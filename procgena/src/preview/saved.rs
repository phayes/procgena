//! Library pictures kept on disk, so that a later launch shows them
//! without drawing them again.

use super::atlas::DOWNSAMPLE_WGSL;
use super::render::{BIOME_WGSL, IMPOSTORS_WGSL, STAGE_WGSL};
use super::terrain::TERRAIN_WGSL;
use crate::assets::{Producer, Wanted};
use crate::recipes::{self, BIOME, ECOTOPE, TERRAIN};
use image::ImageEncoder;
use procgena_core::DEFAULT_BASE_SEED;
use procgena_core::derived::{DerivedKey, DerivedStore, KeyBuilder};
use procgena_core::library::{Layer, Library};
use procgena_gpu::Specimen;
use procgena_gpu::flora_maps::texture_fingerprint;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, Mutex};

/// The width and height of a library picture, in pixels.
pub const PICTURE: u32 = 256;

/// The revision of each kind's pictures, by kind. Raise a kind's number
/// whenever code on the CPU changes how its pictures look, such as the
/// terrain or placement code behind a Biome's picture. A kind that isn't
/// listed, such as a World, is never saved.
const REVISIONS: [(&str, u32); 13] = [
    ("flora", 2),
    ("vine", 1),
    ("mushroom", 1),
    ("plant", 1),
    ("flower", 2),
    ("fruit", 2),
    ("produce", 1),
    ("deadwood", 1),
    ("stone", 1),
    ("texture", 1),
    (TERRAIN, 1),
    (ECOTOPE, 4),
    (BIOME, 3),
];

/// Where a library picture is kept: a PNG file in a store of derived
/// files, named by its recipe and keyed by everything it is drawn from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedPicture {
    store: DerivedStore,
    folder: String,
    name: String,
    key: DerivedKey,
}

impl SavedPicture {
    /// The file for the picture of `spec`, the saved settings of the recipe
    /// `name` of its kind, kept in `store`. `library` finds the textures
    /// the settings name.
    ///
    /// # Errors
    ///
    /// When `spec`'s kind has no saved pictures, such as a World, or its
    /// settings can't be read.
    pub fn new(
        store: DerivedStore,
        library: &Library,
        name: &str,
        spec: &Specimen,
    ) -> Result<Self, String> {
        Ok(Self {
            store,
            folder: folder(spec.kind),
            name: name.to_owned(),
            key: key(library, spec)?,
        })
    }

    /// The picture's pixels, read from its file: `PICTURE` rows of
    /// `PICTURE` sRGB pixels with alpha, top row first. `None` when there is
    /// no file for this key, or it can't be read as such a picture.
    pub fn load(&self) -> Option<Vec<u8>> {
        let bytes = self.store.read(&self.folder, &self.name, self.key, "png")?;
        let picture = image::load_from_memory_with_format(&bytes, image::ImageFormat::Png)
            .ok()?
            .into_rgba8();
        (picture.dimensions() == (PICTURE, PICTURE)).then(|| picture.into_raw())
    }

    /// Writes `pixels`, laid out as [`load`](Self::load) gives them, as the
    /// picture's file, replacing the file of any earlier version of it.
    ///
    /// # Errors
    ///
    /// When the pixels are the wrong size or the file can't be written.
    pub fn save(&self, pixels: &[u8]) -> Result<(), String> {
        let png = png(pixels)?;
        self.store
            .write(&self.folder, &self.name, self.key, "png", &png)
            .map(drop)
            .map_err(|e| format!("Can't save a library picture: {e}"))
    }
}

/// The folder of a store that holds the pictures of `kind`.
fn folder(kind: &str) -> String {
    format!("previews/{kind}")
}

/// The library pictures of the built-in recipes, for `procgena assets`:
/// each one under the key it has now, drawn as Studio draws it. The first
/// picture it draws opens a GPU device, kept for the rest.
#[derive(Default)]
pub struct Previews {
    drawer: RefCell<Option<Drawer>>,
}

