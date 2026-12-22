//! World-grid cache of the solid layers. Generate with the normal placement
//! halo, then keep only owned copies. Never use the camera to choose seeds.
use super::biome::{Biomes, Region, Survey};
use glam::{DVec2, Mat4, Vec2, Vec3};
use procgena_biome::{
    Algorithm, CachedFootprints, EcotopePlacement, Layer, PlacementArea, PlacementInput,
};
use procgena_core::{ChildKey, FlatGround, Ground, RegionId};
use procgena_gpu::Specimen;
use procgena_terrain::ChunkKey;
use std::{
    collections::BTreeMap,
    sync::atomic::{AtomicBool, AtomicUsize, Ordering},
};

/// Terrain level for point placement. Each chunk covers a 128 m square.
pub const LEVEL: u8 = 1;

/// Returns the side length of a placement chunk in metres.
pub fn side() -> f64 {
    ChunkKey::size_at(LEVEL)
}

/// Returns the chunk centre in world x and z coordinates, in metres.
fn centre(key: ChunkKey) -> DVec2 {
    (key.min_corner() + key.max_corner()) * 0.5
}

/// Returns the placement square for a level 1 chunk. It includes instances whose placement
/// cells start in the square, even if the instances extend into another chunk.
fn area(key: ChunkKey) -> PlacementArea {
    PlacementArea::new(centre(key), Vec2::splat(side() as f32))
}

/// Returns `biomes` with only the layers that place their instances by `algorithm`:
/// individually at points, or as dense cover.
fn only(biomes: &Biomes, algorithm: Algorithm) -> Biomes {
    // Keep rules even when all their layers are gone. They still affect how neighbouring
    // landforms blend.
    biomes.each(|biome| {
        for rule in &mut biome.ecotope_rules {
            rule.ecotope.layers.retain(|_, l| l.algorithm == algorithm);
        }
    })
}

/// A specimen in the layer of a Biome. Regions of the same Biome share their specimens, so it
/// doesn't tell them apart.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Key {
    layer: LayerKey,
    entry: ChildKey,
    slot: u32,
}

/// A layer of one of the two Biomes shown.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct LayerKey {
    /// Whether it's a layer of the Biome around the centre one, when that differs.
    around: bool,
    /// The salts of its rule and its own key.
    rule: u32,
    layer: u32,
}

/// What [`Instances`] need to know of a layer.
struct Named<'a> {
    label: String,
    layer: &'a Layer,
}

/// Lists every layer of `biomes`.
fn layers(biomes: &Biomes) -> BTreeMap<LayerKey, Named<'_>> {
    let mut layers = BTreeMap::new();
    for (around, biome) in [(false, &biomes.centre), (true, &biomes.around)] {
        for rule in &biome.ecotope_rules {
            for (key, layer) in &rule.ecotope.layers {
                let id = LayerKey {
                    around,
                    rule: rule.key.salt(),
                    layer: key.salt(),
                };
                // The inspector finds a picked instance's rule by the start of its label.
                let side = if around { "Neighbour: " } else { "" };
                let label = format!("{side}{} / {key}", rule.key);
                layers.insert(id, Named { label, layer });
            }
        }
    }
    layers
}

/// A consecutive range of instances in a batch that belong to one chunk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Run {
    /// The chunk containing the corner with the smallest x and z in the placement cell.
    /// The instance's root (its placement point) can lie in a neighbouring chunk.
    pub key: ChunkKey,
    /// Zero-based index of the first instance in the batch's matrix list.
    pub first: u32,
    /// Number of consecutive matrices in this range, always at least one.
    pub count: u32,
}

