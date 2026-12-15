//! Choose what to draw separately from what to build. Only small, audited
//! tile reports travel back from the GPU. All cut decisions use those reports.
use super::{ChunkKey, Grid, TerrainView};
use glam::Vec2;
use procgena_terrain_gpu::Report;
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
    mask: u8,
    pub speculative: bool,
}

impl Request {
    // Fixed 2×2 parent blocks straddle the world axes. Each contains
    // up to 16 children, one Pecania arena. Keep the sampling origin
    // independent of priority order and which slots are already cached.
    fn batch(mut order: impl Iterator<Item = ChunkKey>, speculative: bool) -> Option<Self> {
        let first = order.next()?;
        let origin = first.offset(-(first.x + 1).rem_euclid(2), -(first.z + 1).rem_euclid(2));
        let mut mask = 0;
        for k in std::iter::once(first).chain(order) {
            let (x, z) = (k.x - origin.x, k.z - origin.z);
            if k.level == origin.level && (0..2).contains(&x) && (0..2).contains(&z) {
                mask |= 1 << (x + 2 * z);
            }
        }
        Some(Self {
            origin,
            mask,
            speculative,
        })
    }

    pub fn parents(self) -> impl Iterator<Item = ChunkKey> {
        (0..4)
            .filter(move |i| self.mask & (1 << i) != 0)
            .map(move |i| self.origin.offset(i % 2, i / 2))
    }

    pub fn len(self) -> u32 {
        4 * self.mask.count_ones()
    }

    pub fn grid(self) -> Grid {
        Grid {
            first: self.origin.children().unwrap()[0],
            width: 4,
            depth: 4,
        }
    }

    pub fn same_tiles(self, other: Self) -> bool {
        self.origin == other.origin && self.mask == other.mask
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

// Match project_point in terrain.wgsl. The base extent's frame, colour
// range and shadow origin stay fixed as individual meshes are replaced.
pub(super) struct Camera {
    right: Vec2,
    up: Vec2,
    elevation: f32,
    focus: Vec2,
    height: f32,
    scale: Vec2,
    pixels: f32,
    pan: Vec2,
    interest: Vec2,
}

impl Camera {
    pub fn new(view: TerrainView, size: [u32; 2], grid: Grid, range: [f32; 2]) -> Self {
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
        let pixels = 0.94 * view.zoom * (dim.x / across).min(dim.y / tall);
        Self {
            right,
            up,
            elevation: cb,
            pixels: pixels * 0.5,
            scale: Vec2::splat(pixels) / dim,
            focus: if wide { centre * (1. - close) } else { centre },
            height: if wide {
                150.
            } else {
                (range[0] + range[1]) * 0.5
            },
            pan: view.pan * Vec2::new(2., -2.),
            interest: view.interest * Vec2::new(2., -2.),
        }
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
        Footprint { centre, extent }
    }
}

#[derive(Clone, Copy)]
struct Footprint {
    centre: Vec2,
    extent: Vec2,
}
impl Footprint {
    fn visible(self) -> bool {
        // Leave a thin guard band for edge joins and roundoff.
        (self.centre.abs() - self.extent).max_element() <= 1.025
    }
    fn distance(self, point: Vec2) -> f32 {
        ((self.centre - point).abs() - self.extent)
            .max(Vec2::ZERO)
            .length_squared()
            + 0.05 * self.centre.distance_squared(point)
    }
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

    fn wants(&self, key: ChunkKey) -> bool {
        let threshold = if self.previous.contains(&key) {
            MERGE_PX
        } else {
            SPLIT_PX
        };
        key.level > 0 && self.camera.pixels * key.step() as f32 > threshold
    }

    fn draw(&self, leaves: &BTreeSet<ChunkKey>) -> Draw {
        let mut draw = Draw::default();
        for &key in leaves {
            let r = self.reports[&key];
            let visible = self.camera.project(key, r).visible();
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
                        if visible || self.camera.project(other, self.reports[&other]).visible() {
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
        // The extent's coarsest mesh is always allowed. Further splits
        // must fit, including all newly exposed cross-level joins.
        for level in (1..=self.grid.first.level).rev() {
            if plan.draw.faces > cap {
                break;
            }
            let mut candidates = Vec::new();
            for &k in &plan.draw.tiles {
                if k.level != level || !self.wants(k) || !self.ready(k) {
                    continue;
                }
                let parent = self.reports[&k];
                let area = self.camera.project(k, parent);
                let children = k.children().unwrap();
                let cost = children
                    .iter()
                    .filter_map(|&k| {
                        let child = self.reports[&k];
                        self.camera
                            .project(k, child)
                            .visible()
                            .then_some(child.faces)
                    })
                    .sum::<u32>();
                let gain = (1. + parent.max_error) / (1. + area.distance(Vec2::ZERO));
                let priority = gain / (cost.saturating_sub(parent.faces).max(1) as f32);
                candidates.push((priority, k, children, cost));
            }
            candidates.sort_by(|a, b| b.0.total_cmp(&a.0));
            // At most eight new half-edge joins can touch a split.
            // Account conservatively in bulk until the remaining budget
            // is tight enough to warrant checking the exact neighbours.
            let mut upper = plan.draw.faces;
            let mut changed = false;
            for (_, key, children, cost) in candidates {
                leaves.remove(&key);
                leaves.extend(children);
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
                changed = true;
            }
            if changed {
                plan.draw = self.draw(&leaves);
            }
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
            let distance = fp
                .distance(self.camera.interest)
                .min(fp.distance(Vec2::ZERO) + 0.08);
            if self.wants(key) && !ready && plan.draw.faces < cap {
                demand.push(((1. + distance) / (1. + r.max_error), key));
            }
            ahead.push((distance, key));
        }
        // A pan can put the point of interest just outside the frame.
        // Prepare the next strip without spending any draw triangles.
        if self.camera.interest.abs().max_element() > 1. {
            for &k in &plan.draw.casters {
                if k.level > 0 && !self.failed.contains(&k) {
                    let distance = self
                        .camera
                        .project(k, self.reports[&k])
                        .distance(self.camera.interest);
                    if distance < 0.12 {
                        ahead.push((distance, k));
                    }
                }
            }
        }
        let closest = |list: &mut Vec<(f32, ChunkKey)>| list.sort_by(|a, b| a.0.total_cmp(&b.0));
        closest(&mut demand);
        closest(&mut ahead);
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
    fn looking_ahead_is_bounded_and_follows_the_cursor() {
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
        assert_eq!(request.grid().first, ChunkKey::new(-2, -2, 3));
        for parent in request.parents() {
            for c in parent.children().unwrap() {
                reports.insert(c, report(100));
            }
        }
        let warm = plan(view, &reports);
        assert!(warm.next.is_none());
        assert_eq!(warm.draw.faces, 1600);
        view.interest = Vec2::new(0.38, -0.38);
        let pointed = plan(view, &reports);
        assert_eq!(pointed.draw, warm.draw);
        assert_eq!(
            pointed.next.unwrap().parents().next().unwrap(),
            ChunkKey::new(1, -2, 4)
        );
        view.zoom_at(8., [0., 0.]);
        let zoomed = plan(view, &reports);
        assert_eq!(zoomed.draw.tiles.len(), 4);
        assert!(zoomed.draw.tiles.iter().all(|k| k.level == 3));
        assert!(!zoomed.next.unwrap().speculative);
    }
}
