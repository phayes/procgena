//! Compare the linked compute pipeline with the independent double-precision
//! reference, retaining the original branch and leaf ids across reductions.
use super::flora_reference::{Reference, Surface};
use super::{
    Generator, PlacedSprig, Placement, Specimen, Vertex,
    flora_rig::{Bend, binding, read_joints},
};
use futures_lite::future::block_on;
use glam::{Vec2, Vec3};
use procgena_flora::{GameLevel, import_treegen};
use std::collections::HashMap;

fn compare(label: &str, gpu: &[Vertex], surface: &Surface) {
    assert_eq!(gpu.len(), surface.idx.len(), "{label} triangle stream");
    // The CPU appends cap triangles after the last grid. The GPU allocates
    // a cap with its grid, so put both streams in stable instance order.
    let mut indices = surface.idx.clone();
    indices.sort_by_key(|&i| surface.instance[i as usize]);
    let mut worst = [0_f32; 4];
    let mut tint_sum = 0.;
    let mut at = [0; 4];
    for (k, (v, &index)) in gpu.iter().zip(&indices).enumerate() {
        let i = index as usize;
        assert_eq!(v.instance, surface.instance[i], "{label} vertex {k}");
        let errors = [
            Vec3::from(v.position).distance(surface.pos[i].into()),
            Vec3::from(v.normal).distance(surface.nor[i].into()),
            Vec2::from(v.uv).distance(surface.uv[i].into()),
            Vec3::from(v.colour).distance(surface.tint[i].into()),
        ];
        tint_sum += f64::from(errors[3]);
        for (j, d) in errors.into_iter().enumerate() {
            assert!(d.is_finite(), "{label} vertex {k} attribute {j}");
            if d > worst[j] {
                worst[j] = d;
                at[j] = k;
            }
        }
    }
    let mean_tint = tint_sum / gpu.len().max(1) as f64;
    eprintln!("{label} mean tint {mean_tint} max position,normal,uv,tint {worst:?} at {at:?}");
    // Every CPU path uses f64 while the compute shader uses f32. Test
    // positions to a tenth of a millimetre. A point on a voxel boundary
    // can sample either side, so bound average canopy colour error.
    assert!(worst[0] < 0.0001, "{label} position error {}", worst[0]);
    assert!(worst[1] < 0.001, "{label} normal error {}", worst[1]);
    assert!(worst[2] < 0.0001, "{label} UV error {}", worst[2]);
    assert!(mean_tint < 0.0005, "{label} average tint error {mean_tint}");
}

