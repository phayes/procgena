use super::*;
use crate::{Generator, asset_library};
use glam::Vec3;
use procgena_fruit::{ProduceCondition, ProduceForm};
use serde_json::Value;
use std::collections::HashMap;
use wgpu::naga;

/// Every shader is valid WGSL that needs no optional features.
#[test]
fn shaders_validate() {
    for source in SHADERS {
        let module = naga::front::wgsl::parse_str(source)
            .unwrap_or_else(|e| panic!("{}", e.emit_to_string(source)));
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::empty(),
        )
        .validate(&module)
        .unwrap_or_else(|e| panic!("{}", e.emit_to_string(source)));
    }
}

struct Bench {
    device: wgpu::Device,
    queue: wgpu::Queue,
    generator: Generator,
    pieces: Vec<(String, ProduceOptions)>,
}
impl Bench {
    /// Every built-in piece, with a GPU to build it on.
    fn new() -> Self {
        use futures_lite::future::block_on;
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = block_on(instance.request_adapter(&Default::default())).unwrap();
        let (device, queue) = block_on(adapter.request_device(&Default::default())).unwrap();
        let library = asset_library();
        let pieces: Vec<_> = library
            .entries("produce")
            .into_iter()
            .map(|entry| {
                let recipe = library.resolve::<ProduceRecipe>(&entry.key).unwrap();
                (entry.key.clone(), recipe.produce.clone())
            })
            .collect();
        assert_eq!(pieces.len(), 40);
        Self {
            generator: Generator::new(&device),
            device,
            queue,
            pieces,
        }
    }

    fn grow(&self, options: &ProduceOptions) -> Vec<Vertex> {
        let spec = Specimen {
            kind: "produce",
            value: std::sync::Arc::new(procgena_core::recipe::to_value(options)),
        };
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let mesh = self
            .generator
            .encode(&self.device, &mut encoder, &spec)
            .unwrap();
        self.queue.submit([encoder.finish()]);
        mesh.read_vertices(&self.device, &self.queue).unwrap()
    }
}

const CUTS: [(CutKind, &str); 5] = [
    (CutKind::Whole, "whole"),
    (CutKind::Half, "half"),
    (CutKind::Across, "across"),
    (CutKind::Wedge, "wedge"),
    (CutKind::Slice, "slice"),
];
const LEVELS: [ProduceDetail; 4] = [
    ProduceDetail::Closeup,
    ProduceDetail::Full,
    ProduceDetail::Game,
    ProduceDetail::Mobile,
];

/// Joins the vertices that share a place, then counts the edges that triangles walk in one
/// direction only.
fn open_edges(mesh: &[Vertex]) -> usize {
    let mut places: HashMap<[i64; 3], usize> = HashMap::new();
    let mut ids = Vec::with_capacity(mesh.len());
    for (i, vertex) in mesh.iter().enumerate() {
        // Overlapping cells find points on both sides of a cell's border.
        let near: Vec<[i64; 3]> = (0..8)
            .map(|shift| {
                std::array::from_fn(|axis| {
                    let half = if shift >> axis & 1 == 1 { 0.5 } else { -0.5 };
                    (f64::from(vertex.position[axis]) / 2e-6 + half).floor() as i64
                })
            })
            .collect();
        let id = near
            .iter()
            .find_map(|cell| places.get(cell).copied())
            .unwrap_or(i);
        for cell in near {
            places.entry(cell).or_insert(id);
        }
        ids.push(id);
    }

    let mut edges: HashMap<(usize, usize), i32> = HashMap::new();
    for &[a, b, c] in ids.as_chunks::<3>().0 {
        if a == b || b == c || c == a {
            continue;
        }
        for (from, to) in [(a, b), (b, c), (c, a)] {
            let way = if from < to { 1 } else { -1 };
            *edges.entry((from.min(to), from.max(to))).or_default() += way;
        }
    }
    edges.values().filter(|n| **n != 0).count()
}

/// In cubic centimetres.
fn volume(mesh: &[Vertex]) -> f64 {
    mesh.as_chunks::<3>()
        .0
        .iter()
        .map(|t| {
            let [a, b, c] = [0, 1, 2].map(|i| Vec3::from(t[i].position).as_dvec3());
            a.dot(b.cross(c)) / 6.0 * 1e6
        })
        .sum()
}

