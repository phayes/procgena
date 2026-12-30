//! Choose what to draw separately from what to build. Only small, audited
//! tile reports travel back from the GPU. All cut decisions use those reports.
use super::{ChunkKey, Grid, Scene, TerrainView};
use bevy::math::FloatOrd;
use glam::{BVec3, I64Vec2, Mat4, Vec2, Vec3, Vec4, Vec4Swizzles};
use procgena_terrain_gpu::{Refinement, Report};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) const TRIANGLE_CAP: u32 = 200_000;
pub(super) const JOIN_FACES: u32 = 2 * 64;
const PREFETCH: usize = 4;
const SPLIT_PX: f32 = 4.5;
const MERGE_PX: f32 = 3.6;

pub(super) fn keys(grid: Grid) -> impl Iterator<Item = ChunkKey> {
    (0..grid.depth).flat_map(move |z| {
        (0..grid.width).map(move |x| grid.first.offset(i64::from(x), i64::from(z)))
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Request {
    origin: ChunkKey,
    mask: u16,
    size: [u8; 2],
    pub speculative: bool,
    pub margin: bool,
}

impl Request {
    // Pack nearest-first, even if the centre straddles a block boundary.
    // A single field holds at most 4×4 parents (8×8 children). The
    // sampler's octave blocks are anchored to the world lattice.
    fn batch(mut order: impl Iterator<Item = ChunkKey>, speculative: bool) -> Option<Self> {
        let first = order.next()?;
        let mut lo = I64Vec2::new(first.x, first.z);
        let mut hi = lo;
        let mut mask = 1u16;
        for k in order.filter(|k| k.level == first.level) {
            let point = I64Vec2::new(k.x, k.z);
            let min = lo.min(point);
            let max = hi.max(point);
            if (max - min).max_element() >= 4 {
                continue;
            }
            // Each bit addresses a parent in a four-column rectangle.
            // Move the existing bits if a new row or column precedes them.
            let index = |p: I64Vec2| (p.x - min.x) + 4 * (p.y - min.y);
            mask = (mask << index(lo)) | (1 << index(point));
            (lo, hi) = (min, max);
            if mask.count_ones() as usize == Refinement::MAX_CHUNKS / 4 {
                break;
            }
        }
        Some(Self {
            origin: ChunkKey::new(lo.x, lo.y, first.level),
            size: (hi - lo + I64Vec2::ONE).to_array().map(|n| 2 * n as u8),
            mask,
            speculative,
            margin: false,
        })
    }

    // Use the same rectangle packing for individual support tiles.
    // These keys have no sibling or parent residency requirement.
    pub fn margin(keys: impl Iterator<Item = ChunkKey>) -> Option<Self> {
        let mut r = Self::batch(keys, false)?;
        r.margin = true;
        r.size = r.size.map(|n| n / 2);
        Some(r)
    }

    pub fn parents(self) -> impl Iterator<Item = ChunkKey> {
        debug_assert!(!self.margin);
        self.keys()
    }

    pub fn keys(self) -> impl Iterator<Item = ChunkKey> {
        (0..16)
            .filter(move |i| self.mask & (1 << i) != 0)
            .map(move |i| self.origin.offset(i % 4, i / 4))
    }

    pub fn len(self) -> u32 {
        self.mask.count_ones() * if self.margin { 1 } else { 4 }
    }

    pub fn grid(self) -> Grid {
        Grid {
            first: if self.margin {
                self.origin
            } else {
                self.origin.children().unwrap()[0]
            },
            width: u32::from(self.size[0]),
            depth: u32::from(self.size[1]),
        }
    }
}

// A finer edge owns the join. The two U/V coordinates run in increasing
// world order on both sides, even across the negative world axes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Join {
    pub fine: ChunkKey,
    pub coarse: ChunkKey,
    pub side: u32,
}

#[derive(Default, Debug, PartialEq)]
pub(super) struct Draw {
    pub tiles: Vec<ChunkKey>,
    pub joins: Vec<Join>,
    pub faces: u32,
    // Off-screen ground still casts shadows into the viewport.
    pub casters: Vec<ChunkKey>,
    pub caster_joins: Vec<Join>,
}

#[derive(Debug, Default)]
pub(super) struct Plan {
    pub draw: Draw,
    pub split: BTreeSet<ChunkKey>,
    pub next: Option<Request>,
    pub labels: Vec<Label>,
}

#[derive(Clone, Copy, Debug)]
pub struct Label {
    pub at: [f32; 2],
    pub step: u32,
    pub cached: u32,
}

pub(super) struct Camera {
    lens: Lens,
    // Draw all detail that is ready, whether or not the view needs it.
    finest: bool,
}

enum Lens {
    Parallel(Parallel),
    Perspective(Perspective),
}

impl Camera {
    pub fn new(view: TerrainView, size: [u32; 2], grid: Grid, range: [f32; 2]) -> Self {
        let lens = match view.eye {
            Some((eye, origin)) => Lens::Perspective(Perspective {
                clip: eye.clip(size),
                at: eye.at,
                origin,
                pixels: eye.pixels(size),
            }),
            None => Lens::Parallel(Parallel::new(view, size, grid, range)),
        };
        Self {
            lens,
            finest: view.biome,
        }
    }

    // The smallest comes first.
    fn priority(&self, key: ChunkKey, fp: Footprint) -> [FloatOrd; 2] {
        match &self.lens {
            Lens::Parallel(lens) => lens.priority(fp),
            // Refine the tile whose cells look largest, wherever it is in the picture.
            Lens::Perspective(_) => {
                let cell = fp.pixels * key.step() as f32;
                [-cell, fp.centre.length_squared()].map(FloatOrd)
            }
        }
    }

    fn project(&self, key: ChunkKey, r: Report) -> Footprint {
        match &self.lens {
            Lens::Parallel(lens) => lens.project(key, r),
            Lens::Perspective(lens) => lens.project(key, r),
        }
    }
}

struct Perspective {
    clip: Mat4,
    at: Vec3,
    // The world position that `clip` and `at` count from.
    origin: Vec3,
    // How many pixels a metre covers at a distance of one metre.
    pixels: f32,
}

impl Perspective {
    fn project(&self, key: ChunkKey, r: Report) -> Footprint {
        let corner = key.min_corner().as_vec2();
        let low = Vec3::new(corner.x, r.min_height, corner.y) - self.origin;
        let high = low
            + Vec3::new(
                key.size() as f32,
                r.max_height - r.min_height,
                key.size() as f32,
            );

        // A box is out of view if all its corners are beyond the same edge. This
        // also holds for corners behind the camera.
        let corners = [0, 1, 2, 3, 4, 5, 6, 7].map(|i| {
            let far = BVec3::new(i & 1 != 0, i & 2 != 0, i & 4 != 0);
            self.clip * Vec3::select(far, high, low).extend(1.)
        });
        let beyond = |outside: fn(Vec4) -> bool| corners.into_iter().all(outside);
        let hidden = beyond(|c| c.x > GUARD * c.w)
            || beyond(|c| c.x < -GUARD * c.w)
            || beyond(|c| c.y > GUARD * c.w)
            || beyond(|c| c.y < -GUARD * c.w)
            || beyond(|c| c.w <= 0.);

        let middle = self.clip * (0.5 * (low + high)).extend(1.);
        let nearest = self.at.distance(self.at.clamp(low, high)).max(0.1);
        Footprint {
            centre: middle.xy() / middle.w.max(0.1),
            visible: !hidden,
            pixels: self.pixels / nearest,
            ..Default::default()
        }
    }
}

// Match project_point in shaders/terrain.wesl. The base extent's frame, colour
// range and shadow origin stay fixed as individual meshes are replaced.
struct Parallel {
    right: Vec2,
    up: Vec2,
    elevation: f32,
    focus: Vec2,
    height: f32,
    scale: Vec2,
    pixels: f32,
    pan: Vec2,
}

impl Parallel {
    fn new(view: TerrainView, size: [u32; 2], grid: Grid, range: [f32; 2]) -> Self {
        let half =
            Vec2::new(grid.width as f32, grid.depth as f32) * (0.5 * grid.first.size() as f32);
        let centre = grid.first.min_corner().as_vec2() + half;
        let wide = half.max_element() >= 2048.;
        let radius = view.span() as f32 * 0.5;
        let t = ((view.zoom - 1.) / 0.85).clamp(0., 1.);
        let close = t * t * (3. - 2. * t);
        let (sa, ca) = view.yaw.sin_cos();
        let (sb, cb) = view.pitch.sin_cos();
        let right = Vec2::new(ca, -sa);
        let up = -Vec2::new(sa, ca) * sb;
        let dim = Vec2::new(size[0] as f32, size[1] as f32).max(Vec2::ONE);
        let half_size = half.lerp(Vec2::splat(radius), close);
        let across = half_size.dot(right.abs());
        let tall = half_size.dot(up.abs())
            + if wide {
                radius * 0.16
            } else {
                (range[1] - range[0]) * 0.5
            } * cb;
        let (focus, height, pixels) = if let Some(pivot) = view.pivot {
            (
                Vec2::new(pivot.x, pivot.z),
                pivot.y,
                pivot.w * dim.min_element() * view.zoom / radius,
            )
        } else {
            (
                if wide { centre * (1. - close) } else { centre },
                if wide {
                    150.
                } else {
                    (range[0] + range[1]) * 0.5
                },
                0.94 * view.zoom * (dim.x / across).min(dim.y / tall),
            )
        };
        Self {
            right,
            up,
            elevation: cb,
            pixels: pixels * 0.5,
            scale: Vec2::splat(pixels) / dim,
            focus,
            height,
            pan: view.pan * Vec2::new(2., -2.),
        }
    }

    // Compare actual screen distances even on wide viewports. Any tile
    // touching the centre wins over one outside it. Break overlaps by
    // distance to the tile centre, then by the stable chunk key.
    fn priority(&self, fp: Footprint) -> [FloatOrd; 2] {
        let gap = (fp.centre.abs() - fp.extent).max(Vec2::ZERO);
        [gap, fp.centre].map(|p| FloatOrd((p / self.scale).length_squared()))
    }

    fn project(&self, key: ChunkKey, r: Report) -> Footprint {
        let half = key.size() as f32 * 0.5;
        let p = key.min_corner().as_vec2() + Vec2::splat(half) - self.focus;
        let h = (r.min_height + r.max_height) * 0.5 - self.height;
        let centre = Vec2::new(p.dot(self.right), p.dot(self.up) + h * self.elevation) * self.scale
            + self.pan;
        let extent = Vec2::new(
            self.right.abs().element_sum() * half,
            self.up.abs().element_sum() * half
                + (r.max_height - r.min_height) * 0.5 * self.elevation.abs(),
        ) * self.scale;
        Footprint {
            centre,
            extent,
            visible: (centre.abs() - extent).max_element() <= GUARD,
            pixels: self.pixels,
        }
    }
}

/// The matrix from the clip space of the Terrain view, without its panning, to
/// metres to the right, up and towards the camera.
pub(super) fn from_clip(view: TerrainView, size: [u32; 2], scene: &Scene) -> Mat4 {
    let range = scene.height_range();
    let lens = Parallel::new(view, size, scene.region.grid, range);

    // Match the depth in `place` in shaders/terrain.wesl.
    let radius = scene.half.max_element() * 1.46 + (range[1] - range[0]) * 0.42;
    let into = Mat4::from_translation(Vec3::new(0., 0., 0.5))
        * Mat4::from_scale(lens.scale.extend(0.25 / radius));
    into.inverse()
}

// Tiles this far from the middle of the view still count as visible, where 1 is
// its edge. Leaves a thin band for edge joins and roundoff.
const GUARD: f32 = 1.025;

#[derive(Clone, Copy, Default)]
struct Footprint {
    centre: Vec2,
    // Only known for a parallel camera.
    extent: Vec2,
    visible: bool,
    // How many pixels a metre covers at most.
    pixels: f32,
}

pub(super) struct Selection<'a> {
    pub grid: Grid,
    pub camera: Camera,
    pub reports: &'a BTreeMap<ChunkKey, Report>,
    pub failed: &'a BTreeSet<ChunkKey>,
    pub previous: &'a BTreeSet<ChunkKey>,
}

impl Selection<'_> {
    fn ready(&self, parent: ChunkKey) -> bool {
        parent
            .children()
            .is_some_and(|children| children.iter().all(|c| self.reports.contains_key(c)))
    }

    fn cached_step(&self, key: ChunkKey) -> u32 {
        if !self.ready(key) {
            return key.step() as u32;
        }
        key.children()
            .unwrap()
            .iter()
            .map(|&c| self.cached_step(c))
            .min()
            .unwrap()
    }

    fn wants(&self, key: ChunkKey, fp: Footprint) -> bool {
        let threshold = if self.previous.contains(&key) {
            MERGE_PX
        } else {
            SPLIT_PX
        };
        key.level > 0 && fp.pixels * key.step() as f32 > threshold
    }

    fn draw(&self, leaves: &BTreeSet<ChunkKey>) -> Draw {
        let mut draw = Draw::default();
        for &key in leaves {
            let r = self.reports[&key];
            let visible = self.camera.project(key, r).visible;
            if visible {
                draw.faces += r.faces;
                draw.tiles.push(key);
            } else {
                draw.casters.push(key);
            }
            if key.level == self.grid.first.level {
                continue;
            }
            for (side, (dx, dz)) in [(0, -1), (1, 0), (0, 1), (-1, 0)].into_iter().enumerate() {
                let mut other = key.offset(dx, dz);
                if leaves.contains(&other) {
                    continue;
                }
                while other.level < self.grid.first.level {
                    other = other.parent().unwrap();
                    if leaves.contains(&other) {
                        let join = Join {
                            fine: key,
                            coarse: other,
                            side: side as u32,
                        };
                        if visible || self.camera.project(other, self.reports[&other]).visible {
                            draw.joins.push(join);
                            draw.faces += JOIN_FACES;
                        } else {
                            draw.caster_joins.push(join);
                        }
                        break;
                    }
                }
            }
        }
        draw
    }

    pub fn plan(&self, cap: u32) -> Plan {
        let mut leaves = keys(self.grid).collect::<BTreeSet<_>>();
        let mut plan = Plan {
            draw: self.draw(&leaves),
            ..Default::default()
        };
        // Spend the budget in the same centre-out order as generation.
        // Put newly exposed children straight into the queue so a cached
        // centre can reach its finest level before distant parents split.
        let candidate = |key| {
            // Biomes keep prefetched detail drawn at every zoom. Both
            // viewers give visible demand priority over background work.
            let fp = self.camera.project(key, self.reports[&key]);
            if !(self.camera.finest || self.wants(key, fp)) || !self.ready(key) {
                return None;
            }
            fp.visible.then(|| (self.camera.priority(key, fp), key))
        };
        let mut queue = leaves
            .iter()
            .copied()
            .filter_map(candidate)
            .collect::<BTreeSet<_>>();
        // The coarsest coverage alone can exceed the cap.
        let mut upper = plan.draw.faces;
        while upper <= cap
            && let Some((_, key)) = queue.pop_first()
        {
            let children = key.children().unwrap();
            let cost = children
                .iter()
                .filter_map(|&child| {
                    let r = self.reports[&child];
                    self.camera.project(child, r).visible.then_some(r.faces)
                })
                .sum::<u32>();
            leaves.remove(&key);
            leaves.extend(children);
            // At most eight new half-edge joins can touch a split.
            // Check exact joins only if the conservative bound is tight.
            let bound = upper - self.reports[&key].faces + cost + 8 * JOIN_FACES;
            if bound <= cap {
                upper = bound;
            } else {
                let exact = self.draw(&leaves).faces;
                if exact > cap {
                    for c in children {
                        leaves.remove(&c);
                    }
                    leaves.insert(key);
                    continue;
                }
                upper = exact;
            }
            plan.split.insert(key);
            queue.extend(children.into_iter().filter_map(candidate));
        }
        if !plan.split.is_empty() {
            plan.draw = self.draw(&leaves);
        }
        // Visible demand takes precedence over look-ahead. Rank the
        // nearest few *including* those already ready, so idling at a
        // fixed camera eventually stops instead of filling the world.
        let mut demand = Vec::new();
        let mut ahead = Vec::new();
        for &key in &plan.draw.tiles {
            let r = self.reports[&key];
            let fp = self.camera.project(key, r);
            let ready = self.ready(key);
            let step = key.step() as u32;
            plan.labels.push(Label {
                at: (fp.centre * Vec2::new(0.5, -0.5) + Vec2::splat(0.5)).to_array(),
                step,
                cached: self.cached_step(key),
            });
            if key.level == 0 || self.failed.contains(&key) {
                continue;
            }
            let priority = self.camera.priority(key, fp);
            if self.wants(key, fp) && !ready && plan.draw.faces < cap {
                demand.push((priority, key));
            }
            ahead.push((priority, key));
        }
        demand.sort_unstable();
        ahead.sort_unstable();
        plan.next = Request::batch(demand.into_iter().map(|(_, k)| k), false).or_else(|| {
            Request::batch(
                ahead
                    .into_iter()
                    .take(PREFETCH)
                    .map(|(_, k)| k)
                    .filter(|&k| !self.ready(k)),
                true,
            )
        });
        plan
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::preview::eye::Eye;
    use bytemuck::Zeroable;

    fn roots() -> Grid {
        Grid {
            first: ChunkKey::new(-1, -1, 1),
            width: 2,
            depth: 2,
        }
    }
    fn report(faces: u32) -> Report {
        Report {
            faces,
            status: 2,
            ..Report::zeroed()
        }
    }
    fn coarse(grid: Grid) -> BTreeMap<ChunkKey, Report> {
        keys(grid).map(|k| (k, report(100))).collect()
    }
    fn choose(
        reports: &BTreeMap<ChunkKey, Report>,
        zoom: f32,
        previous: &BTreeSet<ChunkKey>,
        cap: u32,
    ) -> Plan {
        let mut view = TerrainView {
            extent: 1,
            ..Default::default()
        };
        view.set_map(true);
        view.zoom = zoom;
        Selection {
            grid: roots(),
            camera: Camera::new(view, [600; 2], roots(), [0., 0.]),
            reports,
            failed: &BTreeSet::new(),
            previous,
        }
        .plan(cap)
    }

    #[test]
    fn full_coverage_is_the_only_exception_to_the_cap() {
        let mut reports = coarse(roots());
        let parent = roots().first;
        for child in parent.children().unwrap() {
            reports.insert(child, report(80));
        }
        let empty = BTreeSet::new();
        let tight = choose(&reports, 1.2, &empty, 399);
        assert_eq!(tight.draw.faces, 400);
        assert_eq!(tight.draw.tiles.len(), 4);
        assert!(tight.split.is_empty());
        assert!(tight.next.unwrap().speculative);
        // Three remaining roots, four children and four half-edge joins.
        let exact = choose(&reports, 1.2, &empty, 1132);
        assert_eq!(exact.draw.faces, 1132);
        assert_eq!(exact.draw.joins.len(), 4);
        assert!(exact.draw.tiles.iter().all(|k| *k != parent));
        assert_eq!(exact.draw.tiles.len(), 7);
        let below = choose(&reports, 1.2, &empty, 1131);
        assert_eq!(below.draw.faces, 400);
        assert!(below.draw.joins.is_empty());
    }

    #[test]
    fn cache_warms_without_changing_the_draw_and_hysteresis_survives_zoom() {
        let mut reports = coarse(roots());
        let empty = BTreeSet::new();
        let initial = choose(&reports, 1., &empty, TRIANGLE_CAP);
        assert!(initial.next.unwrap().speculative);
        let parent = initial.next.unwrap().parents().next().unwrap();
        let [a, b, c, d] = parent.children().unwrap();
        for child in [a, b, c] {
            reports.insert(child, report(80));
        }
        let partial = choose(&reports, 1.2, &empty, TRIANGLE_CAP);
        assert_eq!(partial.draw, initial.draw);
        assert!(!partial.next.unwrap().speculative);
        reports.insert(d, report(80));
        let warm = choose(&reports, 1., &empty, TRIANGLE_CAP);
        assert_eq!(warm.draw, initial.draw);
        assert_eq!(warm.labels.iter().filter(|l| l.cached == 1).count(), 1);
        let close = choose(&reports, 1.2, &empty, TRIANGLE_CAP);
        assert!(close.split.contains(&parent));
        let steady = choose(&reports, 1., &close.split, TRIANGLE_CAP);
        assert_eq!(steady.draw, close.draw);
        let far = choose(&reports, 0.75, &steady.split, TRIANGLE_CAP);
        assert_eq!(far.draw, initial.draw);
    }

    #[test]
    fn looking_ahead_is_bounded_and_follows_the_view_centre() {
        let grid = Grid {
            first: ChunkKey::new(-2, -2, 4),
            width: 4,
            depth: 4,
        };
        let mut view = TerrainView::default();
        view.set_map(true);
        let mut reports = coarse(grid);
        let plan = |view, reports: &BTreeMap<ChunkKey, Report>| {
            Selection {
                grid,
                camera: Camera::new(view, [768; 2], grid, [0., 0.]),
                reports,
                failed: &BTreeSet::new(),
                previous: &BTreeSet::new(),
            }
            .plan(TRIANGLE_CAP)
        };
        let request = plan(view, &reports).next.unwrap();
        assert!(request.speculative);
        assert_eq!(request.len(), 16);
        assert_eq!(
            request.parents().collect::<Vec<_>>(),
            [
                ChunkKey::new(-1, -1, 4),
                ChunkKey::new(0, -1, 4),
                ChunkKey::new(-1, 0, 4),
                ChunkKey::new(0, 0, 4),
            ]
        );
        for parent in request.parents() {
            for c in parent.children().unwrap() {
                reports.insert(c, report(100));
            }
        }
        let warm = plan(view, &reports);
        assert!(warm.next.is_none());
        assert_eq!(warm.draw.faces, 1600);
        view.pan([-0.32, 0.32]);
        let panned = plan(view, &reports);
        assert!(
            panned
                .next
                .unwrap()
                .parents()
                .any(|k| k == ChunkKey::new(1, -2, 4))
        );
        view.fit();
        view.zoom_at(8., [0., 0.]);
        let zoomed = plan(view, &reports);
        assert_eq!(zoomed.draw.tiles.len(), 4);
        assert!(zoomed.draw.tiles.iter().all(|k| k.level == 3));
        assert!(!zoomed.next.unwrap().speculative);
    }

    #[test]
    fn a_batch_follows_nearby_tiles_across_block_boundaries() {
        let keys = [(2, -2), (1, -2), (2, -3), (1, -3), (2, -7), (0, -3)];
        let request =
            Request::batch(keys.map(|(x, z)| ChunkKey::new(x, z, 2)).into_iter(), false).unwrap();
        let grid = request.grid();
        assert_eq!(grid.first, ChunkKey::new(0, -6, 1));
        assert_eq!([grid.width, grid.depth], [6, 4]);
        assert_eq!(
            request.parents().map(|p| (p.x, p.z)).collect::<Vec<_>>(),
            [(0, -3), (1, -3), (2, -3), (1, -2), (2, -2)]
        );
    }

    #[test]
    fn visible_work_starts_at_the_centre_even_when_outer_terrain_is_rough() {
        let grid = Grid {
            first: ChunkKey::new(-2, -2, 4),
            width: 4,
            depth: 4,
        };
        let mut view = TerrainView::default();
        view.set_map(true);
        let mut reports = coarse(grid);
        for (&key, r) in &mut reports {
            if !(-1..=0).contains(&key.x) || !(-1..=0).contains(&key.z) {
                r.max_error = 8.;
            }
        }
        let plan = Selection {
            grid,
            camera: Camera::new(view, [1400; 2], grid, [0., 0.]),
            reports: &reports,
            failed: &BTreeSet::new(),
            previous: &BTreeSet::new(),
        }
        .plan(TRIANGLE_CAP);
        let request = plan.next.unwrap();
        assert!(!request.speculative);
        assert_eq!(request.len(), 32);
        for z in -1..=0 {
            for x in -1..=0 {
                assert!(request.parents().any(|p| p == ChunkKey::new(x, z, 4)));
            }
        }
        // No corner should displace a nearer edge in the same wave.
        assert!(
            request
                .parents()
                .all(|p| (-1..=0).contains(&p.x) || (-1..=0).contains(&p.z))
        );
    }

    #[test]
    fn perspective_shows_the_tiles_in_front_and_refines_the_coarsest_looking() {
        let eye = Eye {
            at: Vec3::new(0., 100., 0.),
            focus: Vec3::new(0., 0., -300.),
            width: 1.,
        };
        let view = TerrainView {
            eye: Some((eye, Vec3::ZERO)),
            ..Default::default()
        };
        let size = [1600, 900];
        let camera = Camera::new(view, size, roots(), [0., 0.]);
        let look = |x, z, level| {
            let key = ChunkKey::new(x, z, level);
            let fp = camera.project(key, report(100));
            (fp, camera.priority(key, fp))
        };

        // A tile is in view if any part of it is, even if every corner is outside.
        let clip = eye.clip(size);
        for level in 0..8 {
            for (x, z) in (-4..4).flat_map(|x| (-4..4).map(move |z| (x, z))) {
                let key = ChunkKey::new(x, z, level);
                let (corner, side) = (key.min_corner().as_vec2(), key.size() as f32);
                let mut parts = (0..=16).flat_map(|i| (0..=16).map(move |j| (i, j)));
                let seen = parts.any(|(i, j)| {
                    let xz = corner + side * Vec2::new(i as f32, j as f32) / 16.;
                    let at = clip * Vec4::new(xz.x, 0., xz.y, 1.);
                    at.w > 0. && at.x.abs() <= at.w && at.y.abs() <= at.w
                });
                assert!(!seen || look(x, z, level).0.visible, "{key:?}");
            }
        }
        assert!(!look(0, 3, 6).0.visible, "behind the camera");

        // Closer tiles come first, but not before larger cells that are little
        // further away.
        assert!(look(0, -1, 4).1 < look(0, -8, 4).1);
        assert!(look(0, -1, 5).1 < look(0, -1, 2).1);
    }

    #[test]
    fn tight_budget_reaches_the_panned_centre_before_cheaper_outer_splits() {
        let grid = Grid {
            first: ChunkKey::new(-2, -2, 4),
            width: 4,
            depth: 4,
        };
        let mut view = TerrainView::default();
        view.set_map(true);
        view.pan([-0.06, 0.06]);
        let central = ChunkKey::new(0, -1, 4);
        let child = ChunkKey::new(0, -1, 3);
        let far = ChunkKey::new(-2, 1, 4);
        let mut reports = coarse(grid);
        reports.get_mut(&far).unwrap().max_error = 8.;
        for parent in [central, child, far] {
            for k in parent.children().unwrap() {
                reports.insert(k, report(if parent == far { 40 } else { 100 }));
            }
        }
        // 22 visible leaves, eight then six additional half-edge joins.
        let plan = Selection {
            grid,
            camera: Camera::new(view, [2800; 2], grid, [0., 0.]),
            reports: &reports,
            failed: &BTreeSet::new(),
            previous: &BTreeSet::new(),
        }
        .plan(3992);
        assert_eq!(plan.split, BTreeSet::from([central, child]));
        assert_eq!(plan.draw.faces, 3992);
        assert!(plan.draw.tiles.contains(&far));
    }
}
