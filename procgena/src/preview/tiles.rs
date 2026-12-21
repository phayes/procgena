//! World-grid cache of the solid layers. Generate with the normal placement
//! halo, then keep only owned copies. Never use the camera to choose seeds.
use super::biome::{Region, Survey};
use glam::{DVec2, Mat4, Vec2, Vec3};
use procgena_biome::{
    Algorithm, Biome, CachedFootprints, EcotopePlacement, PlacementArea, PlacementInput,
};
use procgena_core::{AddressPrefix, ChildKey, Ground};
use procgena_gpu::Specimen;
use std::{
    collections::BTreeMap,
    sync::atomic::{AtomicBool, AtomicUsize, Ordering},
};

pub const SIDE: f64 = 128.;

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Key(AddressPrefix, ChildKey, u32);

/// An instancing batch has one stable pick label and specimen seed.
pub struct Instances {
    pub cover: bool,
    pub item: Specimen,
    pub flora_id: Option<procgena_core::SpecimenId>,
    pub label: String,
    pub matrices: Vec<[f32; 16]>,
}

// Keep the full identity for caching, even when two slots map to the same
// six-digit generator seed.
pub(super) fn slot_identity(
    layer: &procgena_biome::PlacedLayer,
    key: &ChildKey,
    slot: u32,
) -> (u32, Option<procgena_core::SpecimenId>) {
    let seed = layer.variant_seed(key, slot);
    if let procgena_biome::AssetOptions::Flora(o) = layer.settings.entries[key].asset.options() {
        (
            procgena_flora::slot_seed(seed),
            Some(o.specimen_id(layer.specimen_seed(key), slot)),
        )
    } else {
        (seed, None)
    }
}

struct Cluster {
    flora_id: Option<procgena_core::SpecimenId>,
    seed: u32,
    transforms: Vec<Mat4>,
}
type Groups = BTreeMap<Key, Cluster>;

fn group(placed: &EcotopePlacement) -> Groups {
    let mut groups = Groups::new();
    for layer in placed.layers() {
        for (name, entry) in &layer.settings.entries {
            let mut slots = vec![Vec::new(); entry.placement.variants as usize];
            for copy in layer.copies().iter().filter(|c| c.entry == *name) {
                slots[copy.variant as usize].push(Mat4::from(copy.transform));
            }
            for (slot, transforms) in slots.into_iter().enumerate().filter(|(_, v)| !v.is_empty()) {
                let slot = slot as u32;
                let (seed, flora_id) = slot_identity(layer, name, slot);
                groups.insert(
                    Key(layer.prefix, name.clone(), slot),
                    Cluster {
                        seed,
                        flora_id,
                        transforms,
                    },
                );
            }
        }
    }
    groups
}

struct Tile {
    centre: DVec2,
    footprints: CachedFootprints,
    groups: Groups,
}

#[derive(Default)]
pub struct Tiles {
    tiles: Vec<Tile>,
}

fn tile_centres(region: &Region, max_cell: f64) -> Vec<DVec2> {
    let boundary = &region.terrain().region().boundary;
    // Ownership follows the cell corner, but the jittered candidate may
    // lie up to a cell beyond the tile. Each retained tile computes its
    // own spacing halo, so outside tiles cannot affect its decisions.
    let reach = (SIDE * 0.5 + max_cell) * std::f64::consts::SQRT_2;
    let (lo, hi) = (
        (region.centre - region.span * 0.5 - max_cell) / SIDE,
        (region.centre + region.span * 0.5) / SIDE,
    );
    let mut centres = Vec::new();
    for z in lo.y.floor() as i32..hi.y.ceil() as i32 {
        for x in lo.x.floor() as i32..hi.x.ceil() as i32 {
            let centre = (DVec2::new(x.into(), z.into()) + 0.5) * SIDE;
            if boundary.contains(centre) || boundary.distance_to_border(centre) <= reach {
                centres.push(centre);
            }
        }
    }
    centres
}

