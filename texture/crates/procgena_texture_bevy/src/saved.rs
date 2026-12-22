//! Painted textures kept on disk as KTX2 files of BC7 blocks, so a later
//! run loads them instead of painting them again.

use bevy::asset::RenderAssetUsages;
use bevy::image::{Image, ImageSampler};
use bevy::render::render_resource::{
    BufferDescriptor, BufferUsages, CommandEncoder, Extent3d, MapMode, TexelCopyBufferInfo,
    TexelCopyBufferLayout, TextureDimension, TextureFormat,
};
use bevy::render::renderer::RenderDevice;
use procgena_core::derived::{DerivedKey, DerivedStore, KeyBuilder};
use procgena_core::ktx2::{self, CompressedLevel, Pixels};
use procgena_core::library::{Layer, Library};
use procgena_core::recipe::Recipe;
use procgena_gpu::flora_maps::GpuMaps;
use procgena_gpu::flora_maps::painter_shaders;
use procgena_texture::{TextureOptions, TextureRecipe};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Condvar, LazyLock, Mutex, OnceLock};
use std::time::Duration;

#[cfg(test)]
pub(crate) mod tests;

/// Raise whenever code on the CPU changes what a saved texture holds, such
/// as how its maps are read back or compressed.
const REVISION: u32 = 1;

/// The folder of a store that holds painted textures.
const FOLDER: &str = "textures";

/// What each of the three maps is called in its file's extension: colour,
/// normal, and the surface map (occlusion, roughness and metallic or
/// height).
const MAPS: [&str; 3] = ["albedo", "normal", "surface"];

/// Text stored in every file, so a stray file is never read as another's.
const METADATA: &str = "procgena texture";

/// The most textures compressed at once.
const ENCODERS: usize = 2;

/// The colour, normal and surface maps of one painted texture, each its
/// levels from the full size down.
type Maps = [Vec<Vec<u8>>; 3];

/// How many textures handed to [`SavedTexture::save_later`] aren't saved
/// yet, told to waiters whenever one is.
static SAVING: (Mutex<usize>, Condvar) = (Mutex::new(0), Condvar::new());

/// The longest an app waits, as it shuts down, for textures being saved.
const LONGEST_WAIT: Duration = Duration::from_secs(5);

/// Put in an app by [`install`](crate::install). When the app shuts down
/// and drops it, it waits for the painted textures still being compressed
/// and saved, up to [`LONGEST_WAIT`], so an app that runs only briefly
/// still keeps them. A texture painted in the last frame or two may not be
/// saved.
#[derive(bevy::prelude::Resource, Default)]
pub(crate) struct FinishSaving;

impl Drop for FinishSaving {
    fn drop(&mut self) {
        let (count, done) = &SAVING;
        let saving = count.lock().unwrap();
        if *saving > 0 {
            bevy::log::info!("Saving {} painted textures before closing", *saving);
        }
        let (saving, waited) = done
            .wait_timeout_while(saving, LONGEST_WAIT, |saving| *saving > 0)
            .unwrap();
        if waited.timed_out() {
            bevy::log::warn!("Closed with {} painted textures not yet saved", *saving);
        }
    }
}

/// The multiple of bytes each row of a texture copied to a buffer starts
/// at, as GPUs require.
const ROW_ALIGNMENT: u32 = 256;

/// Where the three maps of one painted built-in texture are kept.
#[derive(Debug, Clone)]
pub(crate) struct SavedTexture {
    store: DerivedStore,
    name: String,
    key: DerivedKey,
    /// Texels along each side of the maps.
    size: u32,
}

/// Loads a texture’s colour, normal and surface maps together on the first
/// request. All three must load before any can be used.
pub(crate) struct SavedMaps {
    saved: SavedTexture,
    sampler: ImageSampler,
    /// The outer option records whether the read succeeded. Each inner option
    /// holds an image until a caller takes it.
    read: OnceLock<Option<[Mutex<Option<Image>>; 3]>>,
}

impl SavedMaps {
    /// Sets up `saved` with the sampling settings in `sampler` without reading
    /// any files.
    pub(crate) fn new(saved: SavedTexture, sampler: ImageSampler) -> Self {
        Self {
            saved,
            sampler,
            read: OnceLock::new(),
        }
    }

