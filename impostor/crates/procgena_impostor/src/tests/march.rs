//! `march_view` and `blend_views` in `surface.wesl`, run on the GPU: how one
//! baked view is marched along the viewer's ray, and how three views are
//! blended.

use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use wgpu::{Device, Queue, Texture};

use super::support::{Binding, device, run_test_surface};
use crate::{COLOUR_FORMAT, DETAIL_FORMAT};

/// Texels along each side of the test views' squares.
const TEXELS: usize = 64;

/// What one view says about the viewer's ray.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Seen {
    /// The ray meets the surface this far along it, 0 to 1.
    Hit(f32),
    /// The ray passes clear through the view's picture of the object.
    Clear,
    /// The ray passes behind something the view saw, so the view can't
    /// tell what it meets there. `guess` is where it first went behind a
    /// nearer surface, if it did, as a best guess.
    Unknown { guess: Option<f32> },
}

/// One march case, as `test_surface.wesl`'s `MarchCase`.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct MarchCase {
    entry: [f32; 3],
    level: f32,
    exit: [f32; 3],
    padding: f32,
}

/// A view whose stored depth and coverage vary only across x, as the bake
/// stores them: 8-bit depth and coverage in the atlas's own formats, read
/// through a linear sampler, in an atlas holding just this view. The depth
/// is held twice: in the normal atlas's alpha, as a fresh bake keeps it, and
/// in a one-channel texture of its own, as a loaded impostor keeps it.
struct Row {
    device: Device,
    queue: Queue,
    albedo: Texture,
    normal: Texture,
    depth: Texture,
}

impl Row {
    /// A view of `surfaces`, each a span of x and its height, the nearest
    /// winning where they overlap. Uncovered texels take the nearest
    /// covered texel's depth, as the bake's filling does.
    fn new(surfaces: &[(f32, f32, f32)]) -> Self {
        // The view, one row of texels.
        let centre = |t: usize| (t as f32 + 0.5) / TEXELS as f32 * 2.0 - 1.0;
        let mut depth = [f32::NAN; TEXELS];
        let mut covered = [false; TEXELS];
        for t in 0..TEXELS {
            for &(from, to, height) in surfaces {
                let x = centre(t);
                if x >= from && x <= to && (depth[t].is_nan() || height > depth[t]) {
                    depth[t] = height;
                    covered[t] = true;
                }
            }
        }
        let filled: Vec<f32> = (0..TEXELS)
            .map(|t| {
                (0..TEXELS)
                    .filter(|&u| covered[u])
                    .min_by_key(|&u| u.abs_diff(t))
                    .map_or(-1.0, |u| depth[u])
            })
            .collect();

        // The same row all the way down the atlas.
        let mut albedo = Vec::with_capacity(TEXELS * TEXELS * 4);
        let mut normal = Vec::with_capacity(TEXELS * TEXELS * 4);
        let mut depth = Vec::with_capacity(TEXELS * TEXELS);
        for _ in 0..TEXELS {
            for t in 0..TEXELS {
                let alpha = if covered[t] { 255 } else { 0 };
                albedo.extend([200, 200, 200, alpha]);
                let stored = ((filled[t] * 0.5 + 0.5) * 255.0).round() as u8;
                normal.extend([128, 128, 255, stored]);
                depth.push(stored);
            }
        }
        let (device, queue) = device(wgpu::Features::empty());
        let albedo = upload(&device, &queue, COLOUR_FORMAT, &albedo);
        let normal = upload(&device, &queue, DETAIL_FORMAT, &normal);
        let depth = upload(&device, &queue, wgpu::TextureFormat::R8Unorm, &depth);
        Self {
            device,
            queue,
            albedo,
            normal,
            depth,
        }
    }

    /// What the view shows along the ray from `entry` to `exit`, each a
    /// place on its square and a height.
    fn march(&self, entry: Vec3, exit: Vec3) -> Seen {
        let [hit, guess, blocked, _] = self.march_raw(entry, exit, false);
        if hit >= 0.0 {
            Seen::Hit(hit)
        } else if blocked != 0.0 {
            Seen::Unknown {
                guess: (guess >= 0.0).then_some(guess),
            }
        } else {
            Seen::Clear
        }
    }

