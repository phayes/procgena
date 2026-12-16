//! The complete export level stays resident. Finer meshes enter and leave
//! as sibling groups so an eviction can always fall back to their parent.
use super::*;
use procgena_terrain_gpu::{Classification, ClassificationInput, HeightMargin, Report};
use selection::{Camera, Plan, Selection, TRIANGLE_CAP};
use std::collections::{BTreeMap, BTreeSet};

const CACHE_BYTES: u64 = 256 * 1024 * 1024;

pub(super) struct Resident {
    pub chunk: Chunk,
    pub edge: Buffer,
    pub tags: Option<Classification>,
}

impl Resident {
    fn bytes(&self) -> u64 {
        self.chunk.vertices().size()
            + self.chunk.indices().size()
            + self.chunk.info().size()
            + self.edge.size()
            + Classification::MAX_BYTES
            + 8 * HeightMargin::BYTES
    }
}

pub(super) struct Cache {
    pub tiles: BTreeMap<ChunkKey, Resident>,
    pub range: [f32; 2],
    pub plan: Plan,
    pub failed: BTreeSet<ChunkKey>,
    margins: BTreeMap<ChunkKey, HeightMargin>,
    failed_margins: BTreeSet<ChunkKey>,
    reports: BTreeMap<ChunkKey, Report>,
    last_used: BTreeMap<ChunkKey, u64>,
    epoch: u64,
    bytes: u64,
    base: u8,
}

pub(super) fn summary(reports: &[Report]) -> (MeshStats, [f32; 2]) {
    let mut range = [f32::INFINITY, f32::NEG_INFINITY];
    let mut mesh = MeshStats {
        status: 2,
        faces: 0,
        max_error: 0.,
        relief: 0.,
    };
    for r in reports {
        if r.status != 2 {
            mesh.status = r.status;
        }
        mesh.faces += r.faces;
        mesh.max_error = mesh.max_error.max(r.max_error);
        range[0] = range[0].min(r.min_height);
        range[1] = range[1].max(r.max_height);
    }
    mesh.relief = range[1] - range[0];
    (mesh, range)
}

impl Cache {
    pub fn new(range: [f32; 2], base: u8) -> Self {
        Self {
            range,
            base,
            tiles: BTreeMap::new(),
            margins: BTreeMap::new(),
            failed_margins: BTreeSet::new(),
            reports: BTreeMap::new(),
            last_used: BTreeMap::new(),
            epoch: 0,
            bytes: 0,
            plan: Plan::default(),
            failed: BTreeSet::new(),
        }
    }

    pub fn below_sea_level(&self, key: ChunkKey) -> bool {
        self.reports[&key].min_height < 0.
    }

    pub fn insert(&mut self, chunk: Chunk, edge: Buffer, report: Report) {
        let key = chunk.key();
        self.margins.remove(&key);
        self.failed_margins.remove(&key);
        self.invalidate_margin(key);
        let tile = Resident {
            chunk,
            edge,
            tags: None,
        };
        debug_assert!(!self.tiles.contains_key(&key));
        self.bytes += tile.bytes();
        self.tiles.insert(key, tile);
        self.reports.insert(key, report);
        if key.level < self.base {
            self.last_used.insert(key.parent().unwrap(), self.epoch);
        }
    }

    pub fn insert_margin(&mut self, chunk: Chunk, report: Report) {
        let key = chunk.key();
        if report.status != 2 {
            self.failed_margins.insert(key);
        } else if !self.tiles.contains_key(&key)
            && neighbourhood(key).any(|k| self.tiles.contains_key(&k))
        {
            self.margins.insert(key, chunk.into_margin());
            self.invalidate_margin(key);
        }
    }

    pub fn fail(&mut self, request: selection::Request) {
        if request.margin {
            self.failed_margins.extend(request.keys());
        } else {
            self.failed.extend(request.parents());
        }
    }

    fn missing_margin(&self) -> Option<selection::Request> {
        let mut sources = BTreeSet::new();
        let mut missing = BTreeSet::new();
        for &key in &self.plan.draw.tiles {
            let mut current = key;
            while sources.insert(current) {
                for k in neighbourhood(current) {
                    if !self.tiles.contains_key(&k)
                        && !self.margins.contains_key(&k)
                        && !self.failed_margins.contains(&k)
                    {
                        missing.insert(k);
                    }
                }
                if current.level == self.base {
                    break;
                }
                current = current.parent().unwrap();
            }
        }
        selection::Request::margin(missing.into_iter())
    }

    // A tagged child always has a tagged parent. Stop at the first
    // unclassified tile, including during initial cache population.
    fn invalidate_tree(&mut self, key: ChunkKey) {
        if self
            .tiles
            .get_mut(&key)
            .and_then(|t| t.tags.take())
            .is_some()
            && let Some(children) = key.children()
        {
            for child in children {
                self.invalidate_tree(child);
            }
        }
    }

    fn invalidate_margin(&mut self, key: ChunkKey) {
        for source in neighbourhood(key) {
            self.invalidate_tree(source);
        }
    }

