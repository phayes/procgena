//! The material texture: its finishing against a CPU reference, how it
//! lines up with the colour, and `impostor_material` reading it.

use bytemuck::{Pod, Zeroable};
use wgpu::{Device, Queue, Texture, TextureUsages};

use super::reference::{srgb_to_linear, to_byte};
use super::support::{
    Binding, device, draw_pattern, fixture, hash, read_buffer, read_texture, run_test_surface,
    upload_first,
};
use crate::{BakeConfig, BakeError, Coverage, Finisher, MATERIAL_FORMAT, Normals};

/// Views per side, texels per view and smallest view: the shipped layouts,
/// an odd view after one halving, and a chain down to 1 texel.
const LAYOUTS: [(u32, u32, u32); 5] = [(8, 256, 8), (6, 192, 3), (5, 64, 1), (3, 6, 1), (4, 16, 1)];

/// Byte tolerance for values the GPU writes through a render target.
const ROUNDING: u8 = 1;

/// A configuration with a material texture.
fn config(views: u32, texels: u32, smallest: u32, samples: u32, coverage: Coverage) -> BakeConfig {
    BakeConfig {
        views_per_side: views,
        texels_per_view: texels,
        smallest_view: smallest,
        samples,
        coverage,
        material: true,
        normals: Normals::Unit,
    }
}

/// A finished impostor with its material, read back.
struct Finished {
    /// Colour, then normal and depth, per level, full size first.
    levels: Vec<[Vec<u8>; 2]>,
    /// The material, per level, half size first.
    material: Vec<Vec<u8>>,
    /// Per full-size texel, where the finisher filled it from: `y << 16 |
    /// x` within its view, or `u32::MAX`.
    sources: Vec<u32>,
}

/// Finishes `first` (colour, normal and depth, material) with a finisher
/// for `config`, which has a material, and reads everything back.
fn finish(device: &Device, queue: &Queue, config: BakeConfig, first: [&Texture; 3]) -> Finished {
    let finisher = Finisher::new(device, config).expect("a valid configuration");
    let [colour, detail] = config
        .destination_descriptors()
        .map(|descriptor| device.create_texture(&descriptor));
    let [_, material] = config.material_descriptors().expect("views that halve");
    let material = device.create_texture(&material);
    let mut encoder = device.create_command_encoder(&Default::default());
    finisher
        .encode_with_material(device, &mut encoder, first, [&colour, &detail, &material])
        .expect("finishing");
    queue.submit([encoder.finish()]);
    Finished {
        levels: (0..config.levels())
            .map(|level| [&colour, &detail].map(|t| read_texture(device, queue, t, level)))
            .collect(),
        material: (0..config.material_levels())
            .map(|level| read_texture(device, queue, &material, level))
            .collect(),
        sources: bytemuck::cast_slice(&read_buffer(device, queue, finisher.sources())).to_vec(),
    }
}

/// The first-level material texture for `config`, holding `texels`.
fn upload_material(device: &Device, queue: &Queue, config: &BakeConfig, texels: &[u8]) -> Texture {
    let [mut descriptor, _] = config.material_descriptors().expect("views that halve");
    descriptor.usage |= TextureUsages::COPY_DST;
    let texture = device.create_texture(&descriptor);
    let size = config.atlas_size();
    queue.write_texture(
        texture.as_image_copy(),
        texels,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(size * 4),
            rows_per_image: None,
        },
        descriptor.size,
    );
    texture
}

/// A material for `fixture`'s `albedo` and `normal`: on covered texels,
/// the depth in red and random bytes in the rest; zero elsewhere, as a
/// cleared target holds.
fn material_fixture(albedo: &[u8], normal: &[u8]) -> Vec<u8> {
    let mut material = vec![0u8; albedo.len()];
    for (t, texel) in material.chunks_mut(4).enumerate() {
        if albedo[t * 4 + 3] > 0 {
            let random = |salt: u32| hash(t as u32 ^ (salt << 26)) as u8;
            texel.copy_from_slice(&[normal[t * 4 + 3], random(1), random(2), random(3)]);
        }
    }
    material
}

