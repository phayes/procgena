//! Bakes the models of scenes on a background thread, and keeps them on disk.
use super::model::{self, Baked, Textures};
use crate::preview::{grow, maps::Maps, viewed};
use ::lodlets::{
    ModelFile,
    lighting::LightCopy,
    ranges::{FileRanges, MemoryRanges, RangeSource},
};
use bevy::tasks::block_on;
use lodlets_wgpu::draw::{DrawModel, Kind, Loader, Program, Resources, Shader, Source};
use procgena_core::{
    derived::{DerivedKey, DerivedStore, KeyBuilder},
    library::Library,
};
use procgena_gpu::{Generator, Materials, Specimen, flora_maps};
use std::{
    collections::{BTreeMap, HashMap},
    panic::{self, AssertUnwindSafe},
    sync::{
        Arc, OnceLock, Weak,
        mpsc::{Receiver, Sender, channel},
    },
    time::{Duration, SystemTime},
};
use wgpu::{util::DeviceExt, *};

/// Raise this whenever a change to the code that prepares specimens for baking
/// changes the models.
const REVISION: u32 = 5;
/// The most that saved models may take up. The least recently used go first.
const MOST_BYTES: u64 = 30 << 30;
const EXTENSION: &str = "lodlets";
const LIGHT: &str = "light";

/// A specimen's model, which may still be baking.
pub struct Model(OnceLock<Result<Ready, String>>);

/// A model that can be drawn.
pub struct Ready {
    pub model: Arc<DrawModel>,
    /// The shader of each of the model's meshes. `None` for the plain one.
    pub shaders: Vec<Option<Arc<Shader>>>,
    /// Whole-specimen densities, including the parts that stay triangles.
    pub light: Option<Arc<LightCopy>>,
}

impl Model {
    /// `None` until the model is baked, and if that fails.
    pub fn ready(&self) -> Option<&Ready> {
        self.0.get()?.as_ref().ok()
    }

    pub fn is_pending(&self) -> bool {
        self.0.get().is_none()
    }

    /// Why baking failed, if it did.
    pub fn error(&self) -> Option<&str> {
        self.0.get()?.as_ref().err().map(String::as_str)
    }
}

/// A specimen to bake, unless nobody waits for it anymore.
struct Job {
    model: Weak<Model>,
    key: DerivedKey,
    item: Specimen,
    materials: Materials,
    library: Library,
}

/// The models of all scenes.
pub struct Models {
    models: HashMap<DerivedKey, Weak<Model>>,
    jobs: Sender<Job>,
}

impl Models {
    /// Starts the thread that bakes. It ends once this is dropped and its last
    /// bake has finished.
    pub fn new(
        gpu: (&Device, &Queue),
        generator: Arc<Generator>,
        loader: Arc<Loader>,
        patterned: Program,
    ) -> Self {
        let (jobs, waiting) = channel();
        let worker = Worker {
            device: gpu.0.clone(),
            queue: gpu.1.clone(),
            generator,
            loader,
            patterned,
            maps: Maps::default(),
        };
        let thread = std::thread::Builder::new().name("Bake models".into());
        let thread = thread.spawn(move || worker.run(&waiting));
        thread.expect("start a thread");
        Self {
            models: HashMap::new(),
            jobs,
        }
    }

    /// Returns the model of `item`, which starts to load or bake if no scene
    /// uses it yet. `materials` are those of its mesh. Dropping the last handle
    /// cancels a bake that hasn't started.
    ///
    /// # Errors
    ///
    /// When the settings of `item` can't be read.
    pub fn request(
        &mut self,
        library: &Library,
        item: &Specimen,
        materials: &Materials,
    ) -> Result<Arc<Model>, String> {
        let item = viewed(item);
        let key = key(library, &item)?;
        if let Some(model) = self.models.get(&key).and_then(Weak::upgrade) {
            return Ok(model);
        }
        self.models.retain(|_, model| model.strong_count() > 0);

        let model = Arc::new(Model(OnceLock::new()));
        self.models.insert(key, Arc::downgrade(&model));
        let job = Job {
            model: Arc::downgrade(&model),
            key,
            item,
            materials: materials.clone(),
            library: library.clone(),
        };
        let sent = self.jobs.send(job);
        sent.map_err(|_| "The thread that bakes models has stopped")?;
        Ok(model)
    }
}