impl Producer for Previews {
    fn label(&self) -> &str {
        "previews"
    }

    fn wanted(&self, library: &Library) -> Vec<Wanted> {
        // Every built-in recipe of a kind whose pictures are saved, read as
        // Studio reads it. A recipe that can't be read has no picture.
        REVISIONS
            .iter()
            .flat_map(|(kind, _)| library.entries(kind))
            .filter(|entry| entry.layer == Layer::BuiltIn)
            .filter_map(|entry| {
                let spec = recipes::resolve(library, entry.kind, &entry.key, entry.layer).ok()?;
                Some(Wanted {
                    folder: folder(entry.kind),
                    key: key(library, &spec).ok()?,
                    name: entry.key,
                    ext: "png".to_owned(),
                })
            })
            .collect()
    }

    fn make(&self, library: &Library, wanted: &Wanted) -> Result<Vec<u8>, String> {
        // The recipe, read as `wanted` lists it.
        let kind = REVISIONS
            .iter()
            .map(|(kind, _)| *kind)
            .find(|kind| folder(kind) == wanted.folder)
            .ok_or_else(|| format!("No pictures are kept in {}", wanted.folder))?;
        let spec = recipes::resolve(library, kind, &wanted.name, Layer::BuiltIn)?;

        // Drawn, on the device of the first picture.
        let mut drawer = self.drawer.borrow_mut();
        let drawer = match &mut *drawer {
            Some(drawer) => drawer,
            empty => empty.insert(Drawer::new()?),
        };
        let pixels = drawer.draw(library, &spec)?;
        png(&pixels)
    }
}

/// Draws library pictures on a GPU device of its own, as Studio draws them.
struct Drawer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    generator: procgena_gpu::Generator,
    stage: super::Stage,
    tile: super::Target,
    terrain: Option<super::terrain::Stage>,
}

impl Drawer {
    /// Opens the first GPU device the system offers, with all it can do
    /// apart from experimental features.
    fn new() -> Result<Self, String> {
        use bevy::tasks::block_on;
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = block_on(instance.request_adapter(&Default::default()))
            .map_err(|e| format!("No GPU to draw library pictures with: {e}"))?;
        let descriptor = wgpu::DeviceDescriptor {
            label: Some("Library pictures"),
            required_features: adapter.features() - wgpu::Features::all_experimental_mask(),
            required_limits: adapter.limits(),
            ..Default::default()
        };
        let (device, queue) = block_on(adapter.request_device(&descriptor))
            .map_err(|e| format!("No GPU to draw library pictures with: {e}"))?;
        procgena_biome::set_placement_device(&procgena_biome::Compute::new(&device, &queue));
        Ok(Self {
            generator: procgena_gpu::Generator::new(&device),
            stage: super::Stage::new(&device),
            tile: super::Target::new(&device, [PICTURE, PICTURE]),
            terrain: None,
            device,
            queue,
        })
    }

