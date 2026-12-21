//! Writes shaded relief images of a World's blended ground, to judge by
//! eye how its regions meet.
//!
//! ```bash
//! cargo run --release -p procgena_terrain_gpu --example blended_world -- target/blended_world
//! ```
//!
//! Each image is a binary PPM of the default world layout (regions 2 km
//! wide, the default warp and world elevation) with the built-in recipes
//! mixed region by region, for seeds 1 and 2. It covers 4 km square at 4 m
//! a pixel, tinted by recipe, with the tints mixed where recipes blend.
//!
//! `procgena_terrain`'s `seam_spike` example, run with `shipped`, draws the
//! same worlds with the same recipes, framing and tints, joined along
//! stored borders. The borders themselves fall in different places, and
//! only that example draws rivers, ponds and roads.
//!
//! Needs a GPU that runs compute shaders.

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

/// Image size in pixels, and metres per pixel.
const PIXELS: u32 = 1000;
const STEP: f64 = 4.0;

/// The image is sampled in this many tiles a side, to keep each request
/// within a modest GPU's storage limits.
const TILES: u32 = 2;

/// Region tints, by recipe.
const TINTS: [Vec3; 3] = [
    Vec3::new(0.75, 0.9, 0.6),
    Vec3::new(0.85, 0.8, 0.95),
    Vec3::new(0.95, 0.85, 0.6),
];

/// The built-in recipe for `region`, by a hash of its id: its index in
/// [`builtin::KEYS`].
fn recipe_index(region: RegionId) -> usize {
    let hash = region.0.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 40;
    hash as usize % builtin::KEYS.len()
}

/// The default world layout seeded with `seed`, each region holding a
/// built-in recipe.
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

/// The world position of pixel (`i`, `j`), in metres. The image is centred
/// on the origin.
fn position(i: u32, j: u32) -> DVec2 {
    (DVec2::new(f64::from(i), f64::from(j)) - f64::from(PIXELS / 2)) * STEP
}

/// The blended ground height of every pixel, row by row.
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

        // Sample the tile, and copy it somewhere it can be read from.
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

        // Each sample is its ground height, then the world elevation.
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

/// Each region's blend width in metres and its tint, looked up once.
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

    /// The tint at `p`: each region's own, mixed as the ground is. Also
    /// whether more than one region has a share there.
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

/// Writes `heights` as a shaded relief image of `world`.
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
            // Normal from neighbouring samples.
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
