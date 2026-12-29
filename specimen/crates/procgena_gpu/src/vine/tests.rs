use super::*;
use crate::Generator;
use procgena_flora::vine::VineRecipe;
use std::collections::HashSet;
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

/// Boxes of these sizes around these middles.
fn boxes(boxes: &[[f32; 6]]) -> VineHost {
    let mut positions = vec![];
    let mut indices = vec![];
    for &[w, h, d, x, y, z] in boxes {
        let first = positions.len() as u32;
        for i in 0..8 {
            let side = |axis: u32| if i >> axis & 1 == 1 { 0.5 } else { -0.5 };
            positions.push([x + w * side(0), y + h * side(1), z + d * side(2)]);
        }
        let faces = [
            [0, 2, 3, 1],
            [4, 5, 7, 6],
            [0, 1, 5, 4],
            [2, 6, 7, 3],
            [0, 4, 6, 2],
            [1, 3, 7, 5],
        ];
        for [a, b, c, d] in faces {
            indices.extend([a, b, c, a, c, d].map(|i: u32| first + i));
        }
    }
    VineHost::new(&positions, &indices).unwrap()
}

/// A wall 6 m wide and high whose front is at z = 0, with a ledge 3 m up that is 3 m wide and
/// comes 0.6 m out.
fn wall() -> VineHost {
    boxes(&[
        [6.0, 6.0, 0.2, 0.0, 3.0, -0.1],
        [3.0, 0.2, 0.6, 0.0, 2.9, 0.3],
    ])
}

/// Discs along the front of the ledge of [`wall`].
fn ledge() -> Vec<VineDisc> {
    (0..9)
        .map(|i| VineDisc {
            position: [i as f32 * 0.2 - 0.8, 3.0, 0.45],
            normal: [0.0, 1.0, 0.0],
            radius: 0.15,
        })
        .collect()
}

/// A root at the foot of [`wall`].
const FOOT: VineRoot = VineRoot {
    position: [0.0, 0.02, 0.0],
    normal: [0.0, 0.0, 1.0],
};

struct Bench {
    device: wgpu::Device,
    queue: wgpu::Queue,
    generator: Generator,
}

/// What a grown vine holds.
#[derive(Debug)]
struct Grown {
    vertices: Vec<Vertex>,
}

impl Bench {
    fn new() -> Self {
        use futures_lite::future::block_on;
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = block_on(instance.request_adapter(&Default::default())).unwrap();
        let (device, queue) = block_on(adapter.request_device(&Default::default())).unwrap();
        Self {
            generator: Generator::new(&device),
            device,
            queue,
        }
    }

    fn grow(&self, options: &VineOptions, input: &VineInput, lower: bool) -> Grown {
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let mesh = self
            .generator
            .encode_vine(&self.device, &mut encoder, options, input, lower)
            .unwrap();
        self.queue.submit([encoder.finish()]);
        let named = map_options(mesh.materials.leaf.as_deref().unwrap()).unwrap();
        let plants = |o: &VineOptions| o.mix.plants().map(|(p, _)| p).collect::<Vec<_>>();
        assert_eq!(plants(&named), plants(options));
        Grown {
            vertices: mesh.read_vertices(&self.device, &self.queue).unwrap(),
        }
    }
}

impl Grown {
    /// The vertices of the stems and shoots, or of the leaves.
    fn part(&self, part: u32) -> impl Iterator<Item = &Vertex> {
        self.vertices.iter().filter(move |v| v.part == part)
    }

    /// How many shoots, stems or leaves with these numbers there are.
    fn count(&self, part: u32, numbers: std::ops::Range<u32>) -> usize {
        self.part(part)
            .map(|v| v.instance)
            .filter(|i| numbers.contains(i))
            .collect::<HashSet<_>>()
            .len()
    }

    fn stems(&self) -> usize {
        self.count(1, 0..MOST_STEMS)
    }

    fn shoots(&self) -> usize {
        self.count(1, MOST_STEMS..MOST_STEMS + MOST_SHOOTS)
    }

    fn leaves(&self) -> usize {
        self.count(2, 0..u32::MAX)
    }

    fn bounds(&self) -> [Vec3; 2] {
        let points = self.vertices.iter().map(|v| Vec3::from(v.position));
        points.fold([Vec3::INFINITY, Vec3::NEG_INFINITY], |[low, high], p| {
            [low.min(p), high.max(p)]
        })
    }

    fn describe(&self) -> String {
        format!(
            "{} stems, {} shoots, {} leaves, {} triangles, {:.2?}",
            self.stems(),
            self.shoots(),
            self.leaves(),
            self.vertices.len() / 3,
            self.bounds()
        )
    }
}

fn recipe(key: &str) -> VineOptions {
    use procgena_core::library::{Library, assets_dir};
    let mut library = Library::new();
    library.register::<VineRecipe>();
    library.load_assets(&assets_dir()).unwrap();
    library.resolve::<VineRecipe>(key).unwrap().vine.clone()
}

/// Checks what holds for every vine.
fn check_vertices(grown: &Grown, label: &str) {
    assert!(!grown.vertices.is_empty(), "{label} is empty");
    for v in &grown.vertices {
        let finite = v.position.iter().chain(&v.colour).chain(&v.uv);
        assert!(finite.clone().all(|x| x.is_finite()), "{label}: {v:?}");
        let n = Vec3::from(v.normal).length();
        assert!((n - 1.0).abs() < 0.01, "{label} has a normal of length {n}");
        assert!(
            v.uv.iter().all(|x| (0.0..=1.0).contains(x)),
            "{label}: {v:?}"
        );
    }
}

