//! `lighting.wesl` against the truth it stands for: the lighting of single
//! surfaces averaged over the spread of directions the stored length fixes
//! (see `test_lighting.wesl`). Prints the error by kind of case, and the
//! error of reading the normal from an 8-bit atlas, with `--nocapture`.
//!
//! Errors are in units of a fully lit white surface's brightness (1/π for
//! one unit of light), so dark and bright materials compare alike.

use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use wgpu::util::DeviceExt;
use wgpu::{BufferUsages, ComputePipelineDescriptor, ShaderModuleDescriptor, ShaderSource};

use super::support::{device, read_buffer};
use crate::shader_constants::LINE;

/// One case, as `test_lighting.wesl`'s `Case`.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Case {
    direction: [f32; 3],
    mean_length: f32,
    to_light: [f32; 3],
    perceptual_roughness: f32,
    to_viewer: [f32; 3],
    reflectance: f32,
    base_color: [f32; 3],
    metallic: f32,
}

/// What a case is, for grouping its error.
#[derive(Clone, Copy)]
struct Kind {
    metal: bool,
    /// The dark green material.
    dark: bool,
    mean_length: f32,
    roughness: f32,
    /// Angle between the average direction and the viewer, in degrees.
    view: f32,
    /// Angle between the average direction and the light, in degrees.
    light: f32,
}

/// The materials: grey, dark green like conifer needles, near white, and a
/// copper-like metal, as (base colour, reflectance, metallic).
const MATERIALS: [([f32; 3], f32, f32); 4] = [
    ([0.5, 0.5, 0.5], 0.5, 0.0),
    ([0.03, 0.06, 0.02], 0.5, 0.0),
    ([0.85, 0.82, 0.75], 0.35, 0.0),
    ([0.9, 0.6, 0.3], 0.5, 1.0),
];

/// A unit vector `theta` degrees from `axis`, turned `phi` degrees around
/// it from `reference`'s side.
fn tilted(axis: Vec3, reference: Vec3, theta: f32, phi: f32) -> Vec3 {
    let side = (reference - axis * axis.dot(reference)).normalize_or(axis.any_orthonormal_vector());
    let up = axis.cross(side);
    let (t, p) = (theta.to_radians(), phi.to_radians());
    (axis * t.cos() + (side * p.cos() + up * p.sin()) * t.sin()).normalize()
}

/// Every case: lengths, roughnesses, materials, views and lights, around
/// average directions spread over the sphere.
fn cases() -> (Vec<Case>, Vec<Kind>) {
    let mut cases = Vec::new();
    let mut kinds = Vec::new();
    let mut spin = 0u32;
    for mean_length in [1.0, 0.98, 0.9, 0.8, 0.7, 0.6, 0.5, 0.4, 0.3] {
        for roughness in [0.1, 0.3, 0.5, 0.7, 0.9, 1.0] {
            for (base_color, reflectance, metallic) in MATERIALS {
                for view in [0.0, 30.0, 60.0, 80.0] {
                    for light in [0.0, 30.0, 60.0, 90.0, 120.0, 150.0, 180.0] {
                        for around in [0.0, 90.0, 180.0] {
                            // A new average direction for each case.
                            spin += 1;
                            let y = 1.0 - 2.0 * ((spin * 7919) % 1000) as f32 / 1000.0;
                            let a = spin as f32 * 2.399_963;
                            let r = (1.0 - y * y).sqrt();
                            let direction = Vec3::new(r * a.cos(), y, r * a.sin());
                            let reference = direction.any_orthonormal_vector();
                            let to_viewer = tilted(direction, reference, view, 0.0);
                            let to_light = tilted(direction, reference, light, around);
                            if (to_light + to_viewer).length() < 1e-3 {
                                continue;
                            }
                            cases.push(Case {
                                direction: direction.to_array(),
                                mean_length,
                                to_light: to_light.to_array(),
                                perceptual_roughness: roughness,
                                to_viewer: to_viewer.to_array(),
                                reflectance,
                                base_color,
                                metallic,
                            });
                            kinds.push(Kind {
                                metal: metallic > 0.0,
                                dark: base_color == MATERIALS[1].0,
                                mean_length,
                                roughness,
                                view,
                                light,
                            });
                        }
                    }
                }
            }
        }
    }
    (cases, kinds)
}

/// Vectors per case in the results, as `test_lighting.wesl` writes them.
const VECTORS: usize = 7;

/// A white surface's light under Bevy's ambient light of unit colour: its
/// `F_AB(1, NdotV).x`, which doesn't depend on the angle. Ambient errors
/// are measured in units of it.
const WHITE_AMBIENT: f32 = 0.452;