/// An instancing batch has one stable pick label and specimen seed.
pub struct Instances {
    pub cover: bool,
    pub item: Specimen,
    pub flora_id: Option<procgena_core::SpecimenId>,
    pub label: String,
    pub matrices: Vec<[f32; 16]>,
    /// Ranges of matrices grouped by owning chunk. For regional point placement, the ranges
    /// cover `matrices` in order without gaps or overlaps. Cover and flat Ecotope previews
    /// have no chunk ownership, so this list is empty.
    pub runs: Vec<Run>,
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

/// Groups the copies of `placed` by specimen. `around` tells whether a region holds a Biome
/// other than the centre one.
fn group(placed: &EcotopePlacement, around: impl Fn(RegionId) -> bool) -> Groups {
    let mut groups = Groups::new();
    for layer in placed.layers() {
        let id = LayerKey {
            around: around(layer.prefix.region),
            rule: layer.prefix.ecotope,
            layer: layer.prefix.layer,
        };
        for (name, entry) in &layer.settings.entries {
            let mut slots = vec![Vec::new(); entry.placement.variants as usize];
            for copy in layer.copies().iter().filter(|c| c.entry == *name) {
                slots[copy.variant as usize].push(Mat4::from(copy.transform));
            }
            for (slot, transforms) in slots.into_iter().enumerate().filter(|(_, v)| !v.is_empty()) {
                let slot = slot as u32;
                let key = Key {
                    layer: id,
                    entry: name.clone(),
                    slot,
                };
                let cluster = groups.entry(key).or_insert_with(|| {
                    let (seed, flora_id) = slot_identity(layer, name, slot);
                    Cluster {
                        seed,
                        flora_id,
                        transforms: Vec::new(),
                    }
                });
                cluster.transforms.extend(transforms);
            }
        }
    }
    groups
}

/// The square that limits which instance roots a survey includes.
#[derive(Clone, Copy)]
struct Clip {
    /// World x and z coordinates of the square's centre, in metres.
    centre: DVec2,
    /// Length of each side in metres.
    span: f64,
}

impl Clip {
    /// Returns the world x and z of the root of an instance that `key` owns, or `None` if it
    /// isn't strictly inside the square. Pass its transform relative to the chunk centre.
    fn root(self, key: ChunkKey, transform: &Mat4) -> Option<DVec2> {
        let root = transform.w_axis;
        let p = centre(key) + DVec2::new(root.x.into(), root.z.into());
        ((p - self.centre).abs().max_element() < self.span * 0.5).then_some(p)
    }
}

/// Instances of one specimen within the survey square.
struct Gathered {
    /// Full specimen ID for flora, or `None` for other asset types.
    flora_id: Option<procgena_core::SpecimenId>,
    /// Seed for generating the specimen shared by these instances.
    seed: u32,
    /// Instance transforms with x and z relative to the survey centre.
    transforms: Vec<Mat4>,
    /// Ranges in `transforms` grouped by owning chunk. Empty for cover.
    runs: Vec<Run>,
}

impl Gathered {
    /// Takes the instances as placed over `survey`, owned by no chunk. Leaves out those whose
    /// roots lie beyond the square its region shows.
    fn over(survey: &Survey, mut cluster: Cluster) -> Self {
        let offset = survey.centre - survey.region.centre;
        cluster.transforms.retain(|m| {
            let root = offset + DVec2::new(m.w_axis.x.into(), m.w_axis.z.into());
            root.abs().max_element() < survey.region.span * 0.5
        });
        Self {
            flora_id: cluster.flora_id,
            seed: cluster.seed,
            transforms: cluster.transforms,
            runs: Vec::new(),
        }
    }