/// Names everything that shapes the model of `item`.
fn key(library: &Library, item: &Specimen) -> Result<DerivedKey, String> {
    let names = crate::recipes::texture_names(item)?;
    let textures = flora_maps::texture_fingerprint(library, names.iter().map(String::as_str));
    Ok(KeyBuilder::new("model", REVISION)
        .bytes(item.kind.as_bytes())
        .settings(&item.value)
        .bytes(&item.base_seed().to_le_bytes())
        .bytes(&textures)
        .bytes(&model::fingerprint())
        .shaders(&procgena_gpu::kind_shaders(item.kind))
        .finish())
}

impl Job {
    /// Fails once no scene wants the model anymore. Call this on the thread that
    /// makes it.
    fn check_wanted(&self) -> Result<(), String> {
        // That thread holds the model too.
        if self.model.strong_count() < 2 {
            return Err("No scene needs this model anymore".into());
        }
        Ok(())
    }
}

/// What the background thread works with.
struct Worker {
    device: Device,
    queue: Queue,
    generator: Arc<Generator>,
    loader: Arc<Loader>,
    /// Draws materials with a pattern, once it has the textures they need.
    patterned: Program,
    maps: Maps,
}

impl Worker {
    fn run(mut self, jobs: &Receiver<Job>) {
        while let Ok(job) = jobs.recv() {
            let Some(model) = job.model.upgrade() else {
                continue;
            };
            let start = std::time::Instant::now();
            let made = panic::catch_unwind(AssertUnwindSafe(|| self.make(&job)));
            let made = made.unwrap_or_else(|_| Err("The baker stopped unexpectedly".into()));
            let kind = job.item.kind;
            bevy::log::debug!("Model of a {kind} ready after {:?}", start.elapsed());
            let _ = model.0.set(made);
        }
    }

    fn make(&mut self, job: &Job) -> Result<Ready, String> {
        self.maps.set_library(&job.library);
        let folder = format!("models/{}", job.item.kind);
        let name = job.key.to_string();
        let key = u128::from(job.key.0).to_le_bytes();

        // Use the saved model if there is one.
        let store = job.library.derived();
        let saved = store.as_ref().and_then(|store| {
            let path = store.file(&folder, &name, job.key, EXTENSION).ok()?;
            let ranges = FileRanges::open(path).ok()?;
            let file = block_on(ModelFile::open(Arc::new(ranges))).ok()?;
            if file.fingerprint() != key {
                return None;
            }
            let bytes = store.read(&folder, &name, job.key, LIGHT)?;
            let light = LightCopy::decode(&bytes, key).ok()?;
            for ext in [EXTENSION, LIGHT] {
                touch(store, &folder, &name, job.key, ext);
            }
            let baked = Baked {
                file,
                light: Some(light),
            };
            let loaded = self.load(baked, &job.materials);
            loaded
                .inspect_err(|error| bevy::log::warn!("Can't load a saved model: {error}"))
                .ok()
        });

        // Otherwise bake it, and save it for the next launch.
        if let Some(ready) = saved {
            return Ok(ready);
        }
        let mut baked = self.bake(job, key)?;
        match stream(store.as_ref(), &folder, &name, job.key, &baked) {
            Ok(file) => baked.file = file,
            Err(error) => bevy::log::warn!("Can't stream this model, keeping it resident: {error}"),
        }
        self.load(baked, &job.materials)
    }

    /// Prepare the coarse fallback and shaders. The rest streams on demand.
    fn load(&mut self, baked: Baked, materials: &Materials) -> Result<Ready, String> {
        let source = Source::File(baked.file);
        let gpu = (&self.device, &self.queue);
        let mut loading = self.loader.start(&source, gpu).map_err(describe)?;
        let model = loop {
            if let Some(model) = loading.advance().map_err(describe)? {
                break model;
            }
            let polled = self.device.poll(PollType::wait_indefinitely());
            polled.map_err(|error| error.to_string())?;
        };
        let kinds = model::kinds(source.layout(), &model.materials);
        let shaders = self.shaders(&kinds, materials)?;
        Ok(Ready {
            model,
            shaders,
            light: baked.light.map(Arc::new),
        })
    }

    /// Grows and bakes a specimen.
    fn bake(&mut self, job: &Job, key: [u8; 16]) -> Result<Baked, String> {
        let Self { device, queue, .. } = self;
        let mut encoder = device.create_command_encoder(&Default::default());
        let mesh = grow(
            &self.generator,
            device,
            &mut encoder,
            &job.item,
            &job.library,
        )?;
        queue.submit([encoder.finish()]);

        // Leaf cards can still be on their way from the internet.
        let textures = loop {
            let textures = Textures::new(&mut self.maps, device, queue, &mesh.materials);
            self.maps.check_paint()?;
            if !self.maps.waiting() {
                break textures;
            }
            while self.maps.waiting() {
                std::thread::sleep(Duration::from_millis(20));
                job.check_wanted()?;
                if let (_, Some(error)) = self.maps.poll(device, queue) {
                    return Err(error);
                }
            }
        };

        job.check_wanted()?;
        model::bake((device, queue), (job.item.kind, &mesh), &textures, key)
    }