/// Finishes `fixture(views, texels, 1)` with its material.
fn run(config: BakeConfig) -> (Vec<u8>, Finished) {
    let (device, queue) = device(wgpu::Features::empty());
    let (albedo, normal) = fixture(config.views_per_side, config.texels_per_view, 1);
    let material = material_fixture(&albedo, &normal);
    let [colour, detail] = upload_first(&device, &queue, &config, &albedo, &normal);
    let drawn = upload_material(&device, &queue, &config, &material);
    let finished = finish(&device, &queue, config, [&colour, &detail, &drawn]);
    (material, finished)
}

/// Halves `alpha`, one byte per texel of a `size` square level, as an
/// unscaled smaller level holds it: the mean of each 2 × 2 block.
fn halve_alpha(alpha: &[u8], size: u32) -> Vec<u8> {
    let half = size / 2;
    let mut out = Vec::with_capacity((half * half) as usize);
    for y in 0..half {
        for x in 0..half {
            let total: f32 = block(x, y, size)
                .map(|t| f32::from(alpha[t]) / 255.0)
                .iter()
                .sum();
            out.push(to_byte(total / 4.0));
        }
    }
    out
}

/// Halves `values`, RGBA bytes of a `size` square level, averaging each
/// 2 × 2 block weighted by the block's `alpha` bytes, or evenly where they
/// are all zero.
fn halve_weighted(values: &[u8], alpha: &[u8], size: u32) -> Vec<u8> {
    let half = size / 2;
    let mut out = Vec::with_capacity((half * half * 4) as usize);
    for y in 0..half {
        for x in 0..half {
            let texels = block(x, y, size);
            let weights = texels.map(|t| f32::from(alpha[t]) / 255.0);
            let total: f32 = weights.iter().sum();
            for channel in 0..4 {
                let value: f32 = (0..4)
                    .map(|i| {
                        let weight = if total > 0.0 {
                            weights[i] / total
                        } else {
                            0.25
                        };
                        f32::from(values[texels[i] * 4 + channel]) / 255.0 * weight
                    })
                    .sum();
                out.push(to_byte(value));
            }
        }
    }
    out
}

/// The texel indices of the 2 × 2 block above texel `(x, y)` of the next
/// level, in a `size` square level, in the finishing's order.
fn block(x: u32, y: u32, size: u32) -> [usize; 4] {
    [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(dx, dy)| ((y * 2 + dy) * size + x * 2 + dx) as usize)
}

/// Every fourth byte of `texels`, from `channel`.
fn channel(texels: &[u8], channel: usize) -> Vec<u8> {
    texels.iter().skip(channel).step_by(4).copied().collect()
}

/// `a` and `b` differ by at most [`ROUNDING`] in every byte, or else the
/// first texel and channel where they don't.
fn first_difference(a: &[u8], b: &[u8]) -> Option<(usize, u8, u8)> {
    assert_eq!(a.len(), b.len());
    a.iter()
        .zip(b)
        .position(|(a, b)| a.abs_diff(*b) > ROUNDING)
        .map(|i| (i, a[i], b[i]))
}

#[test]
#[ignore = "requires a GPU"]
fn the_material_lines_up_with_the_colour_level_below() {
    // The material's red is the depth, which the colour's levels average
    // with the same weights from the same filled texels, so each material
    // level matches the depth of the colour level it lines up with.
    for (views, texels, smallest) in LAYOUTS {
        for coverage in [Coverage::Averaged, Coverage::Kept { cutoff: 0.5 }] {
            let config = config(views, texels, smallest, 1, coverage);
            let (_, finished) = run(config);
            assert_eq!(finished.material.len() as u32, config.levels() - 1);
            for (m, material) in finished.material.iter().enumerate() {
                let depth = channel(&finished.levels[m + 1][1], 3);
                let label = format!("{views}×{texels}, {coverage:?}, material level {m}");
                assert_eq!(
                    first_difference(&channel(material, 0), &depth),
                    None,
                    "{label}"
                );
            }
        }
    }
}

#[test]
#[ignore = "requires a GPU"]
fn four_samples_resolve_the_material_as_the_colour() {
    // As above, with samples resolved over the covered ones only.
    let (device, queue) = device(wgpu::Features::empty());
    let config = config(4, 16, 1, 4, Coverage::Kept { cutoff: 0.5 });
    let first = draw_pattern(&device, &queue, &config, true);
    let finished = finish(&device, &queue, config, [&first[0], &first[1], &first[2]]);
    assert_eq!(finished.material.len(), 4, "views of 8, 4, 2 and 1 texels");
    for (m, material) in finished.material.iter().enumerate() {
        let depth = channel(&finished.levels[m + 1][1], 3);
        assert_eq!(
            first_difference(&channel(material, 0), &depth),
            None,
            "material level {m}"
        );
    }
}