/// Ivy grows as much as ProcThreeTree's on the same wall: about as many shoots and leaves, over
/// the same area.
#[test]
#[ignore = "requires a GPU"]
fn ivy_on_a_wall_matches_the_reference() {
    let bench = Bench::new();
    let host = wall();
    let ivy = recipe("english_ivy");
    let near = |own: usize, want: f32, label: &str| {
        let ratio = own as f32 / want;
        assert!((0.7..1.4).contains(&ratio), "{label}: {own} for {want}");
    };

    // From a root.
    let climbs = VineInput {
        host: &host,
        roots: &[FOOT],
        area: &[],
        ground: 0.0,
    };
    let grown = bench.grow(&ivy, &climbs, false);
    eprintln!("climbs: {}", grown.describe());
    check_vertices(&grown, "climbing ivy");
    near(grown.stems(), 39.0, "stems");
    near(grown.shoots(), 1029.0, "climbing shoots");
    near(grown.leaves(), 9259.0, "climbing leaves");
    let [low, high] = grown.bounds();
    assert!(high.y > 2.4 && high.y < 3.2, "climbs to {}", high.y);
    assert!(low.y > -0.1, "goes down to {}", low.y);
    assert!(low.x < -0.6 && high.x > 0.6, "spreads {low} {high}");

    // Over the front of the ledge.
    let discs = ledge();
    let hangs = VineInput {
        roots: &[],
        area: &discs,
        ..climbs
    };
    let grown = bench.grow(&ivy, &hangs, false);
    eprintln!("hangs: {}", grown.describe());
    check_vertices(&grown, "hanging ivy");
    near(grown.shoots(), 411.0, "hanging shoots");
    near(grown.leaves(), 3868.0, "hanging leaves");
    let [low, high] = grown.bounds();
    assert!(low.y > 1.6 && low.y < 2.4, "hangs down to {}", low.y);
    assert!(high.y > 3.0 && high.y < 3.25, "rises to {}", high.y);
}

/// With any seed, ivy hangs from the whole ledge without bare gaps, and stays near its area.
#[test]
#[ignore = "requires a GPU"]
fn hanging_ivy_covers_its_ledge() {
    let bench = Bench::new();
    let host = wall();
    let discs = ledge();
    let input = VineInput {
        host: &host,
        roots: &[],
        area: &discs,
        ground: 0.0,
    };
    for default_seed in 1..=8 {
        let options = VineOptions {
            default_seed,
            ..recipe("english_ivy")
        };
        let grown = bench.grow(&options, &input, false);

        // The share of the curtain in each 15 cm of the ledge, just below its top.
        let mut parts = [0.0f32; 12];
        for v in grown.part(2) {
            let part = ((v.position[0] + 0.9) / 0.15).floor();
            if (2.6..2.95).contains(&v.position[1]) && (0.0..12.0).contains(&part) {
                parts[part as usize] += 1.0;
            }
        }
        let mean = parts.iter().sum::<f32>() / 12.0;
        let parts = parts.map(|n| n / mean);
        eprintln!("seed {default_seed}: {parts:.1?}, {}", grown.describe());
        assert!(parts.iter().all(|n| *n > 0.3), "seed {default_seed}");
        let [low, high] = grown.bounds();
        assert!(
            low.x > -1.45 && high.x < 1.45,
            "seed {default_seed}: {low} {high}"
        );
    }
}

/// Points of leaves and stems lie outside the wall, and no farther from it than a leaf reaches.
#[test]
#[ignore = "requires a GPU"]
fn climbing_ivy_keeps_to_the_outside_of_its_wall() {
    let bench = Bench::new();
    let host = wall();
    let input = VineInput {
        host: &host,
        roots: &[FOOT],
        area: &[],
        ground: 0.0,
    };
    let options = VineOptions {
        style: procgena_flora::vine::VineStyle::Climb,
        climb_height: 2.0,
        ..recipe("english_ivy")
    };
    let grown = bench.grow(&options, &input, false);

    // Below the ledge, the wall's front is at z = 0.
    let inside = grown.vertices.iter().filter(|v| v.position[2] < -0.012);
    let share = inside.count() as f32 / grown.vertices.len() as f32;
    assert!(share < 0.01, "{share} of the vine is inside the wall");
    let far = grown.vertices.iter().map(|v| v.position[2]);
    let far = far.fold(0.0, f32::max);
    assert!(far < 0.2, "the vine reaches {far} m from the wall");
}

#[test]
#[ignore = "requires a GPU"]
fn a_seed_repeats_a_vine_and_another_changes_it() {
    let bench = Bench::new();
    let host = wall();
    let discs = ledge();
    let input = VineInput {
        host: &host,
        roots: &[FOOT],
        area: &discs,
        ground: 0.0,
    };
    let grow = |default_seed| {
        let options = VineOptions {
            default_seed,
            ..recipe("english_ivy")
        };
        bench.grow(&options, &input, false).vertices
    };
    let first = grow(3);
    for _ in 0..4 {
        assert!(grow(3) == first, "the vine changes");
    }
    assert!(grow(4) != first, "the vine stays");
}
