//! Measures placement time in 64 m squares inside regions and along borders.
//!
//! `cargo run --release -p procgena_biome --example border_cost -- [rounds]
//! [--biome <name>] [--solid] [--gpu <name>]`
//!
//! The benchmark samples two interiors, five borders and five three-way
//! junctions. Each line reports the candidate region count, copy count,
//! placement hash and milliseconds per round including the GPU wait.
//! Compare hashes across builds to check for changes in placement or order.
//!
//! `--biome` defaults to `rock_garden`. Use `rock_garden+pine_glade` for
//! alternating rows. `--solid` keeps only point layers. To override the
//! default GPU, pass a name fragment matching exactly one GPU, such as
//! `--gpu NVIDIA`.
use glam::{DVec2, Vec2};
use procgena_biome::{
    Algorithm, Biome, BiomeFile, BiomeRecipe, BlendedLand, Compute, EcotopePlacement,
    PlacementArea, PlacementInput, set_placement_device,
};
use procgena_core::{
    DEFAULT_BASE_SEED, FlatGround, WorldSeeds,
    library::{Library, assets_dir},
};
use procgena_terrain::{ElevationOptions, RegionGraph, RegionKey};
use std::collections::BTreeSet;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;
use std::time::Instant;

const SEED: u32 = 11;
const SIDE: f64 = 64.;

/// Minimum separation in metres between centres of squares of the same kind.
const APART: f64 = 400.;

/// Builds a World that cycles through `biomes` by region row.
fn world(biomes: &[Arc<Biome>]) -> BlendedLand {
    let seeds = WorldSeeds::new(DEFAULT_BASE_SEED, SEED);
    let graph = RegionGraph::new(Default::default(), seeds.world).unwrap();
    let biomes = biomes.to_vec();
    let elevation = ElevationOptions::default();
    BlendedLand::new(graph, seeds, elevation, move |key: RegionKey| {
        Ok(biomes[key.0.y.rem_euclid(biomes.len() as i32) as usize].clone())
    })
    .unwrap()
}

/// Counts possible cover sources within the circle enclosing the square.
fn listed(land: &BlendedLand, centre: DVec2) -> usize {
    let near = land.regions_near(centre, SIDE * 0.5_f64.sqrt());
    near.unwrap().len()
}

/// Counts distinct cover regions on a 9 × 9 grid across the square.
fn held(land: &BlendedLand, centre: DVec2) -> usize {
    let regions: BTreeSet<_> = (0..81)
        .map(|i| DVec2::new(f64::from(i % 9), f64::from(i / 9)) - 4.)
        .filter_map(|cell| land.cover_region_at(centre + cell * SIDE / 8.))
        .collect();
    regions.len()
}

/// Searches outward from the world origin for `count` squares accepted by `wanted`.
fn find(count: usize, wanted: impl Fn(DVec2) -> bool) -> Vec<DVec2> {
    let mut found: Vec<DVec2> = Vec::new();
    for ring in 1..400_i32 {
        for i in 0..8 * ring {
            let (side, along) = (i / (2 * ring), i % (2 * ring) - ring);
            let corner = match side {
                0 => (along, -ring),
                1 => (ring, along),
                2 => (-along, ring),
                _ => (-ring, -along),
            };
            let centre = DVec2::new(corner.0.into(), corner.1.into()) * 48.;
            let clear = found.iter().all(|p| p.distance(centre) >= APART);
            if clear && wanted(centre) {
                found.push(centre);
                if found.len() == count {
                    return found;
                }
            }
        }
    }
    panic!("only {} suitable squares within 19 km", found.len());
}

/// Returns elapsed milliseconds and either the placement or its error.
fn place(land: &BlendedLand, centre: DVec2) -> (f64, Result<EcotopePlacement, String>) {
    let start = Instant::now();
    let area = PlacementArea::new(centre, Vec2::splat(SIDE as f32));
    let placed = land.place(PlacementInput::new(&FlatGround, area, 0));
    let ms = start.elapsed().as_secs_f64() * 1e3;
    (ms, placed.map_err(|error| error.to_string()))
}

