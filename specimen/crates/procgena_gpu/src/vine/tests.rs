mod settings;

use super::*;
use crate::Generator;
use procgena_flora::vine::{VinePlant, VineRecipe, VineStyle};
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
        let mesh = self
            .generator
            .grow_vine(&self.device, &self.queue, options, input, lower)
            .unwrap();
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

    /// How many single flowers there are, when all of them are of this form.
    fn flowers(&self, form: FlowerForm) -> usize {
        let parts = self.count(3, 0..u32::MAX);
        match form {
            // Three bracts and a heart.
            FlowerForm::Bracts => parts / 4,
            // Eight share a stalk.
            FlowerForm::Petals => parts * 8 / 9,
            _ => parts,
        }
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

/// What a plant of ProcThreeTree grows on the sample wall, on average over its seeds 1 to 8.
struct Reference {
    key: &'static str,
    climbs: bool,
    shoots: f32,
    /// Counts each leaflet.
    leaves: f32,
    flowers: f32,
    /// Its lowest and highest points.
    heights: [f32; 2],
}

const fn reference(
    key: &'static str,
    climbs: bool,
    [shoots, leaves, flowers]: [f32; 3],
    heights: [f32; 2],
) -> Reference {
    Reference {
        key,
        climbs,
        shoots,
        leaves,
        flowers,
        heights,
    }
}

const REFERENCES: [Reference; 14] = [
    reference("english_ivy", false, [411.0, 3722.0, 0.0], [2.04, 3.09]),
    reference("english_ivy", true, [890.0, 7824.0, 0.0], [-0.05, 2.79]),
    reference(
        "variegated_ivy",
        true,
        [1200.0, 11131.0, 0.0],
        [-0.03, 2.79],
    ),
    reference("boston_ivy", true, [251.0, 1298.0, 0.0], [-0.02, 2.87]),
    reference(
        "virginia_creeper",
        false,
        [186.0, 4918.0, 0.0],
        [2.01, 3.16],
    ),
    reference(
        "virginia_creeper",
        true,
        [415.0, 11483.0, 0.0],
        [-0.06, 2.84],
    ),
    reference(
        "creeping_jenny",
        false,
        [1015.0, 21529.0, 416.0],
        [1.99, 3.09],
    ),
    reference("golden_pothos", false, [189.0, 877.0, 0.0], [2.05, 3.16]),
    reference("golden_pothos", true, [401.0, 2000.0, 0.0], [-0.09, 2.84]),
    reference("star_jasmine", false, [366.0, 4720.0, 2248.0], [2.09, 3.15]),
    reference("star_jasmine", true, [790.0, 9135.0, 4151.0], [-0.05, 2.79]),
    reference(
        "bougainvillea",
        false,
        [351.0, 3296.0, 3592.0],
        [2.19, 3.30],
    ),
    reference(
        "trailing_petunia",
        false,
        [541.0, 6673.0, 1881.0],
        [2.04, 3.18],
    ),
    reference("ivy_geranium", false, [393.0, 3401.0, 3169.0], [2.10, 3.22]),
];

/// Every plant grows about as many shoots, leaves and flowers as ProcThreeTree's, over the same
/// heights. Its lower level has the same leaves with at most a third of the triangles.
#[test]
#[ignore = "requires a GPU"]
fn every_plant_matches_the_reference() {
    let bench = Bench::new();
    let host = wall();
    let discs = ledge();
    let mut wrong = vec![];
    for own in REFERENCES {
        let options = recipe(own.key);
        let input = VineInput {
            host: &host,
            roots: if own.climbs { &[FOOT] } else { &[] },
            area: if own.climbs { &[] } else { &discs },
            ground: 0.0,
        };
        let traits = VinePlant::ALL
            .into_iter()
            .find(|p| p.key() == own.key)
            .unwrap()
            .traits();
        let label = format!(
            "{} {}",
            own.key,
            if own.climbs { "climbs" } else { "hangs" }
        );

        let mut sums = [0.0f32; 5];
        let mut triangles = [0; 2];
        for default_seed in 1..=8 {
            let options = VineOptions {
                default_seed,
                ..options.clone()
            };
            let full = bench.grow(&options, &input, false);
            check_vertices(&full, &label);
            let [low, high] = full.bounds();
            let flowers = traits.flower.map_or(0, |f| full.flowers(f.form));
            let leaves = full.leaves() * traits.fingers as usize;
            let grown = [full.shoots(), leaves, flowers].map(|n| n as f32);
            for (sum, n) in sums
                .iter_mut()
                .zip(grown.into_iter().chain([low.y, high.y]))
            {
                *sum += n / 8.0;
            }

            let lower = bench.grow(&options, &input, true);
            check_vertices(&lower, &label);
            assert_eq!(lower.leaves(), full.leaves(), "{label}");
            triangles[0] += full.vertices.len() / 24;
            triangles[1] += lower.vertices.len() / 24;
        }

        let [shoots, leaves, flowers, low, high] = sums;
        let ratios = [
            shoots / own.shoots,
            leaves / own.leaves,
            if own.flowers > 0.0 {
                flowers / own.flowers
            } else {
                1.0
            },
        ];
        let share = triangles[1] as f32 / triangles[0] as f32;
        eprintln!(
            "{label}: {ratios:.2?} of the reference, from {low:.2} to {high:.2}, {triangles:?} triangles ({share:.2})"
        );
        if !ratios.iter().all(|r| (0.8..1.25).contains(r)) {
            wrong.push(format!("{label} grows {ratios:.2?} of the reference"));
        }
        if (low - own.heights[0]).abs() > 0.2 || (high - own.heights[1]).abs() > 0.15 {
            wrong.push(format!("{label} grows from {low} to {high}"));
        }
        if share > 0.34 {
            wrong.push(format!("{label} keeps {share} of its triangles"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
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
    let [mut covered, mut reached] = [0.0, 0.0];
    for default_seed in 1..=24 {
        let options = VineOptions {
            default_seed,
            ..recipe("english_ivy")
        };
        let grown = bench.grow(&options, &input, false);

        // How much of the top 30 cm is covered in the thinnest 15 cm of the ledge, from the front.
        // ProcThreeTree's covers at least 0.92 with these seeds.
        let mut cells = [[false; 60]; 10];
        for t in grown.vertices.chunks(3) {
            let corners = [0, 1, 2].map(|i| Vec3::from(t[i].position));
            let middle = (corners[0] + corners[1] + corners[2]) / 3.0;
            for p in corners.into_iter().chain([middle]) {
                let [x, y] = [(p.x + 0.9) / 0.03, (p.y - 2.6) / 0.03];
                if (0.0..60.0).contains(&x) && (0.0..10.0).contains(&y) {
                    cells[y as usize][x as usize] = true;
                }
            }
        }
        let thinnest = (0..=55)
            .map(|x| {
                cells
                    .iter()
                    .flat_map(|row| &row[x..x + 5])
                    .filter(|c| **c)
                    .count()
            })
            .min();
        let thinnest = thinnest.unwrap() as f32 / 50.0;
        eprintln!("covered {thinnest}");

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
        assert!(thinnest >= 0.85, "seed {default_seed} covers {thinnest}");
        let [low, high] = grown.bounds();
        let reach = high.x.max(-low.x);
        assert!(reach < 1.6, "seed {default_seed} reaches {reach}");
        covered += thinnest / 24.0;
        reached += reach / 24.0;
    }

    // ProcThreeTree's cover 0.98 and reach 1.26 m on average, and 1.56 m at most.
    eprintln!("covers {covered:.3}, reaches {reached:.3}");
    assert!(covered > 0.95, "covers {covered}");
    assert!((1.1..1.4).contains(&reached), "reaches {reached}");
}

/// Over eight seeds, climbing ivy grows as much as ProcThreeTree's: about as many shoots and
/// leaves for each metre of stem, and as many stems.
#[test]
#[ignore = "requires a GPU"]
fn climbing_ivy_is_as_dense_as_the_reference() {
    let bench = Bench::new();
    let host = wall();
    let input = VineInput {
        host: &host,
        roots: &[FOOT],
        area: &[],
        ground: 0.0,
    };
    let mut total = [0; 3];
    let mut widths = [0.0f32; 6];
    for default_seed in 1..=8 {
        let options = VineOptions {
            default_seed,
            ..recipe("english_ivy")
        };
        let grown = bench.grow(&options, &input, false);
        eprintln!("seed {default_seed}: {}", grown.describe());
        for (sum, n) in total
            .iter_mut()
            .zip([grown.stems(), grown.shoots(), grown.leaves()])
        {
            *sum += n;
        }
        for (y, width) in (0u8..).zip(&mut widths) {
            let row = f32::from(y) / 2.0..f32::from(y + 1) / 2.0;
            let row = grown
                .vertices
                .iter()
                .filter(|v| row.contains(&v.position[1]));
            let [low, high] = row.fold([f32::INFINITY, f32::NEG_INFINITY], |[low, high], v| {
                [low.min(v.position[0]), high.max(v.position[0])]
            });
            *width += (high - low).max(0.0) / 8.0;
        }
    }

    // How wide ProcThreeTree's are on average in each half metre of their height.
    eprintln!("widths: {widths:.2?}");
    for (own, want) in widths.iter().zip([1.50, 1.76, 1.91, 1.95, 1.75, 1.25]) {
        assert!((own - want).abs() < 0.35, "{widths:?}");
    }

    // What its seeds 1 to 8 grow on the same wall.
    for (own, want, label) in [
        (total[0], 325.0, "stems"),
        (total[1], 7121.0, "shoots"),
        (total[2], 62_594.0, "leaves"),
    ] {
        let ratio = own as f32 / want;
        eprintln!("{label}: {ratio:.2} of the reference");
        assert!((0.9..1.1).contains(&ratio), "{label}: {own} for {want}");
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
        style: VineStyle::Climb,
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
fn a_specimen_has_tagged_parts_in_the_hosts_coordinates() {
    use procgena_specimen::{TagSet, tags};
    let bench = Bench::new();
    let host = wall();
    let input = VineInput {
        host: &host,
        roots: &[FOOT],
        area: &ledge(),
        ground: 0.0,
    };
    let kinds = [(1, tags::STEM), (2, tags::LEAF), (3, tags::FLOWER)];
    for (key, parts) in [("english_ivy", 2), ("trailing_petunia", 3)] {
        let options = recipe(key);
        let vine = bench
            .generator
            .grow_vine_specimen(&bench.device, &bench.queue, &options, &input)
            .unwrap();
        vine.validate().unwrap();
        assert_eq!(vine.levels.len(), 2, "{key}");

        // Each part holds the same triangles as the mesh for drawing.
        for (level, lower) in vine.levels.iter().zip([false, true]) {
            let mesh = bench.grow(&options, &input, lower);
            assert_eq!(level.parts.len(), parts, "{key}");
            for (part, (number, tag)) in level.parts.iter().zip(&kinds) {
                assert_eq!(part.tags, TagSet::from([tag.clone()]), "{key}");
                let drawn: Vec<_> = mesh.part(*number).map(|v| v.position).collect();
                let at = |&i: &u32| part.mesh.positions[i as usize];
                let held: Vec<_> = part.mesh.indices.iter().map(at).collect();
                assert!(held == drawn, "{key}: part {number} differs");
            }
        }
    }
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