    /// What `march_view` gives for the ray from `entry` to `exit`: the hit,
    /// the guess, and 1 if blocked, as the shader writes them. With
    /// `own_depth` it reads the depth from its own texture, otherwise from
    /// the normal atlas's alpha.
    fn march_raw(&self, entry: Vec3, exit: Vec3, own_depth: bool) -> [f32; 4] {
        let sampler = self.device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let cases = [MarchCase {
            entry: entry.to_array(),
            level: 0.0,
            exit: exit.to_array(),
            padding: 0.0,
        }];
        let mut bindings = vec![
            (2, Binding::Texture(&self.albedo)),
            (4, Binding::Sampler(&sampler)),
            (5, Binding::Input(bytemuck::cast_slice(&cases))),
            (6, Binding::Output(16)),
        ];
        let entry_point = if own_depth {
            bindings.push((13, Binding::Texture(&self.depth)));
            "march_depth"
        } else {
            bindings.push((3, Binding::Texture(&self.normal)));
            "march"
        };
        let output = run_test_surface(&self.device, &self.queue, entry_point, 1, &bindings);
        bytemuck::cast_slice(&output)[0]
    }
}

/// A `TEXELS` square texture of `format` holding `texels`.
fn upload(device: &Device, queue: &Queue, format: wgpu::TextureFormat, texels: &[u8]) -> Texture {
    let size = wgpu::Extent3d {
        width: TEXELS as u32,
        height: TEXELS as u32,
        depth_or_array_layers: 1,
    };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("March test view"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    queue.write_texture(
        texture.as_image_copy(),
        texels,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(TEXELS as u32 * format.block_copy_size(None).unwrap()),
            rows_per_image: None,
        },
        size,
    );
    texture
}

/// Where along the ray from `entry` to `exit` x reaches `x`.
fn along(entry: Vec3, exit: Vec3, x: f32) -> f32 {
    (x - entry.x) / (exit.x - entry.x)
}

#[test]
#[ignore = "requires a GPU"]
fn a_ray_passing_under_the_edge_of_a_near_leaf_is_not_a_hit() {
    // A far leaf, and a near one in front of part of it. The ray passes in
    // front of the far leaf, under the near leaf's edge, and leaves over
    // the far leaf again without coming down onto it.
    let row = Row::new(&[(-0.8, 0.8, -0.5), (0.2, 0.6, 0.5)]);
    let (entry, exit) = (Vec3::new(-0.6, 0.0, 0.3), Vec3::new(0.9, 0.0, -0.2));
    let seen = row.march(entry, exit);
    assert!(
        !matches!(seen, Seen::Hit(_)),
        "the near leaf's edge is drawn as if it reached back: {seen:?}"
    );
    let Seen::Unknown { guess: Some(guess) } = seen else {
        panic!("the ray went behind the near leaf: {seen:?}");
    };
    // The best guess is the near leaf's edge.
    let edge = along(entry, exit, 0.2);
    assert!(guess >= edge && guess < edge + 0.1, "guess {guess}");
}

#[test]
#[ignore = "requires a GPU"]
fn a_small_jump_inside_a_long_step_is_still_found() {
    // A long ray takes few steps for the texels it crosses, so a step spans
    // several texels; the near leaf is only 0.35 nearer.
    let row = Row::new(&[(-0.95, 0.95, -0.2), (0.2, 0.5, 0.15)]);
    let (entry, exit) = (Vec3::new(-0.9, 0.0, 0.25), Vec3::new(0.9, 0.0, -0.15));
    let seen = row.march(entry, exit);
    assert!(
        matches!(seen, Seen::Unknown { guess: Some(_) }),
        "the near leaf's edge is drawn as if it reached back: {seen:?}"
    );
}

#[test]
#[ignore = "requires a GPU"]
fn a_ray_passing_under_a_near_leaf_finds_the_far_one_behind_it() {
    let row = Row::new(&[(-0.9, 0.9, -0.3), (-0.2, 0.1, 0.5)]);
    let (entry, exit) = (Vec3::new(-0.5, 0.0, 0.3), Vec3::new(0.9, 0.0, -0.6));
    let seen = row.march(entry, exit);
    let Seen::Hit(s) = seen else {
        panic!("the far leaf is missed: {seen:?}");
    };
    // The far leaf is met where the ray comes down to -0.3, not at the near
    // leaf's edge at x = -0.2.
    let expected = (0.3 + 0.3) / 0.9;
    assert!((s - expected).abs() < 0.03, "met at {s}, not {expected}");
}