/// Returns the copy count and an order-sensitive hash of placement data.
fn digest(placed: &EcotopePlacement) -> (usize, u64) {
    let mut hasher = DefaultHasher::new();
    let mut count = 0;
    for layer in placed.layers() {
        layer.prefix.hash(&mut hasher);
        layer.copies().len().hash(&mut hasher);
        count += layer.copies().len();
        for copy in layer.copies() {
            copy.address.hash(&mut hasher);
            (copy.entry.salt(), copy.variant).hash(&mut hasher);
            let centre = copy.footprint.centre;
            (centre.x, centre.z, copy.footprint.radius).hash(&mut hasher);
            let pose = copy.transform.to_cols_array();
            let ground = [copy.ground_gradient.x, copy.ground_gradient.y, copy.radius];
            for value in pose.into_iter().chain(ground) {
                value.to_bits().hash(&mut hasher);
            }
        }
    }
    (count, hasher.finish())
}

/// Selects and prints the default GPU or the unique match for `wanted`.
/// Panics if selection or device creation fails.
fn choose_gpu(wanted: Option<&str>) {
    use futures_lite::future::block_on;
    let descriptor = wgpu::InstanceDescriptor::new_without_display_handle_from_env();
    let instance = wgpu::Instance::new(descriptor);
    let adapter = match wanted {
        Some(wanted) => {
            let mut found = block_on(instance.enumerate_adapters(wgpu::Backends::all()));
            found.retain(|adapter| adapter.get_info().name.contains(wanted));
            assert_eq!(found.len(), 1, "GPUs called {wanted}: {found:?}");
            found.remove(0)
        }
        None => block_on(instance.request_adapter(&Default::default())).expect("a GPU"),
    };
    let info = adapter.get_info();
    eprintln!("GPU: {} ({:?})", info.name, info.backend);
    let (device, queue) = block_on(adapter.request_device(&Default::default())).unwrap();
    set_placement_device(&Compute::new(&device, &queue));
}

fn main() {
    let mut gpu = None;
    let mut rounds = 5;
    let mut names = "rock_garden".to_owned();
    let mut solid = false;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match &*arg {
            "--biome" => names = args.next().expect("a Biome's name"),
            "--solid" => solid = true,
            "--gpu" => gpu = Some(args.next().expect("part of a GPU's name")),
            _ => rounds = arg.parse().expect("a number of rounds"),
        }
    }
    choose_gpu(gpu.as_deref());

    let mut library = Library::new();
    procgena_biome::register(&mut library);
    library.register::<BiomeFile>();
    library.load_assets(&assets_dir()).unwrap();
    let biomes: Vec<_> = names
        .split('+')
        .map(|name| {
            let mut biome = BiomeRecipe::find(&library, name).unwrap().biome;
            for rule in &mut biome.ecotope_rules {
                let layers = &mut rule.ecotope.layers;
                layers.retain(|_, l| !solid || l.algorithm == Algorithm::Points);
            }
            Arc::new(biome)
        })
        .collect();

    // Classify squares by cover regions, even when they share a Biome.
    let land = world(&biomes);
    let mut squares = Vec::new();
    for (kind, centres) in [
        ("inside", find(2, |p| listed(&land, p) == 1)),
        ("border", find(5, |p| held(&land, p) == 2)),
        ("junction", find(5, |p| held(&land, p) == 3)),
    ] {
        squares.extend(centres.into_iter().map(|at| (kind, at)));
    }

    // Use the warm-up round as the reference for all timed placements.
    let mut times = vec![Vec::new(); squares.len()];
    let mut digests = vec![None; squares.len()];
    for round in 0..=rounds {
        for (i, &(kind, at)) in squares.iter().enumerate() {
            let (ms, placed) = place(&land, at);
            let digest = placed.map(|placed| digest(&placed));
            let first = digests[i].get_or_insert_with(|| digest.clone());
            assert_eq!(digest, *first, "{kind} at {at} changed");
            if round > 0 {
                times[i].push(ms);
            }
        }
    }
    for (i, (kind, at)) in squares.into_iter().enumerate() {
        let near = listed(&land, at);
        print!("{names} {kind} {},{} listed {near} ", at.x, at.y);
        match digests[i].take().unwrap() {
            Ok((copies, hash)) => {
                let ms: Vec<_> = times[i].iter().map(|ms| format!("{ms:.2}")).collect();
                println!("copies {copies} {hash:016x} ms {}", ms.join(" "));
            }
            Err(problem) => println!("refused: {problem}"),
        }
    }
}
