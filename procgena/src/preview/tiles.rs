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
    ops::Range,
    sync::{
        OnceLock,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
};
use wgpu::{Buffer, BufferUsages, Device, util, util::DeviceExt};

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

/// A consecutive range of instances that belong to one chunk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Run {
    /// The chunk containing the corner with the smallest x and z in the placement cell.
    /// The instance's root (its placement point) can lie in a neighbouring chunk.
    pub key: ChunkKey,
    /// Zero-based index of the first instance.
    pub first: u32,
    /// Number of consecutive instances in this range, always at least one.
    pub count: u32,
}

/// An instancing batch has one stable pick label and specimen seed.
pub struct Instances {
    pub cover: bool,
    pub item: Specimen,
    pub flora_id: Option<procgena_core::SpecimenId>,
    pub label: String,
    pub copies: Copies,
}

/// Where the transforms of a batch come from.
pub enum Copies {
    /// Transforms in metres from the region's centre and origin height.
    Listed(Vec<[f32; 16]>),
    /// Rows that the GPU fills in from a [`Seating`].
    Seated {
        rows: Range<u32>,
        /// How many of the rows hold a copy inside the window, at least one.
        shown: u32,
        /// The largest scale of any copy inside the window.
        max_scale: f32,
    },
}

/// A copy as placed: the three axes of its transform, then its root in metres from the centre
/// of the chunk that owns it.
type Placed = [f32; 12];

/// Copies of one specimen that one chunk owns, as the GPU reads them. Keep the layout in step
/// with `Run` in `shaders/solids.wesl`.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct SeatRun {
    /// The window's edges from the chunk's centre in x and z. A root is inside if it lies
    /// strictly between them.
    low: [f32; 2],
    high: [f32; 2],
    /// The chunk's centre from the region's centre in x and z.
    offset: [f32; 2],
    /// Where the chunk's centre lies on the survey's grid: a sample, and the part of a step
    /// beyond it.
    fraction: [f32; 2],
    cell: [i32; 2],
    /// The first copy in [`Tiles::solids`].
    source: u32,
    /// The first row to fill in.
    first: u32,
    /// How far roots sink into the ground.
    sink: f32,
    pad: [u32; 3],
}

/// How the solid copies near a window are seated on its ground.
#[derive(Default)]
pub struct Seating {
    /// What to fill in, in ascending order of rows without gaps.
    pub runs: Vec<SeatRun>,
    /// The chunk that owns the copies of each run.
    pub owners: Vec<ChunkKey>,
    /// How many rows there are in all.
    pub rows: u32,
}

impl Seating {
    /// Returns the rows of each chunk that owns some, in ascending order.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "only the chunk index asks who owns the rows")
    )]
    pub fn owned(&self) -> Vec<Run> {
        let ends = self.runs.iter().skip(1).map(|run| run.first);
        let ends = ends.chain([self.rows]);
        let runs = self.runs.iter().zip(&self.owners).zip(ends);
        runs.map(|((run, &key), end)| Run {
            key,
            first: run.first,
            count: end - run.first,
        })
        .collect()
    }
}

