//! Bakes the models of scenes on a background thread, and keeps them on disk.
use super::model::{self, Textures};
use crate::preview::{grow, maps::Maps, viewed};
use ::lodlets::ModelFile;
use lodlets_wgpu::{
    ModelBaker,
    draw::{DrawModel, Kind, Loader, Program, Resources, Shader, Source},
};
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
const REVISION: u32 = 4;
/// The most that saved models may take up. The least recently used go first.
const MOST_BYTES: u64 = 30 << 30;
const EXTENSION: &str = "lodlets";

/// A specimen's model, which may still be baking.
pub struct Model(OnceLock<Result<Ready, String>>);

/// A model that can be drawn.
pub struct Ready {
    pub model: Arc<DrawModel>,
    /// The shader of each of the model's meshes. `None` for the plain one.
    pub shaders: Vec<Option<Arc<Shader>>>,
    /// How much light passes through its leaves from behind. 0 without any.
    pub transmission: f32,
    /// The roughness of its leaves, or of its wood without any.
    pub roughness: f32,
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
        [patterned, thin]: [Program; 2],
    ) -> Self {
        let (jobs, waiting) = channel();
        let worker = Worker {
            device: gpu.0.clone(),
            queue: gpu.1.clone(),
            generator,
            loader,
            patterned,
            thin: Arc::new(Shader::new(gpu.0, thin)),
            maps: Maps::default(),
            baker: None,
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
    /// Draws leaves, and other materials that let light through.
    thin: Arc<Shader>,
    maps: Maps,
    baker: Option<ModelBaker>,
}

impl Worker {
    fn run(mut self, jobs: &Receiver<Job>) {
        while let Ok(job) = jobs.recv() {
            let Some(model) = job.model.upgrade() else {
                continue;
            };
            let start = std::time::Instant::now();
            let made = panic::catch_unwind(AssertUnwindSafe(|| self.make(&job)));
            let made = made.unwrap_or_else(|_| {
                // The baker may have stopped halfway, so start with another one.
                self.baker = None;
                Err("The baker stopped unexpectedly".into())
            });
            let kind = job.item.kind;
            bevy::log::debug!("Model of a {kind} ready after {:?}", start.elapsed());
            let _ = model.0.set(made);
        }
    }

    fn make(&mut self, job: &Job) -> Result<Ready, String> {
        self.maps.set_library(&job.library);
        let folder = format!("models/{}", job.item.kind);
        let name = job.key.to_string();

        // Use the saved model if there is one.
        let store = job.library.derived();
        let saved = store.as_ref().and_then(|store| {
            let bytes = store.read(&folder, &name, job.key, EXTENSION)?;
            touch(store, &folder, &name, job.key);
            let file = ModelFile::from_bytes(&bytes).ok()?;
            let loaded = self.load(file);
            loaded
                .inspect_err(|error| bevy::log::warn!("Can't load a saved model: {error}"))
                .ok()
        });

        // Otherwise bake it, and save it for the next launch.
        let (model, kinds) = match saved {
            Some(loaded) => loaded,
            None => {
                let file = self.bake(job)?;
                if let Some(store) = &store {
                    let bytes = file.to_bytes().map_err(describe)?;
                    match store.write(&folder, &name, job.key, EXTENSION, &bytes) {
                        Ok(_) => trim(store),
                        Err(error) => bevy::log::warn!("Can't save a model: {error}"),
                    }
                }
                self.load(file)?
            }
        };

        // Find its shaders.
        let shaders = self.shaders(&kinds, &job.materials)?;
        let thin = kinds.iter().any(|&kind| is_thin(kind, &job.materials));
        Ok(Ready {
            model,
            shaders,
            transmission: if thin { job.materials.translucency } else { 0. },
            roughness: model::roughness(&job.materials, kinds.contains(&model::LEAF)),
        })
    }

    /// Prepares a model for drawing. Also returns the kind of material of each
    /// of its meshes.
    fn load(&self, file: ModelFile) -> Result<(Arc<DrawModel>, Vec<u32>), String> {
        // Only the coarsest voxels load now. The rest follow when a view needs them.
        let source = Source::File(file);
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
        Ok((model, kinds))
    }

    /// Grows and bakes a specimen.
    fn bake(&mut self, job: &Job) -> Result<ModelFile, String> {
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

        let baker = match &mut self.baker {
            Some(baker) => baker,
            empty => empty.insert(ModelBaker::new(device, queue).map_err(describe)?),
        };
        let gpu = (&*device, &*queue);
        // This is the longest step, and can't be stopped.
        job.check_wanted()?;
        let model = model::bake(baker, gpu, (job.item.kind, &mesh), &textures)?;
        baker.read(&model, [0; 16]).map_err(describe)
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
            } else if is_thin(kind, materials) {
                made.insert(kind, self.thin.clone());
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

/// Whether light passes through this kind of material. On trees and shrubs, it
/// only passes through leaves.
fn is_thin(kind: u32, own: &Materials) -> bool {
    let tree = own.projection[0] < 0.;
    own.translucency > 0. && (!tree || kind == model::LEAF)
}

/// Writes an error with everything that led to it.
fn describe(error: impl std::fmt::Display) -> String {
    format!("{error:#}")
}

/// Marks a saved model as used now.
fn touch(store: &DerivedStore, folder: &str, name: &str, key: DerivedKey) {
    let Ok(path) = store.file(folder, name, key, EXTENSION) else {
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

/// Deletes the least recently used models beyond [`MOST_BYTES`].
fn trim(store: &DerivedStore) {
    let files = store
        .list()
        .into_iter()
        .filter(|file| file.ext == EXTENSION);
    let used = |file: &procgena_core::derived::DerivedFile| {
        let data = std::fs::metadata(&file.path);
        data.and_then(|data| data.modified())
            .unwrap_or(SystemTime::UNIX_EPOCH)
    };
    let mut files: Vec<_> = files.map(|file| (used(&file), file)).collect();
    files.sort_by_key(|(used, _)| std::cmp::Reverse(*used));
    let mut total = 0;
    for (_, file) in files {
        total += file.bytes;
        if total > MOST_BYTES {
            let _ = std::fs::remove_file(&file.path);
        }
    }
}
