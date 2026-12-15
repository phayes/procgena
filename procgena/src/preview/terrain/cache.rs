//! The complete export level stays resident. Finer meshes enter and leave
//! as sibling groups so an eviction can always fall back to their parent.
use super::*;
use procgena_terrain_gpu::Report;
use selection::{Camera, Plan, Selection, TRIANGLE_CAP};
use std::collections::{BTreeMap, BTreeSet};

const CACHE_BYTES: u64 = 256 * 1024 * 1024;

pub(super) struct Resident {
    pub chunk: Chunk,
    pub edge: Buffer,
}

impl Resident {
    fn bytes(&self) -> u64 {
        self.chunk.vertices().size()
            + self.chunk.indices().size()
            + self.chunk.info().size()
            + self.edge.size()
    }
}

pub(super) struct Cache {
    pub tiles: BTreeMap<ChunkKey, Resident>,
    pub range: [f32; 2],
    pub plan: Plan,
    pub failed: BTreeSet<ChunkKey>,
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
            reports: BTreeMap::new(),
            last_used: BTreeMap::new(),
            epoch: 0,
            bytes: 0,
            plan: Plan::default(),
            failed: BTreeSet::new(),
        }
    }

    pub fn insert(&mut self, chunk: Chunk, edge: Buffer, report: Report) {
        let key = chunk.key();
        let tile = Resident { chunk, edge };
        debug_assert!(!self.tiles.contains_key(&key));
        self.bytes += tile.bytes();
        self.tiles.insert(key, tile);
        self.reports.insert(key, report);
        if key.level < self.base {
            self.last_used.insert(key.parent().unwrap(), self.epoch);
        }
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
                self.bytes -= self.tiles.remove(&key).unwrap().bytes();
                self.reports.remove(&key);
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
            failed: self.failed.len(),
        }
    }
}