    /// The picture of `spec`, laid out as [`SavedPicture::load`] gives it,
    /// with the textures and cards `library` names. Waits for any card it
    /// names to download.
    fn draw(&mut self, library: &Library, spec: &Specimen) -> Result<Vec<u8>, String> {
        let (d, q) = (&self.device, &self.queue);
        self.stage.maps.set_library(library);
        let size = wgpu::Extent3d {
            width: PICTURE,
            height: PICTURE,
            depth_or_array_layers: 1,
        };
        let texture = d.create_texture(&wgpu::TextureDescriptor {
            label: Some("Library picture"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: super::render::FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&Default::default());
        loop {
            // Draw it.
            let mut encoder = d.create_command_encoder(&Default::default());
            let tools = super::PictureTools {
                device: d,
                queue: q,
                generator: &self.generator,
                stage: &mut self.stage,
                tile: &self.tile,
                terrain: &mut self.terrain,
                overview: None,
            };
            let base = DEFAULT_BASE_SEED;
            super::draw_picture(tools, &mut encoder, spec, base, &view).map_err(|error| {
                error.unwrap_or_else(|| format!("The {} can't be grown", spec.kind))
            })?;
            if !self.stage.maps.waiting() {
                return read_back(d, q, encoder, &texture, size);
            }

            // A card it names is still downloading: wait for it, then draw
            // it again.
            q.submit([encoder.finish()]);
            while self.stage.maps.waiting() {
                std::thread::sleep(std::time::Duration::from_millis(10));
                if let (_, Some(error)) = self.stage.maps.poll(d, q) {
                    return Err(error);
                }
            }
        }
    }
}

/// Submits `encoder` with a copy of `texture`, a `PICTURE`-square picture
/// of `size`, and gives its pixels once the GPU has run it.
fn read_back(
    d: &wgpu::Device,
    q: &wgpu::Queue,
    mut encoder: wgpu::CommandEncoder,
    texture: &wgpu::Texture,
    size: wgpu::Extent3d,
) -> Result<Vec<u8>, String> {
    let row = PICTURE * 4;
    let buffer = d.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Library picture"),
        size: u64::from(row * PICTURE),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: Some(PICTURE),
            },
        },
        size,
    );
    q.submit([encoder.finish()]);
    buffer.slice(..).map_async(wgpu::MapMode::Read, |_| ());
    d.poll(wgpu::PollType::wait_indefinitely())
        .map_err(|e| e.to_string())?;
    let pixels = buffer
        .get_mapped_range(..)
        .map_err(|e| e.to_string())?
        .to_vec();
    Ok(pixels)
}

/// `pixels`, laid out as [`SavedPicture::load`] gives them, as a PNG file.
///
/// # Errors
///
/// When the pixels are the wrong size.
fn png(pixels: &[u8]) -> Result<Vec<u8>, String> {
    if pixels.len() != (PICTURE * PICTURE * 4) as usize {
        return Err(format!(
            "A library picture has {} bytes, not {}",
            pixels.len(),
            PICTURE * PICTURE * 4
        ));
    }
    let mut png = Vec::new();
    image::codecs::png::PngEncoder::new(&mut png)
        .write_image(pixels, PICTURE, PICTURE, image::ExtendedColorType::Rgba8)
        .map_err(|e| e.to_string())?;
    Ok(png)
}

/// Records, in `encoder`, a copy of `texture`, a `PICTURE`-square picture
/// in the preview's format, and saves it to `saved` on another thread once
/// the commands have run. A save that fails is reported once a run.
pub(super) fn save_when_drawn(
    device: &wgpu::Device,
    encoder: &mut wgpu::CommandEncoder,
    texture: &wgpu::Texture,
    saved: Arc<SavedPicture>,
) {
    // Copy the picture into a buffer that can be read.
    let row = PICTURE * 4;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Library picture"),
        size: u64::from(row * PICTURE),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: Some(PICTURE),
            },
        },
        wgpu::Extent3d {
            width: PICTURE,
            height: PICTURE,
            depth_or_array_layers: 1,
        },
    );

    // Once copied, encode and write it away from the render thread.
    encoder.map_buffer_on_submit(&buffer.clone(), wgpu::MapMode::Read, .., move |mapped| {
        let Some(pixels) = mapped
            .ok()
            .and_then(|()| buffer.get_mapped_range(..).ok())
            .map(|bytes| bytes.to_vec())
        else {
            return;
        };
        buffer.unmap();
        std::thread::spawn(move || {
            static REPORTED: AtomicBool = AtomicBool::new(false);
            if let Err(error) = saved.save(&pixels)
                && !REPORTED.swap(true, Ordering::Relaxed)
            {
                bevy::log::warn!("{error}");
            }
        });
    });
}