#[test]
#[ignore = "requires a GPU"]
fn the_material_matches_the_cpu() {
    for (views, texels, smallest) in LAYOUTS {
        // Kept coverage scales the colour's stored alpha, which the
        // material's weights must not follow.
        for coverage in [Coverage::Averaged, Coverage::Kept { cutoff: 0.5 }] {
            let config = config(views, texels, smallest, 1, coverage);
            let (drawn, finished) = run(config);
            let size = config.atlas_size();
            let label = format!("{views}×{texels}, {coverage:?}");

            // The full-size material, each texel from where its colour was
            // filled from, then halved by the colour's alpha.
            let mut filled = vec![0u8; drawn.len()];
            for y in 0..size {
                for x in 0..size {
                    let p = (y * size + x) as usize;
                    let source = finished.sources[p];
                    let s = if source == u32::MAX {
                        p
                    } else {
                        let (sx, sy) = (source & 0xffff, source >> 16);
                        ((y / texels * texels + sy) * size + x / texels * texels + sx) as usize
                    };
                    filled[p * 4..p * 4 + 4].copy_from_slice(&drawn[s * 4..s * 4 + 4]);
                }
            }
            let mut alpha = channel(&finished.levels[0][0], 3);
            let expected = halve_weighted(&filled, &alpha, size);
            assert_eq!(
                first_difference(&finished.material[0], &expected),
                None,
                "{label}, material level 0"
            );

            // Each later level from the GPU's level above, so differences
            // don't add up, weighted by the colour's unscaled alpha.
            for m in 1..config.material_levels() {
                alpha = halve_alpha(&alpha, config.level_size(m - 1));
                let above = &finished.material[m as usize - 1];
                let expected = halve_weighted(above, &alpha, config.level_size(m));
                assert_eq!(
                    first_difference(&finished.material[m as usize], &expected),
                    None,
                    "{label}, material level {m}"
                );
            }
        }
    }
}

#[test]
#[ignore = "requires a GPU"]
fn a_roughness_edge_stays_where_the_colour_edge_is() {
    // Two full views, black and smooth left of column 21, white and rough
    // from there, and empty from column 50: the empty texels take the
    // white, rough texels' values.
    const TEXELS: u32 = 64;
    let config = config(2, TEXELS, 1, 1, Coverage::Kept { cutoff: 0.5 });
    let size = config.atlas_size();
    let mut albedo = vec![0u8; (size * size * 4) as usize];
    let mut normal = vec![0u8; albedo.len()];
    let mut material = vec![0u8; albedo.len()];
    for y in 0..size {
        for x in 0..size {
            let t = ((y * size + x) * 4) as usize;
            let local = x % TEXELS;
            if local >= 50 {
                continue;
            }
            let value = if local >= 21 { 255 } else { 0 };
            albedo[t..t + 4].copy_from_slice(&[value, value, value, 255]);
            normal[t..t + 4].copy_from_slice(&[128, 128, 255, 128]);
            material[t..t + 4].copy_from_slice(&[value, 128, 0, 255]);
        }
    }
    let (device, queue) = device(wgpu::Features::empty());
    let [colour, detail] = upload_first(&device, &queue, &config, &albedo, &normal);
    let drawn = upload_material(&device, &queue, &config, &material);
    let finished = finish(&device, &queue, config, [&colour, &detail, &drawn]);

    for (m, material) in finished.material.iter().enumerate() {
        let colour = &finished.levels[m + 1][0];
        let level_size = config.level_size(m as u32 + 1);
        for y in 0..level_size {
            for x in 0..level_size {
                let t = ((y * level_size + x) * 4) as usize;
                let label = format!("material level {m}, texel ({x}, {y})");
                // Roughness rises where the colour brightens, by as much:
                // colour averages in linear light, so compare linear values.
                let linear = srgb_to_linear(colour[t]) * 255.0;
                assert!(
                    (f32::from(material[t]) - linear).abs() <= 2.5,
                    "{label}: roughness {} against colour {} ({linear} linear)",
                    material[t],
                    colour[t]
                );
                // The other channels don't change across the edge.
                assert_eq!(&material[t + 1..t + 4], &[128, 0, 255], "{label}");
            }
        }
    }
}