/// Runs every case on the GPU: `VECTORS` vectors each.
fn run(cases: &[Case]) -> Vec<[f32; 4]> {
    let (device, queue) = device(wgpu::Features::empty());
    let module = device.create_shader_module(ShaderModuleDescriptor {
        label: Some("Lighting test"),
        source: ShaderSource::Wgsl(linked_wgsl!("test_lighting").into()),
    });
    let pipeline = device.create_compute_pipeline(&ComputePipelineDescriptor {
        label: Some("Lighting test"),
        layout: None,
        module: &module,
        entry_point: Some("run"),
        compilation_options: Default::default(),
        cache: None,
    });
    let mut results = Vec::with_capacity(cases.len() * VECTORS);
    // In batches, so that no single dispatch runs long enough to time out.
    for batch in cases.chunks(4096) {
        let input = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Lighting cases"),
            contents: bytemuck::cast_slice(batch),
            usage: BufferUsages::STORAGE,
        });
        let output = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Lighting results"),
            size: (batch.len() * VECTORS * 16) as u64,
            usage: BufferUsages::STORAGE | BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: input.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: output.as_entire_binding(),
                },
            ],
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        let mut pass = encoder.begin_compute_pass(&Default::default());
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.dispatch_workgroups((batch.len() as u32).div_ceil(LINE), 1, 1);
        drop(pass);
        queue.submit([encoder.finish()]);
        results.extend_from_slice(bytemuck::cast_slice::<u8, [f32; 4]>(&read_buffer(
            &device, &queue, &output,
        )));
    }
    results
}

/// The largest difference between two colours' channels, in units of a
/// fully lit white surface.
fn error(a: [f32; 4], b: [f32; 4]) -> f32 {
    (0..3).map(|i| (a[i] - b[i]).abs()).fold(0.0, f32::max) * std::f32::consts::PI
}

/// The median, 95th percentile and largest of `values`.
fn spread(mut values: Vec<f32>) -> (f32, f32, f32) {
    if values.is_empty() {
        return (0.0, 0.0, 0.0);
    }
    values.sort_by(f32::total_cmp);
    let at = |q: f32| values[((values.len() - 1) as f32 * q).round() as usize];
    (at(0.5), at(0.95), values[values.len() - 1])
}

#[test]
#[ignore = "requires a GPU"]
fn spread_lighting_is_close_to_the_average_over_its_spread() {
    let (cases, kinds) = cases();
    let results = run(&cases);
    let case = |i: usize| &results[i * VECTORS..(i + 1) * VECTORS];
    let ambient_error =
        |a: [f32; 4], b: [f32; 4]| error(a, b) / std::f32::consts::PI / WHITE_AMBIENT;

    // A single surface (length 1) is exact: the truth is then the same
    // surface, summed 16 384 times in 32-bit floats, which can round by up
    // to about one part in 1000.
    let close = |a: [f32; 4], b: [f32; 4]| {
        (0..3).all(|c| (a[c] - b[c]).abs() <= 1e-3 * b[c].abs().max(1.0 / std::f32::consts::PI))
    };
    for (i, kind) in kinds.iter().enumerate() {
        if kind.mean_length == 1.0 {
            let r = case(i);
            assert!(
                close(r[0], r[1]) && close(r[3], r[4]),
                "length 1 differs from a single surface: {:?} against {:?}",
                r[0],
                r[1]
            );
        }
    }

    // Every result of the module is a finite amount of light, never
    // negative.
    for (i, kind) in kinds.iter().enumerate() {
        for slot in [0, 2, 3, 5, 6] {
            let value = case(i)[slot];
            assert!(
                value[..3].iter().all(|c| c.is_finite() && *c >= 0.0),
                "result {slot} is {value:?} at length {}, roughness {}, view {}°, light {}°",
                kind.mean_length,
                kind.roughness,
                kind.view,
                kind.light
            );
        }
    }

    // The dark green at roughness 0.9, like conifer needles, against its
    // own brightness: the signed error of its green channel, with the
    // light in front of the average direction and behind it. Cases whose
    // truth is under a thousandth of a lit white surface are left out.
    for (name, front) in [
        ("in front (90° or less)", true),
        ("behind (over 90°)", false),
    ] {
        let mut errors: Vec<f32> = (0..kinds.len())
            .filter(|&i| {
                let k = kinds[i];
                k.dark && k.roughness == 0.9 && (k.light <= 90.0) == front
            })
            .filter(|&i| case(i)[1][1] * std::f32::consts::PI > 1e-3)
            .map(|i| case(i)[0][1] / case(i)[1][1] - 1.0)
            .collect();
        errors.sort_by(f32::total_cmp);
        if let (Some(low), Some(high)) = (errors.first(), errors.last()) {
            let at = |q: f32| errors[((errors.len() - 1) as f32 * q).round() as usize];
            println!(
                "dark green, roughness 0.9, light {name} ({} cases), signed share of its own light: median {:+.3} p5 {:+.3} p95 {:+.3} lowest {low:+.3} highest {high:+.3}",
                errors.len(),
                at(0.5),
                at(0.05),
                at(0.95),
            );
        }
    }

    // The error by kind of case: light and ambient against the truth, and
    // the light's change from an 8-bit normal, read with `stored_length`
    // and raw. Ambient errors are in units of a white surface's ambient
    // light.
    type Keep = dyn Fn(&Kind) -> bool;
    let groups: [(&str, &Keep); 9] = [
        ("non-metal, view within 60°", &|k| {
            !k.metal && k.view <= 60.0
        }),
        ("non-metal, view within 60°, roughness 0.5 or more", &|k| {
            !k.metal && k.view <= 60.0 && k.roughness >= 0.5
        }),
        ("non-metal, view at 80°", &|k| !k.metal && k.view > 60.0),
        ("non-metal, roughness 0.5 or more", &|k| {
            !k.metal && k.roughness >= 0.5
        }),
        ("non-metal, roughness below 0.5", &|k| {
            !k.metal && k.roughness < 0.5
        }),
        ("non-metal, light from behind (over 90°)", &|k| {
            !k.metal && k.light > 90.0
        }),
        ("non-metal, length one half or more", &|k| {
            !k.metal && k.mean_length >= 0.5
        }),
        ("non-metal, length below one half", &|k| {
            !k.metal && k.mean_length < 0.5
        }),
        ("metal", &|k| k.metal),
    ];
    let mut summary = std::collections::HashMap::new();
    for (name, keep) in groups {
        let chosen: Vec<usize> = (0..kinds.len()).filter(|&i| keep(&kinds[i])).collect();
        let light = spread(
            chosen
                .iter()
                .map(|&i| error(case(i)[0], case(i)[1]))
                .collect(),
        );
        let ambient = spread(
            chosen
                .iter()
                .map(|&i| ambient_error(case(i)[3], case(i)[4]))
                .collect(),
        );
        let stored = spread(
            chosen
                .iter()
                .map(|&i| error(case(i)[0], case(i)[2]))
                .collect(),
        );
        let raw = spread(
            chosen
                .iter()
                .map(|&i| error(case(i)[0], case(i)[6]))
                .collect(),
        );
        let show = |(median, p95, worst): (f32, f32, f32)| {
            format!("median {median:.4} p95 {p95:.4} worst {worst:.3}")
        };
        println!(
            "{name} ({} cases)\n  light {}\n  ambient {}\n  8-bit normal {}\n  8-bit normal, raw length {}",
            chosen.len(),
            show(light),
            show(ambient),
            show(stored),
            show(raw),
        );
        summary.insert(name, (light, ambient, stored));
    }

    // The 8-bit atlas's own error in the length, by length.
    for mean_length in [0.98, 0.7, 0.5, 0.3] {
        let lengths: Vec<f32> = (0..kinds.len())
            .filter(|&i| kinds[i].mean_length == mean_length)
            .map(|i| (case(i)[2][3] - mean_length).abs())
            .collect();
        let (median, _, worst) = spread(lengths);
        println!("8-bit length {mean_length}: error median {median:.4} worst {worst:.4}");
    }

    // Guard the measured accuracy where the module is meant to be used:
    // non-metals seen within 60° of the average direction, and for ambient
    // light the rougher of them.
    let (light, _, stored) = summary["non-metal, view within 60°"];
    assert!(light.0 < 0.01 && light.1 < 0.1, "light error {light:?}");
    assert!(
        stored.0 < 0.01 && stored.1 < 0.05,
        "8-bit normal error {stored:?}"
    );
    let (_, ambient, _) = summary["non-metal, view within 60°, roughness 0.5 or more"];
    assert!(
        ambient.0 < 0.02 && ambient.1 < 0.1,
        "ambient error {ambient:?}"
    );
}