#[test]
#[ignore = "requires a GPU"]
fn woody_vertices() {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = block_on(instance.request_adapter(&Default::default())).unwrap();
    let (device, queue) = block_on(adapter.request_device(&Default::default())).unwrap();
    let generator = Generator::new(&device);
    for (name, input, level) in [
        (
            "oak",
            r#"{"species":"English Oak","seed":334}"#,
            GameLevel::Full,
        ),
        (
            "other seed",
            r#"{"species":"English Oak","seed":335}"#,
            GameLevel::Full,
        ),
        (
            "leafless",
            r#"{"species":"English Oak","density":0}"#,
            GameLevel::Full,
        ),
        (
            "ring rounding",
            r#"{"species":"English Oak","density":0,"ringRes":1.166666666}"#,
            GameLevel::Full,
        ),
        (
            "curve and cap rounding",
            r#"{"species":"English Oak","density":0,"curveRes":1.166666666,"tipRadius":0.02700000001}"#,
            GameLevel::Full,
        ),
        // At this resolution, 24 trunk rows scale to 32.5 and round up to 33.
        // With 72 rows, the result falls just below 97.5 and rounds down to 97.
        (
            "shared rounding boundary",
            r#"{"species":"English Oak","detail":"balanced","density":0,"curveRes":1.3541666666666666}"#,
            GameLevel::Full,
        ),
        (
            "taller",
            r#"{"species":"English Oak","height":13}"#,
            GameLevel::Game,
        ),
        (
            "donor",
            r#"{"species":"English Oak","leafSource":"Douglas Fir"}"#,
            GameLevel::Mobile,
        ),
        (
            "roots and tips",
            r#"{"species":"English Oak","seed":0,"surfaceRoots":0.9,"tipRadius":0.1,"ringRes":0.72,"curveRes":0.8}"#,
            GameLevel::Full,
        ),
        (
            "autumn",
            r#"{"species":"English Oak","autumn":0.7}"#,
            GameLevel::Game,
        ),
        ("fir", r#"{"species":"Douglas Fir"}"#, GameLevel::Full),
        // Game moves the needle sprays onto resampled twigs. Mobile drops
        // the last shoots entirely and attaches each spray to its parent.
        ("fir game", r#"{"species":"Douglas Fir"}"#, GameLevel::Game),
        (
            "fir mobile",
            r#"{"species":"Douglas Fir"}"#,
            GameLevel::Mobile,
        ),
        ("salal", r#"{"species":"Salal"}"#, GameLevel::Full),
        ("salal game", r#"{"species":"Salal"}"#, GameLevel::Game),
        ("salal mobile", r#"{"species":"Salal"}"#, GameLevel::Mobile),
    ] {
        let mut recipe = (*crate::test_library::flora("tg_english_oak_full")).clone();
        // The reference draws leaf cards.
        recipe.flora = import_treegen(input).unwrap().options.without_sprigs();
        recipe.flora.game_level = level;
        let mut encoder = device.create_command_encoder(&Default::default());
        let mesh = generator
            .encode_flora(&device, &mut encoder, &Specimen::of(&recipe), None, false)
            .unwrap();
        queue.submit([encoder.finish()]);
        let mut vertices = mesh.read_vertices(&device, &queue).unwrap();
        let joints = read_joints(&device, &queue, mesh.indirect.as_ref().unwrap()).unwrap();
        for (i, j) in joints
            .iter()
            .enumerate()
            .skip(1)
            .filter(|(_, j)| j.kind != 0)
        {
            assert!((j.parent as usize) < i);
            let parent = joints[j.parent as usize];
            assert!(j.parent == 0 || parent.kind != 0);
            assert!(j.rest_length > 0.);
            let bind = Vec3::from(parent.origin) + Vec3::from(j.local);
            assert!(bind.distance(j.origin.into()) < 1e-5);
            assert!((bind + Vec3::from(j.inverse_translation)).length() < 1e-5);
        }
        for tri in vertices.as_chunks::<3>().0 {
            let first = binding(&tri[0]);
            for v in &tri[1..] {
                let b = binding(v);
                assert_eq!(
                    (b.kind, b.source, b.joint),
                    (first.kind, first.source, first.joint)
                );
            }
        }
        let mut blended = false;
        for v in &vertices {
            let b = binding(v);
            let j = joints[b.joint as usize];
            assert_ne!(j.kind, 0);
            if b.kind == 1 {
                assert_eq!(b.weight, 0.);
            }
            if v.part == 2 {
                assert_eq!(b.weight, 1.);
                assert!((7..=10).contains(&b.kind));
                if name == "fir mobile" {
                    assert_eq!(b.kind, 8);
                    assert_ne!(j.kind, 6);
                }
            } else {
                assert!(matches!(b.kind, 1..=6 | 15));
                blended |= b.weight > 0. && b.weight < 1.;
            }
        }
        if name == "oak" {
            assert!(blended);
        }
        // Workgroup scheduling only determines the order of complete grids.
        vertices.sort_by_key(|v| (v.part, v.instance));
        let first_leaf = vertices.partition_point(|v| v.part == 1);
        let reference = recipe.flora.plan(false).unwrap();
        if name == "ring rounding" {
            // Pinned TreeGen output, with three sides on all 1,512 shoots.
            assert_eq!(first_leaf, 68_770 * 3);
        }
        compare(
            &format!("{name} wood"),
            &vertices[..first_leaf],
            &reference.wood,
        );
        compare(
            &format!("{name} foliage"),
            &vertices[first_leaf..],
            &reference.foliage,
        );
    }
}

#[test]
#[ignore = "requires a GPU"]
fn bending_a_frond_moves_its_leaflets_only() {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = block_on(instance.request_adapter(&Default::default())).unwrap();
    let (d, q) = block_on(adapter.request_device(&Default::default())).unwrap();
    let generator = Generator::new(&d);
    let mut e = d.create_command_encoder(&Default::default());
    let spec = Specimen::of(&*crate::test_library::flora("tg_western_sword_fern"));
    let mut mesh = generator
        .encode_flora(&d, &mut e, &spec, None, false)
        .unwrap();
    let cards = generator
        .encode_flora(&d, &mut e, &spec, None, true)
        .unwrap();
    let bend = Bend::new(&d);
    let unchanged = bend.encode(&d, &mut e, &mesh, 1, [0.; 3]).unwrap();
    let posed = bend
        .encode(&d, &mut e, &mesh, 1, [0., 0., std::f32::consts::FRAC_PI_2])
        .unwrap();
    q.submit([e.finish()]);
    let joints = read_joints(&d, &q, mesh.indirect.as_ref().unwrap()).unwrap();
    assert_eq!(joints[1].kind, 11);
    let pivot = Vec3::from(joints[1].origin);
    let rest = mesh.read_vertices(&d, &q).unwrap();
    mesh.vertices = unchanged;
    assert!(mesh.read_vertices(&d, &q).unwrap() == rest);
    mesh.vertices = posed;
    let after = mesh.read_vertices(&d, &q).unwrap();
    let mut moved = 0;
    let mut stationary = 0;
    for (v, w) in rest.iter().zip(after) {
        let b = binding(v);
        assert_eq!(u32::from(b.joint), v.instance + 1);
        assert_eq!(
            if b.kind == 13 {
                b.source >> 8
            } else {
                b.source
            },
            v.instance
        );
        if b.joint == 1 {
            let delta = Vec3::from(v.position) - pivot;
            let want = pivot + Vec3::new(-delta.y, delta.x, delta.z);
            assert!(want.distance(w.position.into()) < 1e-5);
            if b.kind == 13 && want.distance(v.position.into()) > 0.01 {
                moved += 1;
            }
        } else {
            assert_eq!(v.position, w.position);
            stationary += 1;
        }
    }
    assert!(moved > 0 && stationary > 0);
    for v in cards.read_vertices(&d, &q).unwrap() {
        let b = binding(&v);
        assert_eq!((b.kind, b.joint), (14, 0));
    }
}

/// One branch of a plant: where it starts, the direction it leaves in and its length.
struct Limb {
    base: Vec3,
    direction: Vec3,
    length: f32,
}
impl Limb {
    /// How far apart two branches are, in metres. Directions count over the first 10 cm.
    fn gap(&self, other: &Self) -> f32 {
        self.base
            .distance(other.base)
            .max((self.length - other.length).abs())
            .max(0.1 * self.direction.distance(other.direction))
    }
}

/// Checks the branches of every tree and shrub against those that ProcThreeTree grows.
///
/// Record them first with `flora/tools/skeletons.mjs`, and set `PROCGENA_FLORA_SKELETONS`
/// to their folder, or the test does nothing. `PROCGENA_FLORA_SPECIES` picks the species:
/// parts of names, separated by commas.
#[test]
#[ignore = "requires a GPU and recorded skeletons"]
fn skeletons_match_treegen() {
    let Some(folder) = std::env::var_os("PROCGENA_FLORA_SKELETONS") else {
        return;
    };
    let folder = std::path::PathBuf::from(folder);
    let words = std::env::var("PROCGENA_FLORA_SPECIES").unwrap_or_default();
    let words: Vec<_> = words.split(',').collect();
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = block_on(instance.request_adapter(&Default::default())).unwrap();
    let (device, queue) = block_on(adapter.request_device(&Default::default())).unwrap();
    let generator = Generator::new(&device);

    let mut checked = 0;
    let mut wrong = vec![];
    for name in procgena_flora::species() {
        if !words.iter().any(|word| name.contains(word)) {
            continue;
        }
        let Ok(bytes) = std::fs::read(folder.join(format!("{name}.f32"))) else {
            continue;
        };
        let recorded: Vec<Limb> = bytemuck::pod_collect_to_vec::<u8, f32>(&bytes)
            .as_chunks::<8>()
            .0
            .iter()
            // The trunk is resampled, so its first segment has a different direction.
            .filter(|limb| limb[0] > 0.)
            .map(|&[_, x, y, z, i, j, k, length]| Limb {
                base: Vec3::new(x, y, z),
                direction: Vec3::new(i, j, k),
                length,
            })
            .collect();

        let mut recipe = (*crate::test_library::flora("tg_english_oak_full")).clone();
        let input = serde_json::json!({"species": name, "detail": "balanced"});
        recipe.flora = import_treegen(&input.to_string()).unwrap().options;
        recipe.flora.game_level = GameLevel::Full;
        let mut encoder = device.create_command_encoder(&Default::default());
        let mesh = generator
            .encode_flora(&device, &mut encoder, &Specimen::of(&recipe), None, false)
            .unwrap();
        queue.submit([encoder.finish()]);
        let joints = read_joints(&device, &queue, mesh.indirect.as_ref().unwrap()).unwrap();
        // Surface roots are traced over the ground and have no recorded branch.
        let grown: Vec<_> = joints
            .iter()
            .skip(2)
            .filter(|joint| (1..=6).contains(&joint.kind))
            .map(|joint| (joint.kind == 1, joint))
            .map(|(root, joint)| {
                let limb = Limb {
                    base: joint.origin.into(),
                    direction: joint.tangent.into(),
                    length: joint.rest_length,
                };
                (root, limb)
            })
            .collect();
        let above: Vec<_> = grown.iter().filter(|(root, _)| !root).collect();
        let tolerance = 0.001 + 1e-4 * recipe.flora.recipe.height as f32;
        let all: Vec<_> = grown.iter().map(|(_, limb)| limb).collect();
        let missing = recorded
            .iter()
            .filter(|limb| !all.iter().any(|other| limb.gap(other) < tolerance))
            .count();
        let extra = above
            .iter()
            .filter(|(_, limb)| !recorded.iter().any(|other| limb.gap(other) < tolerance))
            .count();
        checked += 1;
        if missing + extra > 0 {
            wrong.push(format!(
                "{name}: {missing} of {} missing, {extra} of {} extra",
                recorded.len(),
                above.len()
            ));
        }
    }
    assert!(
        wrong.is_empty(),
        "{} of {checked} species differ:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

/// The position, normal and colour of a vertex.
fn painted(v: &Vertex) -> [Vec3; 3] {
    [v.position, v.normal, v.colour].map(Vec3::from)
}

/// Looks for each recorded vertex among the `grown` ones. A vertex is its position, its normal
/// and its colour or another attribute. Returns the shares of the recorded vertices that have
/// no grown one within `tolerance` metres, that have one but with another normal, and with
/// another colour. The first recorded vertex that is off in each of these ways comes with them.
fn mismatch(
    recorded: &[[Vec3; 3]],
    grown: &[[Vec3; 3]],
    tolerance: f32,
) -> ([f32; 3], [Option<[Vec3; 3]>; 3]) {
    // Sort our vertices into cells, so that a vertex is only compared with its neighbours.
    let cell = |p: Vec3| (p / tolerance).floor().as_ivec3();
    let mut cells = std::collections::HashMap::<glam::IVec3, Vec<usize>>::new();
    for (i, v) in grown.iter().enumerate() {
        cells.entry(cell(v[0])).or_default().push(i);
    }

    let mut off = [0; 3];
    let mut first = [None; 3];
    for &[position, normal, colour] in recorded {
        let home = cell(position);
        let near = (0..27)
            .map(|i| home + glam::IVec3::new(i % 3, i / 3 % 3, i / 9) - 1)
            .filter_map(|cell| cells.get(&cell))
            .flatten()
            .map(|&i| grown[i])
            .filter(|v| position.distance(v[0]) < tolerance);
        let errors = near.fold([f32::MAX; 2], |[n, c], v| {
            [n.min(normal.distance(v[1])), c.min(colour.distance(v[2]))]
        });
        let missing = errors[0] == f32::MAX;
        let wrong = [
            missing,
            !missing && errors[0] > 0.05,
            !missing && errors[1] > 0.01,
        ];
        for i in (0..3).filter(|&i| wrong[i]) {
            off[i] += 1;
            first[i].get_or_insert([position, normal, colour]);
        }
    }
    (off.map(|n| n as f32 / recorded.len() as f32), first)
}

/// Checks the plants that are drawn from a plan against those of ProcThreeTree.
///
/// Record them first with `flora/tools/plants.mjs`, and set `PROCGENA_FLORA_PLANTS` to the
/// folder, or the test does nothing. The plants grow with the settings in its `settings.json`.
/// `PROCGENA_FLORA_SPECIES` picks the species: parts of names, separated by commas.
#[test]
#[ignore = "requires a GPU and recorded plants"]
fn plants_match_treegen() {
    let Some(folder) = std::env::var_os("PROCGENA_FLORA_PLANTS") else {
        return;
    };
    let words = std::env::var("PROCGENA_FLORA_SPECIES").unwrap_or_default();
    let words: Vec<_> = words.split(',').collect();
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = block_on(instance.request_adapter(&Default::default())).unwrap();
    let (device, queue) = block_on(adapter.request_device(&Default::default())).unwrap();
    let generator = Generator::new(&device);

    let folder = std::path::PathBuf::from(folder);
    let mut files: Vec<_> = std::fs::read_dir(&folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    files.retain(|file| file.extension().is_some_and(|kind| kind == "f32"));
    files.sort();
    let settings: serde_json::Map<_, _> =
        serde_json::from_slice(&std::fs::read(folder.join("settings.json")).unwrap()).unwrap();
    let mut checked = 0;
    let mut wrong = vec![];
    for file in files {
        let label = file.file_stem().unwrap().to_str().unwrap();
        let (species, variant) = label.rsplit_once('.').unwrap();
        if !words.iter().any(|word| species.contains(word)) {
            continue;
        }
        let values = bytemuck::pod_collect_to_vec::<u8, f32>(&std::fs::read(&file).unwrap());
        let recorded = values[1..].as_chunks::<11>().0;

        let mut recipe = (*crate::test_library::flora("tg_english_oak_full")).clone();
        let mut input = settings.clone();
        input.insert("species".into(), species.into());
        input.insert("variant".into(), variant.into());
        input.insert("detail".into(), "closeup".into());
        let input = serde_json::Value::from(input);
        recipe.flora = import_treegen(&input.to_string()).unwrap().options;
        recipe.flora.game_level = GameLevel::Full;
        let mut encoder = device.create_command_encoder(&Default::default());
        let mesh = generator
            .encode_flora(&device, &mut encoder, &Specimen::of(&recipe), None, false)
            .unwrap();
        queue.submit([encoder.finish()]);
        checked += 1;
        let grown = match mesh.read_vertices(&device, &queue) {
            Ok(grown) => grown,
            Err(error) => {
                wrong.push(format!("{label}: {error}"));
                continue;
            }
        };
        let tolerance = 1e-5 + 1e-4 * recipe.flora.recipe.height as f32;

        // Compare the vertices once with their colours and once with their texture places.
        let vector = |v: &[f32; 11], i: usize| Vec3::new(v[i], v[i + 1], v[i + 2]);
        let theirs: Vec<_> = recorded
            .iter()
            .map(|v| [0, 3, 6].map(|i| vector(v, i)))
            .collect();
        let ours: Vec<_> = grown.iter().map(painted).collect();
        let (share, first) = mismatch(&theirs, &ours, tolerance);
        let theirs: Vec<_> = recorded
            .iter()
            .map(|v| [vector(v, 0), vector(v, 3), Vec3::new(v[9], v[10], 0.)])
            .collect();
        let ours: Vec<_> = grown
            .iter()
            .map(|v| {
                [
                    v.position.into(),
                    v.normal.into(),
                    Vec2::from(v.uv).extend(0.),
                ]
            })
            .collect();
        let (place, _) = mismatch(&theirs, &ours, tolerance);

        let triangles = [values[0] as usize, grown.len() / 3];
        let share = [share[0], share[1], share[2], place[2]];
        let report = format!(
            "{label}: {triangles:?} triangles, off: position {:.2}% normal {:.2}% colour {:.2}% \
             texture {:.2}%, first {first:?}",
            100. * share[0],
            100. * share[1],
            100. * share[2],
            100. * share[3],
        );
        eprintln!("{report}");
        if share.iter().any(|&share| share > 0.005) || triangles[0] != triangles[1] {
            wrong.push(report);
        }
    }
    assert!(
        wrong.is_empty(),
        "{} of {checked} plants differ:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

/// Checks the foliage textures of some plants against those of ProcThreeTree.
///
/// Record them first with `flora/tools/maps.mjs`, and set `PROCGENA_FLORA_MAPS` to the folder,
/// or the test does nothing. At most 0.5% of the pixels of each picture may differ by more
/// than 4 of 255 steps.
#[test]
#[ignore = "requires a GPU and recorded textures"]
fn maps_match_treegen() {
    let Some(folder) = std::env::var_os("PROCGENA_FLORA_MAPS") else {
        return;
    };
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = block_on(instance.request_adapter(&Default::default())).unwrap();
    let (device, queue) = block_on(adapter.request_device(&Default::default())).unwrap();
    let painter = crate::flora_maps::Painter::default();

    let folder = std::path::PathBuf::from(folder);
    let mut files: Vec<_> = std::fs::read_dir(&folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    files.retain(|file| file.extension().is_some_and(|kind| kind == "rgba"));
    files.sort();
    let settings: serde_json::Map<_, _> =
        serde_json::from_slice(&std::fs::read(folder.join("settings.json")).unwrap()).unwrap();
    let mut wrong = vec![];
    for file in &files {
        let species = file.file_stem().unwrap().to_str().unwrap();
        let mut input = settings.clone();
        input.insert("species".into(), species.into());
        input.insert("detail".into(), "closeup".into());
        let input = serde_json::Value::from(input);
        let options = import_treegen(&input.to_string()).unwrap().options;
        let maps = painter
            .readback(&device, &queue, &options, None, true)
            .unwrap();

        let recorded = std::fs::read(file).unwrap();
        let theirs = recorded.chunks_exact(recorded.len() / 3);
        let ours = [&maps.albedo, &maps.normal, &maps.orm];
        let mut report = format!("{species}, {} pixels wide:", maps.size);
        let mut differs = false;
        for ((name, ours), theirs) in ["colour", "normal", "surface"]
            .into_iter()
            .zip(ours)
            .zip(theirs)
        {
            assert_eq!(ours.len(), theirs.len(), "{species} has another size");
            let pixels = ours
                .as_chunks::<4>()
                .0
                .iter()
                .zip(theirs.as_chunks::<4>().0);
            let off = pixels
                .map(|(a, b)| (0..4).map(|i| a[i].abs_diff(b[i])).max().unwrap())
                .collect::<Vec<_>>();
            let share = off.iter().filter(|&&off| off > 4).count() as f32 / off.len() as f32;
            let worst = off.iter().enumerate().max_by_key(|(_, off)| **off).unwrap();
            report += &format!(" {name} {:.2}% off, most {worst:?};", 100. * share);
            differs |= share > 0.005;
        }
        eprintln!("{report}");
        if differs {
            wrong.push(report);
        }
    }
    assert!(
        wrong.is_empty(),
        "{} of {} textures differ:\n{}",
        wrong.len(),
        files.len(),
        wrong.join("\n")
    );
}

/// Checks where trees carry their heads of flowers and fruit, and how large and bright those
/// are, against ProcThreeTree.
///
/// Record them first with `flora/tools/blooms.mjs`, and set `PROCGENA_FLORA_BLOOMS` to the
/// folder, or the test does nothing. `PROCGENA_FLORA_SPECIES` picks the species: parts of
/// names, separated by commas.
#[test]
#[ignore = "requires a GPU and recorded flowers"]
fn blooms_match_treegen() {
    let Some(folder) = std::env::var_os("PROCGENA_FLORA_BLOOMS") else {
        return;
    };
    let words = std::env::var("PROCGENA_FLORA_SPECIES").unwrap_or_default();
    let words: Vec<_> = words.split(',').collect();
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = block_on(instance.request_adapter(&Default::default())).unwrap();
    let limits = adapter.limits();
    let descriptor = wgpu::DeviceDescriptor {
        required_limits: limits,
        ..Default::default()
    };
    let (device, queue) = block_on(adapter.request_device(&descriptor)).unwrap();
    let generator = Generator::new(&device);

    let mut wrong = vec![];
    let mut checked = 0;
    for name in procgena_flora::species() {
        let file = std::path::Path::new(&folder).join(format!("{name}.f32"));
        let Ok(bytes) = std::fs::read(file) else {
            continue;
        };
        if !words.iter().any(|word| name.contains(word)) {
            continue;
        }
        // Each head is its foot, its direction, its length and its brightness.
        let recorded: Vec<[f32; 8]> = bytemuck::pod_collect_to_vec::<u8, f32>(&bytes)
            .as_chunks::<8>()
            .0
            .to_vec();

        let mut recipe = (*crate::test_library::flora("tg_english_oak_full")).clone();
        let input = serde_json::json!({"species": name, "detail": "sprigs"});
        recipe.flora = import_treegen(&input.to_string()).unwrap().options;
        recipe.flora.game_level = GameLevel::Full;
        let mut encoder = device.create_command_encoder(&Default::default());
        checked += 1;
        let specimen = Specimen::of(&recipe);
        let mesh = match generator.encode_flora(&device, &mut encoder, &specimen, None, false) {
            Ok(mesh) => mesh,
            Err(error) => {
                wrong.push(format!("{name}: {error}"));
                continue;
            }
        };
        queue.submit([encoder.finish()]);
        let (_, sprigs) = mesh.read_parts(&device, &queue).unwrap();
        // Clusters of large fruit have higher numbers.
        let is_head = |place: &&Placement| (1 << 23..3 << 22).contains(&place.source);
        let mut heads: Vec<_> = sprigs
            .iter()
            .flat_map(|sprig| &sprig.placements)
            .filter(is_head)
            .collect();
        heads.sort_by_key(|place| place.source);

        // The twig drawn for each leafy shoot, and the branch that it stands in for. Conifers
        // and trees with separate leaves have fewer models, and draw every branch itself.
        let branches = mesh.sprigs.as_ref().unwrap().branches.as_ref().unwrap();
        let branches = read_branches(&device, &queue, branches);
        let models = sprigs.get(..super::flora::SHOOT_KINDS as usize);
        let twigs: HashMap<u32, (Vec<Vec3>, &Placement)> = models
            .unwrap_or_default()
            .iter()
            .filter(|sprig| !sprig.placements.is_empty())
            .flat_map(|sprig| {
                let middle = middle_of_twig(sprig);
                let places = sprig.placements.iter();
                places.map(move |place| (place.shoot, (middle.clone(), place)))
            })
            .collect();
        let shoots: Vec<u32> = heads.iter().map(|head| head.shoot).collect();
        let settings = procgena_flora::growth_settings(&recipe.flora.recipe);
        let unit = (settings.height * settings.leaf_size * 0.1) as f32;
        let mut grown: Vec<[f32; 8]> = heads
            .into_iter()
            .map(|place| {
                let way = glam::Quat::from_array(place.rotation) * Vec3::X;
                let [x, y, z] = place.position;
                // Shade from the leaves has already darkened each head.
                let light = place.tint[0] / place.shade;
                [x, y, z, way.x, way.y, way.z, unit * place.scale, light]
            })
            .collect();

        // Pale heads are darker than the reference's, all by the same amount.
        let dimmer = match (recorded.first(), grown.first()) {
            (Some(a), Some(b)) => (b[7] / a[7]).min(1.),
            _ => 1.,
        };

        // Both grow their heads in the same order.
        grown.resize(recorded.len().max(grown.len()), [f32::MAX; 8]);
        let tolerance = 0.001 + 1e-4 * recipe.flora.recipe.height as f32;
        let moved = |i: usize, there: Vec3, here: Vec3| {
            let shoot = shoots.get(i).copied().unwrap_or_default();
            let Some((middle, twig)) = twigs.get(&shoot) else {
                return there.distance(here) > tolerance;
            };
            // The reference's head grows from the branch. Ours grows from the drawn twig,
            // equally far along.
            let turn = glam::Quat::from_array(twig.rotation).inverse();
            let on_twig = turn * (here - Vec3::from(twig.position)) / twig.scale;
            let (gap, drawn) = nearest(middle, on_twig);
            let (miss, along) = nearest(&branches[shoot as usize], there);
            miss > tolerance || gap > tolerance || (drawn - along).abs() > 0.03
        };
        let off: Vec<_> = recorded
            .iter()
            .zip(&grown)
            .enumerate()
            .filter(|(i, (a, b))| {
                let [foot, way] =
                    [0, 3].map(|i| [a, b].map(|head| Vec3::from_slice(&head[i..i + 3])));
                moved(*i, foot[0], foot[1])
                    || way[0].distance(way[1]) > 0.02
                    || (a[6] - b[6]).abs() > 0.01 * a[6]
                    || (dimmer * a[7] - b[7]).abs() > 0.01 * a[7]
            })
            .collect();
        if !off.is_empty() || grown.len() != recorded.len() {
            wrong.push(format!(
                "{name}: {} of {} off, {} grown, first {:?}",
                off.len(),
                recorded.len(),
                grown.len(),
                off.first(),
            ));
        }
    }
    assert!(
        wrong.is_empty(),
        "{} of {checked} species differ:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

/// Checks the painted wood of cut stems against that of ProcThreeTree.
///
/// Record it first with `flora/tools/cuts.mjs`, and set `PROCGENA_FLORA_CUTS` to the folder,
/// or the test does nothing.
#[test]
#[ignore = "requires a GPU and recorded maps"]
fn cut_ends_match_treegen() {
    let Some(folder) = std::env::var_os("PROCGENA_FLORA_CUTS") else {
        return;
    };
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = block_on(instance.request_adapter(&Default::default())).unwrap();
    let (device, queue) = block_on(adapter.request_device(&Default::default())).unwrap();
    let painter = super::flora_maps::Painter::default();

    let mut checked = 0;
    let mut wrong = vec![];
    for entry in std::fs::read_dir(folder).unwrap() {
        // Paint the same plant.
        let path = entry.unwrap().path();
        let stem = path.file_stem().unwrap().to_str().unwrap();
        let (species, habit) = stem.rsplit_once('.').unwrap();
        let input = serde_json::json!({
            "species": species, "habit": habit, "cutHeight": 1, "cutWeathering": 0.4,
        });
        let options = import_treegen(&input.to_string()).unwrap().options;
        let maps = painter.readback_cut_ends(&device, &queue, &options);
        let maps = maps.unwrap().unwrap();

        // Compare all bytes of each map.
        let recorded = std::fs::read(&path).unwrap();
        let size = maps.albedo.len();
        assert_eq!(recorded.len(), 3 * size, "{stem}: size {}", maps.size);
        let painted = [&maps.albedo, &maps.normal, &maps.orm];
        let far = std::array::from_fn::<_, 3, _>(|map| {
            let theirs = &recorded[map * size..(map + 1) * size];
            let off = painted[map].iter().zip(theirs);
            off.filter(|(a, b)| a.abs_diff(**b) > 6).count() as f32 / size as f32
        });
        eprintln!("{stem}: share of bytes that are off {far:?}");
        if far.iter().any(|&share| share > 0.005) {
            wrong.push(stem.to_owned());
        }
        checked += 1;
    }
    assert!(checked > 0 && wrong.is_empty(), "{checked}: {wrong:?}");
}

// The points along each branch of a tree, from its foot to its tip.
fn read_branches(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    axes: &wgpu::Buffer,
) -> Vec<Vec<Vec3>> {
    // Copy the buffer to where the CPU can read it.
    let staging = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Branches"),
        size: axes.size(),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_buffer_to_buffer(axes, 0, &staging, 0, axes.size());
    queue.submit([encoder.finish()]);
    staging.map_async(wgpu::MapMode::Read, .., |result| result.unwrap());
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    let bytes = staging.get_mapped_range(..).unwrap();

    // `Axis` in flora_common.wesl: 145 points, then its parent, `t`, radius and segments.
    bytemuck::cast_slice::<u8, [f32; 4]>(&bytes)
        .as_chunks::<{ super::flora::AXIS_BYTES as usize / 16 }>()
        .0
        .iter()
        .map(|axis| {
            let segments = axis[145][3].to_bits() as usize;
            let points = axis[..=segments.min(144)].iter();
            points.map(|&[x, y, z, _]| Vec3::new(x, y, z)).collect()
        })
        .collect()
}

// The middle of the twig of a leafy shoot, from its foot to its tip.
fn middle_of_twig(sprig: &PlacedSprig) -> Vec<Vec3> {
    // `grow_twig` in flora_sprigs.wesl: rings of three sides, each with two triangles.
    let rings = sprig.vertices[..4 * 3 * 6].as_chunks::<{ 3 * 6 }>().0;
    let mean = |ring: &[Vertex; 18], corners: &[usize]| {
        let sides = ring.as_chunks::<6>().0.iter();
        let corners = sides.flat_map(|side| corners.iter().map(|&i| side[i].position));
        corners.clone().map(Vec3::from).sum::<Vec3>() / corners.count() as f32
    };
    let feet = rings.iter().map(|ring| mean(ring, &[0]));
    feet.chain(rings.last().map(|ring| mean(ring, &[4, 5])))
        .collect()
}

// The distance from `at` to `path`, and how far along the path the nearest point is, from 0
// to 1.
fn nearest(path: &[Vec3], at: Vec3) -> (f32, f32) {
    let steps = path.windows(2).enumerate().map(|(i, ends)| {
        let [a, b] = [ends[0], ends[1]];
        let share = ((at - a).dot(b - a) / (b - a).length_squared()).clamp(0., 1.);
        let along = (i as f32 + share) / (path.len() - 1) as f32;
        (at.distance(a.lerp(b, share)), along)
    });
    steps.min_by(|a, b| a.0.total_cmp(&b.0)).unwrap()
}

/// Checks the surface of the wood of some trees and shrubs, without leaves, against that of
/// ProcThreeTree.
///
/// Record it first with `flora/tools/wood.mjs`, and set `PROCGENA_FLORA_WOOD` to the folder,
/// or the test does nothing. The plants grow with the settings in its `settings.json`.
#[test]
#[ignore = "requires a GPU and recorded wood"]
fn wood_matches_treegen() {
    let Some(folder) = std::env::var_os("PROCGENA_FLORA_WOOD") else {
        return;
    };
    let settings = std::path::Path::new(&folder).join("settings.json");
    let settings: serde_json::Map<String, serde_json::Value> =
        serde_json::from_slice(&std::fs::read(settings).unwrap()).unwrap();
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = block_on(instance.request_adapter(&Default::default())).unwrap();
    let (device, queue) = block_on(adapter.request_device(&Default::default())).unwrap();
    let generator = Generator::new(&device);

    let mut wrong = vec![];
    for name in procgena_flora::species() {
        let file = std::path::Path::new(&folder).join(format!("{name}.f32"));
        let Ok(bytes) = std::fs::read(file) else {
            continue;
        };
        let recorded: Vec<[Vec3; 3]> = bytemuck::pod_collect_to_vec::<u8, f32>(&bytes)
            .as_chunks::<9>()
            .0
            .iter()
            .map(|v| [0, 3, 6].map(|i| Vec3::from_slice(&v[i..i + 3])))
            .collect();

        let mut recipe = (*crate::test_library::flora("tg_english_oak_full")).clone();
        let mut input = serde_json::json!({"species": name, "detail": "balanced", "density": 0});
        for (setting, value) in &settings {
            input[setting] = value.clone();
        }
        recipe.flora = import_treegen(&input.to_string()).unwrap().options;
        recipe.flora.game_level = GameLevel::Full;
        let mut encoder = device.create_command_encoder(&Default::default());
        let mesh = generator
            .encode_flora(&device, &mut encoder, &Specimen::of(&recipe), None, false)
            .unwrap();
        queue.submit([encoder.finish()]);
        let grown = mesh.read_vertices(&device, &queue).unwrap();
        let grown: Vec<_> = grown.iter().filter(|v| v.part == 1).map(painted).collect();

        let tolerance = 0.001 + 1e-4 * recipe.flora.recipe.height as f32;
        let (share, first) = mismatch(&recorded, &grown, tolerance);
        eprintln!(
            "{name}: {} vertices, off: position {:.2}% normal {:.2}% colour {:.2}%, first {first:?}",
            recorded.len(),
            100. * share[0],
            100. * share[1],
            100. * share[2],
        );
        if share.iter().any(|&share| share > 0.005) {
            wrong.push(name);
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}