fn height(mesh: &[Vertex]) -> [f32; 2] {
    let y = mesh.iter().map(|v| v.position[1]);
    [
        y.clone().fold(f32::INFINITY, f32::min),
        y.fold(f32::NEG_INFINITY, f32::max),
    ]
}

/// Checks what holds for every piece at every setting: one closed surface that faces outwards,
/// stands on the ground and has usable normals.
fn check(mesh: &[Vertex], label: &str) {
    assert_eq!(open_edges(mesh), 0, "{label} is open");
    assert!(volume(mesh) > 0.0, "{label} faces inwards");
    for v in mesh {
        assert!(
            v.position.iter().chain(&v.colour).all(|x| x.is_finite()),
            "{label}"
        );
        let n = Vec3::from(v.normal).length();
        assert!((n - 1.0).abs() < 0.01, "{label} has a normal of length {n}");
        assert!(
            v.uv.iter().all(|x| (0.0..=1.0).contains(x)),
            "{label} {:?}",
            v.uv
        );
        assert!((1..=3).contains(&v.part), "{label}");
    }
}

#[test]
#[ignore = "requires a GPU"]
fn every_piece_is_closed_at_each_level_and_cut() {
    let bench = Bench::new();
    for (key, piece) in &bench.pieces {
        for (kind, cut) in CUTS {
            if kind != CutKind::Whole && !piece.form.can_be_cut() {
                continue;
            }
            let mut counts = vec![];
            let mut full = [0.0; 2];
            for game_level in LEVELS {
                let mut options = piece.clone();
                options.cut.kind = kind;
                options.game_level = game_level;
                let label = format!("{key} {cut} {game_level:?}");
                let mesh = bench.grow(&options);
                check(&mesh, &label);

                // A whole piece is as high as its recipe says, and coarser levels keep to it.
                let coarse = matches!(game_level, ProduceDetail::Game | ProduceDetail::Mobile);
                let own = height(&mesh);
                assert!(
                    own[0].abs() < if coarse { 0.1 * own[1] } else { 1e-6 },
                    "{label} {own:?}"
                );
                if game_level == ProduceDetail::Full {
                    full = own;
                }
                if kind == CutKind::Whole && !coarse {
                    let parts = mesh.chunk_by(|a, b| a.instance == b.instance);
                    for part in parts.filter(|part| part[0].part == 2) {
                        assert!(volume(part) > 0.0, "{label} has a part inside out");
                    }
                    assert!((own[1] - piece.height).abs() < 1e-5, "{label} {own:?}");
                }
                if coarse {
                    assert!(
                        own[1] <= full[1] + 1e-6 && own[1] > full[1] * 0.85,
                        "{label}"
                    );
                }
                counts.push(mesh.len() / 3);
            }
            let [closeup, full, game, mobile] = counts[..] else {
                unreachable!()
            };
            assert!(
                closeup >= full && full > game && game > mobile,
                "{key} {cut} {counts:?}"
            );
        }
    }
}

/// Triangles and volume agree with ProcThreeTree's, as `fruit/tools/produce_reference.mjs`
/// measured them.
#[test]
#[ignore = "requires a GPU"]
fn pieces_match_the_reference() {
    let bench = Bench::new();
    let reference: Value = serde_json::from_str(include_str!("reference.json")).unwrap();
    for (key, piece) in &bench.pieces {
        for (kind, cut) in CUTS {
            let Some(row) = reference[key].get(cut) else {
                assert!(!piece.form.can_be_cut(), "{key} has no {cut}");
                continue;
            };
            let mut options = piece.clone();
            options.cut.kind = kind;
            let mesh = bench.grow(&options);
            let want = row[1].as_f64().unwrap();
            let gain = volume(&mesh) / want - 1.0;

            // Which way a round piece settles hangs on the last digits, and a cut one may keep
            // more of the leaves that the knife only just meets.
            let near = match (piece.form, kind) {
                (_, CutKind::Whole) => 0.015,
                (ProduceForm::Cabbage, CutKind::Slice) => 0.07,
                _ => 0.03,
            };
            assert!(gain.abs() < near, "{key} {cut} differs by {gain}");
            if kind == CutKind::Whole {
                assert_eq!(mesh.len() as u64 / 3, row[0].as_u64().unwrap(), "{key}");
            }
        }
    }
}