impl Tiles {
    pub fn populate(
        mut biome: Biome,
        region: &Region,
        seed: u32,
        stop: &AtomicBool,
    ) -> Result<Self, String> {
        // Cover never supplies footprints. Keep even the now-empty rules
        // because they still negotiate the very same landform transitions.
        for rule in &mut biome.ecotope_rules {
            rule.ecotope
                .layers
                .retain(|_, l| l.algorithm == Algorithm::Points);
        }
        if biome
            .ecotope_rules
            .iter()
            .all(|r| r.ecotope.layers.is_empty())
        {
            return Ok(Self::default());
        }
        let placer = region.placement.placer(&biome)?;
        let max_cell = biome
            .ecotope_rules
            .iter()
            .flat_map(|r| r.ecotope.layers.values())
            .map(|l| procgena_core::placement::lattice::Lattice::new(l.cell).cell_metres())
            .fold(0., f32::max);
        let centres = tile_centres(region, f64::from(max_cell));
        let next = AtomicUsize::new(0);
        let workers = std::thread::available_parallelism()
            .map_or(1, usize::from)
            .saturating_sub(2)
            .clamp(1, 8);
        #[cfg(test)]
        let workers = std::env::var("PROCGENA_BENCH_WORKERS")
            .ok()
            .and_then(|s| s.parse::<usize>().ok())
            .map_or(workers, |n| n.clamp(1, 16));
        let mut tiles = std::thread::scope(|scope| {
            let mut tasks = Vec::new();
            let work = || -> Result<Vec<(usize, Tile)>, String> {
                let mut tiles = Vec::new();
                while !stop.load(Ordering::Relaxed) {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(&centre) = centres.get(i) else {
                        break;
                    };
                    let area = PlacementArea::new(centre, Vec2::splat(SIDE as f32));
                    let request = PlacementInput::new(region.terrain(), area, seed);
                    let placed = placer.place(request)?;
                    let groups = group(&placed);
                    if !groups.is_empty() {
                        tiles.push((
                            i,
                            Tile {
                                centre,
                                groups,
                                footprints: CachedFootprints::from_placement(&placed),
                            },
                        ));
                    }
                }
                Ok(tiles)
            };
            for _ in 0..workers {
                tasks.push(scope.spawn(work));
            }
            let mut all = Vec::new();
            for task in tasks {
                all.extend(task.join().map_err(|_| "Biome placement task stopped")??);
            }
            Ok::<_, String>(all)
        })?;
        tiles.sort_unstable_by_key(|t| t.0);
        Ok(Self {
            tiles: tiles.into_iter().map(|(_, t)| t).collect(),
        })
    }

    pub fn count(&self) -> usize {
        self.tiles
            .iter()
            .flat_map(|t| t.groups.values())
            .map(|c| c.transforms.len())
            .sum()
    }