    /// Appends one range of instances owned by `key` whose roots fall strictly inside `clip`.
    /// Roots on the boundary are excluded.
    ///
    /// Pass `transforms` relative to the chunk centre. The stored x and z coordinates are
    /// relative to `clip.centre`. Each root sits `sink` metres below the elevation returned
    /// by `height` at its world x and z coordinates.
    fn append(
        &mut self,
        key: ChunkKey,
        transforms: &[Mat4],
        clip: Clip,
        sink: f32,
        height: impl Fn(DVec2) -> f32,
    ) {
        let first = self.transforms.len();
        for &m in transforms {
            let Some(p) = clip.root(key, &m) else {
                continue;
            };
            let local = p - clip.centre;
            let mut matrix = m;
            matrix.w_axis = Vec3::new(local.x as f32, height(p) - sink, local.y as f32).extend(1.);
            self.transforms.push(matrix);
        }
        // Skip the range if clipping removed every instance.
        let count = self.transforms.len() - first;
        if count > 0 {
            self.runs.push(Run {
                key,
                first: first as u32,
                count: count as u32,
            });
        }
    }
}

struct Tile {
    key: ChunkKey,
    footprints: CachedFootprints,
    groups: Groups,
}

impl Tile {
    /// Returns the total number of point instances in this chunk across all specimens.
    fn count(&self) -> usize {
        self.groups.values().map(|c| c.transforms.len()).sum()
    }
}

/// The region's point instances grouped by owning chunk. A survey can include only part
/// of a chunk's placement.
#[derive(Default)]
pub struct Tiles {
    /// Rows run in increasing z order, with x increasing within each row.
    tiles: Vec<Tile>,
}

/// Returns the distance in metres beyond a chunk within which every footprint of its `layers`
/// lies.
fn overhang(layers: &BTreeMap<LayerKey, Named<'_>>) -> f64 {
    let reach = |layer: &Layer| {
        let sizes = layer.entries.values().map(|e| &e.placement);
        let radius = sizes.map(|p| p.radius * p.size[1]).fold(0., f32::max);
        // Leave room for rounding.
        layer.cell + radius + layer.clearance + 0.1
    };
    layers
        .values()
        .map(|l| reach(l.layer))
        .fold(0., f32::max)
        .into()
}

/// Returns the chunks whose points stand in the square `region` shows or can keep cover in it
/// clear, ordered by z then x. Pass the [`overhang`] of their layers.
fn tile_keys(region: &Region, overhang: f64) -> Vec<ChunkKey> {
    // Ownership follows the cell corner, but the jittered candidate may
    // lie up to a cell beyond the tile. Each tile computes its own
    // spacing halo, so outside tiles cannot affect its decisions.
    let lo = (region.centre - region.span * 0.5 - overhang) / side();
    let hi = (region.centre + region.span * 0.5 + overhang) / side();
    (lo.y.floor() as i64..hi.y.ceil() as i64)
        .flat_map(|z| {
            (lo.x.floor() as i64..hi.x.ceil() as i64).map(move |x| ChunkKey::new(x, z, LEVEL))
        })
        .collect()
}

/// Places every layer of `biomes` over `survey`, thinned out when it's wide: a quick first
/// view until [`Tiles`] are ready.
pub fn sampled(biomes: &Biomes, survey: &Survey) -> Result<Vec<Instances>, String> {
    let placed = survey.placement(biomes, None)?;
    let groups = group(&placed, around(biomes, &survey.region));
    let groups = groups
        .into_iter()
        .map(|(k, c)| (k, Gathered::over(survey, c)))
        .collect();
    Ok(batches(&layers(biomes), survey, groups))
}

/// Tells whether a region of `region`'s land holds a Biome other than the centre one.
fn around(biomes: &Biomes, region: &Region) -> impl Fn(RegionId) -> bool + Sync + use<> {
    let (alike, centre) = (biomes.alike(), region.key.id());
    move |id| !alike && id != centre
}

/// Makes the batches of `groups`, whose layers are listed in `layers`. Their transforms are
/// relative to the centre of `survey`.
fn batches(
    layers: &BTreeMap<LayerKey, Named<'_>>,
    survey: &Survey,
    groups: BTreeMap<Key, Gathered>,
) -> Vec<Instances> {
    let mut ordered = groups.into_iter().collect::<Vec<_>>();
    ordered.sort_by_key(|(k, _)| (std::cmp::Reverse(layers[&k.layer].layer.priority), k.layer));

    let delta = (survey.centre - survey.region.centre).as_vec2();
    let offset = Vec3::new(delta.x, -survey.region.origin, delta.y).extend(0.);
    let mut batches = Vec::new();
    for (key, gathered) in ordered {
        if gathered.transforms.is_empty() {
            continue;
        }
        let Named { label, layer } = &layers[&key.layer];
        let asset = &layer.entries[&key.entry].asset;
        let item = Specimen {
            kind: asset.kind(),
            value: std::sync::Arc::new(asset.settings()),
        };
        let matrices = gathered.transforms.into_iter().map(|mut m| {
            m.w_axis += offset;
            m.to_cols_array()
        });
        batches.push(Instances {
            cover: layer.algorithm == Algorithm::Cover,
            flora_id: gathered.flora_id,
            item: item.seeded(gathered.seed),
            label: format!("{label} / {}", key.entry),
            matrices: matrices.collect(),
            runs: gathered.runs,
        });
    }
    batches
}

impl Tiles {
    /// Places the individual instances of `biomes` over the square `region` shows, which they
    /// must [suit](Region::suits). Setting `stop` ends the work early, with tiles missing.
    pub fn populate(biomes: &Biomes, region: &Region, stop: &AtomicBool) -> Result<Self, String> {
        let points = only(biomes, Algorithm::Points);
        let layers = layers(&points);

        if layers.is_empty() {
            return Ok(Self::default());
        }
        let land = region.land(&points);
        // Compare the whole Biomes, which can differ in their cover alone.
        let around = around(biomes, region);
        let keys = tile_keys(region, overhang(&layers));
        let shown = Clip {
            centre: region.centre,
            span: region.span,
        };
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
                    let Some(&key) = keys.get(i) else {
                        break;
                    };
                    let request = PlacementInput::new(&FlatGround, area(key), biomes.seed);
                    let placed = land.place(request)?;
                    let mut groups = group(&placed, &around);
                    // Leave out the instances of an edge chunk that lie beyond the square.
                    groups.retain(|_, cluster| {
                        cluster.transforms.retain(|m| shown.root(key, m).is_some());
                        !cluster.transforms.is_empty()
                    });
                    // Such a chunk can still keep cover in the square clear.
                    let footprints = CachedFootprints::from_placement(&placed);
                    if !groups.is_empty() || !footprints.is_empty() {
                        tiles.push((
                            i,
                            Tile {
                                key,
                                groups,
                                footprints,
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
        self.tiles.iter().map(Tile::count).sum()
    }

    /// Returns the number of point instances `key` owns across the full region, including
    /// those outside the survey. Returns zero if the chunk is absent.
    pub fn owned(&self, key: ChunkKey) -> usize {
        let order = |k: ChunkKey| (k.level, k.z, k.x);
        self.tiles
            .binary_search_by_key(&order(key), |t| order(t.key))
            .map_or(0, |i| self.tiles[i].count())
    }

    /// Extract just the tiles intersecting this working set. Re-seat the
    /// roots on the displayed triangles while preserving horizontal position.
    ///
    /// [`Instances::runs`] identifies the owning chunk for each point instance whose root
    /// falls strictly inside the survey. Compare the total for a chunk across all batches
    /// with [`Tiles::owned`] to see whether the survey includes all its instances.
    pub fn instances(&self, biomes: &Biomes, survey: &Survey) -> Result<Vec<Instances>, String> {
        let layers = layers(biomes);
        // Process one chunk at a time to keep its instances together in each specimen's batch.
        let clip = Clip {
            centre: survey.centre,
            span: survey.span,
        };
        // Cover can stand up to a cell beyond the survey too.
        let margin = 2. * overhang(&layers);
        let mut cached = CachedFootprints::default();
        let mut groups = BTreeMap::<Key, Gathered>::new();
        for tile in &self.tiles {
            if (centre(tile.key) - survey.centre).abs().max_element()
                > (side() + survey.span) * 0.5 + margin
            {
                continue;
            }
            cached.include(&tile.footprints);
            for (key, cluster) in &tile.groups {
                let sink = layers[&key.layer].layer.entries[&key.entry].placement.sink;
                groups
                    .entry(key.clone())
                    .or_insert_with(|| Gathered {
                        seed: cluster.seed,
                        flora_id: cluster.flora_id,
                        transforms: Vec::new(),
                        runs: Vec::new(),
                    })
                    .append(tile.key, &cluster.transforms, clip, sink, |p| {
                        survey.height(p)
                    });
            }
        }
        // Apply the cached solid footprints in the same order as the
        // Ecotope evaluator. Dense, footprint-free cover can be sampled.
        // Place cover across the survey without assigning it to chunks.
        let cover = survey.placement(&only(biomes, Algorithm::Cover), Some(&cached))?;
        let cover = group(&cover, around(biomes, &survey.region));
        groups.extend(
            cover
                .into_iter()
                .map(|(key, cluster)| (key, Gathered::over(survey, cluster))),
        );
        Ok(batches(&layers, survey, groups))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::preview::biome::{Window, built_in};

    fn fingerprint(cache: &Tiles) -> (String, usize) {
        use sha2::{Digest, Sha256};
        let mut bytes = Sha256::new();
        let mut variants = std::collections::BTreeSet::new();
        for tile in &cache.tiles {
            let centre = centre(tile.key);
            bytes.update(centre.x.to_le_bytes());
            bytes.update(centre.y.to_le_bytes());
            for (key, cluster) in &tile.groups {
                variants.insert((key, cluster.seed));
                for value in [
                    u32::from(key.layer.around),
                    key.layer.rule,
                    key.layer.layer,
                    key.entry.salt(),
                    key.slot,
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

    /// Returns an order-sensitive digest and the total instance count. The digest includes
    /// labels, cover flags, seeds, flora IDs and matrices, but omits chunk ownership.
    fn instance_digest(batches: &[Instances]) -> (String, usize) {
        use sha2::{Digest, Sha256};
        let mut bytes = Sha256::new();
        for batch in batches {
            bytes.update(batch.label.as_bytes());
            bytes.update([u8::from(batch.cover)]);
            bytes.update(batch.item.seed().to_le_bytes());
            bytes.update(format!("{:?}", batch.flora_id).as_bytes());
            bytes.update(bytemuck::cast_slice(&batch.matrices));
        }
        (
            bytes
                .finalize()
                .iter()
                .map(|v| format!("{v:02x}"))
                .collect(),
            batches.iter().map(|b| b.matrices.len()).sum(),
        )
    }

    /// Returns the full region and two off-centre windows at increasing levels of detail.
    fn windows() -> [Window; 3] {
        [
            Window::default(),
            Window::at(3, glam::IVec2::new(5, -9)),
            Window::at(5, glam::IVec2::new(-37, 22)),
        ]
    }

    #[test]
    fn a_chunk_is_placed_over_its_own_square() {
        use procgena_core::placement::{Fixed2, FixedRect};
        for (key, low, high) in [
            (ChunkKey::new(0, 0, LEVEL), [0., 0.], [128., 128.]),
            (ChunkKey::new(-1, -1, LEVEL), [-128., -128.], [0., 0.]),
            (ChunkKey::new(-3, 2, LEVEL), [-384., 256.], [-256., 384.]),
        ] {
            let corner = |p: [f64; 2]| Fixed2::from_world(DVec2::from(p));
            assert_eq!(
                area(key).bounds(),
                FixedRect::new(corner(low), corner(high))
            );
        }
    }

    #[test]
    fn gathering_keeps_each_copy_with_its_owner_and_clips_to_the_square() {
        let at = |x: f32, z: f32| {
            Mat4::from_scale_rotation_translation(
                Vec3::splat(2.),
                glam::Quat::from_rotation_y(0.5),
                Vec3::new(x, 7., z),
            )
        };
        let mut gathered = Gathered {
            flora_id: None,
            seed: 0,
            transforms: Vec::new(),
            runs: Vec::new(),
        };
        // Centre a 40 m square on the shared edge. Vary the height along both world axes
        // so a misplaced root also gives the wrong elevation.
        let clip = Clip {
            centre: DVec2::new(0., 64.),
            span: 40.,
        };
        let height = |p: DVec2| (p.x + 2. * p.y) as f32;

        // The western chunk owns the second instance even though its root lies 6 m east
        // of the shared edge at x = 0.
        let west = ChunkKey::new(-1, 0, LEVEL);
        let copies = [at(10., 20.), at(70., -10.), at(44., 0.), at(83.5, 0.)];
        gathered.append(west, &copies, clip, 0.5, height);
        // The northern root falls outside the square, so it contributes no range.
        let north = ChunkKey::new(-1, -1, LEVEL);
        gathered.append(north, &[at(60., 60.)], clip, 0.5, height);
        // The eastern chunk contributes one root inside the square and one on its edge.
        let east = ChunkKey::new(0, 0, LEVEL);
        gathered.append(east, &[at(-60., -10.), at(-44., 0.)], clip, 0.25, height);

        // Exclude both boundary roots at x = -20 m and x = 20 m.
        let run = |key, first, count| Run { key, first, count };
        assert_eq!(gathered.runs, [run(west, 0, 2), run(east, 2, 1)]);
        let roots: Vec<_> = gathered
            .transforms
            .iter()
            .map(|m| m.w_axis.truncate().to_array())
            .collect();
        assert_eq!(
            roots,
            [[6., 113.5, -10.], [19.5, 147., 0.], [4., 111.75, -10.]]
        );
        // Moving the roots must preserve rotation and scale.
        for m in &gathered.transforms {
            assert_eq!(m.x_axis, copies[0].x_axis);
            assert_eq!(m.z_axis, copies[0].z_axis);
        }
    }

    #[test]
    fn every_window_keeps_each_copy_with_the_chunk_of_its_cell_corner() {
        use procgena_core::placement::lattice::Lattice;
        // A 128 m chunk cannot fit a whole number of 0.75 m cells. Some cells cross an edge,
        // so their roots can fall outside the owning chunk.
        let biomes = built_in("pine_glade").each(|biome| {
            for rule in &mut biome.ecotope_rules {
                for layer in rule.ecotope.layers.values_mut() {
                    if layer.algorithm == Algorithm::Points {
                        layer.cell = 0.75;
                    }
                }
            }
        });
        let region = Region::new(&biomes).unwrap();
        let cache = Tiles::populate(&biomes, &region, &AtomicBool::new(false)).unwrap();

        // Repeat placement for the 4 × 4 chunks around the world origin to recover the cell
        // addresses omitted from the cache.
        let land = region.land(&only(&biomes, Algorithm::Points));
        let mut copies = Vec::new();
        let mut addresses = std::collections::HashSet::new();
        for (x, z) in (-2..2).flat_map(|x| (-2..2).map(move |z| (x, z))) {
            let key = ChunkKey::new(x, z, LEVEL);
            let request = PlacementInput::new(&FlatGround, area(key), biomes.seed);
            let placed = land.place(request).unwrap();
            let mut count = 0;
            for layer in placed.layers() {
                let lattice = Lattice::new(layer.settings.cell);
                for copy in layer.copies() {
                    // Check that the cell starts in this chunk and its address occurs only once.
                    let corner = lattice.corner(copy.address.cell).to_world();
                    assert_eq!(ChunkKey::containing(corner, LEVEL), key);
                    assert!(addresses.insert(copy.address), "{key} repeats a copy");
                    let root = copy.transform.translation;
                    copies.push((centre(key) + DVec2::new(root.x.into(), root.z.into()), key));
                    count += 1;
                }
            }
            assert_eq!(cache.owned(key), count, "{key}");
        }

        // Include owners on opposite sides of the origin and at least one root outside
        // its owner's square.
        assert!(copies.iter().any(|(_, k)| k.x < 0 && k.z < 0));
        assert!(copies.iter().any(|(_, k)| k.x >= 0 && k.z >= 0));
        let crossed =
            |&(root, owner): &(DVec2, ChunkKey)| ChunkKey::containing(root, LEVEL) != owner;
        assert!(copies.iter().any(crossed));

        // Search neighbouring centimetre squares for a unique root less than 2 mm away.
        let bucket = |p: DVec2| ((p.x * 100.).floor() as i64, (p.y * 100.).floor() as i64);
        let mut grid = std::collections::HashMap::<_, Vec<usize>>::new();
        for (i, (root, _)) in copies.iter().enumerate() {
            grid.entry(bucket(*root)).or_default().push(i);
        }
        let find = |p: DVec2| {
            let (x, z) = bucket(p);
            let mut found = None;
            for near in (-1..=1).flat_map(|dx| (-1..=1).map(move |dz| (x + dx, z + dz))) {
                for &i in grid.get(&near).into_iter().flatten() {
                    if copies[i].0.distance(p) < 0.002 {
                        assert_eq!(found.replace(i), None, "two copies share a root");
                    }
                }
            }
            found
        };

        // Keep the sample block in view while changing the window size and centre.
        let near_origin = |level: u8, nudge: glam::IVec2| {
            let step = region.span / f64::from(1u32 << level) / 8.;
            Window::at(level, (-region.centre / step).round().as_ivec2() + nudge)
        };
        let mut crossed_seen = 0;
        for window in [
            Window::default(),
            near_origin(2, glam::IVec2::ZERO),
            near_origin(3, glam::IVec2::new(1, -1)),
            near_origin(4, glam::IVec2::new(-2, 3)),
        ] {
            let survey = Survey::sample(region.clone(), &biomes, window, false).unwrap();
            let batches = cache.instances(&biomes, &survey).unwrap();
            let mut seen = vec![0; copies.len()];
            let mut submitted = BTreeMap::<ChunkKey, usize>::new();
            for batch in &batches {
                // Only cover batches should have no owning chunks.
                assert_eq!(batch.cover, batch.runs.is_empty(), "{}", batch.label);
                if batch.cover {
                    continue;
                }
                // Check that the ranges cover the batch in order without gaps or overlaps.
                let mut next = 0;
                for run in &batch.runs {
                    assert_eq!(run.first, next);
                    assert!(run.count > 0);
                    next += run.count;
                    *submitted.entry(run.key).or_default() += run.count as usize;
                    // Compare each matched root's owner with the chunk where its cell starts.
                    for m in &batch.matrices[run.first as usize..next as usize] {
                        let root = region.centre + DVec2::new(m[12].into(), m[14].into());
                        if let Some(i) = find(root) {
                            assert_eq!(run.key, copies[i].1, "{window:?} {root}");
                            seen[i] += 1;
                            crossed_seen += usize::from(crossed(&copies[i]));
                        }
                    }
                }
                assert_eq!(next as usize, batch.matrices.len(), "{}", batch.label);
            }

            // Reject duplicates everywhere. Check inclusion only for roots more than 1 cm
            // from the window edge to allow for rounding.
            let mut inside = 0;
            for ((root, _), &n) in copies.iter().zip(&seen) {
                let off = (*root - survey.centre).abs().max_element() - survey.span * 0.5;
                assert!(n <= 1, "{window:?} {root} submitted {n} times");
                if off.abs() > 0.01 {
                    assert_eq!(n, usize::from(off < 0.), "{window:?} {root}");
                }
                inside += n;
            }
            assert!(inside > 0, "{window:?} shows none of the block");

            // The full view includes every instance. Each smaller window should omit at least
            // one instance from a chunk it still shows.
            for (&key, &n) in &submitted {
                assert!(n <= cache.owned(key), "{key}");
            }
            let complete = submitted.iter().filter(|(k, n)| **n == cache.owned(**k));
            if window == Window::default() {
                assert_eq!(complete.count(), submitted.len());
                assert_eq!(submitted.values().sum::<usize>(), cache.count());
            } else {
                assert!(
                    complete.count() < submitted.len(),
                    "{window:?} cuts no chunk"
                );
            }
        }
        assert!(crossed_seen > 0);
    }

    #[test]
    fn a_different_biome_around_the_centre_has_batches_of_its_own() {
        // Both Biomes have the same rules, and differ only in their cover.
        let alike = built_in("pine_glade");
        let mut other = (*alike.centre).clone();
        for rule in &mut other.ecotope_rules {
            for layer in rule.ecotope.layers.values_mut() {
                if layer.algorithm == Algorithm::Cover {
                    for entry in layer.entries.values_mut() {
                        entry.placement.density *= 0.5;
                    }
                }
            }
        }
        let mixed = Biomes {
            around: std::sync::Arc::new(other),
            ..alike.clone()
        };
        let region = Region::new(&alike).unwrap();
        assert!(region.suits(&mixed));
        let labels = |biomes: &Biomes| {
            let tiles = Tiles::populate(biomes, &region, &AtomicBool::new(false)).unwrap();
            let survey = Survey::sample(region.clone(), biomes, Window::default(), false).unwrap();
            let batches = tiles.instances(biomes, &survey).unwrap();
            let points = batches.iter().filter(|b| !b.cover);
            let total: usize = points.map(|b| b.matrices.len()).sum();
            assert_eq!(total, tiles.count());
            let labels: Vec<_> = batches.into_iter().map(|b| (b.label, b.cover)).collect();
            (labels, total)
        };

        // Regions of one Biome share their batches, one for each specimen.
        let (own, count) = labels(&alike);
        assert!(own.iter().all(|(label, _)| !label.starts_with("Neighbour")));
        // A different one gets its own, for its points as well as its cover.
        let (both, same_count) = labels(&mixed);
        assert_eq!(count, same_count);
        for cover in [false, true] {
            let theirs =
                |(label, c): &&(String, bool)| *c == cover && label.starts_with("Neighbour: ");
            assert!(both.iter().any(|b| theirs(&b)));
        }
    }

    #[test]
    fn cached_points_clear_the_same_cover_as_points_placed_with_it() {
        // A few pines anywhere, each keeping 38 m around it clear.
        let biomes = built_in("pine_glade").each(|biome| {
            for rule in &mut biome.ecotope_rules {
                rule.landforms.clear();
                for layer in rule.ecotope.layers.values_mut() {
                    if layer.algorithm == Algorithm::Points {
                        (layer.cell, layer.clearance) = (4., 32.);
                        for entry in layer.entries.values_mut() {
                            entry.placement.density = 0.00005;
                            entry.placement.size = [1.; 2];
                            entry.placement.radius = 6.;
                        }
                    }
                }
            }
        });
        let region = Region::new(&biomes).unwrap();
        let tiles = Tiles::populate(&biomes, &region, &AtomicBool::new(false)).unwrap();
        let (mut standing, mut cleared) = (0, 0);
        for (x, z) in [(0, 0), (3, 1), (-200, 40), (256, 0), (0, -256), (-256, 256)] {
            let window = Window::at(6, glam::IVec2::new(x, z));
            let survey = Survey::sample(region.clone(), &biomes, window, false).unwrap();
            assert!(survey.span < 64.);
            let cover = |batches: Vec<Instances>| {
                let cover = batches.into_iter().filter(|b| b.cover);
                let mut all: Vec<_> = cover
                    .flat_map(|b| b.matrices)
                    .map(|m| m.map(f32::to_bits))
                    .collect();
                all.sort_unstable();
                all
            };
            let cached = cover(tiles.instances(&biomes, &survey).unwrap());
            assert!(
                cached == cover(sampled(&biomes, &survey).unwrap()),
                "{x}, {z}"
            );
            let bare = cover(sampled(&only(&biomes, Algorithm::Cover), &survey).unwrap());
            standing += cached.len();
            cleared += bare.len() - cached.len();

            // Nothing stands beyond the ground shown, which half of the
            // windows on an edge lie beyond.
            for m in &bare {
                let root = [m[12], m[14]].map(f32::from_bits);
                assert!(root.iter().all(|v| f64::from(v.abs()) < region.span * 0.5));
            }
        }
        assert!(standing > 0 && cleared > 0, "{standing}, {cleared}");
    }

    #[test]
    fn a_glade_among_rock_gardens_has_the_cover_of_both() {
        let mixed = Biomes {
            around: built_in("rock_garden").centre,
            ..built_in("pine_glade")
        };
        let region = Region::new(&mixed).unwrap();
        let tiles = Tiles::populate(&mixed, &region, &AtomicBool::new(false)).unwrap();
        for zoom in [1., 256.] {
            let window = region.window(
                crate::preview::View {
                    zoom,
                    ..Default::default()
                },
                [1600, 900],
            );
            let survey = Survey::sample(region.clone(), &mixed, window, false).unwrap();
            let batches = tiles.instances(&mixed, &survey).unwrap();
            assert!(batches.iter().any(|b| !b.cover));
            if zoom == 1. {
                let theirs = |b: &&Instances| b.label.starts_with("Neighbour: ");
                assert!(batches.iter().any(|b| b.cover && theirs(&b)));
                assert!(batches.iter().any(|b| b.cover && !theirs(&b)));
            }
        }
    }

    #[test]
    #[ignore = "prints digests of what each survey window submits"]
    fn measure_regional_instances() {
        for name in ["pine_glade", "rock_garden"] {
            let biomes = built_in(name);
            let region = Region::new(&biomes).unwrap();
            let cache = Tiles::populate(&biomes, &region, &AtomicBool::new(false)).unwrap();
            let (digest, variants) = fingerprint(&cache);
            eprintln!(
                "{name}: {} tiles, {} solid copies of {variants} specimens, {digest}",
                cache.tiles.len(),
                cache.count()
            );
            for window in windows() {
                let survey = Survey::sample(region.clone(), &biomes, window, false).unwrap();
                let batches = cache.instances(&biomes, &survey).unwrap();
                let (digest, n) = instance_digest(&batches);
                eprintln!(
                    "{name} {window:?}: {} batches, {n} instances, {digest}",
                    batches.len()
                );
            }
        }
    }

    #[test]
    #[ignore = "benchmarks the complete seeded region"]
    fn measure_regional_population() {
        let runs = std::env::var("PROCGENA_BENCH_RUNS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(1usize)
            .max(1);
        for name in ["pine_glade", "rock_garden"] {
            let biomes = built_in(name);
            let mut timings = Vec::new();
            let mut first = None;
            let mut edits = Vec::new();
            for _ in 0..runs {
                let region = Region::new(&biomes).unwrap();
                let start = std::time::Instant::now();
                let cache = Tiles::populate(&biomes, &region, &AtomicBool::new(false)).unwrap();
                let elapsed = start.elapsed();
                timings.push(elapsed);
                let (digest, n) = fingerprint(&cache);
                eprintln!(
                    "{name}: {} tiles, {} solid copies of {n} specimens in {elapsed:?}, {digest}",
                    cache.tiles.len(),
                    cache.count()
                );
                // Changes that only make placement faster must keep these.
                let expected = if name == "pine_glade" {
                    "4b352733c090fc5b"
                } else {
                    "0bfc615234d7ec39"
                };
                assert!(digest.starts_with(expected), "{digest}");
                let start = std::time::Instant::now();
                let warm = Tiles::populate(&biomes, &region, &AtomicBool::new(false)).unwrap();
                edits.push(start.elapsed());
                assert_eq!(digest, fingerprint(&warm).0);
                assert_eq!(
                    cache.count(),
                    if name == "pine_glade" { 113008 } else { 187102 }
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
