//! Render two shaded maps to see how a World's ground blends across region
//! borders. You need a GPU that supports compute shaders.
//!
//! ```bash
//! cargo run --release -p procgena_terrain_gpu --example blended_world \
//!     -- target/blended_world
//! ```
//!
//! The optional last argument is the output directory. It defaults to
//! `target/blended_world`. Open `blended_seed1.ppm` and `blended_seed2.ppm`
//! in a viewer that supports binary PPM images. Each map covers 4 km × 4 km
//! around the World origin at 4 m per pixel.
//!
//! The maps use the default World layout and built-in terrain recipes.
//! Colours mix in the same proportions as the regions' heights. Several
//! recipes share each colour, so a blend can be visible only in the shading.
//! The reported percentage counts pixels where more than one region
//! contributes, even if the recipes match.
//!
//! For comparison, run the `seam_spike` example in `procgena_terrain` with
//! `shipped` as its second argument. It uses the same seeds and framing, but
//! follows stored borders and includes rivers, ponds and roads.

#[path = "../tests/builtin/mod.rs"]
mod builtin;

use std::collections::HashMap;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use futures_lite::future::block_on;
use glam::{DVec2, Vec3};
use procgena_terrain::lookup::{self, BlendSource, Warp};
use procgena_terrain::{
    Elevation, RegionGraph, RegionId, RegionKey, TerrainOptions, WorldTerrain, WorldTerrainOptions,
};
use procgena_terrain_gpu::Generator;
use wgpu::{BufferUsages, Device, Queue};

/// Number of pixels along each side of the square map.
const PIXELS: u32 = 1000;
/// Distance in metres between adjacent samples along either axis.
const STEP: f64 = 4.0;

/// Tiles per side. Sampling one tile at a time limits GPU memory use.
const TILES: u32 = 2;

/// Recipe colours, repeated in order across the built-in recipes.
const TINTS: [Vec3; 3] = [
    Vec3::new(0.75, 0.9, 0.6),
    Vec3::new(0.85, 0.8, 0.95),
    Vec3::new(0.95, 0.85, 0.6),
];

/// Returns the index in `builtin::KEYS` for this region. The same region ID
/// always selects the same recipe.
fn recipe_index(region: RegionId) -> usize {
    let hash = region.0.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 40;
    hash as usize % builtin::KEYS.len()
}

/// Creates a World with the given seed, the default region layout and a
/// built-in terrain recipe for each region.
fn world(seed: u32) -> WorldTerrain {
    let recipes: Vec<TerrainOptions> = builtin::KEYS.map(builtin::options).to_vec();
    let source =
        move |region: RegionId, _: DVec2, _: &Elevation| recipes[recipe_index(region)].clone();
    let options = WorldTerrainOptions {
        seed,
        ..WorldTerrainOptions::default()
    };
    WorldTerrain::new(options, Arc::new(source)).expect("the default world is valid")
}

/// Returns the world coordinates in metres of column `i`, row `j`. Pixel
/// (500, 500) lies at the origin.
fn position(i: u32, j: u32) -> DVec2 {
    (DVec2::new(f64::from(i), f64::from(j)) - f64::from(PIXELS / 2)) * STEP
}

/// Returns one blended ground height in metres per pixel, in row order. Fails
/// if GPU sampling or readback fails or any height is non-finite.
fn heights(
    device: &Device,
    queue: &Queue,
    generator: &Generator,
    world: &WorldTerrain,
) -> Result<Vec<f32>, Box<dyn Error>> {
    let side = PIXELS / TILES;
    let mut heights = vec![0.0; (PIXELS * PIXELS) as usize];
    for tile in 0..TILES * TILES {
        let (column, row) = (tile % TILES * side, tile / TILES * side);

        // Copy the GPU samples into a buffer the CPU can read.
        let mut encoder = device.create_command_encoder(&Default::default());
        let first = position(column, row);
        let sampled =
            generator.sample_blended_area(&mut encoder, world, first, STEP, side, side)?;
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

        // Use the first value of each pair. The ground height already
        // includes the World elevation stored in the second value.
        let mapped = staging.get_mapped_range(..)?;
        let samples: &[[f32; 2]] = bytemuck::cast_slice(&mapped);
        for (k, sample) in samples.iter().enumerate() {
            let (i, j) = (column + k as u32 % side, row + k as u32 / side);
            if !sample[0].is_finite() {
                return Err(format!("the ground at pixel ({i}, {j}) is {}", sample[0]).into());
            }
            heights[(j * PIXELS + i) as usize] = sample[0];
        }
    }
    Ok(heights)
}

