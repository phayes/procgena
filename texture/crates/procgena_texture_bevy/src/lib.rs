//! Allocate Bevy images for texture recipes. A single queue serves all asset
//! families in the app and fills the images on the render device.
pub use cache::{CachedTexture, TextureCache};

use bevy::{
    asset::RenderAssetUsages,
    image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    prelude::*,
    render::{
        Render, RenderApp, RenderSystems,
        render_asset::RenderAssets,
        render_resource::{Extent3d, TextureDimension, TextureFormat},
        renderer::{RenderDevice, RenderQueue},
        texture::GpuImage,
    },
};
use procgena_core::library::Library;
pub use procgena_core_bevy::AssetLibrary;
use procgena_gpu::flora_maps::Painter;
pub use procgena_gpu::flora_maps::{painter_fingerprint, texture_fingerprint};
use procgena_texture::{TextureOptions, TextureRecipe};
use saved::{FinishSaving, SavedMaps, SavedTexture};
use std::convert::Infallible;
use std::sync::{Arc, Mutex, OnceLock};

mod cache;
mod saved;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Layout {
    Orm,
    Orh,
}

struct Job {
    options: TextureOptions,
    height: bool,
    handles: [Handle<Image>; 3],
    /// Where a built-in texture's maps are kept once painted.
    saved: Option<SavedTexture>,
}

/// Keeps the painting job ready in case the saved texture fails to load.
struct Loading {
    job: Job,
    maps: Arc<SavedMaps>,
}

/// Only unfinished requests own handles here. The material cache determines
/// the lifetime of finished images.
#[derive(Clone, Resource, Default)]
pub struct TextureQueue {
    /// The textures to paint.
    paint: Arc<Mutex<Vec<Job>>>,
    /// The textures being read from their saved files.
    loading: Arc<Mutex<Vec<Loading>>>,
    /// Whether the GPU supports BC7, the compression format for saved textures.
    /// This stays unset if the app has no render device.
    bc7: Arc<OnceLock<bool>>,
}

/// What a system needs to request textures: the asset server, the queue and
/// the [`AssetLibrary`] the textures are looked up in. Works with minimal
/// headless test apps that only register the asset server; requests then
/// give default images.
pub type Sources<'w> = (
    Res<'w, AssetServer>,
    Option<Res<'w, TextureQueue>>,
    Option<Res<'w, AssetLibrary>>,
);

/// Adds the texture queue, and the texture kind to the app's
/// [`AssetLibrary`]. Asset plugins that draw textures call it from their
/// `build`; calling it again does nothing.
///
/// Built-in textures painted while the app runs are saved in the
/// background; when the app shuts down, it waits up to 5 seconds for those
/// still being saved. One not saved by then is painted again next time.
pub fn install(app: &mut App) {
    AssetLibrary::register::<TextureRecipe>(app);
    if app.world().contains_resource::<TextureQueue>() {
        return;
    }
    let requests = TextureQueue::default();
    if let Some(render) = app.get_sub_app_mut(RenderApp) {
        render.insert_resource(requests.clone()).add_systems(
            Render,
            paint
                .after(RenderSystems::PrepareAssets)
                .before(RenderSystems::Queue),
        );
    }
    app.insert_resource(requests)
        .init_resource::<FinishSaving>()
        .add_systems(PreStartup, check_bc7)
        .add_systems(Update, finish_loads);
}

/// Checks whether the GPU can read BC7 textures directly.
fn samples_bc7(device: &RenderDevice) -> bool {
    device
        .features()
        .contains(bevy::render::render_resource::WgpuFeatures::TEXTURE_COMPRESSION_BC)
}

/// Records BC7 support before startup if a render device is available.
fn check_bc7(queue: Res<TextureQueue>, device: Option<Res<RenderDevice>>) {
    if let Some(device) = device {
        let _ = queue.bc7.set(samples_bc7(&device));
    }
}

