//! Draws a large World of bare land as images: where each Biome falls, the
//! fields that chose it, and the land in the middle.
//!
//! ```text
//! cargo run -p procgena_world --example large_world -- <dir> [--seed N] [--recipe KEY]
//!     [--span KM] [--land KM] [--centre X Z] [--size PX] [--weighted]
//!     [--iterations K] [--temperature T] [--strength S]
//! ```
//!
//! `--weighted` enables default weighted selection for a rule-based
//! recipe. Landscape recipes keep their candidates and affinities.
//! `--iterations`, `--temperature` and `--strength` (neighbour strength)
//! change those settings, and imply `--weighted`.
//!
//! Writes binary PPM images into `<dir>`:
//!
//! - `biomes.ppm`: each region filled with its Biome's colour, shaded by
//!   the world elevation E, with region borders dark and the pinned region
//!   outlined in red;
//! - `elevation.ppm`, `ruggedness.ppm` and `moisture.ppm`: the fields the
//!   Biome rules read, with region borders;
//! - `land.ppm`: the land in a square `--land` km wide (default 12) around
//!   `--centre` (x and z in km, default the origin), shaded and tinted by
//!   Biome. Sampling it needs a GPU that supports compute shaders.
//!
//! The wide images cover `--span` km (default 96) around the origin; the
//! scale classes demonstrate a mountain pin at the origin. Prints how many regions
//! each Biome got and how often neighbours share a Biome.

use std::collections::HashMap;
use std::error::Error;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;

use futures_lite::future::block_on;
use glam::{DVec2, Vec3};
use procgena_biome::{BiomeFile, BiomeRecipe};
use procgena_core::library::{Library, assets_dir};
use procgena_terrain::RegionId;
use procgena_terrain_gpu::Generator;
use procgena_world::{BiomePin, World, WorldRecipe};
use wgpu::BufferUsages;

/// The settings read from the command line.
struct Args {
    dir: PathBuf,
    seed: Option<u32>,
    recipe: String,
    span_km: f64,
    land_km: f64,
    /// The middle of the land image, in km.
    centre_km: DVec2,
    size: usize,
    /// Weighted selection instead of the recipe's rules.
    weighted: bool,
    iterations: Option<u32>,
    temperature: Option<f64>,
    strength: Option<f64>,
}

fn args() -> Args {
    let mut args = Args {
        dir: PathBuf::new(),
        seed: None,
        recipe: "medium_small".to_owned(),
        span_km: 96.0,
        land_km: 12.0,
        centre_km: DVec2::ZERO,
        size: 512,
        weighted: false,
        iterations: None,
        temperature: None,
        strength: None,
    };
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        let mut value = || it.next().expect("a value after the flag");
        match arg.as_str() {
            "--seed" => args.seed = Some(value().parse().expect("a whole number")),
            "--recipe" => args.recipe = value(),
            "--span" => args.span_km = value().parse().expect("a number"),
            "--land" => args.land_km = value().parse().expect("a number"),
            "--centre" => {
                let x = value().parse().expect("a number");
                let z = value().parse().expect("a number");
                args.centre_km = DVec2::new(x, z);
            }
            "--size" => args.size = value().parse().expect("a whole number"),
            "--weighted" => args.weighted = true,
            "--iterations" => args.iterations = Some(value().parse().expect("a whole number")),
            "--temperature" => args.temperature = Some(value().parse().expect("a number")),
            "--strength" => args.strength = Some(value().parse().expect("a number")),
            _ => args.dir = PathBuf::from(arg),
        }
    }
    assert!(
        !args.dir.as_os_str().is_empty(),
        "usage: large_world <dir> [--seed N] [--recipe KEY] [--span KM] [--land KM] \
         [--centre X Z] [--size PX] [--weighted] [--iterations K] [--temperature T] \
         [--strength S]"
    );
    args
}

/// A Biome's colour on the maps.
fn biome_colour(key: &str) -> Vec3 {
    match key {
        "plains" => Vec3::new(0.66, 0.78, 0.42),
        "rolling_hills" => Vec3::new(0.36, 0.56, 0.27),
        "mountains" => Vec3::new(0.56, 0.48, 0.42),
        "desert" => Vec3::new(0.82, 0.52, 0.26),
        "dunes" => Vec3::new(0.95, 0.8, 0.46),
        "badlands" => Vec3::new(0.66, 0.3, 0.19),
        "tidal_flats" => Vec3::new(0.64, 0.77, 0.66),
        "islands" => Vec3::new(0.21, 0.67, 0.55),
        "shallow_ocean" => Vec3::new(0.15, 0.48, 0.72),
        "deep_ocean" => Vec3::new(0.07, 0.2, 0.38),
        _ => Vec3::new(0.8, 0.3, 0.8),
    }
}