/// Caches each region's blend width in metres and its recipe colour.
struct Regions<'a> {
    world: &'a WorldTerrain,
    known: HashMap<RegionKey, (f64, Vec3)>,
}

impl Regions<'_> {
    fn of(&mut self, key: RegionKey) -> (f64, Vec3) {
        *self.known.entry(key).or_insert_with(|| {
            let terrain =
                BlendSource::terrain(self.world, key).expect("built-in recipes are valid");
            let tint = TINTS[recipe_index(key.id()) % TINTS.len()];
            (f64::from(terrain.edges.blend), tint)
        })
    }

    /// Returns the mixed colour at world point `p` in metres and whether more
    /// than one region contributes, even if their colours match.
    fn tint(&mut self, graph: &RegionGraph, warp: &Warp, p: DVec2) -> (Vec3, bool) {
        let at = p + warp.displacement(p);
        let listed = lookup::candidates(graph, at, 0.0, f64::INFINITY, |key| {
            Ok::<_, std::convert::Infallible>(self.of(key).0)
        })
        .expect("the image lies within the graph");
        let shares = lookup::weights(&listed, at);
        let tint = listed
            .iter()
            .zip(&shares)
            .map(|(region, &share)| self.of(region.key).1 * share as f32)
            .sum();
        (
            tint,
            shares.iter().filter(|&&share| share > 0.0).count() > 1,
        )
    }
}

/// Writes a shaded binary PPM to `path`, replacing any existing file. Pass
/// one height in metres per pixel in row order.
fn write(path: &Path, world: &WorldTerrain, heights: &[f32]) -> Result<(), Box<dyn Error>> {
    let light = Vec3::new(-0.5, 0.8, -0.4).normalize();
    let warp = Warp::new(BlendSource::seed(world), &world.graph().options().warp)?;
    let mut regions = Regions {
        world,
        known: HashMap::new(),
    };
    let mut blended = 0;
    let mut bytes = format!("P6\n{PIXELS} {PIXELS}\n255\n").into_bytes();
    for j in 0..PIXELS {
        for i in 0..PIXELS {
            // Estimate the surface slope from neighbouring heights to work
            // out how much light reaches this pixel.
            let h = |di: i32, dj: i32| {
                let x = (i as i32 + di).clamp(0, PIXELS as i32 - 1) as u32;
                let z = (j as i32 + dj).clamp(0, PIXELS as i32 - 1) as u32;
                heights[(z * PIXELS + x) as usize]
            };
            let dx = (h(1, 0) - h(-1, 0)) / (2.0 * STEP as f32);
            let dz = (h(0, 1) - h(0, -1)) / (2.0 * STEP as f32);
            let normal = Vec3::new(-dx, 1.0, -dz).normalize();
            let shade = 0.25 + 0.75 * normal.dot(light).max(0.0);

            let (tint, shared) = regions.tint(world.graph(), &warp, position(i, j));
            blended += u32::from(shared);
            bytes.extend(
                (tint * shade * 255.0)
                    .to_array()
                    .map(|c| c.clamp(0.0, 255.0) as u8),
            );
        }
    }
    fs::write(path, bytes)?;

    let (low, high) = heights
        .iter()
        .fold((f32::INFINITY, f32::NEG_INFINITY), |(low, high), &h| {
            (low.min(h), high.max(h))
        });
    println!(
        "{}: ground from {low:.1} to {high:.1} m, {:.0}% of it in a blend",
        path.display(),
        100.0 * f64::from(blended) / f64::from(PIXELS * PIXELS)
    );
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let dir = PathBuf::from(
        std::env::args()
            .nth(1)
            .unwrap_or_else(|| "target/blended_world".into()),
    );
    fs::create_dir_all(&dir)?;
    let adapter = block_on(wgpu::Instance::default().request_adapter(&Default::default()))?;
    let (device, queue) = block_on(adapter.request_device(&Default::default()))?;
    let generator = Generator::new(&device)?;
    for seed in [1, 2] {
        let world = world(seed);
        let heights = heights(&device, &queue, &generator, &world)?;
        write(
            &dir.join(format!("blended_seed{seed}.ppm")),
            &world,
            &heights,
        )?;
    }
    Ok(())
}
