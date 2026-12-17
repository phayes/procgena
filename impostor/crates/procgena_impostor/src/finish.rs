//! Finishing bakes on the GPU. Once a bake's cameras have drawn the first
//! level of its atlases, the render world fills the texels around the
//! object and makes the smaller levels, straight into the impostor's own
//! textures, with [`procgena_impostor_bake`]. When baked impostors are
//! saved, it also copies every level of both textures into a buffer and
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
    Texture, TextureAspect,
};
use bevy::render::renderer::{RenderDevice, RenderQueue};
use bevy::render::texture::GpuImage;
use procgena_impostor_bake::{BakeConfig, BakeError, Coverage, Finisher};

use crate::bake::ActiveBakes;
use crate::cache::MipChains;
use crate::key::{BakeSettings, ImpostorKey};

/// The smallest view a smaller level may have, in texels along a side.
const SMALLEST_VIEW: u32 = 8;

/// The coverage below which the impostor shaders discard a texel. Smaller
/// levels keep each view's share of texels at or above it.
const CUTOFF: f32 = 0.5;

/// How an impostor baked with `bake` is finished: drawn with one sample per
/// texel, views halved down to 8 texels, and coverage kept at the shaders'
/// cut-off.
pub(crate) fn bake_config(bake: BakeSettings) -> BakeConfig {
    BakeConfig {
        views_per_side: bake.frames,
        texels_per_view: bake.frame_size,
        smallest_view: SMALLEST_VIEW,
        samples: 1,
        coverage: Coverage::Kept { cutoff: CUTOFF },
    }
}

/// The impostor's own textures for `config`, colour then normals and
/// depth, with every mip level, for the GPU to finish into. They hold no
/// pixels on the CPU.
pub(crate) fn destination_images(config: &BakeConfig) -> [Image; 2] {
    config.destination_descriptors().map(|descriptor| Image {
        data: None,
        texture_descriptor: descriptor,
        sampler: ImageSampler::Descriptor(ImageSamplerDescriptor::linear()),
        asset_usage: RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
        ..Image::default()
    })
}

/// What the render world reports to the app about a bake.
pub(crate) enum FinishReport {
    /// The bake's finishing was submitted: its textures are complete for
    /// anything the GPU does after it, and its drawn first level is no
    /// longer needed.
    Finished(ImpostorKey),
    /// The bake can't be finished on this device.
    Failed(ImpostorKey, BakeError),
    /// Every level of both textures, read back as [`readback_layout`] lays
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
    /// Whether to read every level back, to save it.
    pub(crate) read_back: bool,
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
/// render world.
pub(crate) fn extract_finishes(
    mut finishes: ResMut<GpuFinishes>,
    active: Extract<Res<ActiveBakes>>,
) {
    finishes.asked.clear();
    finishes.asked.extend(active.to_finish());
    finishes.in_use.clear();
    finishes.in_use.extend(active.configs());
}

/// Finishes every bake asked for whose textures are on the GPU, after this
/// frame's drawing, in one submission, then reports each and starts reading
/// back those to be saved. A finisher is freed as soon as no bake in
/// progress has its configuration.
pub(crate) fn finish_on_gpu(
    mut finishes: ResMut<GpuFinishes>,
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

    // Record each bake whose four textures are ready.
    let mut encoder: Option<CommandEncoder> = None;
    let mut finished = Vec::new();
    let mut reads = Vec::new();
    for bake in &finishes.asked {
        if finishes.done.contains(&bake.key) {
            continue;
        }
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
        .map(|id| images.get(id))
        else {
            continue;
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
                    reports.push(FinishReport::Failed(bake.key, error));
                    continue;
                }
            },
        };

        let encoder = encoder.get_or_insert_with(|| {
            device.create_command_encoder(&CommandEncoderDescriptor {
                label: Some("Impostor finishing"),
            })
        });
        let destination = [&colour.texture, &detail.texture];
        if let Err(error) = finishes.finishers[index].1.encode(
            device.wgpu_device(),
            encoder,
            [&*first_colour.texture, &*first_detail.texture],
            destination.map(|texture| &**texture),
        ) {
            reports.push(FinishReport::Failed(bake.key, error));
            continue;
        }
        if bake.read_back {
            let buffer = copy_levels(&device, encoder, &bake.config, destination);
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
    /// Bytes from the start of the buffer.
    pub(crate) offset: u64,
    /// Texels along each side of the level.
    pub(crate) side: u32,
    /// Bytes from one row to the next, a multiple of 256 as GPU copies
    /// need.
    pub(crate) row: u32,
}

/// Where each level of the colour texture, then of the normal and depth
/// texture, lies in a buffer reading back an impostor finished with
/// `config`, and the buffer's size in bytes.
pub(crate) fn readback_layout(config: &BakeConfig) -> (Vec<LevelSpan>, u64) {
    let mut spans = Vec::new();
    let mut offset = 0;
    for _texture in 0..2 {
        for level in 0..config.levels() {
            let side = config.level_size(level);
            let row = (side * 4).next_multiple_of(256);
            spans.push(LevelSpan { offset, side, row });
            offset += u64::from(row) * u64::from(side);
        }
    }
    (spans, offset)
}

/// Records copies of every level of `destination` (colour, then normals and
/// depth) into a new buffer laid out as [`readback_layout`] says, and
/// returns the buffer.
fn copy_levels(
    device: &RenderDevice,
    encoder: &mut CommandEncoder,
    config: &BakeConfig,
    destination: [&Texture; 2],
) -> Buffer {
    let (spans, size) = readback_layout(config);
    let buffer = device.create_buffer(&BufferDescriptor {
        label: Some("Impostor readback"),
        size,
        usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let levels = config.levels() as usize;
    for (index, span) in spans.iter().enumerate() {
        encoder.copy_texture_to_buffer(
            TexelCopyTextureInfo {
                texture: &**destination[index / levels],
                mip_level: (index % levels) as u32,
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

/// Every level of both textures, rows packed tightly, from `data` read back
/// as [`readback_layout`] lays it out for `config`. `None` if `data` is
/// shorter than the layout.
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
    let levels = config.levels() as usize;
    Some(MipChains {
        albedo: spans[..levels].iter().map(level).collect(),
        normal: spans[levels..].iter().map(level).collect(),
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
}