#[test]
#[ignore = "requires a GPU"]
fn views_that_cannot_halve_have_no_material() {
    let (device, _queue) = device(wgpu::Features::empty());
    for (texels, smallest) in [(7, 1), (16, 16), (12, 8)] {
        let config = config(4, texels, smallest, 1, Coverage::Averaged);
        assert_eq!(config.material_levels(), 0, "{texels}, {smallest}");
        assert!(config.material_descriptors().is_none());
        let built = Finisher::new(&device, config);
        assert!(matches!(built, Err(BakeError::Config(_))), "{texels}");
    }
}

#[test]
#[ignore = "requires a GPU"]
fn mismatched_material_textures_are_errors() {
    // The queue must outlive the encoders.
    let (device, _queue) = device(wgpu::Features::empty());
    let config = config(4, 16, 1, 1, Coverage::Averaged);
    let first = config
        .first_level_descriptors()
        .map(|d| device.create_texture(&d));
    let destination = config
        .destination_descriptors()
        .map(|d| device.create_texture(&d));
    let [first_material, material] = config
        .material_descriptors()
        .unwrap()
        .map(|d| device.create_texture(&d));
    let mut encoder = device.create_command_encoder(&Default::default());
    let first3 = [&first[0], &first[1], &first_material];
    let destination3 = [&destination[0], &destination[1], &material];

    // A configuration without a material can't finish one, and one with a
    // material can't finish without it.
    let plain = Finisher::new(
        &device,
        BakeConfig {
            material: false,
            ..config
        },
    )
    .unwrap();
    let without = plain.encode_with_material(&device, &mut encoder, first3, destination3);
    assert!(matches!(without, Err(BakeError::Config(_))), "{without:?}");
    let finisher = Finisher::new(&device, config).unwrap();
    let skipped = finisher.encode(
        &device,
        &mut encoder,
        [&first[0], &first[1]],
        [&destination[0], &destination[1]],
    );
    assert!(matches!(skipped, Err(BakeError::Config(_))), "{skipped:?}");
    // The material's two textures swapped.
    let swapped = finisher.encode_with_material(
        &device,
        &mut encoder,
        [&first[0], &first[1], &material],
        [&destination[0], &destination[1], &first_material],
    );
    assert!(
        matches!(swapped, Err(BakeError::Texture { .. })),
        "{swapped:?}"
    );
    // A full-size destination, with the colour's levels.
    let full = device.create_texture(&wgpu::TextureDescriptor {
        format: MATERIAL_FORMAT,
        ..config.destination_descriptors()[1].clone()
    });
    let wrong = finisher.encode_with_material(
        &device,
        &mut encoder,
        first3,
        [&destination[0], &destination[1], &full],
    );
    assert!(matches!(wrong, Err(BakeError::Texture { .. })), "{wrong:?}");
    // The colour's first level as the material's.
    let shared = finisher.encode_with_material(
        &device,
        &mut encoder,
        [&first[0], &first[1], &first[1]],
        destination3,
    );
    assert!(
        matches!(shared, Err(BakeError::Texture { .. })),
        "{shared:?}"
    );
    // The right textures work.
    finisher
        .encode_with_material(&device, &mut encoder, first3, destination3)
        .unwrap();
}

#[test]
#[ignore = "requires a GPU"]
fn the_surface_and_material_compile_into_render_pipelines() {
    // The backend translates a shader when a pipeline is built, not when
    // its module is created, so build one for each fragment entry.
    let (device, _queue) = device(wgpu::Features::empty());
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("Surface test"),
        source: wgpu::ShaderSource::Wgsl(linked_wgsl!("test_surface").into()),
    });
    for (entry, colour) in [("surface", false), ("surface_material", true)] {
        let targets = [Some(wgpu::ColorTargetState::from(MATERIAL_FORMAT))];
        let _pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(entry),
            layout: None,
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("surface_vertex"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some(entry),
                targets: if colour { &targets } else { &[] },
                compilation_options: Default::default(),
            }),
            primitive: Default::default(),
            depth_stencil: (!colour).then(|| wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Always),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
    }
}

/// One `impostor_material` case, as `test_surface.wesl`'s `MaterialCase`.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct MaterialCase {
    cell: [u32; 2],
    across: [f32; 2],
    level: f32,
    padding: [f32; 3],
}

/// The impostor's layout, as `place.wesl`'s `ImpostorParams`.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Params {
    center: [f32; 3],
    radius: f32,
    frames: u32,
    lowest_elevation: f32,
    padding: [f32; 2],
}