/// An image being drawn: `size` × `size` pixels over the square of side
/// `span` metres centred on `centre`.
struct Image {
    size: usize,
    span: f64,
    centre: DVec2,
    pixels: Vec<Vec3>,
}

impl Image {
    fn new(size: usize, span: f64, centre: DVec2) -> Self {
        Self {
            size,
            span,
            centre,
            pixels: vec![Vec3::ZERO; size * size],
        }
    }

    /// The world position at the middle of pixel (`i`, `j`); `j` runs
    /// north (towards −z) to south.
    fn position(&self, i: usize, j: usize) -> DVec2 {
        let step = self.span / self.size as f64;
        self.centre
            + DVec2::new(
                -0.5 * self.span + (i as f64 + 0.5) * step,
                -0.5 * self.span + (j as f64 + 0.5) * step,
            )
    }

    fn write(&self, path: &Path) -> std::io::Result<()> {
        let mut out = BufWriter::new(File::create(path)?);
        write!(out, "P6\n{} {}\n255\n", self.size, self.size)?;
        for p in &self.pixels {
            let c = (p.clamp(Vec3::ZERO, Vec3::ONE) * 255.0).round();
            out.write_all(&[c.x as u8, c.y as u8, c.z as u8])?;
        }
        out.flush()
    }
}

/// A colour for E: blue below sea level, then green, brown and white.
fn elevation_colour(e: f32) -> Vec3 {
    if e < 0.0 {
        let t = (-e / 400.0).min(1.0);
        Vec3::new(0.45, 0.65, 0.9).lerp(Vec3::new(0.1, 0.2, 0.5), t)
    } else {
        let stops = [
            (0.0, Vec3::new(0.35, 0.6, 0.35)),
            (150.0, Vec3::new(0.75, 0.75, 0.45)),
            (350.0, Vec3::new(0.55, 0.4, 0.3)),
            (600.0, Vec3::new(0.95, 0.95, 0.95)),
        ];
        for w in stops.windows(2) {
            let ((a, ca), (b, cb)) = (w[0], w[1]);
            if e < b {
                return ca.lerp(cb, (e - a) / (b - a));
            }
        }
        stops[stops.len() - 1].1
    }
}

/// A colour for a selector field value: brown below 0, blue-green above.
fn field_colour(v: f32) -> Vec3 {
    let t = (v.clamp(-1.5, 1.5) / 1.5 + 1.0) * 0.5;
    Vec3::new(0.6, 0.4, 0.2).lerp(Vec3::new(0.15, 0.5, 0.6), t)
}

/// The regions beside `region`.
fn neighbours(world: &World, region: RegionId) -> Vec<RegionId> {
    let spacing = world.options().regions.size / 20.0;
    let sides = world.terrain().outline(region, spacing);
    let sides = sides.expect("the map lies within the World");
    sides.iter().map(|side| side.neighbour.id()).collect()
}

/// The ground's heights in metres on a `side` × `side` grid from `first`,
/// `step` metres apart, row by row. Samples them on the GPU, a tile at a
/// time.
fn heights(
    world: &World,
    first: DVec2,
    step: f64,
    side: usize,
) -> Result<Vec<f32>, Box<dyn Error>> {
    const TILE: usize = 512;
    let adapter = block_on(wgpu::Instance::default().request_adapter(&Default::default()))?;
    let (device, queue) = block_on(adapter.request_device(&Default::default()))?;
    let generator = Generator::new(&device)?;
    let mut heights = vec![0.0; side * side];
    for row in (0..side).step_by(TILE) {
        for column in (0..side).step_by(TILE) {
            let (width, depth) = (TILE.min(side - column), TILE.min(side - row));

            // Sample the tile and copy it where the CPU can read it.
            let mut encoder = device.create_command_encoder(&Default::default());
            let corner = first + DVec2::new(column as f64, row as f64) * step;
            let land = world.terrain().as_ref();
            let sampled = generator.sample_blended_area(
                &mut encoder,
                land,
                corner,
                step,
                width as u32,
                depth as u32,
            )?;
            let staging = device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size: sampled.size(),
                usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            encoder.copy_buffer_to_buffer(&sampled, 0, &staging, 0, sampled.size());
            queue.submit([encoder.finish()]);
            let (sender, receiver) = std::sync::mpsc::channel();
            staging
                .slice(..)
                .map_async(wgpu::MapMode::Read, move |result| {
                    sender.send(result).expect("the receiver is waiting")
                });
            device.poll(wgpu::PollType::wait_indefinitely())?;
            receiver.recv()??;

            // Each sample is the ground's height, then E.
            let mapped = staging.get_mapped_range(..)?;
            let samples: &[[f32; 2]] = bytemuck::cast_slice(&mapped);
            for (k, sample) in samples.iter().enumerate() {
                heights[(row + k / width) * side + column + k % width] = sample[0];
            }
        }
    }
    Ok(heights)
}