#[test]
#[ignore = "requires a GPU"]
fn every_setting_keeps_a_piece_closed() {
    type Setting = (&'static str, fn(&mut ProduceOptions, f32), [f32; 2]);
    let settings: [Setting; 12] = [
        ("length", |o, x| o.shape.length = x, [0.5, 1.8]),
        ("girth", |o, x| o.shape.girth = x, [0.5, 1.7]),
        ("taper", |o, x| o.shape.taper = x, [-1.0, 1.0]),
        ("shoulder", |o, x| o.shape.shoulder = x, [-1.0, 1.0]),
        ("bend", |o, x| o.shape.bend = x, [-1.0, 1.0]),
        ("bumps", |o, x| o.shape.bumps = x, [0.0, 3.0]),
        ("stem", |o, x| o.shape.stem = x, [0.0, 2.5]),
        ("hairs", |o, x| o.shape.hairs = x, [0.0, 3.0]),
        ("tail", |o, x| o.shape.tail = x, [0.0, 2.5]),
        ("ageing", |o, x| o.ageing = x, [0.0, 1.0]),
        ("variation", |o, x| o.variation = x, [0.0, 1.0]),
        ("height", |o, x| o.height = x, [0.03, 0.3]),
    ];
    let bench = Bench::new();
    for (key, piece) in &bench.pieces {
        for (name, set, ends) in settings {
            for end in ends {
                let mut options = piece.clone();
                set(&mut options, end);
                options.validate().unwrap();
                let mesh = bench.grow(&options);
                check(&mesh, &format!("{key} {name} {end}"));
                assert!(height(&mesh)[0].abs() < 1e-6, "{key} {name} {end} floats");
            }
        }

        // The knife at both ends of its ranges.
        for at in [0.2, 0.8] {
            for size in [0.05, 0.5] {
                for (kind, cut) in CUTS {
                    if !piece.form.can_be_cut() || kind == CutKind::Whole {
                        continue;
                    }
                    let mut options = piece.clone();
                    options.cut = ProduceCut { kind, at, size };
                    check(&bench.grow(&options), &format!("{key} {cut} {at} {size}"));
                }
            }
        }
    }
}

#[test]
#[ignore = "requires a GPU"]
fn a_seed_repeats_a_piece_and_another_changes_it() {
    let bench = Bench::new();
    for (key, piece) in &bench.pieces {
        let mesh = |default_seed| {
            bench.grow(&ProduceOptions {
                default_seed,
                ..piece.clone()
            })
        };
        assert!(mesh(3) == mesh(3), "{key} changes");
        assert!(mesh(3) != mesh(4), "{key} stays");

        // Ripeness is for the skin alone, but age wrinkles the piece.
        let mut young = piece.clone();
        young.condition = ProduceCondition::Young;
        assert!(bench.grow(&young) == bench.grow(piece), "{key}");
        young.condition = ProduceCondition::Aged;
        let coconut = piece.form == ProduceForm::Coconut;
        assert!(coconut || bench.grow(&young) != bench.grow(piece), "{key}");
    }
}

#[test]
#[ignore = "requires a GPU"]
fn length_and_girth_each_change_one_side() {
    let bench = Bench::new();
    let (_, cucumber) = bench
        .pieces
        .iter()
        .find(|(key, _)| key == "cucumber_fruit")
        .unwrap();
    let size = |length, girth| {
        let mut options = cucumber.clone();
        options.shape = ProduceShape {
            length,
            girth,
            stem: 0.0,
            ..ProduceShape::default()
        };
        let mesh = bench.grow(&options);
        let side = |axis: usize| {
            let x = mesh.iter().map(|v| v.position[axis]);
            x.clone().fold(f32::MIN, f32::max) - x.fold(f32::MAX, f32::min)
        };
        [side(0).max(side(2)), side(1)]
    };
    let [long, high] = size(1.0, 1.0);
    let [longer, same] = size(1.5, 1.0);
    let [steady, thick] = size(1.0, 1.5);
    assert!(longer / long > 1.4 && (same / high - 1.0).abs() < 0.08);
    assert!(thick / high > 1.4 && (steady / long - 1.0).abs() < 0.08);
}
