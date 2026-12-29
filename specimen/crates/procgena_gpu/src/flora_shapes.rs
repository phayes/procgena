//! Compares plants grown on the GPU with those that ProcThreeTree grows.
use super::{
    Generator, Specimen, Vertex,
    flora_rig::{Joint, binding, read_joints},
    tests::device,
};
use glam::{Vec2, Vec3};
use procgena_flora::{GameLevel, import_treegen};
use serde_json::{Value, json};

/// The position, normal, place in the texture and colour of a vertex.
type Corner = [f32; 11];

fn corner(v: &Vertex) -> Corner {
    let mut values = [0.; 11];
    let parts = [&v.position[..], &v.normal, &v.uv, &v.colour];
    for (value, from) in values.iter_mut().zip(parts.into_iter().flatten()) {
        *value = *from;
    }
    values
}

/// How far apart two corners are in position, normal, place in the texture and colour.
fn gaps(a: &Corner, b: &Corner) -> [f32; 4] {
    let vector = |v: &Corner, i: usize| Vec3::from_slice(&v[i..i + 3]);
    let place = |v: &Corner| Vec2::new(v[6], v[7]);
    [
        vector(a, 0).distance(vector(b, 0)),
        vector(a, 3).distance(vector(b, 3)),
        place(a).distance(place(b)),
        vector(a, 8).distance(vector(b, 8)),
    ]
}

/// The largest gaps allowed: 0.1 mm, and the same small steps for the others. ProcThreeTree
/// works with 64-bit numbers and the GPU with 32-bit ones.
const LIMITS: [f32; 4] = [1e-4, 1e-3, 1e-4, 5e-4];

/// Compares the wood or the foliage of a plant with the same surface in `reference.json`, and
/// lists what differs.
fn differences(label: &str, grown: &[Corner], recorded: &Value) -> Vec<String> {
    let mut wrong = vec![];
    let triangles = recorded["triangles"].as_u64().unwrap() as usize;
    if grown.len() != triangles * 3 {
        let count = grown.len() / 3;
        wrong.push(format!("{label}: {count} triangles, not {triangles}"));
    }
    if grown.is_empty() || triangles == 0 {
        return wrong;
    }

    // The averages show a change anywhere on the plant.
    let mean: Corner = std::array::from_fn(|i| {
        let sum: f64 = grown.iter().map(|v| f64::from(v[i])).sum();
        (sum / grown.len() as f64) as f32
    });
    let expected: Corner = serde_json::from_value(recorded["mean"].clone()).unwrap();
    let mean = gaps(&mean, &expected);
    if (0..4).any(|i| mean[i] > LIMITS[i]) {
        wrong.push(format!("{label}: averages off by {mean:?}"));
    }

    // Each recorded corner must be among ours, whatever the order of the triangles.
    let corners: Vec<Corner> = serde_json::from_value(recorded["corners"].clone()).unwrap();
    let mut tint = 0.;
    let mut missing = vec![];
    for expected in &corners {
        let near = grown.iter().map(|v| gaps(v, expected));
        let same = near.filter(|gap| (0..3).all(|i| gap[i] < LIMITS[i]));
        match same.map(|gap| gap[3]).min_by(f32::total_cmp) {
            Some(gap) => tint += gap / corners.len() as f32,
            None => missing.push(expected),
        }
    }
    if let Some(first) = missing.first() {
        let count = missing.len();
        wrong.push(format!(
            "{label}: {count} of {} corners missing, first {first:?}",
            corners.len()
        ));
    }
    // The shading of a crown is read from a coarse grid, so a corner on the border of two
    // cells can take the colour of either. Only the average has a limit.
    if tint > LIMITS[3] {
        wrong.push(format!("{label}: colours off by {tint} on average"));
    }
    eprintln!("{label}: averages off by {mean:?}, colours by {tint}");
    wrong
}

/// Checks that every vertex of a tree or shrub follows a valid joint. Returns whether some wood
/// follows two joints.
fn check_joints(name: &str, vertices: &[Vertex], joints: &[Joint]) -> bool {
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
    for v in vertices {
        let b = binding(v);
        let j = joints[b.joint as usize];
        assert_ne!(j.kind, 0);
        if b.kind == 1 {
            assert_eq!(b.weight, 0.);
        }
        if v.part == 2 {
            assert_eq!(b.weight, 1.);
            assert!((7..=10).contains(&b.kind));
            if name == "pine mobile" {
                assert_eq!(b.kind, 8);
                assert_ne!(j.kind, 6);
            }
        } else {
            assert!(matches!(b.kind, 1..=6 | 15));
            blended |= b.weight > 0. && b.weight < 1.;
        }
    }
    blended
}