#[test]
#[ignore = "requires a GPU"]
fn a_steep_but_continuous_surface_is_still_hit() {
    // A surface rising towards the view's camera at 3.5 across each unit of
    // the square, as a slope seen nearly edge-on.
    let surfaces: Vec<(f32, f32, f32)> = (0..TEXELS)
        .map(|t| {
            let x = (t as f32 + 0.5) / TEXELS as f32 * 2.0 - 1.0;
            let half = 1.0 / TEXELS as f32;
            (x - half, x + half, ((x + 0.2) * 3.5).clamp(-0.9, 0.9))
        })
        .collect();
    let row = Row::new(&surfaces);
    let (entry, exit) = (Vec3::new(-0.9, 0.0, 0.2), Vec3::new(0.9, 0.0, -0.4));
    // The ray height is 0.2 - (x + 0.9) / 3; the surface (x + 0.2) * 3.5.
    let x = (0.2 - 0.3 - 0.7) / (3.5 + 1.0 / 3.0);
    let seen = row.march(entry, exit);
    let Seen::Hit(s) = seen else {
        panic!("the slope is missed: {seen:?}");
    };
    assert!((s - along(entry, exit, x)).abs() < 0.02, "met at {s}");
}

#[test]
#[ignore = "requires a GPU"]
fn a_ray_coming_under_the_outline_into_the_object_shows_nothing() {
    // The ray comes down beside the object, where the stored depth is the
    // outline's, then passes into the object below its surface: it meets
    // the side of the stored depth, which the view never saw.
    let row = Row::new(&[(0.0, 0.8, 0.3)]);
    let (entry, exit) = (Vec3::new(-0.9, 0.0, 0.5), Vec3::new(0.9, 0.0, -0.5));
    assert_eq!(row.march(entry, exit), Seen::Clear);
}

#[test]
#[ignore = "requires a GPU"]
fn a_ray_passing_over_the_object_or_beside_it_sees_clear_through() {
    let row = Row::new(&[(-0.3, 0.3, 0.2)]);
    // Over it.
    let seen = row.march(Vec3::new(-0.9, 0.0, 0.9), Vec3::new(0.9, 0.0, 0.5));
    assert_eq!(seen, Seen::Clear);
    // Down beside it, under the outline's depth, never entering it.
    let seen = row.march(Vec3::new(0.4, 0.0, 0.5), Vec3::new(0.95, 0.0, -0.5));
    assert_eq!(seen, Seen::Clear);
}

#[test]
#[ignore = "requires a GPU"]
fn depth_in_its_own_texture_finds_the_same_surface_as_depth_in_alpha() {
    // The scenes of the tests above, each crossed by rays coming down at
    // several slopes from either side.
    let scenes: [&[(f32, f32, f32)]; 4] = [
        &[(-0.8, 0.8, -0.5), (0.2, 0.6, 0.5)],
        &[(-0.95, 0.95, -0.2), (0.2, 0.5, 0.15)],
        &[(-0.9, 0.9, -0.3), (-0.2, 0.1, 0.5)],
        &[(0.0, 0.8, 0.3)],
    ];
    let mut hits = 0;
    for surfaces in scenes {
        let row = Row::new(surfaces);
        for i in 0..16 {
            let side = if i % 2 == 0 { 1.0 } else { -1.0 };
            let drop = 0.1 + 0.15 * (i / 2) as f32;
            let entry = Vec3::new(-0.9 * side, 0.0, 0.6);
            let exit = Vec3::new(0.9 * side, 0.0, 0.6 - drop);
            let in_alpha = row.march_raw(entry, exit, false);
            let own = row.march_raw(entry, exit, true);
            assert_eq!(own, in_alpha, "{surfaces:?} from {entry} to {exit}");
            hits += usize::from(in_alpha[0] >= 0.0);
        }
    }
    assert!(hits > 10, "only {hits} rays met a surface");
}

/// One view's part in a blend: its weight, whether it can tell what the ray
/// meets, its coverage and its normal.
#[derive(Clone, Copy)]
struct Part {
    weight: f32,
    known: bool,
    coverage: f32,
    normal: Vec3,
}

/// A part with a normal facing the view.
fn part(weight: f32, known: bool, coverage: f32) -> Part {
    Part {
        weight,
        known,
        coverage,
        normal: Vec3::Z,
    }
}

/// One blend case, as `test_surface.wesl`'s `BlendCase`.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct BlendCase {
    weights: [f32; 3],
    padding: f32,
    known: [u32; 3],
    padding_2: u32,
    coverages: [f32; 3],
    padding_3: f32,
    normals: [[f32; 4]; 3],
}

/// What `blend_views` gives for one case.
#[derive(Clone, Copy, Debug)]
struct Blended {
    coverage: f32,
    heaviest: u32,
    normal_length: f32,
}