/// Removes completed requests from the loading queue and schedules any textures
/// that failed to load for painting.
fn finish_loads(queue: Res<TextureQueue>) {
    // Lock in the same order as `TextureQueue::request`, which can run at the
    // same time, so neither waits for the other forever.
    let mut paint = queue.paint.lock().unwrap();
    let mut loading = queue.loading.lock().unwrap();
    for Loading { job, maps } in loading.extract_if(.., |loading| loading.maps.tried()) {
        if maps.were_read() {
            debug!("Loaded the texture {} from its saved files", maps.name());
        } else {
            paint.push(job);
        }
    }
}

/// The impostor key part of a specimen drawn without textures, in place of
/// its [`painted_fingerprint`].
pub const UNTEXTURED_KEY_PART: [u8; 8] = *b"plain   ";

/// The [`texture_fingerprint`] of the textures `names` name, as the app's
/// `library` resolves them, for the key of anything that keeps painted
/// pixels, such as an impostor.
///
/// With no library, every name counts as missing, as it does when painting:
/// [`generate`] then gives default images.
#[must_use]
pub fn painted_fingerprint<'a>(
    library: Option<&AssetLibrary>,
    names: impl IntoIterator<Item = &'a str>,
) -> [u8; 8] {
    match library {
        Some(library) => texture_fingerprint(library, names),
        None => texture_fingerprint(&Library::new(), names),
    }
}

/// Linear base colour for the end-grain tint applied by the log material,
/// of the texture `key` names in `library`. White when there is no library
/// or it has no such texture.
pub fn base_color(library: Option<&AssetLibrary>, key: &str) -> Vec3 {
    library
        .ok_or_else(|| "Asset library unavailable".to_owned())
        .and_then(|library| TextureOptions::find(library, key))
        .map(|o| {
            let [r, g, b] = o.color;
            let c = LinearRgba::from(Srgba::rgb(r, g, b));
            Vec3::new(c.red, c.green, c.blue)
        })
        .unwrap_or(Vec3::ONE)
}

fn image(size: u32, color: bool) -> Image {
    let mut image = Image::new_uninit(
        Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        if color {
            TextureFormat::Rgba8UnormSrgb
        } else {
            TextureFormat::Rgba8Unorm
        },
        RenderAssetUsages::RENDER_WORLD,
    );
    if color {
        image.texture_descriptor.mip_level_count = size.ilog2() + 1;
    }
    image.sampler = sampler();
    image
}

/// How every texture map is sampled: repeating, and filtered between
/// texels and levels.
fn sampler() -> ImageSampler {
    ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        ..default()
    })
}

impl TextureQueue {
    /// Returns handles to the colour, normal and surface maps for `key` in
    /// `library`, in that order. Pass an empty `size` to use the recipe’s
    /// resolution. `layout` selects which properties the surface map stores.
    /// Keep the handles to reuse the texture: asking again once it is ready
    /// makes new images.
    ///
    /// On GPUs that support BC7 compression, built-in textures load in the
    /// background when a matching saved copy is available. Materials wait for
    /// the images while the files are read. If the files are missing,
    /// unreadable or unsupported, the GPU paints the texture.
    pub fn request(
        &self,
        library: &Library,
        server: &AssetServer,
        key: &str,
        size: &str,
        layout: Layout,
    ) -> Result<[Handle<Image>; 3], String> {
        let mut options = TextureOptions::find(library, key)?;
        options.resolution = match size {
            "512" => 512,
            "1k" => 1024,
            "2k" => 2048,
            "128" => 128,
            "256" => 256,
            "" => options.resolution,
            _ => return Err(format!("Invalid texture size {size}")),
        };
        let height = matches!(layout, Layout::Orh);

        // The same texture, already asked for and not yet painted or read.
        let mut paint = self.paint.lock().unwrap();
        let mut loading = self.loading.lock().unwrap();
        let same = |job: &&Job| job.options == options && job.height == height;
        if let Some(job) = paint
            .iter()
            .chain(loading.iter().map(|l| &l.job))
            .find(same)
        {
            return Ok(job.handles.clone());
        }

        let size = options.resolution;
        let saved = SavedTexture::find(library, key, &options, height);
        let job = |handles: &[Handle<Image>; 3]| Job {
            options,
            height,
            handles: handles.clone(),
            saved: saved.clone(),
        };

        // Wait for the read to finish before supplying images. Otherwise a
        // material could keep using a blank image after the saved one loads.
        // Only a failed read needs blank images for painting.
        if let Some(saved) = &saved
            && self.bc7.get() == Some(&true)
        {
            let maps = Arc::new(SavedMaps::new(saved.clone(), sampler()));
            let handles = std::array::from_fn(|i| {
                let maps = maps.clone();
                server.add_async(async move {
                    Ok::<_, Infallible>(maps.take(i).unwrap_or_else(|| image(size, i == 0)))
                })
            });
            loading.push(Loading {
                job: job(&handles),
                maps,
            });
            return Ok(handles);
        }

        // The GPU paints these blank images as soon as it receives them.
        let handles = std::array::from_fn(|i| server.add(image(size, i == 0)));
        paint.push(job(&handles));
        Ok(handles)
    }
}