fn reference() -> Value {
    serde_json::from_str(include_str!(
        "../../../../flora/crates/procgena_flora/data/reference.json"
    ))
    .unwrap()
}

/// Checks some plants, at every distance level, against those recorded in `reference.json` by
/// `flora/tools/reference.mjs`. Their leaves are cards.
#[test]
#[ignore = "requires a GPU"]
fn plants_match_the_recorded_shapes() {
    let (device, queue) = device();
    let generator = Generator::new(&device);

    let mut wrong = vec![];
    for shape in reference()["shapes"].as_array().unwrap() {
        let name = shape["name"].as_str().unwrap();
        let options = import_treegen(&shape["input"].to_string()).unwrap().options;
        let mut recipe = (*crate::test_library::flora("tg_english_oak_full")).clone();
        recipe.flora = options.without_sprigs();
        recipe.flora.game_level = match shape["level"].as_str().unwrap() {
            "game" => GameLevel::Game,
            "mobile" => GameLevel::Mobile,
            _ => GameLevel::Full,
        };
        let mut encoder = device.create_command_encoder(&Default::default());
        let mesh = generator
            .encode_flora(&device, &mut encoder, &Specimen::of(&recipe), None, false)
            .unwrap();
        queue.submit([encoder.finish()]);
        let vertices = mesh.read_vertices(&device, &queue).unwrap();
        if recipe.flora.recipe.planes.is_empty() {
            let joints = read_joints(&device, &queue, mesh.indirect.as_ref().unwrap()).unwrap();
            let blended = check_joints(name, &vertices, &joints);
            assert!(blended || name != "oak");
        }

        for (part, surface) in [(1, "wood"), (2, "foliage")] {
            let grown = vertices.iter().filter(|v| v.part == part);
            let grown: Vec<_> = grown.map(corner).collect();
            wrong.extend(differences(
                &format!("{name} {surface}"),
                &grown,
                &shape[surface],
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Imports a project saved by an old release of ProcThreeTree, without its shader, and checks
/// the size of its tree.
#[test]
#[ignore = "requires a GPU"]
fn an_old_project_grows_the_same_tree() {
    let (device, queue) = device();
    let woodland = &reference()["woodland"];
    let input = woodland["recipe"].to_string();
    assert!(
        import_treegen(&input)
            .unwrap_err()
            .contains("recipe.shader")
    );
    let base = procgena_flora::import_treegen_base(&input).unwrap();
    assert!(base.omitted_shader && base.diagnostics.iter().any(|d| d.contains("shader")));
    assert_eq!(base.options.recipe.height_mode, woodland["heightMode"]);

    let mut recipe = (*crate::test_library::flora("tg_english_oak_full")).clone();
    recipe.flora = base.options;
    recipe.flora.game_level = GameLevel::Full;
    let mut encoder = device.create_command_encoder(&Default::default());
    let mesh = Generator::new(&device)
        .encode_flora(&device, &mut encoder, &Specimen::of(&recipe), None, false)
        .unwrap();
    queue.submit([encoder.finish()]);
    assert_eq!(
        mesh.read_vertices(&device, &queue).unwrap().len() / 3,
        woodland["triangles"].as_u64().unwrap() as usize
    );
}

/// Checks how many crossed cards a fern keeps at the two lower levels.
#[test]
#[ignore = "requires a GPU"]
fn fern_cards_survive_reduction() {
    let (device, queue) = device();
    let generator = Generator::new(&device);
    for (planes, density, high, low) in [
        ("flat", 1, 1, 1),
        ("cross", 1, 2, 2),
        ("star", 1, 3, 2),
        ("hash", 1, 4, 2),
        ("star", 0, 0, 0),
    ] {
        let input = json!({"species":"Western Sword Fern","detail":"balanced","planes":planes,"density":density,"resolution":512.0});
        let mut recipe = (*crate::test_library::flora("tg_english_oak_full")).clone();
        recipe.flora = import_treegen(&input.to_string()).unwrap().options;
        recipe.flora.game_level = GameLevel::Game;
        for (lower, count) in [(false, high), (true, low)] {
            let mut encoder = device.create_command_encoder(&Default::default());
            let mesh = generator
                .encode_flora(&device, &mut encoder, &Specimen::of(&recipe), None, lower)
                .unwrap();
            queue.submit([encoder.finish()]);
            // Reading back a plant without any vertices is an error.
            let vertices = mesh.read_vertices(&device, &queue);
            assert_eq!(vertices.is_err(), count == 0, "{planes} {density}");
            if let Ok(vertices) = vertices {
                assert_eq!(vertices.len(), count * 6, "{planes} lower={lower}");
            }
        }
    }
}