    /// Takes the colour (0), normal (1) or surface (2) map. If another thread
    /// is loading the maps, this call waits. Returns `None` if any file failed
    /// to load or the requested map has already been taken.
    pub(crate) fn take(&self, map: usize) -> Option<Image> {
        self.read
            .get_or_init(|| Some(self.saved.load(&self.sampler)?.map(|i| Mutex::new(Some(i)))))
            .as_ref()?[map]
            .lock()
            .unwrap()
            .take()
    }

    /// Returns `true` once loading has finished, even if it failed.
    pub(crate) fn tried(&self) -> bool {
        self.read.get().is_some()
    }

    /// Returns `true` only if all three maps loaded successfully.
    pub(crate) fn were_read(&self) -> bool {
        matches!(self.read.get(), Some(Some(_)))
    }

    /// Returns the part of each filename that identifies the texture key,
    /// resolution and surface layout.
    pub(crate) fn name(&self) -> &str {
        &self.saved.name
    }
}

impl SavedTexture {
    /// The files of the texture `name` names in `library`, painted with
    /// `options` (its settings at the size asked for) and the surface map's
    /// height layout if `height`. `None` unless the name finds a built-in
    /// texture and the library has a folder of built-in assets.
    pub(crate) fn find(
        library: &Library,
        name: &str,
        options: &TextureOptions,
        height: bool,
    ) -> Option<Self> {
        let (layer, key) = library
            .find_from(TextureRecipe::KIND, name, Layer::Project)
            .ok()?;
        if layer != Layer::BuiltIn {
            return None;
        }
        let layout = if height { "orh" } else { "orm" };
        Some(Self {
            store: library.derived()?,
            name: format!("{key}-{}-{layout}", options.resolution),
            key: KeyBuilder::new("texture", REVISION)
                .bytes(options.reference().as_bytes())
                .bytes(&[u8::from(height)])
                .shaders(&painter_shaders())
                .finish(),
            size: options.resolution,
        })
    }

    /// The three maps, read from their files, as images ready to draw with
    /// `sampler`: BC7 blocks, the colour map sRGB with its smaller levels.
    /// `None` unless all three files are there and whole.
    pub(crate) fn load(&self, sampler: &ImageSampler) -> Option<[Image; 3]> {
        let mut images = Vec::with_capacity(3);
        for (i, map) in MAPS.iter().enumerate() {
            let bytes = self
                .store
                .read(FOLDER, &self.name, self.key, &format!("{map}.ktx2"))?;
            let read = ktx2::read(&bytes)?;
            let colour = i == 0;
            if read.pixels != Pixels::Bc7
                || read.srgb != colour
                || read.size != self.size
                || read.metadata != METADATA
            {
                return None;
            }
            let format = if colour {
                TextureFormat::Bc7RgbaUnormSrgb
            } else {
                TextureFormat::Bc7RgbaUnorm
            };
            let size = Extent3d {
                width: self.size,
                height: self.size,
                depth_or_array_layers: 1,
            };
            let mut image = Image::new_uninit(
                size,
                TextureDimension::D2,
                format,
                RenderAssetUsages::RENDER_WORLD,
            );
            image.texture_descriptor.mip_level_count = read.levels.len() as u32;
            image.data = Some(read.levels.concat());
            image.sampler = sampler.clone();
            images.push(image);
        }
        images.try_into().ok()
    }