/// What `blend_views` gives for each case of three parts.
fn blend(cases: &[[Part; 3]]) -> Vec<Blended> {
    let cases: Vec<BlendCase> = cases
        .iter()
        .map(|parts| BlendCase {
            weights: parts.map(|part| part.weight),
            padding: 0.0,
            known: parts.map(|part| part.known.into()),
            padding_2: 0,
            coverages: parts.map(|part| part.coverage),
            padding_3: 0.0,
            normals: parts.map(|part| part.normal.extend(0.0).to_array()),
        })
        .collect();
    let (device, queue) = device(wgpu::Features::empty());
    let output = run_test_surface(
        &device,
        &queue,
        "blend",
        cases.len() as u32,
        &[
            (7, Binding::Input(bytemuck::cast_slice(&cases))),
            (8, Binding::Output((cases.len() * 16) as u64)),
        ],
    );
    let results: &[[f32; 4]] = bytemuck::cast_slice(&output);
    results
        .iter()
        .map(|&[coverage, heaviest, normal_length, _]| Blended {
            coverage,
            heaviest: heaviest as u32,
            normal_length,
        })
        .collect()
}

#[test]
#[ignore = "requires a GPU"]
fn a_view_that_cannot_tell_does_not_thin_the_coverage() {
    let hit = |weight| part(weight, true, 1.0);
    let clear = |weight| part(weight, true, 0.0);
    let blocked = |weight| part(weight, false, 0.0);
    let blends = blend(&[
        [hit(0.5), blocked(0.3), hit(0.2)],
        [hit(0.5), blocked(0.3), clear(0.2)],
        [clear(0.5), blocked(0.3), clear(0.2)],
    ]);
    let coverages: Vec<f32> = blends.iter().map(|b| b.coverage).collect();
    assert!((coverages[0] - 1.0).abs() < 1e-6, "{}", coverages[0]);
    assert!((coverages[1] - 0.5 / 0.7).abs() < 1e-6, "{}", coverages[1]);
    assert_eq!(coverages[2], 0.0);
}

#[test]
#[ignore = "requires a GPU"]
fn when_no_view_can_tell_their_best_guesses_are_used() {
    let guessed = |weight, coverage| part(weight, false, coverage);
    let blends = blend(&[[guessed(0.5, 1.0), guessed(0.3, 0.0), guessed(0.2, 1.0)]]);
    assert!((blends[0].coverage - 0.7).abs() < 1e-6, "{:?}", blends[0]);
}

#[test]
#[ignore = "requires a GPU"]
fn the_heaviest_view_is_chosen_among_those_blended_by_weight_and_coverage() {
    let blends = blend(&[
        // The largest blend weight found little; the second weighs more.
        [
            part(0.5, true, 0.2),
            part(0.3, true, 1.0),
            part(0.2, true, 1.0),
        ],
        // The heaviest view by weight can't tell, so it isn't blended.
        [
            part(0.6, false, 1.0),
            part(0.15, true, 1.0),
            part(0.25, true, 1.0),
        ],
        // No view can tell: the heaviest of the guesses.
        [
            part(0.2, false, 1.0),
            part(0.5, false, 0.1),
            part(0.3, false, 1.0),
        ],
        // Nothing covered: the first blended.
        [
            part(0.4, false, 0.0),
            part(0.3, true, 0.0),
            part(0.3, true, 0.0),
        ],
    ]);
    let heaviest: Vec<u32> = blends.iter().map(|b| b.heaviest).collect();
    assert_eq!(heaviest, [1, 2, 2, 1]);
}

#[test]
#[ignore = "requires a GPU"]
fn the_normal_length_is_that_of_the_blended_normal() {
    let tilted = |weight, coverage, normal: Vec3| Part {
        normal,
        ..part(weight, true, coverage)
    };
    let across = Vec3::new(1.0, 0.0, 0.0);
    let blends = blend(&[
        // Agreeing normals: unit length.
        [
            part(0.5, true, 1.0),
            part(0.3, true, 0.5),
            part(0.2, true, 1.0),
        ],
        // Two views at right angles, weighted equally by weight times
        // coverage: half the diagonal.
        [
            tilted(0.5, 0.5, Vec3::Z),
            tilted(0.25, 1.0, across),
            tilted(0.25, 0.0, Vec3::NEG_Z),
        ],
        // Nothing covered.
        [
            part(0.4, true, 0.0),
            part(0.3, true, 0.0),
            part(0.3, true, 0.0),
        ],
    ]);
    assert!(
        (blends[0].normal_length - 1.0).abs() < 1e-6,
        "{:?}",
        blends[0]
    );
    let half_diagonal = std::f32::consts::FRAC_1_SQRT_2;
    assert!(
        (blends[1].normal_length - half_diagonal).abs() < 1e-6,
        "{:?}",
        blends[1]
    );
    assert_eq!(blends[2].normal_length, 1.0, "{:?}", blends[2]);
}