/// The key of the picture of `spec`: its settings, the textures they name
/// as `library` gives them, the picture's size, and the shaders and
/// revision of its kind. The picture must show the default base seed, which
/// isn't part of the key.
///
/// # Errors
///
/// When `spec`'s kind has no saved pictures, or its settings can't be read.
pub fn key(library: &Library, spec: &Specimen) -> Result<DerivedKey, String> {
    let revision = REVISIONS
        .iter()
        .find(|(kind, _)| *kind == spec.kind)
        .map(|(_, revision)| *revision)
        .ok_or_else(|| format!("Pictures of a {} aren't saved", spec.kind))?;
    let names = recipes::texture_names(spec)?;
    let textures = texture_fingerprint(library, names.iter().map(String::as_str));
    Ok(KeyBuilder::new("preview", revision)
        .bytes(spec.kind.as_bytes())
        .settings(&spec.value)
        .bytes(&PICTURE.to_le_bytes())
        .bytes(&textures)
        .bytes(&shader_digest(spec.kind))
        .finish())
}

/// A hash of the text of every shader that draws a picture of `kind`,
/// worked out once a run for each kind.
fn shader_digest(kind: &'static str) -> [u8; 8] {
    static DIGESTS: LazyLock<Mutex<HashMap<&'static str, [u8; 8]>>> =
        LazyLock::new(Default::default);
    *DIGESTS.lock().unwrap().entry(kind).or_insert_with(|| {
        let mut hash = procgena_core::ContentHasher::new();
        let shaders = shaders(kind);
        hash.write_usize(shaders.len());
        for source in shaders {
            hash.write_str(source);
        }
        hash.finish().to_le_bytes()
    })
}