    /// Finds the shader for each of these `kinds` of material, and compiles all
    /// pipelines that their meshes can need.
    fn shaders(
        &mut self,
        kinds: &[u32],
        materials: &Materials,
    ) -> Result<Vec<Option<Arc<Shader>>>, String> {
        let mut made = BTreeMap::new();
        for &kind in kinds {
            if made.contains_key(&kind) {
                continue;
            }
            if kind >= FIRST_PATTERN {
                made.insert(kind, Arc::new(self.pattern(kind, materials)?));
            }
        }
        let pipelines = &self
            .loader
            .pipelines()
            .ok_or("No model is loaded")?
            .meshlets;
        for shader in made.values().chain([&pipelines.matte]) {
            for kind in Kind::all() {
                pipelines.warm(&self.device, shader, kind);
            }
        }
        Ok(kinds.iter().map(|kind| made.get(kind).cloned()).collect())
    }

    /// Makes the shader for one kind of material with a pattern.
    fn pattern(&mut self, kind: u32, own: &Materials) -> Result<Shader, String> {
        let (device, queue) = (&self.device, &self.queue);
        let maps = [&own.surface, &own.secondary];
        let [surface, secondary] = maps.map(|key| self.maps.get(device, queue, key.as_deref()));
        self.maps.check_paint()?;

        // Must match `Look` in shaders/lodlets/meshlets.wesl.
        let [a, b] = own.projection;
        let [r, g, blue] = own.stem_average;
        let look = [
            own.pattern_colour,
            own.pattern,
            [a, b, 0., 0.],
            [r, g, blue, 0.],
            [f32::from_bits(kind), 0., 0., 0.],
        ];
        let look = device.create_buffer_init(&util::BufferInitDescriptor {
            label: Some("Material pattern"),
            contents: bytemuck::cast_slice(&look),
            usage: BufferUsages::UNIFORM,
        });
        let sampler = device.create_sampler(&SamplerDescriptor {
            address_mode_u: AddressMode::Repeat,
            address_mode_v: AddressMode::Repeat,
            min_filter: FilterMode::Linear,
            mag_filter: FilterMode::Linear,
            mipmap_filter: MipmapFilterMode::Linear,
            ..Default::default()
        });

        let texture = BindingType::Texture {
            sample_type: TextureSampleType::Float { filterable: true },
            view_dimension: TextureViewDimension::D2,
            multisampled: false,
        };
        let types = [
            BindingType::Buffer {
                ty: BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            texture,
            texture,
            BindingType::Sampler(SamplerBindingType::Filtering),
        ];
        let entries = (0..).zip(types).map(|(binding, ty)| BindGroupLayoutEntry {
            binding,
            visibility: ShaderStages::FRAGMENT,
            ty,
            count: None,
        });
        let layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("Material pattern"),
            entries: &entries.collect::<Vec<_>>(),
        });
        let resources = [
            look.as_entire_binding(),
            BindingResource::TextureView(&surface),
            BindingResource::TextureView(&secondary),
            BindingResource::Sampler(&sampler),
        ];
        let entries = (0..).zip(resources);
        let entries = entries.map(|(binding, resource)| BindGroupEntry { binding, resource });
        let group = device.create_bind_group(&BindGroupDescriptor {
            label: Some("Material pattern"),
            layout: &layout,
            entries: &entries.collect::<Vec<_>>(),
        });
        let program = Program {
            resources: Some(Resources { layout, group }),
            ..self.patterned.clone()
        };
        Ok(Shader::new(device, program))
    }
}

/// The first material number with a pattern, as `patterned` in
/// `shaders/pattern.wesl` counts them.
const FIRST_PATTERN: u32 = 4;

/// Writes an error with everything that led to it.
fn describe(error: impl std::fmt::Display) -> String {
    format!("{error:#}")
}