#[test]
#[ignore = "requires a GPU"]
fn the_material_is_read_from_its_view_at_the_level_below_the_colour() {
    // 2 × 2 views of 8 texels at the material's first level, which is the
    // colour's second. Each texel holds its view in red, where it is across
    // the view in green and blue, and its level in alpha.
    const FRAMES: u32 = 2;
    const VIEW: u32 = 8;
    let (device, queue) = device(wgpu::Features::empty());
    let size = FRAMES * VIEW;
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Material read test"),
        size: wgpu::Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 1,
        },
        mip_level_count: 2,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: MATERIAL_FORMAT,
        usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let view_byte = |cell: u32| (cell * 80) as u8;
    for level in 0..2 {
        let level_size = size >> level;
        let view = VIEW >> level;
        let mut texels = Vec::new();
        for y in 0..level_size {
            for x in 0..level_size {
                let cell = y / view * FRAMES + x / view;
                let across = |t: u32| (t % view * 255 / (view - 1)) as u8;
                texels.extend([
                    view_byte(cell),
                    across(x),
                    across(y),
                    255 - level as u8 * 128,
                ]);
            }
        }
        let mut copy = texture.as_image_copy();
        copy.mip_level = level;
        queue.write_texture(
            copy,
            &texels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(level_size * 4),
                rows_per_image: None,
            },
            wgpu::Extent3d {
                width: level_size,
                height: level_size,
                depth_or_array_layers: 1,
            },
        );
    }

    // Every view, at its middle and its corners, at the colour's levels
    // 0 to 3.
    let mut cases = Vec::new();
    for cell in 0..FRAMES * FRAMES {
        for across in [
            [0.0, 0.0],
            [-1.0, -1.0],
            [1.0, 1.0],
            [1.0, -1.0],
            [-1.0, 1.0],
        ] {
            for level in [0.0, 1.0, 2.0, 3.0] {
                cases.push(MaterialCase {
                    cell: [cell % FRAMES, cell / FRAMES],
                    across,
                    level,
                    padding: [0.0; 3],
                });
            }
        }
    }
    let params = Params {
        center: [0.0; 3],
        radius: 1.0,
        frames: FRAMES,
        lowest_elevation: -90.0,
        padding: [0.0; 2],
    };
    let params = {
        use wgpu::util::DeviceExt;
        device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Material read params"),
            contents: bytemuck::bytes_of(&params),
            usage: wgpu::BufferUsages::UNIFORM,
        })
    };
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        ..Default::default()
    });
    let output = run_test_surface(
        &device,
        &queue,
        "material_read",
        cases.len() as u32,
        &[
            (4, Binding::Sampler(&sampler)),
            (9, Binding::Uniform(&params)),
            (10, Binding::Texture(&texture)),
            (11, Binding::Input(bytemuck::cast_slice(&cases))),
            (12, Binding::Output((cases.len() * 16) as u64)),
        ],
    );
    let reads: &[[f32; 4]] = bytemuck::cast_slice(&output);

    for (case, read) in cases.iter().zip(reads) {
        let label = format!(
            "cell {:?}, across {:?}, level {}: {read:?}",
            case.cell, case.across, case.level
        );
        // Its own view only, even at the view's edges.
        let cell = case.cell[1] * FRAMES + case.cell[0];
        let expected_view = f32::from(view_byte(cell)) / 255.0;
        assert!((read[0] - expected_view).abs() < 1e-3, "{label}: view");
        // The material level below the colour's, down to the material's
        // first and up to its last.
        let material_level = (case.level - 1.0).clamp(0.0, 1.0);
        let expected_level = 1.0 - material_level * 128.0 / 255.0;
        assert!((read[3] - expected_level).abs() < 1e-3, "{label}: level");
        // Where the surface is across the view, to within the half texel
        // kept clear of the neighbouring view.
        let view = (VIEW >> material_level as u32) as f32;
        let tolerance = 1.0 / (view - 1.0) + 1e-3;
        let expected = [case.across[0] * 0.5 + 0.5, 0.5 - case.across[1] * 0.5];
        assert!(
            (read[1] - expected[0]).abs() <= tolerance,
            "{label}: across x"
        );
        assert!(
            (read[2] - expected[1]).abs() <= tolerance,
            "{label}: across y"
        );
    }
}
