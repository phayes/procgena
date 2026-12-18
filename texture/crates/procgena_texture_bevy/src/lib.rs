//! Allocate Bevy images for texture recipes. A single queue serves all asset
//! families in the app and fills the images on the render device.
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
use saved::{FinishSaving, SavedTexture};
use std::sync::{Arc, Mutex};

mod saved;

#[derive(Clone, Copy)]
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

/// A texture whose saved maps are being read, with the maps once read, or
/// `None` inside if they couldn't be.
struct Loading {
    job: Job,
    result: Arc<Mutex<Option<Option<[Image; 3]>>>>,
}

/// Only unfinished requests own handles here. The material cache determines
/// the lifetime of finished images.
#[derive(Clone, Resource, Default)]
pub struct TextureQueue {
    /// The textures to paint.
    paint: Arc<Mutex<Vec<Job>>>,
    /// The textures being read from their saved files.
    loading: Arc<Mutex<Vec<Loading>>>,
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
        .add_systems(Update, finish_loads);
}

/// Shows the textures read from their saved files, once the device can
/// sample BC7, and paints those that couldn't be read instead.
fn finish_loads(
    queue: Res<TextureQueue>,
    device: Option<Res<RenderDevice>>,
    mut images: ResMut<Assets<Image>>,
) {
    let Some(device) = device else {
        return;
    };
    let compressed = device
        .features()
        .contains(bevy::render::render_resource::WgpuFeatures::TEXTURE_COMPRESSION_BC);
    let mut loading = queue.loading.lock().unwrap();
    let mut index = 0;
    while index < loading.len() {
        let Some(result) = loading[index].result.lock().unwrap().take() else {
            index += 1;
            continue;
        };
        let Loading { mut job, .. } = loading.swap_remove(index);
        match result {
            Some(maps) if compressed => {
                if let Some(saved) = &job.saved {
                    debug!("Loaded the texture {} from its saved files", saved.name());
                }
                for (handle, image) in job.handles.iter().zip(maps) {
                    let _ = images.insert(handle, image);
                }
            }
            _ => {
                // Painted now, and saved only where BC7 can be sampled.
                if !compressed {
                    job.saved = None;
                }
                queue.paint.lock().unwrap().push(job);
            }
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
    /// Return colour, normal and surface maps of the texture `key` names in
    /// `library`, with the surface channels requested by the material.
    /// Callers cache the returned handles by ID.
    ///
    /// A built-in texture painted before, with the same settings, size and
    /// painter, is read from the files it was saved as in the library's
    /// derived files, in the background, instead of being painted again.
    /// Its images are filled once read.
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

        // Read from its saved files if it has them, else painted.
        let handles = std::array::from_fn(|i| server.add(image(options.resolution, i == 0)));
        let saved = SavedTexture::find(library, key, &options, height);
        let job = Job {
            options,
            height,
            handles: handles.clone(),
            saved: saved.clone(),
        };
        match saved {
            Some(saved) => {
                let result = Arc::new(Mutex::new(None));
                let done = result.clone();
                bevy::tasks::IoTaskPool::get_or_init(bevy::tasks::TaskPool::new)
                    .spawn(async move {
                        let maps = saved.load(&sampler());
                        *done.lock().unwrap() = Some(maps);
                    })
                    .detach();
                loading.push(Loading { job, result });
            }
            None => paint.push(job),
        }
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
    let compressed = device
        .features()
        .contains(bevy::render::render_resource::WgpuFeatures::TEXTURE_COMPRESSION_BC);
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
}