// Keep the full identity for caching, even when two slots map to the same
// six-digit generator seed.
pub(super) fn slot_identity(
    layer: &procgena_biome::PlacedLayer,
    key: &ChildKey,
    slot: u32,
) -> (u32, Option<procgena_core::SpecimenId>) {
    let seed = layer.specimen_seed(slot);
    if let procgena_biome::AssetOptions::Flora(o) = layer.settings.entries[key].asset.options() {
        (
            procgena_flora::slot_seed(seed),
            Some(o.specimen_id(layer.base_seed(), slot)),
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
    /// Returns the square's edges in x and z from the centre of chunk `key`. They are rounded,
    /// but still divide any two f32 coordinates as the exact edges do.
    fn edges(self, key: ChunkKey) -> Edges {
        // Round outwards to the nearest f32.
        let low = |v: f64| {
            let near = v as f32;
            if f64::from(near) > v {
                near.next_down()
            } else {
                near
            }
        };
        let from = self.centre - centre(key);
        let [lo, hi] = [from - self.span * 0.5, from + self.span * 0.5];
        Edges {
            low: Vec2::new(low(lo.x), low(lo.y)),
            high: -Vec2::new(low(-hi.x), low(-hi.y)),
        }
    }
}

/// The edges of a [`Clip`] in x and z from the centre of a chunk.
#[derive(Clone, Copy)]
struct Edges {
    low: Vec2,
    high: Vec2,
}

impl Edges {
    /// Tells whether a root at `xz` from the chunk's centre lies strictly inside the square.
    fn hold(self, xz: Vec2) -> bool {
        xz.cmpgt(self.low).all() && xz.cmplt(self.high).all()
    }

    /// Tells whether no spot in the box from `low` to `high` lies strictly inside the square.
    fn miss(self, low: Vec2, high: Vec2) -> bool {
        high.cmple(self.low).any() || low.cmpge(self.high).any()
    }
}

/// Leaves out the copies placed over `survey` whose roots lie beyond the square its region
/// shows.
fn trim(survey: &Survey, cluster: &mut Cluster) {
    let offset = survey.centre - survey.region.centre;
    cluster.transforms.retain(|m| {
        let root = offset + DVec2::new(m.w_axis.x.into(), m.w_axis.z.into());
        root.abs().max_element() < survey.region.span * 0.5
    });
}

/// The copies of one specimen in the whole region.
struct Stand {
    /// Full specimen ID for flora, or `None` for other asset types.
    flora_id: Option<procgena_core::SpecimenId>,
    /// Seed for generating the specimen the copies share.
    seed: u32,
    /// Ranges of the region's solids, in the order of its chunks.
    runs: Vec<Owned>,
}

/// The copies of one specimen that one chunk owns.
struct Owned {
    run: Run,
    /// The corners of a box around their roots, in x and z from the chunk's centre.
    low: Vec2,
    high: Vec2,
    /// The largest scale of any of them.
    max_scale: f32,
}

/// Returns the largest scale of `copies`, or 0 if there are none.
fn largest<'a>(copies: impl Iterator<Item = &'a Placed>) -> f32 {
    copies
        .map(|copy| Vec3::from_slice(copy).length())
        .fold(0., f32::max)
}

struct Tile {
    key: ChunkKey,
    footprints: CachedFootprints,
    /// How many point instances the chunk owns, of all specimens.
    count: usize,
}

/// The region's point instances grouped by specimen and owning chunk. A survey can include
/// only part of a chunk's placement.
#[derive(Default)]
pub struct Tiles {
    /// Rows run in increasing z order, with x increasing within each row.
    tiles: Vec<Tile>,
    stands: BTreeMap<Key, Stand>,
    /// The copies of every stand, one after another.
    solids: Vec<Placed>,
    /// The same copies on the GPU, once a scene has drawn them.
    resident: OnceLock<Buffer>,
}

fn root(copy: &Placed) -> Vec3 {
    Vec3::from_slice(&copy[9..])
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
    Ok(batches(&layers(biomes), listed(survey, groups)))
}

/// Lists the copies of `groups`, placed over `survey`, from the region's centre. Leaves out
/// those beyond the square the region shows.
fn listed(survey: &Survey, groups: Groups) -> BTreeMap<Key, Gathered> {
    let delta = (survey.centre - survey.region.centre).as_vec2();
    let offset = Vec3::new(delta.x, -survey.region.origin, delta.y).extend(0.);
    let mut all = BTreeMap::new();
    for (key, mut cluster) in groups {
        trim(survey, &mut cluster);
        if cluster.transforms.is_empty() {
            continue;
        }
        let matrices = cluster.transforms.into_iter().map(|mut m| {
            m.w_axis += offset;
            m.to_cols_array()
        });
        let gathered = Gathered {
            flora_id: cluster.flora_id,
            seed: cluster.seed,
            copies: Copies::Listed(matrices.collect()),
        };
        all.insert(key, gathered);
    }
    all
}

/// Copies of one specimen to show, at least one.
struct Gathered {
    /// Full specimen ID for flora, or `None` for other asset types.
    flora_id: Option<procgena_core::SpecimenId>,
    /// Seed for generating the specimen the copies share.
    seed: u32,
    copies: Copies,
}

/// Tells whether a region of `region`'s land holds a Biome other than the centre one.
fn around(biomes: &Biomes, region: &Region) -> impl Fn(RegionId) -> bool + Sync + use<> {
    let (alike, centre) = (biomes.alike(), region.key.id());
    move |id| !alike && id != centre
}

/// Makes the batches of `groups`, whose layers are listed in `layers`.
fn batches(
    layers: &BTreeMap<LayerKey, Named<'_>>,
    groups: BTreeMap<Key, Gathered>,
) -> Vec<Instances> {
    let mut ordered = groups.into_iter().collect::<Vec<_>>();
    ordered.sort_by_key(|(k, _)| (std::cmp::Reverse(layers[&k.layer].layer.priority), k.layer));

    let batch = |(key, gathered): (Key, Gathered)| {
        let Named { label, layer } = &layers[&key.layer];
        let asset = &layer.entries[&key.entry].asset;
        let item = Specimen {
            kind: asset.kind(),
            value: std::sync::Arc::new(asset.settings()),
        };
        let item = item.seeded(gathered.seed);
        Instances {
            cover: layer.algorithm == Algorithm::Cover,
            flora_id: gathered.flora_id,
            item: match gathered.flora_id {
                Some(id) => item.with_base_seed(id.base_seed),
                None => item,
            },
            label: format!("{label} / {}", key.entry),
            copies: gathered.copies,
        }
    };
    ordered.into_iter().map(batch).collect()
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
        let land = region.land(&points).with_shared_ground();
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
            let work = || -> Result<Vec<(usize, Tile, Groups)>, String> {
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
                    let edges = shown.edges(key);
                    groups.retain(|_, cluster| {
                        let roots = &mut cluster.transforms;
                        roots.retain(|m| edges.hold(Vec2::new(m.w_axis.x, m.w_axis.z)));
                        !roots.is_empty()
                    });
                    // Such a chunk can still keep cover in the square clear.
                    let footprints = CachedFootprints::from_placement(&placed);
                    if !groups.is_empty() || !footprints.is_empty() {
                        let tile = Tile {
                            key,
                            footprints,
                            count: groups.values().map(|c| c.transforms.len()).sum(),
                        };
                        tiles.push((i, tile, groups));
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
        Ok(Self::join(
            tiles.into_iter().map(|(_, tile, groups)| (tile, groups)),
        ))
    }

    /// Joins the copies of each specimen across `tiles`, given in order. Each comes with the
    /// copies it owns.
    fn join(tiles: impl Iterator<Item = (Tile, Groups)>) -> Self {
        let mut all = Self::default();
        let mut stands = BTreeMap::<Key, Vec<(ChunkKey, Cluster)>>::new();
        for (tile, groups) in tiles {
            for (key, cluster) in groups {
                stands.entry(key).or_default().push((tile.key, cluster));
            }
            all.tiles.push(tile);
        }

        for (key, clusters) in stands {
            let (_, first) = &clusters[0];
            let mut stand = Stand {
                flora_id: first.flora_id,
                seed: first.seed,
                runs: Vec::with_capacity(clusters.len()),
            };
            for (key, cluster) in clusters {
                let first = all.solids.len();
                all.solids.extend(cluster.transforms.iter().map(|m| {
                    let columns = [m.x_axis, m.y_axis, m.z_axis, m.w_axis];
                    let columns = columns.map(|c| c.truncate().to_array());
                    bytemuck::cast::<_, Placed>(columns)
                }));
                let copies = &all.solids[first..];
                let roots = || copies.iter().map(|c| Vec2::new(c[9], c[11]));
                stand.runs.push(Owned {
                    run: Run {
                        key,
                        first: first as u32,
                        count: copies.len() as u32,
                    },
                    low: roots().fold(Vec2::INFINITY, Vec2::min),
                    high: roots().fold(Vec2::NEG_INFINITY, Vec2::max),
                    max_scale: largest(copies.iter()),
                });
            }
            all.stands.insert(key, stand);
        }
        all
    }

    pub fn count(&self) -> usize {
        self.solids.len()
    }

    /// Returns the region's solid copies on the GPU, as [`SeatRun`] reads them. Pass the same
    /// device each time: the first call uploads them. There must be at least one copy.
    pub fn resident(&self, device: &Device) -> &Buffer {
        self.resident.get_or_init(|| {
            device.create_buffer_init(&util::BufferInitDescriptor {
                label: Some("Solid copies of the region"),
                usage: BufferUsages::STORAGE,
                contents: bytemuck::cast_slice(&self.solids),
            })
        })
    }

    /// Returns the number of point instances `key` owns across the full region, including
    /// those outside the survey. Returns zero if the chunk is absent.
    pub fn owned(&self, key: ChunkKey) -> usize {
        let order = |k: ChunkKey| (k.level, k.z, k.x);
        self.tiles
            .binary_search_by_key(&order(key), |t| order(t.key))
            .map_or(0, |i| self.tiles[i].count)
    }

    /// Returns the batches to show over `survey`, and how to seat their solid copies on its
    /// ground.
    pub fn instances(
        &self,
        biomes: &Biomes,
        survey: &Survey,
    ) -> Result<(Vec<Instances>, Seating), String> {
        let layers = layers(biomes);
        let (mut groups, seating) = self.seat(&layers, survey);

        // Cover can stand up to a cell beyond the survey too.
        let margin = 2. * overhang(&layers);
        let mut cached = CachedFootprints::default();
        for tile in &self.tiles {
            let apart = (centre(tile.key) - survey.centre).abs().max_element();
            if apart <= (side() + survey.span) * 0.5 + margin {
                cached.include(&tile.footprints);
            }
        }
        // Apply the cached solid footprints in the same order as the
        // Ecotope evaluator. Dense, footprint-free cover can be sampled.
        // Place cover across the survey without assigning it to chunks.
        let cover = survey.placement(&only(biomes, Algorithm::Cover), Some(&cached))?;
        let cover = group(&cover, around(biomes, &survey.region));
        groups.extend(listed(survey, cover));
        Ok((batches(&layers, groups), seating))
    }

    /// Works out which solid copies stand on the ground of `survey`. Each chunk that shows some
    /// of its copies of a specimen gets a row for all of them.
    fn seat(
        &self,
        layers: &BTreeMap<LayerKey, Named<'_>>,
        survey: &Survey,
    ) -> (BTreeMap<Key, Gathered>, Seating) {
        let clip = Clip {
            centre: survey.centre,
            span: survey.span,
        };
        let steps = f64::from(survey.side() - 1);
        let mut seating = Seating::default();
        let mut groups = BTreeMap::new();
        for (key, stand) in &self.stands {
            let sink = layers[&key.layer].layer.entries[&key.entry].placement.sink;
            let (start, mut shown, mut max_scale) = (seating.rows, 0, 0f32);
            for owned in &stand.runs {
                let run = &owned.run;
                let edges = clip.edges(run.key);
                if edges.miss(owned.low, owned.high) {
                    continue;
                }

                // Look at each copy only where the window cuts through them.
                let (count, scale) = if edges.hold(owned.low) && edges.hold(owned.high) {
                    (run.count, owned.max_scale)
                } else {
                    let inside = |copy: &&Placed| edges.hold(Vec2::new(copy[9], copy[11]));
                    let inside = || self.owned_by(run).iter().filter(inside);
                    (inside().count() as u32, largest(inside()))
                };
                if count == 0 {
                    continue;
                }
                shown += count;
                max_scale = max_scale.max(scale);

                let middle = centre(run.key);
                let at = ((middle - survey.centre) / survey.span + 0.5) * steps;
                seating.runs.push(SeatRun {
                    low: edges.low.to_array(),
                    high: edges.high.to_array(),
                    offset: (middle - survey.region.centre).as_vec2().to_array(),
                    fraction: (at - at.floor()).as_vec2().to_array(),
                    cell: at.floor().as_ivec2().to_array(),
                    source: run.first,
                    first: seating.rows,
                    sink,
                    pad: [0; 3],
                });
                seating.owners.push(run.key);
                seating.rows += run.count;
            }
            if shown > 0 {
                let gathered = Gathered {
                    flora_id: stand.flora_id,
                    seed: stand.seed,
                    copies: Copies::Seated {
                        rows: start..seating.rows,
                        shown,
                        max_scale,
                    },
                };
                groups.insert(key.clone(), gathered);
            }
        }
        (groups, seating)
    }

    /// Returns the copies in `run`.
    fn owned_by(&self, run: &Run) -> &[Placed] {
        &self.solids[run.first as usize..(run.first + run.count) as usize]
    }

    /// Returns what the GPU fills the rows of `seating` with, apart from rounding of the
    /// heights. Pass the `survey` it was made for, or a closer one of the same region for finer
    /// ground there. The last element of a transform is 0 if the copy lies outside the window
    /// of `seating`.
    pub fn seated(&self, seating: &Seating, survey: &Survey) -> Vec<[f32; 16]> {
        let mut rows = Vec::with_capacity(seating.rows as usize);
        for (i, run) in seating.runs.iter().enumerate() {
            let end = seating.runs.get(i + 1).map_or(seating.rows, |r| r.first);
            let edges = Edges {
                low: run.low.into(),
                high: run.high.into(),
            };
            let source = run.source as usize;
            for copy in &self.solids[source..source + (end - run.first) as usize] {
                let root = root(copy);
                let inside = edges.hold(Vec2::new(root.x, root.z));
                let at = centre(seating.owners[i]) + DVec2::new(root.x.into(), root.z.into());
                let y = if inside {
                    survey.height(at) - run.sink - survey.region.origin
                } else {
                    0.
                };
                let [x, z] = [run.offset[0] + root.x, run.offset[1] + root.z];
                let axis = |i: usize| Vec3::from_slice(&copy[3 * i..]).extend(0.);
                let last = Vec3::new(x, y, z).extend(f32::from(u8::from(inside)));
                rows.push(Mat4::from_cols(axis(0), axis(1), axis(2), last).to_cols_array());
            }
        }
        rows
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
            for (key, stand) in &cache.stands {
                let mut runs = stand.runs.iter().map(|owned| &owned.run);
                let Some(run) = runs.find(|run| run.key == tile.key) else {
                    continue;
                };
                variants.insert((key, stand.seed));
                for value in [
                    u32::from(key.layer.around),
                    key.layer.rule,
                    key.layer.layer,
                    key.entry.salt(),
                    key.slot,
                    stand.seed,
                ] {
                    bytes.update(value.to_le_bytes());
                }
                for copy in cache.owned_by(run) {
                    let [x, y, z, w]: [[f32; 3]; 4] = bytemuck::cast(*copy);
                    let columns = [(x, 0.), (y, 0.), (z, 0.), (w, 1.)];
                    for ([a, b, c], last) in columns {
                        bytes.update(bytemuck::bytes_of(&[a, b, c, last]));
                    }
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

    /// A batch with the transforms of the copies inside the window.
    struct Shown {
        cover: bool,
        item: Specimen,
        flora_id: Option<procgena_core::SpecimenId>,
        label: String,
        matrices: Vec<[f32; 16]>,
        /// Ranges of `matrices` by owning chunk, in order. Empty for listed copies.
        runs: Vec<Run>,
    }

    /// Returns what `tiles` show over `survey`, with solid copies seated on the host.
    fn shown(tiles: &Tiles, biomes: &Biomes, survey: &Survey) -> Vec<Shown> {
        let (batches, seating) = tiles.instances(biomes, survey).unwrap();
        let (seated, owned) = (tiles.seated(&seating, survey), seating.owned());
        let show = |batch: Instances| {
            let (mut matrices, mut runs) = (Vec::new(), Vec::new());
            match batch.copies {
                Copies::Listed(listed) => matrices = listed,
                Copies::Seated {
                    rows,
                    shown,
                    max_scale,
                } => {
                    for run in owned.iter().filter(|run| rows.contains(&run.first)) {
                        let first = matrices.len() as u32;
                        let all = &seated[run.first as usize..(run.first + run.count) as usize];
                        matrices.extend(all.iter().filter(|m| m[15] != 0.));
                        let count = matrices.len() as u32 - first;
                        runs.push(Run {
                            first,
                            count,
                            ..*run
                        });
                    }
                    assert_eq!(matrices.len(), shown as usize, "{}", batch.label);
                    let scale = |m: &[f32; 16]| Vec3::from_slice(m).length();
                    let largest = matrices.iter().map(scale).fold(0., f32::max);
                    assert_eq!(max_scale, largest, "{}", batch.label);
                }
            }
            Shown {
                cover: batch.cover,
                item: batch.item,
                flora_id: batch.flora_id,
                label: batch.label,
                matrices,
                runs,
            }
        };
        batches.into_iter().map(show).collect()
    }

    /// Returns an order-sensitive digest and the total instance count. The digest includes
    /// labels, cover flags, seeds, flora IDs and matrices, but omits chunk ownership.
    fn instance_digest(batches: &[Shown]) -> (String, usize) {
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
    fn a_square_holds_the_roots_strictly_inside_its_edges() {
        // Centre a 40 m square on the edge that two chunks share at x = 0.
        let clip = Clip {
            centre: DVec2::new(0., 64.),
            span: 40.,
        };
        let held = |key, roots: &[[f32; 2]]| -> Vec<bool> {
            let edges = clip.edges(key);
            roots.iter().map(|&xz| edges.hold(xz.into())).collect()
        };

        // The western chunk owns the second copy even though its root lies 6 m east of the
        // shared edge. Roots on the edges of the square at x = -20 m and x = 20 m are out.
        let west = ChunkKey::new(-1, 0, LEVEL);
        let copies = [[10., 20.], [70., -10.], [44., 0.], [83.5, 0.], [84., 0.]];
        assert_eq!(held(west, &copies), [false, true, false, true, false]);
        let north = ChunkKey::new(-1, -1, LEVEL);
        assert_eq!(held(north, &[[60., 60.]]), [false]);
        let east = ChunkKey::new(0, 0, LEVEL);
        assert_eq!(held(east, &[[-60., -10.], [-44., 0.]]), [true, false]);

        // An edge that no f32 can hold still divides them as an exact comparison would.
        let clip = Clip {
            centre: DVec2::new(1000.1, -7000.3),
            span: 100.7,
        };
        for key in [ChunkKey::new(7, -55, LEVEL), ChunkKey::new(8, -56, LEVEL)] {
            let edges = clip.edges(key);
            let from = clip.centre - centre(key);
            for side in [-0.5, 0.5] {
                let edge = from + side * clip.span;
                for near in [(edge.x as f32).next_down(), edge.x as f32] {
                    for x in [near, near.next_up()] {
                        let inside = (f64::from(x) - from.x).abs() < clip.span * 0.5;
                        let xz = Vec2::new(x, from.y as f32);
                        assert_eq!(edges.hold(xz), inside, "{key} {x}");
                    }
                }
            }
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
        let mut placed_as = Vec::new();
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
                    let sink = layer.settings.entries[&copy.entry].placement.sink;
                    placed_as.push((copy.transform.matrix3, sink));
                    count += 1;
                }
            }
            assert_eq!(cache.owned(key), count, "{key}");
        }

        // Some copies must sink, or their height would not show whether seating sinks them.
        assert!(placed_as.iter().any(|(_, sink)| *sink > 0.01));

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
            let batches = shown(&cache, &biomes, &survey);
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
                            // Seating keeps the rotation and scale, and sinks the root into
                            // the ground at its spot.
                            let (axes, sink) = placed_as[i];
                            let m = Mat4::from_cols_array(m);
                            assert_eq!(glam::Mat3A::from_mat4(m), axes);
                            let ground = survey.height(copies[i].0) - region.origin;
                            let above = m.w_axis.y - (ground - sink);
                            assert!(above.abs() < 0.001, "{above} m above {root}");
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
            let batches = shown(&tiles, biomes, &survey);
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
                    .flat_map(|b| match b.copies {
                        Copies::Listed(matrices) => matrices,
                        Copies::Seated { .. } => panic!("{} is cover", b.label),
                    })
                    .map(|m| m.map(f32::to_bits))
                    .collect();
                all.sort_unstable();
                all
            };
            let cached = cover(tiles.instances(&biomes, &survey).unwrap().0);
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
            let (batches, _) = tiles.instances(&mixed, &survey).unwrap();
            assert!(batches.iter().any(|b| !b.cover));
            if zoom == 1. {
                let theirs = |b: &&Instances| b.label.starts_with("Neighbour: ");
                assert!(batches.iter().any(|b| b.cover && theirs(&b)));
                assert!(batches.iter().any(|b| b.cover && !theirs(&b)));
            }
        }
    }

    #[test]
    #[ignore = "times what a new view of a Biome costs before it is uploaded"]
    fn measure_new_views() {
        use std::time::Instant;
        for name in ["pine_glade", "rock_garden"] {
            let biomes = built_in(name);
            let region = Region::new(&biomes).unwrap();
            let tiles = Tiles::populate(&biomes, &region, &AtomicBool::new(false)).unwrap();
            let margin = 2. * overhang(&layers(&biomes));
            for zoom in [1., 8., 24., 96., 192.] {
                let view = crate::preview::View {
                    zoom,
                    pitch: 60f32.to_radians(),
                    ..Default::default()
                };
                let window = region.window(view, [1600, 900]);
                let sample = || Survey::sample(region.clone(), &biomes, window, false).unwrap();
                let survey = sample();
                let mut solids = CachedFootprints::default();
                let reach = (side() + survey.span) * 0.5 + margin;
                for tile in &tiles.tiles {
                    let apart = centre(tile.key) - survey.centre;
                    if apart.abs().max_element() <= reach {
                        solids.include(&tile.footprints);
                    }
                }
                let cover = only(&biomes, Algorithm::Cover);

                // Time each part in a loop of its own. The first two runs
                // prepare pipelines and memory.
                let median = |part: &mut dyn FnMut()| {
                    let times = (0..11).map(|_| {
                        let start = Instant::now();
                        part();
                        start.elapsed()
                    });
                    let mut times = times.skip(2).collect::<Vec<_>>();
                    times.sort();
                    times[4]
                };
                let sampled = median(&mut || drop(sample()));
                let placing = median(&mut || {
                    drop(survey.placement(&cover, Some(&solids)).unwrap());
                });
                // Time cover placement with no solid footprints to avoid.
                let bare = median(&mut || drop(survey.placement(&cover, None).unwrap()));
                let seating = median(&mut || drop(tiles.seat(&layers(&biomes), &survey)));
                let mut batches = Vec::new();
                let all = median(&mut || batches = tiles.instances(&biomes, &survey).unwrap().0);
                let count = |cover| {
                    let batches = batches.iter().filter(|b| b.cover == cover);
                    let copies = batches.map(|b| match &b.copies {
                        Copies::Listed(matrices) => matrices.len(),
                        Copies::Seated { shown, .. } => *shown as usize,
                    });
                    copies.sum::<usize>()
                };
                let [points, cover] = [count(false), count(true)];
                eprintln!(
                    "{name} {zoom}×: sample {sampled:.1?}, place cover {placing:.1?} \
                     ({bare:.1?} without solids), seat solids {seating:.1?}, \
                     cover and copies {all:.1?} for {points} solids and {cover} cover"
                );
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
                let batches = shown(&cache, &biomes, &survey);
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
                    "849cdcd6ddcba5bb"
                } else {
                    "706a5b81abe9f870"
                };
                assert!(digest.starts_with(expected), "{digest}");
                let start = std::time::Instant::now();
                let warm = Tiles::populate(&biomes, &region, &AtomicBool::new(false)).unwrap();
                edits.push(start.elapsed());
                assert_eq!(digest, fingerprint(&warm).0);
                assert_eq!(
                    cache.count(),
                    if name == "pine_glade" { 112941 } else { 185739 }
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