    pub fn classify(&mut self, g: &Generator, e: &mut CommandEncoder) -> Result<bool, String> {
        let mut pending = BTreeMap::<u8, BTreeSet<ChunkKey>>::new();
        for &leaf in &self.plan.draw.tiles {
            let mut key = leaf;
            while self.tiles[&key].tags.is_none()
                && pending.entry(key.level).or_default().insert(key)
            {
                if key.level == self.base {
                    break;
                }
                key = key.parent().unwrap();
            }
        }
        let recorded = !pending.is_empty();
        for (_, keys) in pending.into_iter().rev() {
            let inputs = keys
                .into_iter()
                .map(|key| {
                    let parent = if key.level < self.base {
                        Some(self.tiles[&key.parent().unwrap()].tags.as_ref().unwrap())
                    } else {
                        None
                    };
                    let neighbours = neighbourhood(key)
                        .filter(|&k| k != key)
                        .filter_map(|k| self.tiles.get(&k).map(|t| &t.chunk))
                        .collect();
                    let margins = neighbourhood(key)
                        .filter_map(|k| self.margins.get(&k))
                        .collect();
                    ClassificationInput {
                        chunk: &self.tiles[&key].chunk,
                        neighbours,
                        parent,
                        margins,
                    }
                })
                .collect::<Vec<_>>();
            for tags in g.classify_batch(e, &inputs)? {
                let key = tags.key();
                self.tiles.get_mut(&key).unwrap().tags = Some(tags);
            }
        }
        Ok(recorded)
    }

    // An extent change may turn former base tiles into detail. Only
    // carry complete finer groups. The new base owns all export tiles.
    pub fn inherit(&mut self, mut old: Self) {
        let mut groups = old
            .tiles
            .keys()
            .filter(|k| k.level < self.base && k.x % 2 == 0 && k.z % 2 == 0)
            .map(|k| k.parent().unwrap())
            .collect::<Vec<_>>();
        groups
            .sort_by_key(|k| std::cmp::Reverse(old.last_used.get(k).copied().unwrap_or(old.epoch)));
        self.epoch = old.epoch;
        for parent in groups {
            let children = parent.children().unwrap();
            if !children.iter().all(|c| old.tiles.contains_key(c)) {
                continue;
            }
            if self.bytes + 4 * old.tiles[&children[0]].bytes() > CACHE_BYTES {
                break;
            }
            for child in children {
                let tile = old.tiles.remove(&child).unwrap();
                self.insert(tile.chunk, tile.edge, old.reports[&child]);
            }
            if let Some(&time) = old.last_used.get(&parent) {
                self.last_used.insert(parent, time);
            }
        }
    }

    // Only reserve on dispatch. Reordering the queue must not evict
    // resident tiles or spend a running batch's reservation twice.
    pub fn make_room(&mut self, request: selection::Request) -> bool {
        if request.margin {
            return true;
        }
        let need =
            self.tiles[&request.parents().next().unwrap()].bytes() * u64::from(request.len());
        while self.bytes + need > CACHE_BYTES {
            let victim = self
                .last_used
                .iter()
                .filter(|(k, time)| {
                    **time != self.epoch
                        && !self.plan.split.contains(k)
                        && k.children()
                            .unwrap()
                            .iter()
                            .all(|c| !self.last_used.contains_key(c))
                })
                .min_by_key(|(_, time)| *time)
                .map(|(&k, _)| k);
            let Some(victim) = victim else { return false };
            self.last_used.remove(&victim);
            for key in victim.children().unwrap() {
                self.invalidate_margin(key);
                self.bytes -= self.tiles.remove(&key).unwrap().bytes();
                self.reports.remove(&key);
                // Each retained grid must have a resident neighbour to
                // cover its reservation. Eviction drops unused support.
                for k in neighbourhood(key) {
                    if !neighbourhood(k).any(|n| self.tiles.contains_key(&n)) {
                        self.margins.remove(&k);
                        self.failed_margins.remove(&k);
                    }
                }
            }
        }
        true
    }

    pub fn select(&mut self, view: TerrainView, size: [u32; 2], grid: Grid) -> bool {
        let next = Selection {
            grid,
            camera: Camera::new(view, size, grid, self.range),
            reports: &self.reports,
            failed: &self.failed,
            previous: &self.plan.split,
        }
        .plan(TRIANGLE_CAP);
        let changed = next.draw != self.plan.draw;
        self.plan = next;
        if view.show_tags
            && self.plan.next.is_none_or(|r| r.speculative)
            && let Some(request) = self.missing_margin()
        {
            self.plan.next = Some(request);
        }
        self.epoch += 1;
        for k in self.plan.split.iter().chain(&self.plan.draw.tiles) {
            if let Some(last) = self.last_used.get_mut(k) {
                *last = self.epoch;
            }
        }
        changed
    }

    pub fn detail(&self, active: Option<selection::Request>) -> Detail {
        Detail {
            faces: self.plan.draw.faces,
            labels: self.plan.labels.clone(),
            preparing: active.map(|r| r.speculative),
            failed: self.failed.len() + self.failed_margins.len(),
        }
    }
}

fn neighbourhood(key: ChunkKey) -> impl Iterator<Item = ChunkKey> {
    (-1..=1).flat_map(move |dz| {
        (-1..=1).filter_map(move |dx| {
            Some(ChunkKey::new(
                key.x.checked_add(dx)?,
                key.z.checked_add(dz)?,
                key.level,
            ))
        })
    })
}