/// A dark, rough surface like conifer needles (about 0.75 rough) reflects
/// most of its ambient light at grazing angles. As its directions spread,
/// seen from a fixed view, its ambient light must follow the average over
/// the directions the viewer sees, not fall with the light at their average
/// direction.
#[test]
#[ignore = "requires a GPU"]
fn ambient_light_follows_the_spread_of_a_dark_rough_surface() {
    let direction = Vec3::Y;
    let mut cases = Vec::new();
    let mut labels = Vec::new();
    for roughness in [0.75, 0.9] {
        for view in [0.0, 30.0, 60.0] {
            for mean_length in [1.0, 0.9, 0.8, 0.7, 0.6, 0.5] {
                let to_viewer = tilted(direction, Vec3::X, view, 0.0);
                cases.push(Case {
                    direction: direction.to_array(),
                    mean_length,
                    to_light: to_viewer.to_array(),
                    perceptual_roughness: roughness,
                    to_viewer: to_viewer.to_array(),
                    reflectance: MATERIALS[1].1,
                    base_color: MATERIALS[1].0,
                    metallic: MATERIALS[1].2,
                });
                labels.push((roughness, view, mean_length));
            }
        }
    }
    let results = run(&cases);

    // Each case's ambient light against its truth, as a share of the truth.
    let mut worst = 0.0f32;
    for (i, (roughness, view, mean_length)) in labels.into_iter().enumerate() {
        let case = &results[i * VECTORS..(i + 1) * VECTORS];
        let (model, truth) = (case[3][1], case[4][1]);
        let share = (model - truth) / truth;
        println!(
            "roughness {roughness}, view {view}°, length {mean_length}: \
             ambient {model:.5}, truth {truth:.5}, share {share:+.4}"
        );
        worst = worst.max(share.abs());
    }
    assert!(worst < 0.05, "ambient strays {worst:.4} from its truth");
}