/// [`TextureQueue::request`], logging an error and giving default images
/// when it fails or there is no queue or library. Scene plugins can be used
/// in headless tests with no render world.
pub fn generate(
    queue: Option<&TextureQueue>,
    library: Option<&AssetLibrary>,
    server: &AssetServer,
    key: &str,
    size: &str,
    layout: Layout,
) -> [Handle<Image>; 3] {
    let request = queue
        .ok_or("Procedural texture queue unavailable".to_owned())
        .and_then(|q| {
            let library = library.ok_or("Asset library unavailable")?;
            q.request(library, server, key, size, layout)
        });
    match request {
        Ok(images) => images,
        Err(message) => {
            error!("Unable to generate {key}: {message}");
            default()
        }
    }
}

fn paint(
    pending: Res<TextureQueue>,
    painter: Local<Painter>,
    images: Res<RenderAssets<GpuImage>>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
) {
    let jobs = std::mem::take(&mut *pending.paint.lock().unwrap());
    let compressed = samples_bc7(&device);
    let mut waiting = Vec::new();
    for job in jobs {
        if job.handles.iter().any(|h| images.get(h).is_none()) {
            waiting.push(job);
            continue;
        }
        let d = device.wgpu_device();
        let mut encoder = d.create_command_encoder(&default());
        let maps = match painter.paint_material(d, &mut encoder, &job.options, job.height) {
            Ok(maps) => maps,
            Err(e) => {
                error!("Procedural texture generation failed: {e}");
                continue;
            }
        };
        for (source, handle) in [&maps.albedo, &maps.normal, &maps.orm]
            .into_iter()
            .zip(&job.handles)
        {
            let dst = &images.get(handle).unwrap().texture;
            for level in 0..source.mip_level_count() {
                let mut from = source.as_image_copy();
                let mut to = dst.as_image_copy();
                from.mip_level = level;
                to.mip_level = level;
                let edge = maps.size >> level;
                encoder.copy_texture_to_texture(
                    from,
                    to,
                    Extent3d {
                        width: edge,
                        height: edge,
                        depth_or_array_layers: 1,
                    },
                );
            }
        }
        // A built-in texture is saved, for a device that can sample it back.
        if let Some(saved) = job.saved.filter(|_| compressed) {
            saved.save_when_painted(&device, &mut encoder, &maps);
        }
        queue.submit([encoder.finish()]);
    }
    if !waiting.is_empty() {
        pending.paint.lock().unwrap().extend(waiting);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_share_pending_work_without_mixing_layouts_or_resolutions() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>();
        install(&mut app);
        let request = |app: &App, key: &str, size: &str, layout| {
            let server = app.world().resource::<AssetServer>();
            let library = app.world().resource::<AssetLibrary>();
            app.world()
                .resource::<TextureQueue>()
                .request(library, server, key, size, layout)
        };
        let first = request(&app, "builtin:silver_furrowed_bark", "512", Layout::Orm).unwrap();
        install(&mut app);
        let second = request(&app, "silver_furrowed_bark", "512", Layout::Orm).unwrap();
        assert_eq!(first[0].id(), second[0].id());
        let height = request(&app, "silver_furrowed_bark", "512", Layout::Orh).unwrap();
        assert_ne!(first[2].id(), height[2].id());
        let large = request(&app, "silver_furrowed_bark", "1k", Layout::Orm).unwrap();
        assert_ne!(first[0].id(), large[0].id());
        assert!(request(&app, "missing", "512", Layout::Orm).is_err());
        let queue = app.world().resource::<TextureQueue>();
        let queued = queue.paint.lock().unwrap().len() + queue.loading.lock().unwrap().len();
        assert_eq!(queued, 3);
        app.update();
        let images = app.world().resource::<Assets<Image>>();
        let colour = &images.get(&large[0]).unwrap().texture_descriptor;
        assert_eq!(colour.size.width, 1024);
        assert_eq!(colour.format, TextureFormat::Rgba8UnormSrgb);
        assert_eq!(colour.mip_level_count, 11);
        let normal = &images.get(&first[1]).unwrap().texture_descriptor;
        assert_eq!(normal.size.width, 512);
        assert_eq!(normal.format, TextureFormat::Rgba8Unorm);
        assert_eq!(normal.mip_level_count, 1);
    }

    #[test]
    fn a_texture_being_read_has_no_images_until_its_files_are_read_or_fail() {
        // Start with a temporary library containing just the bark recipe.
        let assets = std::path::Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../assets/recipes/texture"
        ));
        let root =
            std::env::temp_dir().join(format!("procgena_texture_read_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("recipes/texture")).unwrap();
        std::fs::copy(assets.join("../../procgena.yml"), root.join("procgena.yml")).unwrap();
        let bark = "silver_furrowed_bark.texture.yml";
        std::fs::copy(assets.join(bark), root.join("recipes/texture").join(bark)).unwrap();
        let mut library = Library::new();
        library.register::<TextureRecipe>();
        library.load_assets(&root).unwrap();

        // Try loading the bark before and after saving its maps.
        for files in [false, true] {
            if files {
                saved::tests::save_ramps(&library, "silver_furrowed_bark", 128);
            }
            let mut app = App::new();
            app.add_plugins((MinimalPlugins, AssetPlugin::default()))
                .init_asset::<Image>()
                .insert_resource(AssetLibrary::new(library.clone()));
            install(&mut app);
            let queue = app.world().resource::<TextureQueue>().clone();
            queue.bc7.set(true).unwrap();
            let server = app.world().resource::<AssetServer>().clone();
            let handles = queue
                .request(
                    &library,
                    &server,
                    "silver_furrowed_bark",
                    "128",
                    Layout::Orm,
                )
                .unwrap();
            for handle in &handles {
                assert!(server.get_load_state(handle).unwrap().is_loading());
                assert!(!app.world().resource::<Assets<Image>>().contains(handle));
            }

            // All handles should resolve, even if they point to blank images
            // awaiting painting.
            let start = std::time::Instant::now();
            while !handles.iter().all(|h| server.is_loaded(h)) {
                assert!(start.elapsed().as_secs() < 10, "never loaded");
                app.update();
            }
            app.update();
            let images = app.world().resource::<Assets<Image>>();
            let format = images.get(&handles[0]).unwrap().texture_descriptor.format;
            let expected = if files {
                TextureFormat::Bc7RgbaUnormSrgb
            } else {
                TextureFormat::Rgba8UnormSrgb
            };
            assert_eq!(format, expected);
            assert!(queue.loading.lock().unwrap().is_empty());
            assert_eq!(queue.paint.lock().unwrap().len(), usize::from(!files));
        }
        std::fs::remove_dir_all(root).unwrap();
    }
}