/// The text of every shader that draws a picture of `kind`.
fn shaders(kind: &str) -> Vec<&'static str> {
    let mut shaders = vec![STAGE_WGSL];
    shaders.extend(super::develop::TARGET_WGSL);
    let terrain = |shaders: &mut Vec<&'static str>| {
        shaders.push(TERRAIN_WGSL);
        shaders.extend(procgena_terrain_gpu::SHADERS);
    };
    if kind == TERRAIN {
        terrain(&mut shaders);
    } else if kind == ECOTOPE || kind == BIOME {
        // A placed scene draws every kind of asset, some as impostors.
        shaders.extend([IMPOSTORS_WGSL, BIOME_WGSL, DOWNSAMPLE_WGSL]);
        for asset in procgena_gpu::KINDS {
            shaders.extend(procgena_gpu::kind_shaders(asset));
        }
        if kind == BIOME {
            terrain(&mut shaders);
        }
    } else {
        shaders.extend(procgena_gpu::kind_shaders(kind));
    }
    shaders
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recipes::RecipeId;
    use crate::studio::StudioLibrary as Studio;

    /// A scratch folder for test `name`, empty.
    fn scratch(name: &str) -> std::path::PathBuf {
        let folder = std::env::temp_dir().join(format!("procgena-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        folder
    }

    /// The built-in recipe `key` of `kind`.
    fn builtin(lib: &Studio, kind: &str, key: &str) -> Specimen {
        let id = lib.find(kind, key, true).unwrap();
        lib.saved(&id).unwrap()
    }

    #[test]
    fn a_key_follows_settings_named_textures_and_kind() {
        let lib = Studio::open(None);
        let stone = builtin(&lib, "stone", "standing_stone");
        let first = key(lib.core(), &stone).unwrap();
        assert_eq!(key(lib.core(), &stone).unwrap(), first);

        // Other settings.
        let mut other = (*stone.value).clone();
        other["scale"] = 2.5.into();
        let other = Specimen::new(stone.kind, other);
        assert_ne!(key(lib.core(), &other).unwrap(), first);

        // The same settings, with a project's version of the texture they
        // name.
        let folder = scratch("picture-texture");
        let project = Studio::open(Some(&folder));
        let recipes = project.project.as_ref().unwrap().recipes();
        let path =
            procgena_core::library::recipe_path(recipes, "texture", "crustose_lichen_outcrop");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(
            &path,
            "base: builtin:crustose_lichen_outcrop\ntexture:\n  grain: 0.1\n",
        )
        .unwrap();
        let project = Studio::open(Some(&folder));
        assert_ne!(key(project.core(), &stone).unwrap(), first);

        // Each kind is drawn by its own shaders, and a World isn't saved.
        assert_ne!(shader_digest("stone"), shader_digest("plant"));
        assert_ne!(shader_digest(ECOTOPE), shader_digest(BIOME));
        let world = builtin(&lib, crate::recipes::WORLD, "rain_shadow");
        assert!(key(lib.core(), &world).is_err());
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn the_asset_command_wants_the_pictures_studio_saves() {
        let lib = Studio::open(None);
        let wanted = Previews::default().wanted(lib.core());

        // The same file Studio saves for a built-in stone, and none for a
        // World.
        let id = lib.find("stone", "standing_stone", true).unwrap();
        let saved = lib.saved_picture(&id, &lib.saved(&id).unwrap()).unwrap();
        let stone = wanted
            .iter()
            .find(|w| w.folder == "previews/stone" && w.name == "standing_stone")
            .unwrap();
        assert_eq!((stone.key, stone.ext.as_str()), (saved.key, "png"));
        assert!(
            wanted
                .iter()
                .all(|w| !w.folder.ends_with(crate::recipes::WORLD))
        );
        assert!(wanted.iter().any(|w| w.folder == "previews/biome"));
    }

    #[test]
    #[ignore = "requires a GPU"]
    fn the_asset_command_draws_pictures_as_studio_does() {
        let lib = Studio::open(None);
        let previews = Previews::default();
        let wanted = previews.wanted(lib.core());
        let picture = |folder: &str, name: &str| {
            let wanted = wanted
                .iter()
                .find(|w| w.folder == folder && w.name == name)
                .unwrap();
            let png = previews.make(lib.core(), wanted).unwrap();
            image::load_from_memory_with_format(&png, image::ImageFormat::Png)
                .unwrap()
                .into_rgba8()
        };

        // A stone, a tree with its bark and an Ecotope, each a full-size
        // picture with something drawn in the middle of it.
        for (folder, name) in [
            ("previews/stone", "standing_stone"),
            ("previews/flora", "tg_english_oak_full"),
            ("previews/ecotope", "pine_forest_floor"),
        ] {
            let picture = picture(folder, name);
            assert_eq!(picture.dimensions(), (PICTURE, PICTURE), "{name}");
            let corner = *picture.get_pixel(0, 0);
            let middle = *picture.get_pixel(PICTURE / 2, PICTURE / 2);
            assert_ne!(middle, corner, "{name} is blank");
        }
    }

    #[test]
    fn pictures_go_to_the_built_in_or_project_store_and_read_back() {
        let folder = scratch("picture-stores");
        let lib = Studio::open(Some(&folder));
        let id = lib.find("stone", "standing_stone", true).unwrap();
        let stone = lib.saved(&id).unwrap();

        // A built-in recipe's picture is kept with the built-in assets, a
        // project recipe's in the project, and an import's nowhere.
        let saved = lib.saved_picture(&id, &stone).unwrap();
        assert_eq!(saved.store, lib.core().derived().unwrap());
        let project = RecipeId::Recipe {
            kind: "stone",
            layer: procgena_core::library::Layer::Project,
            key: "my_stone".into(),
        };
        let mine = lib.saved_picture(&project, &stone).unwrap();
        assert_eq!(mine.store, DerivedStore::project(&folder));
        assert_eq!(mine.key, saved.key);
        assert!(lib.saved_picture(&RecipeId::Loose(0), &stone).is_none());

        // Written, it reads back as written; nothing else does.
        let pixels: Vec<u8> = (0..PICTURE * PICTURE * 4)
            .map(|n| (n % 251) as u8)
            .collect();
        assert!(mine.load().is_none());
        mine.save(&pixels).unwrap();
        assert_eq!(mine.load().unwrap(), pixels);
        assert!(mine.save(&pixels[4..]).is_err());
        let mut other = mine.clone();
        other.key = DerivedKey(other.key.0 ^ 1);
        assert!(other.load().is_none());
        std::fs::remove_dir_all(folder).unwrap();
    }
}