fn main() -> Result<(), Box<dyn Error>> {
    let args = args();
    std::fs::create_dir_all(&args.dir)?;

    // The built-in Worlds and Biomes, and every recipe they name.
    let mut library = Library::new();
    procgena_biome::register(&mut library)
        .register::<BiomeFile>()
        .register::<WorldRecipe>();
    library
        .load_assets(&assets_dir())
        .expect("readable assets folder");
    let mut options = library
        .resolve::<WorldRecipe>(&args.recipe)
        .unwrap_or_else(|error| panic!("no World recipe is named {:?}: {error}", args.recipe))
        .world
        .clone();
    options.seed = args.seed.unwrap_or(options.seed);
    if options.biome_selection.is_none() {
        options.pins.push(BiomePin::at(DVec2::ZERO, "mountains"));
    }
    if args.weighted
        || args.iterations.is_some()
        || args.temperature.is_some()
        || args.strength.is_some()
    {
        let selection = options.biome_selection.get_or_insert_default();
        if let Some(k) = args.iterations {
            selection.iterations = k;
        }
        if let Some(t) = args.temperature {
            selection.temperature = t;
        }
        if let Some(s) = args.strength {
            selection.neighbour_strength = s;
        }
    }
    let biomes = BiomeRecipe::built_in(&library).expect("readable built-in Biomes");
    let world = World::with_biomes(options, biomes).expect("valid World");
    let scale = world.options().scale;
    println!(
        "recipe {}, seed {}, scale {} × {}, regions {} m, {}",
        args.recipe,
        world.options().seed,
        scale.horizontal,
        scale.vertical,
        world.options().regions.size,
        match &world.options().biome_selection {
            Some(s) => format!(
                "weighted selection: {} iterations, temperature {}, strength {}",
                s.iterations, s.temperature, s.neighbour_strength
            ),
            None => "rule selection".to_owned(),
        },
    );

    // Every pixel's region over the wide square.
    let started = Instant::now();
    let span = args.span_km * 1000.0;
    let mut wide = Image::new(args.size, span, DVec2::ZERO);
    let owners: Vec<RegionId> = (0..args.size * args.size)
        .map(|k| world.region_at(wide.position(k % args.size, k / args.size)))
        .collect();
    println!(
        "pixels' regions found in {:.1} s",
        started.elapsed().as_secs_f64()
    );

    // Every region's Biome in one batch, as a map preview would ask.
    let started = Instant::now();
    let mut unique = owners.clone();
    unique.sort_by_key(|r| r.0);
    unique.dedup();
    let biomes: HashMap<RegionId, _> = unique.iter().copied().zip(world.biomes(&unique)).collect();
    println!(
        "{} regions in {span_km} km × {span_km} km, Biomes chosen in {:.3} s",
        biomes.len(),
        started.elapsed().as_secs_f64(),
        span_km = args.span_km,
    );

    // The same regions one query at a time, as the land asks for them.
    let started = Instant::now();
    for &region in &unique {
        assert_eq!(world.biome(region).recipe.key, biomes[&region].recipe.key);
    }
    println!(
        "one at a time: {:.1} µs per region",
        started.elapsed().as_secs_f64() * 1e6 / unique.len() as f64
    );
    let border = |k: usize| {
        let (i, j) = (k % args.size, k / args.size);
        (i + 1 < args.size && owners[k + 1] != owners[k])
            || (j + 1 < args.size && owners[k + args.size] != owners[k])
    };

    // The fields.
    let fields: Vec<_> = (0..args.size * args.size)
        .map(|k| world.fields(wide.position(k % args.size, k / args.size)))
        .collect();
    let (mut low, mut high) = (f32::INFINITY, f32::NEG_INFINITY);
    for f in &fields {
        low = low.min(f.elevation);
        high = high.max(f.elevation);
    }
    println!("E from {low:.0} m to {high:.0} m");
    let names = ["elevation", "ruggedness", "moisture"];
    for (n, name) in names.iter().enumerate() {
        for (k, f) in fields.iter().enumerate() {
            let c = match n {
                0 => elevation_colour(f.elevation / scale.vertical as f32),
                1 => field_colour(f.ruggedness),
                _ => field_colour(f.moisture),
            };
            wide.pixels[k] = if border(k) { c * 0.4 } else { c };
        }
        wide.write(&args.dir.join(format!("{name}.ppm")))?;
    }

    // The Biome map.
    for k in 0..args.size * args.size {
        let biome = &biomes[&owners[k]];
        let e = fields[k].elevation / scale.vertical as f32;
        let shade = 0.8 + 0.2 * (e / 400.0).clamp(-1.0, 1.0);
        let mut c = biome_colour(&biome.recipe.key) * shade;
        if border(k) {
            c = if biome.pinned {
                Vec3::new(0.9, 0.1, 0.1)
            } else {
                c * 0.35
            };
        }
        wide.pixels[k] = c;
    }
    wide.write(&args.dir.join("biomes.ppm"))?;

    // How many regions each Biome got, and how often neighbours match.
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for biome in biomes.values() {
        *counts.entry(&biome.recipe.key).or_default() += 1;
    }
    let mut counts: Vec<_> = counts.into_iter().collect();
    counts.sort();
    println!("regions per Biome: {counts:?}");
    let beside: HashMap<RegionId, Vec<RegionId>> = unique
        .iter()
        .map(|&region| (region, neighbours(&world, region)))
        .collect();
    let (mut same, mut pairs) = (0, 0);
    for (&region, biome) in &biomes {
        for neighbour in &beside[&region] {
            if let Some(other) = biomes.get(neighbour) {
                pairs += 1;
                if other.recipe.key == biome.recipe.key {
                    same += 1;
                }
            }
        }
    }
    println!(
        "neighbours sharing a Biome: {same} of {pairs} ({:.0} %)",
        100.0 * f64::from(same) / f64::from(pairs.max(1))
    );

    // Patches: neighbouring regions of one Biome joined up. Patches cut by
    // the edge of the map count only their part inside it.
    let mut patch_of: HashMap<RegionId, usize> = HashMap::new();
    let mut patches: Vec<(&str, usize)> = Vec::new();
    let mut ordered: Vec<RegionId> = biomes.keys().copied().collect();
    ordered.sort_by_key(|r| r.0);
    for start in ordered {
        if patch_of.contains_key(&start) {
            continue;
        }
        let key: &str = &biomes[&start].recipe.key;
        let (index, mut size, mut todo) = (patches.len(), 0, vec![start]);
        patch_of.insert(start, index);
        while let Some(region) = todo.pop() {
            size += 1;
            for &n in &beside[&region] {
                if biomes.get(&n).is_some_and(|b| b.recipe.key == key) && !patch_of.contains_key(&n)
                {
                    patch_of.insert(n, index);
                    todo.push(n);
                }
            }
        }
        patches.push((key, size));
    }
    for (key, _) in &counts {
        let sizes: Vec<usize> = patches
            .iter()
            .filter(|(k, _)| k == key)
            .map(|&(_, s)| s)
            .collect();
        let lone = sizes.iter().filter(|&&s| s == 1).count();
        let total: usize = sizes.iter().sum();
        println!(
            "{key}: {} patches, mean {:.1} regions, largest {}, {lone} lone regions ({:.0} %)",
            sizes.len(),
            total as f64 / sizes.len().max(1) as f64,
            sizes.iter().max().unwrap_or(&0),
            100.0 * lone as f64 / total.max(1) as f64,
        );
    }

    // The land in the middle, with one more row and column for its slopes.
    let mut land = Image::new(args.size, args.land_km * 1000.0, args.centre_km * 1000.0);
    let land_owners: Vec<RegionId> = (0..args.size * args.size)
        .map(|k| world.region_at(land.position(k % args.size, k / args.size)))
        .collect();
    let mut regions: Vec<RegionId> = land_owners.clone();
    regions.sort_by_key(|r| r.0);
    regions.dedup();
    let started = Instant::now();
    let step = land.span / land.size as f64;
    let side = land.size + 1;
    let heights = heights(&world, land.position(0, 0), step, side)?;
    println!(
        "land over {} regions sampled in {:.1} s",
        regions.len(),
        started.elapsed().as_secs_f64()
    );

    // Shade the land from the north-west, tinted by Biome.
    let land_biomes: HashMap<RegionId, _> = regions
        .iter()
        .copied()
        .zip(world.biomes(&regions))
        .collect();
    let light = Vec3::new(-1.0, 1.5, -1.0).normalize();
    for k in 0..land.size * land.size {
        let (i, j) = (k % land.size, k / land.size);
        let h = heights[j * side + i];
        let dx = heights[j * side + i + 1] - h;
        let dz = heights[(j + 1) * side + i] - h;
        let normal = Vec3::new(-dx, step as f32, -dz).normalize();
        let lit = 0.35 + 0.65 * normal.dot(light).max(0.0);
        let biome = &land_biomes[&land_owners[k]];
        let c = biome_colour(&biome.recipe.key) * lit;
        let edge = (i + 1 < land.size && land_owners[k + 1] != land_owners[k])
            || (j + 1 < land.size && land_owners[k + land.size] != land_owners[k]);
        land.pixels[k] = if edge { c * 0.5 } else { c };
    }
    land.write(&args.dir.join("land.ppm"))?;
    println!("wrote {}", args.dir.display());
    Ok(())
}