/// Open newly baked models the same way as saved ones. Loading the full
/// model would pin even fine triangles in GPU memory. A read-only library
/// can still stream from the encoded bytes kept in system memory.
fn stream(
    store: Option<&DerivedStore>,
    folder: &str,
    name: &str,
    key: DerivedKey,
    baked: &Baked,
) -> Result<ModelFile, String> {
    let bytes = baked.file.to_bytes().map_err(describe)?;
    let save = |store: &DerivedStore, light: &LightCopy| -> Result<FileRanges, String> {
        let cells = light.encode(baked.file.fingerprint()).map_err(describe)?;
        store
            .write(folder, name, key, LIGHT, &cells)
            .map_err(describe)?;
        let path = store
            .write(folder, name, key, EXTENSION, &bytes)
            .map_err(describe)?;
        let file = FileRanges::open(path).map_err(describe)?;
        trim(store, MOST_BYTES);
        Ok(file)
    };
    let disk = store.zip(baked.light.as_ref()).and_then(|(store, light)| {
        save(store, light)
            .inspect_err(|error| bevy::log::warn!("Can't save a model: {error}"))
            .ok()
    });
    let source: Arc<dyn RangeSource> = match disk {
        Some(file) => Arc::new(file),
        None => Arc::new(MemoryRanges(bytes.into())),
    };
    block_on(ModelFile::open(source)).map_err(describe)
}

/// Marks a saved model as used now.
fn touch(store: &DerivedStore, folder: &str, name: &str, key: DerivedKey, ext: &str) {
    let Ok(path) = store.file(folder, name, key, ext) else {
        return;
    };
    // Failing only means that the file is deleted sooner.
    if let Ok(file) = std::fs::File::options().append(true).open(path) {
        let _ = file.set_modified(SystemTime::now());
    }
}

#[test]
fn a_tree_has_a_model_for_each_base_seed() {
    let library = crate::recipes::builtin_library();
    let layer = procgena_core::library::Layer::BuiltIn;
    let find = |kind, name| Specimen::resolve(&library, kind, name, layer).unwrap();

    // A tree's twigs change with the base seed. A stone doesn't change.
    let oak = find("flora", "tg_english_oak");
    let stone = find("stone", "boulder");
    let name = |item: &Specimen, base| key(&library, &item.with_base_seed(base)).unwrap();
    assert_ne!(name(&oak, 0), name(&oak, 7));
    assert_eq!(name(&oak, 7), name(&oak, 7));
    assert_eq!(name(&stone, 0), name(&stone, 7));
}

/// Evict a model and its densities together. An incomplete pair costs a
/// fresh bake on the next load, no matter which file survived.
fn trim(store: &DerivedStore, limit: u64) {
    let mut models = BTreeMap::new();
    for file in store.list() {
        if !file.folder.starts_with("models/")
            || file.key.is_none()
            || !matches!(file.ext.as_str(), EXTENSION | LIGHT)
        {
            continue;
        }
        let modified = std::fs::metadata(&file.path)
            .and_then(|data| data.modified())
            .unwrap_or(SystemTime::UNIX_EPOCH);
        let (used, bytes, paths) = models
            .entry(file.path.with_extension(""))
            .or_insert_with(|| (modified, 0, Vec::new()));
        *used = modified.max(*used);
        *bytes += file.bytes;
        paths.push(file.path);
    }
    let mut models: Vec<_> = models.into_values().collect();
    models.sort_by_key(|(used, ..)| std::cmp::Reverse(*used));
    let mut total = 0;
    for (_, bytes, paths) in models {
        total += bytes;
        if total > limit {
            for path in paths {
                let _ = std::fs::remove_file(path);
            }
        }
    }
}

#[test]
fn the_cache_keeps_models_and_densities_together() {
    let root = std::env::temp_dir().join(format!("procgena-models-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let store = DerivedStore::new(&root);
    let write = |folder, key: DerivedKey, ext| {
        store
            .write(folder, &key.to_string(), key, ext, &[0; 4])
            .unwrap()
    };
    let pair = |key| [EXTENSION, LIGHT].map(|ext| write("models/flora", key, ext));
    let old = pair(DerivedKey(1));
    for path in &old {
        let file = std::fs::File::options().append(true).open(path).unwrap();
        file.set_modified(SystemTime::UNIX_EPOCH).unwrap();
    }
    let recent = pair(DerivedKey(2));
    let other = write("textures", DerivedKey(3), LIGHT);
    // Room for one pair and half the other one.
    trim(&store, 12);
    assert!(recent.iter().all(|path| path.exists()));
    assert!(old.iter().all(|path| !path.exists()));
    assert!(other.exists());
    std::fs::remove_dir_all(root).unwrap();
}
