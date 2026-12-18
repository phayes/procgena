//! Finishing bakes on the GPU. Once the first level of a bake's atlases is
//! drawn, by its cameras or by its caller, the render world fills the texels around the
//! object and makes the smaller levels, straight into the impostor's own
//! textures, with [`procgena_impostor_bake`]. When baked impostors are
//! saved, it also copies every level of every texture into a buffer and
//! reads it back.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::Extract;
use bevy::render::render_asset::RenderAssets;
use bevy::render::render_resource::{
    Buffer, BufferDescriptor, BufferUsages, CommandEncoder, CommandEncoderDescriptor, Extent3d,
    MapMode, Origin3d, PollType, TexelCopyBufferInfo, TexelCopyBufferLayout, TexelCopyTextureInfo,
    Texture, TextureAspect, TextureDescriptor,
};
use bevy::render::renderer::{RenderDevice, RenderQueue};
use bevy::render::texture::GpuImage;
use procgena_impostor_bake::saved::MipChains;
use procgena_impostor_bake::{BakeConfig, BakeError, Coverage, Finisher, Sphere, read_sphere};

use crate::bake::ActiveBakes;
use crate::drawn::{FirstLevelToDraw, FirstLevelsToDraw};
use crate::key::{BakeSettings, ImpostorKey, LevelCoverage};

/// The smallest view a smaller level may have, in texels along a side.
const SMALLEST_VIEW: u32 = 8;

/// The coverage below which the impostor shaders discard a texel. Smaller
/// levels that keep coverage keep each view's share of texels at or above
/// it.
const CUTOFF: f32 = 0.5;

/// How an impostor baked with `bake` is finished: drawn with one sample per
/// texel, views halved down to 8 texels, coverage kept at the shaders'
/// cut-off or averaged as `bake` says, normals stored as `bake` says, and a
/// material texture when `bake` asks for one.
pub(crate) fn bake_config(bake: BakeSettings) -> BakeConfig {
    BakeConfig {
        views_per_side: bake.frames,
        texels_per_view: bake.frame_size,
        smallest_view: SMALLEST_VIEW,
        samples: 1,
        coverage: match bake.level_coverage {
            LevelCoverage::Kept => Coverage::Kept { cutoff: CUTOFF },
            LevelCoverage::Averaged => Coverage::Averaged,
        },
        material: bake.material,
        normals: bake.normals,
    }
}

/// An empty image with `descriptor`, whose pixels only the GPU writes.
fn destination_image(descriptor: TextureDescriptor<'static>) -> Image {
    Image {
        data: None,
        texture_descriptor: descriptor,
        sampler: ImageSampler::Descriptor(ImageSamplerDescriptor::linear()),
        asset_usage: RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
        ..Image::default()
    }
}

/// The impostor's own textures for `config`, colour then normals and
/// depth, with every mip level, for the GPU to finish into. They hold no
/// pixels on the CPU.
pub(crate) fn destination_images(config: &BakeConfig) -> [Image; 2] {
    config.destination_descriptors().map(destination_image)
}

/// Empty textures for a caller to draw `config`'s first level into: colour,
/// normals and depth, then the material's if `config` has one.
pub(crate) fn first_level_images(config: &BakeConfig) -> ([Image; 2], Option<Image>) {
    let drawn = config.first_level_descriptors().map(destination_image);
    let material = config
        .material_descriptors()
        .map(|[first, _]| destination_image(first));
    (drawn, material)
}

/// The impostor's own material texture for `config`, with every mip level,
/// if it has one, as [`destination_images`] makes the others.
pub(crate) fn material_image(config: &BakeConfig) -> Option<Image> {
    let [_, finished] = config.material_descriptors()?;
    Some(destination_image(finished))
}

/// What the render world reports to the app about a bake.
pub(crate) enum FinishReport {
    /// The bake's finishing was submitted: its textures are complete for
    /// anything the GPU does after it, and its drawn first level is no
    /// longer needed.
    Finished(ImpostorKey),
    /// The bake can't be finished, for the reason given.
    Failed(ImpostorKey, String),
    /// The sphere a caller-drawn bake is framed around, read back from the
    /// buffer its caller handed over, or why it couldn't be.
    Measured(ImpostorKey, Result<Sphere, BakeError>),
    /// Every level of every texture, read back as [`readback_layout`] lays
    /// them out, or why reading failed.
    Read(ImpostorKey, Result<Vec<u8>, String>),
}