    /// Compresses `maps`, the texels of the three maps as painted, and
    /// writes them, on a background thread with at most [`ENCODERS`] at
    /// once. Each map is its levels from the full size down, RGBA with 8
    /// bits per channel, rows from the top; levels whose side isn't a
    /// multiple of 4 are left out. A failure is logged.
    pub(crate) fn save_later(self, maps: Maps) {
        // The encoder threads, started the first time, sharing one queue.
        static QUEUE: LazyLock<Sender<(SavedTexture, Maps)>> = LazyLock::new(|| {
            let (send, receive) = channel::<(SavedTexture, Maps)>();
            let receive = Arc::new(Mutex::new(receive));
            for n in 0..ENCODERS {
                let receive = receive.clone();
                std::thread::Builder::new()
                    .name(format!("texture encoder {n}"))
                    .spawn(move || {
                        loop {
                            // Taken in a statement of its own, so the lock
                            // is let go before the texture is encoded.
                            let job = receive.lock().unwrap().recv();
                            let Ok((saved, maps)) = job else {
                                return;
                            };
                            match saved.save(&maps) {
                                Ok(()) => bevy::log::debug!("Saved the texture {}", saved.name),
                                Err(error) => bevy::log::warn!(
                                    "Can't save the painted texture {}: {error}",
                                    saved.name
                                ),
                            }
                            *SAVING.0.lock().unwrap() -= 1;
                            SAVING.1.notify_all();
                        }
                    })
                    .expect("a texture encoder thread");
            }
            send
        });
        *SAVING.0.lock().unwrap() += 1;
        let _ = QUEUE.send((self, maps));
    }

    /// Records, in `encoder`, copies of every level of `maps`, the colour,
    /// normal and surface maps just painted, each `self.size` texels square
    /// and RGBA with 8 bits per channel, and saves them with
    /// [`save_later`](Self::save_later) once the commands have run.
    pub(crate) fn save_when_painted(
        self,
        device: &RenderDevice,
        encoder: &mut CommandEncoder,
        maps: &GpuMaps,
    ) {
        // Where each level goes in one buffer: rows padded as copies need.
        let textures = [&maps.albedo, &maps.normal, &maps.orm];
        let mut regions = Vec::new();
        let mut end = 0;
        for (map, texture) in textures.iter().enumerate() {
            for level in 0..texture.mip_level_count() {
                let side = (self.size >> level).max(1);
                let row = (side * 4).next_multiple_of(ROW_ALIGNMENT);
                regions.push((map, level, side, row, end));
                end += u64::from(row * side);
            }
        }
        let buffer = device.create_buffer(&BufferDescriptor {
            label: Some("Painted texture"),
            size: end,
            usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        for &(map, level, side, row, offset) in &regions {
            let mut from = textures[map].as_image_copy();
            from.mip_level = level;
            encoder.copy_texture_to_buffer(
                from,
                TexelCopyBufferInfo {
                    buffer: &buffer,
                    layout: TexelCopyBufferLayout {
                        offset,
                        bytes_per_row: Some(row),
                        rows_per_image: Some(side),
                    },
                },
                Extent3d {
                    width: side,
                    height: side,
                    depth_or_array_layers: 1,
                },
            );
        }

        // Once copied, unpad each level's rows and save them.
        let mapping = buffer.clone();
        encoder.map_buffer_on_submit(&mapping, MapMode::Read, .., move |mapped| {
            let Some(bytes) = mapped.ok().and_then(|()| buffer.get_mapped_range(..).ok()) else {
                return;
            };
            let mut levels = Maps::default();
            for (map, _, side, row, offset) in regions {
                let texels = (0..side as usize)
                    .flat_map(|y| {
                        let start = offset as usize + y * row as usize;
                        bytes[start..start + side as usize * 4].iter().copied()
                    })
                    .collect();
                levels[map].push(texels);
            }
            drop(bytes);
            buffer.unmap();
            self.save_later(levels);
        });
    }

    /// Compresses and writes `maps`, as [`save_later`](Self::save_later)
    /// describes them.
    fn save(&self, maps: &Maps) -> Result<(), String> {
        for (i, (map, levels)) in MAPS.iter().zip(maps).enumerate() {
            // Each level of whole blocks, compressed to BC7.
            let compressed: Vec<CompressedLevel> = levels
                .iter()
                .enumerate()
                .map_while(|(level, texels)| {
                    let side = self.size >> level;
                    (side >= 4 && side.is_multiple_of(4)).then(|| {
                        let blocks = ktx2::bc7_blocks(texels, side, 0..side / 4, true);
                        CompressedLevel::compress(&blocks)
                    })
                })
                .collect();
            if compressed.is_empty() {
                return Err(format!("its {map} map isn't a whole number of blocks"));
            }
            let file = ktx2::file(Pixels::Bc7, i == 0, self.size, &compressed, METADATA);
            self.store
                .write(FOLDER, &self.name, self.key, &format!("{map}.ktx2"), &file)
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }
}
