use super::*;
use crate::{Generator, asset_library};
use glam::Vec3;
use procgena_flora::Maps;
use procgena_fruit::{ProduceCondition, ProduceForm};
use serde_json::Value;
use std::collections::HashMap;
use wgpu::naga;

/// Every shader is valid WGSL that needs no optional features.
#[test]
fn shaders_validate() {
    for source in shaders() {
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
    painter: Painter,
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
            painter: Painter::default(),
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

        // The mesh names the maps of the same piece.
        let named = map_options(mesh.materials.leaf.as_deref().unwrap()).unwrap();
        assert_eq!(named.options_hash(), options.resolved().options_hash());
        mesh.read_vertices(&self.device, &self.queue).unwrap()
    }

    /// The maps of a piece, small enough to paint many.
    fn paint(&self, options: &ProduceOptions) -> Maps {
        let options = ProduceOptions {
            texture_size: 256,
            ..options.clone()
        };
        self.painter
            .readback(&self.device, &self.queue, &options)
            .unwrap()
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
                assert!(own[0].abs() < 1e-6, "{label} floats {own:?}");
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

/// The maps agree with ProcThreeTree's, as `fruit/tools/produce_map_reference.mjs` measured
/// them: the mean of each of 4 by 4 squares, in six channels.
#[test]
#[ignore = "requires a GPU"]
fn maps_match_the_reference() {
    let bench = Bench::new();
    let reference: Value = serde_json::from_str(include_str!("map_reference.json")).unwrap();
    for (key, piece) in &bench.pieces {
        for (name, row) in reference[key].as_object().unwrap() {
            let mut options = piece.clone();
            match name.as_str() {
                "whole" => {}
                "half" => options.cut.kind = CutKind::Half,
                "worn" => (options.ageing, options.dirt) = (0.8, 0.5),
                _ => unreachable!("{name}"),
            }
            let maps = bench.paint(&options);
            let mut want = row
                .as_str()
                .unwrap()
                .as_bytes()
                .chunks(2)
                .map(|hex| u8::from_str_radix(std::str::from_utf8(hex).unwrap(), 16).unwrap());
            for square in 0..16 {
                let [left, top] = [square % 4 * 64, square / 4 * 64];
                for (map, channel) in [
                    (&maps.albedo, 0),
                    (&maps.albedo, 1),
                    (&maps.albedo, 2),
                    (&maps.normal, 0),
                    (&maps.normal, 1),
                    (&maps.orm, 1),
                ] {
                    let texels = (0..64 * 64).map(|i| {
                        let at = (top + i / 64) * 256 + left + i % 64;
                        f64::from(map[at * 4 + channel])
                    });
                    let mean = texels.sum::<f64>() / 4096.0;
                    let want = f64::from(want.next().unwrap());
                    assert!(
                        (mean - want).abs() < 1.5,
                        "{key} {name} square {square} channel {channel}: {mean} for {want}"
                    );
                }
            }
        }
    }
}

/// The skin closes without a line, every texel is opaque, and all smaller levels are there.
#[test]
#[ignore = "requires a GPU"]
fn a_skin_has_no_seam() {
    let bench = Bench::new();
    for (key, piece) in &bench.pieces {
        for dirt in [0.0, 1.0] {
            let options = ProduceOptions {
                dirt,
                ageing: dirt,
                ..piece.clone()
            };
            let maps = bench.paint(&options);
            assert_eq!(maps.mips.len(), 8, "{key}");
            assert_eq!(maps.mips[7].len(), 4, "{key}");
            for map in [&maps.albedo, &maps.normal] {
                assert!(map.iter().skip(3).step_by(4).all(|a| *a == 255), "{key}");
            }

            // The two columns beyond each side repeat those a full turn away.
            for y in 0..128 {
                for (x, twin) in [(0, 252), (1, 253), (254, 2), (255, 3)] {
                    for channel in 0..3 {
                        let at = |x: usize| maps.albedo[(y * 256 + x) * 4 + channel];
                        let gap = at(x).abs_diff(at(twin));
                        assert!(gap <= 2, "{key} row {y} column {x} differs by {gap}");
                    }
                }
            }
        }
    }
}

#[test]
#[ignore = "requires a GPU"]
fn a_seed_repeats_the_maps_and_settings_change_them() {
    let bench = Bench::new();
    for (key, piece) in &bench.pieces {
        let paint = |set: fn(&mut ProduceOptions)| {
            let mut options = piece.clone();
            set(&mut options);
            bench.paint(&options).albedo
        };
        let own = paint(|_| {});
        assert!(own == paint(|_| {}), "{key} changes");
        assert!(
            own == paint(|o| o.game_level = ProduceDetail::Mobile),
            "{key}"
        );
        for (name, set) in [
            ("seed", (|o| o.default_seed += 1) as fn(&mut ProduceOptions)),
            ("young", |o| o.condition = ProduceCondition::Young),
            ("aged", |o| o.condition = ProduceCondition::Aged),
            ("ageing", |o| o.ageing = 0.3),
            ("dirt", |o| o.dirt = 0.3),
        ] {
            assert!(own != paint(set), "{key} ignores {name}");
        }
    }
}

/// Step by step, a skin past its best takes the colour of rot, and dirt that of soil.
#[test]
#[ignore = "requires a GPU"]
fn decay_and_dirt_build_up() {
    const ROT: [f64; 3] = [79.0, 55.0, 34.0];
    const SOIL: [f64; 3] = [118.0, 90.0, 62.0];
    let bench = Bench::new();
    for (key, piece) in &bench.pieces {
        // How far the skin's colour is from another on average.
        let distance = |ageing, dirt, colour: [f64; 3]| {
            let options = ProduceOptions {
                ageing,
                dirt,
                ..piece.clone()
            };
            let albedo = bench.paint(&options).albedo;
            let texels = albedo[..128 * 256 * 4].as_chunks::<4>().0;
            let far = |t: &[u8; 4]| {
                let square = |i: usize| (f64::from(t[i]) - colour[i]).powi(2);
                (square(0) + square(1) + square(2)).sqrt()
            };
            texels.iter().map(far).sum::<f64>() / texels.len() as f64
        };
        let sound = [0.6, 0.8, 1.0].map(|age| distance(age, 0.0, ROT));
        assert!(sound.is_sorted_by(|a, b| a > b), "{key} {sound:?}");
        let clean = [0.0, 0.35, 0.7, 1.0].map(|dirt| distance(0.0, dirt, SOIL));
        assert!(clean.is_sorted_by(|a, b| a > b), "{key} {clean:?}");
    }
}

/// The relief of a skin and its colour come from the same kernels, so the gaps between them
/// are both deep and dark.
#[test]
#[ignore = "requires a GPU"]
fn relief_lies_under_its_own_colour() {
    let bench = Bench::new();
    let (_, maize) = bench
        .pieces
        .iter()
        .find(|(key, _)| key == "maize_cob")
        .unwrap();
    let maps = bench.paint(maize);

    // The upper part of the cob, where the kernels are full.
    let texels = 90 * 256..170 * 256;
    let [mut deep, mut raised] = [(0.0, 0.0); 2];
    for i in texels {
        let height = maps.orm[i * 4 + 3];
        let tone = f64::from(maps.albedo[i * 4]);
        let sum = if height < 100 { &mut deep } else { &mut raised };
        *sum = (sum.0 + tone, sum.1 + 1.0);
    }
    let [deep, raised] = [deep, raised].map(|(sum, count)| {
        assert!(count > 1000.0);
        sum / count
    });
    assert!(raised > deep + 30.0, "{raised} over {deep}");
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