/// Reports from the render world to the app, shared by both. Present only
/// in apps that render.
#[derive(Resource, Clone, Default)]
pub(crate) struct FinishReports(Arc<Mutex<Vec<FinishReport>>>);

impl FinishReports {
    fn push(&self, report: FinishReport) {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(report);
    }

    /// Every report since the last call, oldest first.
    pub(crate) fn take(&self) -> Vec<FinishReport> {
        std::mem::take(&mut *self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

/// A bake the app asks the render world to finish.
#[derive(Clone)]
pub(crate) struct ToFinish {
    pub(crate) key: ImpostorKey,
    pub(crate) config: BakeConfig,
    /// The drawn first level: colour, then normals and depth.
    pub(crate) first: [AssetId<Image>; 2],
    /// The impostor's own textures: colour, then normals and depth.
    pub(crate) destination: [AssetId<Image>; 2],
    /// The material's drawn first level and own texture, when the
    /// configuration has a material.
    pub(crate) material: Option<[AssetId<Image>; 2]>,
    /// Whether to read every level back, to save it.
    pub(crate) read_back: bool,
    /// Whether the caller draws the first level, and hands it over through
    /// [`FirstLevelsToDraw`]. Otherwise the bake's cameras have drawn it.
    pub(crate) drawn_by_caller: bool,
}

impl ToFinish {
    /// The first level its caller is to draw, for a caller-drawn bake.
    fn to_draw(&self) -> FirstLevelToDraw {
        FirstLevelToDraw {
            key: self.key,
            config: self.config,
            colour: self.first[0],
            detail: self.first[1],
            material: self.material.map(|[first, _]| first),
        }
    }
}

/// The render world's finishing: the bakes asked for, the finishers built,
/// and readbacks in flight.
#[derive(Resource, Default)]
pub(crate) struct GpuFinishes {
    /// Bakes the app asks to finish this frame.
    asked: Vec<ToFinish>,
    /// The configuration of every bake in progress, drawing or finishing.
    in_use: Vec<BakeConfig>,
    /// Keys already finished, until the app stops asking for them.
    done: Vec<ImpostorKey>,
    /// One finisher per configuration in use, built when first needed.
    finishers: Vec<(BakeConfig, Finisher)>,
    /// Readback buffers still being mapped.
    mapping: Arc<AtomicUsize>,
}

/// Copies the bakes to finish, and the configurations in use, into the
/// render world, with the first levels their callers are still to draw.
pub(crate) fn extract_finishes(
    mut finishes: ResMut<GpuFinishes>,
    mut to_draw: ResMut<FirstLevelsToDraw>,
    active: Extract<Res<ActiveBakes>>,
) {
    finishes.asked.clear();
    finishes.asked.extend(active.to_finish());
    finishes.in_use.clear();
    finishes.in_use.extend(active.configs());

    // What callers handed over is kept while the app still asks for it.
    let asked = &finishes.asked;
    to_draw
        .handed
        .retain(|(key, _)| asked.iter().any(|bake| bake.key == *key));
    let waiting = asked
        .iter()
        .filter(|bake| bake.drawn_by_caller)
        .filter(|bake| !to_draw.handed.iter().any(|(key, _)| *key == bake.key))
        .map(ToFinish::to_draw)
        .collect();
    to_draw.waiting = waiting;
}

/// Finishes every bake asked for whose textures are on the GPU, and whose
/// caller has handed it over if it draws the first level itself, after
/// this frame's drawing, in one submission. Then reports each, and starts
/// reading back caller-drawn spheres and the textures to be saved. A
/// finisher is freed as soon as no bake in progress has its configuration.
pub(crate) fn finish_on_gpu(
    mut finishes: ResMut<GpuFinishes>,
    to_draw: Res<FirstLevelsToDraw>,
    reports: Res<FinishReports>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
    images: Res<RenderAssets<GpuImage>>,
) {
    let finishes = &mut *finishes;

    // Forget what no bake needs any more.
    let in_use = &finishes.in_use;
    finishes
        .finishers
        .retain(|(config, _)| in_use.contains(config));
    let asked = &finishes.asked;
    finishes
        .done
        .retain(|key| asked.iter().any(|bake| bake.key == *key));

    // Record each bake whose textures are all ready.
    let mut encoder: Option<CommandEncoder> = None;
    let mut finished = Vec::new();
    let mut reads = Vec::new();
    for bake in &finishes.asked {
        if finishes.done.contains(&bake.key) {
            continue;
        }

        // A caller-drawn bake waits for its caller to hand it over.
        let sphere = if bake.drawn_by_caller {
            match to_draw.handed.iter().find(|(key, _)| *key == bake.key) {
                None => continue,
                Some((_, Err(reason))) => {
                    finishes.done.push(bake.key);
                    reports.push(FinishReport::Failed(bake.key, reason.clone()));
                    continue;
                }
                Some((_, Ok(sphere))) => Some(sphere.clone()),
            }
        } else {
            None
        };

        let texture = |id: AssetId<Image>| images.get(id).map(|image| &image.texture);
        let [
            Some(first_colour),
            Some(first_detail),
            Some(colour),
            Some(detail),
        ] = [
            bake.first[0],
            bake.first[1],
            bake.destination[0],
            bake.destination[1],
        ]
        .map(texture)
        else {
            continue;
        };
        let material = match bake.material {
            None => None,
            Some(ids) => match ids.map(texture) {
                [Some(first), Some(finished)] => Some([first, finished]),
                _ => continue,
            },
        };
        finishes.done.push(bake.key);

        // This configuration's finisher, built once.
        let index = match finishes
            .finishers
            .iter()
            .position(|(config, _)| *config == bake.config)
        {
            Some(index) => index,
            None => match Finisher::new(device.wgpu_device(), bake.config) {
                Ok(finisher) => {
                    finishes.finishers.push((bake.config, finisher));
                    finishes.finishers.len() - 1
                }
                Err(error) => {
                    reports.push(FinishReport::Failed(bake.key, error.to_string()));
                    continue;
                }
            },
        };

        let encoder = encoder.get_or_insert_with(|| {
            device.create_command_encoder(&CommandEncoderDescriptor {
                label: Some("Impostor finishing"),
            })
        });
        let finisher = &finishes.finishers[index].1;
        let wgpu_device = device.wgpu_device();
        let mut destination = vec![colour, detail];
        let encoded = match material {
            None => finisher.encode(
                wgpu_device,
                encoder,
                [&**first_colour, &**first_detail],
                [&**colour, &**detail],
            ),
            Some([first_material, finished]) => {
                destination.push(finished);
                finisher.encode_with_material(
                    wgpu_device,
                    encoder,
                    [&**first_colour, &**first_detail, &**first_material],
                    [&**colour, &**detail, &**finished],
                )
            }
        };
        if let Err(error) = encoded {
            reports.push(FinishReport::Failed(bake.key, error.to_string()));
            continue;
        }

        // A caller-drawn bake's sphere is read back with it.
        if let Some(sphere) = sphere {
            finishes.mapping.fetch_add(1, Ordering::Relaxed);
            let mapping = finishes.mapping.clone();
            let reports = reports.clone();
            let key = bake.key;
            read_sphere(wgpu_device, encoder, &sphere, move |measured| {
                reports.push(FinishReport::Measured(key, measured));
                mapping.fetch_sub(1, Ordering::Relaxed);
            });
        }
        if bake.read_back {
            let buffer = copy_levels(&device, encoder, &bake.config, &destination);
            reads.push((bake.key, buffer));
        }
        finished.push(bake.key);
    }

    // Submit, then report and start mapping the readbacks.
    if let Some(encoder) = encoder {
        queue.submit([encoder.finish()]);
    }
    for key in finished {
        reports.push(FinishReport::Finished(key));
    }
    for (key, buffer) in reads {
        finishes.mapping.fetch_add(1, Ordering::Relaxed);
        let mapping = finishes.mapping.clone();
        let reports = reports.clone();
        let mapped = buffer.clone();
        buffer.slice(..).map_async(MapMode::Read, move |result| {
            let read = result.map_err(|error| error.to_string()).and_then(|()| {
                let data = mapped
                    .slice(..)
                    .get_mapped_range()
                    .map(|view| view.to_vec())
                    .map_err(|error| error.to_string());
                mapped.unmap();
                data
            });
            reports.push(FinishReport::Read(key, read));
            mapping.fetch_sub(1, Ordering::Relaxed);
        });
    }

    // Let mapped buffers report even in frames with nothing else to submit.
    if finishes.mapping.load(Ordering::Relaxed) > 0 {
        let _ = device.poll(PollType::Poll);
    }
}

/// Where one mip level of one texture lies in a readback buffer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct LevelSpan {
    /// Which texture: 0 colour, 1 normal and depth, 2 material.
    pub(crate) texture: usize,
    /// The level within that texture.
    pub(crate) level: u32,
    /// Bytes from the start of the buffer.
    pub(crate) offset: u64,
    /// Texels along each side of the level.
    pub(crate) side: u32,
    /// Bytes from one row to the next, a multiple of 256 as GPU copies
    /// need.
    pub(crate) row: u32,
}

/// Where each level of the colour texture, then of the normal and depth
/// texture, then of the material texture if `config` has one, lies in a
/// buffer reading back an impostor finished with `config`, and the
/// buffer's size in bytes.
pub(crate) fn readback_layout(config: &BakeConfig) -> (Vec<LevelSpan>, u64) {
    // Every texture's level sides: the material's start at half size.
    let full: Vec<u32> = (0..config.levels())
        .map(|level| config.level_size(level))
        .collect();
    let mut textures = vec![full.clone(), full];
    if config.material_descriptors().is_some() {
        textures.push(
            (0..config.material_levels())
                .map(|level| config.level_size(level + 1))
                .collect(),
        );
    }

    // Each level in turn, its rows padded.
    let mut spans = Vec::new();
    let mut offset = 0;
    for (texture, sides) in textures.iter().enumerate() {
        for (level, &side) in sides.iter().enumerate() {
            let row = (side * 4).next_multiple_of(256);
            spans.push(LevelSpan {
                texture,
                level: level as u32,
                offset,
                side,
                row,
            });
            offset += u64::from(row) * u64::from(side);
        }
    }
    (spans, offset)
}

/// Records copies of every level of `destination` (colour, normals and
/// depth, then the material if `config` has one) into a new buffer laid
/// out as [`readback_layout`] says, and returns the buffer.
fn copy_levels(
    device: &RenderDevice,
    encoder: &mut CommandEncoder,
    config: &BakeConfig,
    destination: &[&Texture],
) -> Buffer {
    let (spans, size) = readback_layout(config);
    let buffer = device.create_buffer(&BufferDescriptor {
        label: Some("Impostor readback"),
        size,
        usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    for span in &spans {
        encoder.copy_texture_to_buffer(
            TexelCopyTextureInfo {
                texture: &**destination[span.texture],
                mip_level: span.level,
                origin: Origin3d::ZERO,
                aspect: TextureAspect::All,
            },
            TexelCopyBufferInfo {
                buffer: &buffer,
                layout: TexelCopyBufferLayout {
                    offset: span.offset,
                    bytes_per_row: Some(span.row),
                    rows_per_image: Some(span.side),
                },
            },
            Extent3d {
                width: span.side,
                height: span.side,
                depth_or_array_layers: 1,
            },
        );
    }
    buffer
}

/// Every level of every texture, rows packed tightly, from `data` read back
/// as [`readback_layout`] lays it out for `config`, with depth still in the
/// normal atlas's alpha (see [`MipChains::split_depth`]). `None` if `data`
/// is shorter than the layout.
pub(crate) fn unpack(data: &[u8], config: &BakeConfig) -> Option<MipChains> {
    let (spans, size) = readback_layout(config);
    if (data.len() as u64) < size {
        return None;
    }
    let level = |span: &LevelSpan| -> Vec<u8> {
        let packed = span.side as usize * 4;
        (0..span.side as usize)
            .flat_map(|y| {
                let start = span.offset as usize + y * span.row as usize;
                &data[start..start + packed]
            })
            .copied()
            .collect()
    };
    let chain = |texture: usize| -> Vec<Vec<u8>> {
        spans
            .iter()
            .filter(|span| span.texture == texture)
            .map(level)
            .collect()
    };
    Some(MipChains {
        albedo: chain(0),
        normal: chain(1),
        depth: Vec::new(),
        material: chain(2),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_become_a_valid_configuration() {
        let config = bake_config(BakeSettings::new(8, 256));
        assert_eq!(config.atlas_size(), 2048);
        // Views of 256 down to 8 texels.
        assert_eq!(config.levels(), 6);
        assert!(
            config
                .validate(&bevy::render::render_resource::WgpuLimits::default())
                .is_ok()
        );
    }

    #[test]
    fn readbacks_unpack_into_every_level() {
        // Views of 12 texels, 2 a side: atlas levels of 24, 12 and 6
        // texels, whose rows are padded to 256 bytes.
        let config = BakeConfig {
            texels_per_view: 12,
            views_per_side: 2,
            smallest_view: 3,
            ..bake_config(BakeSettings::new(2, 12))
        };
        let (spans, size) = readback_layout(&config);
        assert_eq!(
            spans.iter().map(|s| s.side).collect::<Vec<_>>(),
            [24, 12, 6, 24, 12, 6]
        );
        assert!(spans.iter().all(|s| s.row == 256 && s.offset % 256 == 0));

        // Each byte names its texture, level, row and column; padding is
        // 0xEE.
        let mut data = vec![0xEE; size as usize];
        for (index, span) in spans.iter().enumerate() {
            for y in 0..span.side as usize {
                for x in 0..span.side as usize * 4 {
                    let at = span.offset as usize + y * span.row as usize + x;
                    data[at] = (index * 50 + y * 7 + x) as u8;
                }
            }
        }
        let levels = unpack(&data, &config).unwrap();
        assert!(levels.material.is_empty());
        for (index, span) in spans.iter().enumerate() {
            let chain = if index < 3 {
                &levels.albedo
            } else {
                &levels.normal
            };
            let pixels = &chain[index % 3];
            let side = span.side as usize;
            assert_eq!(pixels.len(), side * side * 4);
            for y in 0..side {
                for x in 0..side * 4 {
                    assert_eq!(pixels[y * side * 4 + x], (index * 50 + y * 7 + x) as u8);
                }
            }
        }

        // A short readback isn't unpacked.
        assert!(unpack(&data[..data.len() - 1], &config).is_none());
    }

    #[test]
    fn readbacks_with_a_material_hold_it_last_at_half_size() {
        let config = BakeConfig {
            texels_per_view: 12,
            views_per_side: 2,
            smallest_view: 3,
            ..bake_config(BakeSettings::new(2, 12).with_material())
        };
        let (spans, size) = readback_layout(&config);
        assert_eq!(
            spans
                .iter()
                .map(|s| (s.texture, s.level, s.side))
                .collect::<Vec<_>>(),
            [
                (0, 0, 24),
                (0, 1, 12),
                (0, 2, 6),
                (1, 0, 24),
                (1, 1, 12),
                (1, 2, 6),
                (2, 0, 12),
                (2, 1, 6),
            ]
        );

        // Each level filled with its own index.
        let mut data = vec![0xEE; size as usize];
        for (index, span) in spans.iter().enumerate() {
            for y in 0..span.side as usize {
                let start = span.offset as usize + y * span.row as usize;
                data[start..start + span.side as usize * 4].fill(index as u8);
            }
        }
        let levels = unpack(&data, &config).unwrap();
        assert_eq!(levels.material.len(), 2);
        assert_eq!(levels.material[0], vec![6; 12 * 12 * 4]);
        assert_eq!(levels.material[1], vec![7; 6 * 6 * 4]);
        assert_eq!(levels.normal[2], vec![5; 6 * 6 * 4]);
    }
}