    /// Extract just the tiles intersecting this working set. Re-seat the
    /// roots on the displayed triangles while preserving horizontal position.
    pub fn instances(
        &self,
        biome: &Biome,
        survey: &Survey,
        seed: u32,
    ) -> Result<Vec<Instances>, String> {
        let mut layers = BTreeMap::new();
        let mut cover = biome.clone();
        for r in &biome.ecotope_rules {
            for (key, layer) in &r.ecotope.layers {
                layers.insert((r.key.salt(), key.salt()), (&r.key, key, layer));
            }
        }
        for r in &mut cover.ecotope_rules {
            r.ecotope
                .layers
                .retain(|_, l| l.algorithm == Algorithm::Cover);
        }
        let mut cached = CachedFootprints::default();
        let mut groups: Groups = Groups::new();
        for tile in &self.tiles {
            if (tile.centre - survey.centre).abs().max_element() > (SIDE + survey.span) * 0.5 + 32.
            {
                continue;
            }
            cached.include(&tile.footprints);
            for (key, cluster) in &tile.groups {
                let (_, _, layer) = layers[&(key.0.ecotope, key.0.layer)];
                let sink = layer.entries[&key.1].placement.sink;
                let group = groups.entry(key.clone()).or_insert_with(|| Cluster {
                    seed: cluster.seed,
                    flora_id: cluster.flora_id,
                    transforms: Vec::new(),
                });
                for &m in &cluster.transforms {
                    let p = tile.centre + DVec2::new(m.w_axis.x.into(), m.w_axis.z.into());
                    let local = p - survey.centre;
                    if local.abs().max_element() >= survey.span * 0.5 {
                        continue;
                    }
                    let mut matrix = m;
                    matrix.w_axis =
                        Vec3::new(local.x as f32, survey.height(p) - sink, local.y as f32)
                            .extend(1.);
                    group.transforms.push(matrix);
                }
            }
        }
        // Apply the cached solid footprints in the same order as the
        // Ecotope evaluator. Dense, footprint-free cover can be sampled.
        groups.extend(group(&survey.placement_cached(
            &cover,
            seed,
            Some(&cached),
        )?));
        let mut ordered = groups.into_iter().collect::<Vec<_>>();
        ordered.sort_by_key(|(k, _)| {
            (
                std::cmp::Reverse(layers[&(k.0.ecotope, k.0.layer)].2.priority),
                k.0,
            )
        });

        let mut batches = Vec::new();
        let delta = (survey.centre - survey.region.centre).as_vec2();
        let offset = Vec3::new(delta.x, -survey.region.origin, delta.y).extend(0.);
        for (Key(prefix, name, _), cluster) in ordered {
            let (rule, key, layer) = layers[&(prefix.ecotope, prefix.layer)];
            let entry = &layer.entries[&name];
            let mut matrices = Vec::new();
            for mut m in cluster.transforms {
                m.w_axis += offset;
                matrices.push(m.to_cols_array());
            }
            if !matrices.is_empty() {
                let item = Specimen {
                    kind: entry.asset.kind(),
                    value: std::sync::Arc::new(entry.asset.settings()),
                }
                .seeded(cluster.seed);
                batches.push(Instances {
                    cover: layer.algorithm == Algorithm::Cover,
                    flora_id: cluster.flora_id,
                    item,
                    label: format!("{rule} / {key} / {name}"),
                    matrices,
                });
            }
        }
        Ok(batches)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use procgena_biome::BiomeRecipe;

    fn fingerprint(cache: &Tiles) -> (String, usize) {
        use sha2::{Digest, Sha256};
        let mut bytes = Sha256::new();
        let mut variants = std::collections::BTreeSet::new();
        for tile in &cache.tiles {
            bytes.update(tile.centre.x.to_le_bytes());
            bytes.update(tile.centre.y.to_le_bytes());
            for (Key(prefix, key, slot), cluster) in &tile.groups {
                variants.insert((prefix, key, slot, cluster.seed));
                for value in [
                    prefix.ecotope,
                    prefix.layer,
                    key.salt(),
                    *slot,
                    cluster.seed,
                ] {
                    bytes.update(value.to_le_bytes());
                }
                for m in &cluster.transforms {
                    bytes.update(bytemuck::bytes_of(&m.to_cols_array()));
                }
            }
        }
        (
            bytes
                .finalize()
                .iter()
                .map(|v| format!("{v:02x}"))
                .collect(),
            variants.len(),
        )
    }

    #[test]
    #[ignore = "benchmarks the complete seeded region"]
    fn measure_regional_population() {
        let runs = std::env::var("PROCGENA_BENCH_RUNS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(1usize)
            .max(1);
        let library = crate::recipes::builtin_library();
        for name in ["pine_glade", "rock_garden"] {
            let recipe = BiomeRecipe::find(&library, name).unwrap();
            let mut timings = Vec::new();
            let mut first = None;
            let mut edits = Vec::new();
            for _ in 0..runs {
                let region = Region::new(&recipe.biome, recipe.default_seed).unwrap();
                let start = std::time::Instant::now();
                let cache = Tiles::populate(
                    recipe.biome.clone(),
                    &region,
                    recipe.default_seed,
                    &AtomicBool::new(false),
                )
                .unwrap();
                let elapsed = start.elapsed();
                timings.push(elapsed);
                let (digest, n) = fingerprint(&cache);
                eprintln!(
                    "{name}: {} tiles, {} solid copies of {n} specimens in {elapsed:?}, {digest}",
                    cache.tiles.len(),
                    cache.count()
                );
                let start = std::time::Instant::now();
                let warm = Tiles::populate(
                    recipe.biome.clone(),
                    &region,
                    recipe.default_seed,
                    &AtomicBool::new(false),
                )
                .unwrap();
                edits.push(start.elapsed());
                assert_eq!(digest, fingerprint(&warm).0);
                assert_eq!(
                    cache.count(),
                    if name == "pine_glade" { 46038 } else { 93973 }
                );
                assert_eq!(n, if name == "pine_glade" { 12 } else { 18 });
                if let Some(original) = &first {
                    assert_eq!(original, &digest)
                }
                first = Some(digest);
            }
            timings.sort();
            edits.sort();
            eprintln!("{name} cached terrain median {:?}", edits[edits.len() / 2]);
            eprintln!("{name} median {:?}", timings[timings.len() / 2]);
        }
    }
}
