//! Prepares border data for the GPU to calculate terrain heights in a
//! planned region or on either side of an open border.
use super::*;

// These limits match Field in field.wesl. Reject oversized borders so the
// shader never receives an incomplete polygon.
pub(super) const MAX_ZONES: usize = 2;
pub(super) const MAX_EDGES: usize = 16;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Zone {
    fade: f32,
    strip: f32,
    reach: f32,
    count: u32,
    edges: [u32; MAX_EDGES],
}
impl Zone {
    pub fn valid(&self) -> bool {
        [self.fade, self.strip, self.reach]
            .into_iter()
            .all(|v| v.is_normal() && v > 0.)
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Edge {
    first: u32,
    count: u32,
    knots: u32,
    intervals: u32,
    length: f32,
    ramp: f32,
    scale: u32,
    steps: u32,
    ends: [u32; 2],
    weights: [f32; 2],
}

pub(super) struct Borders {
    pub anchor: DVec2,
    pub zones: [Zone; MAX_ZONES],
    pub zone_count: u32,
    pub edges: [Edge; MAX_EDGES],
    pub edge_count: u32,
    pub knots: u32,
    pub scales: Vec<[[f32; 4]; 2]>,
    pub segments: Vec<Segment>,
    // Origins for endpoint and profile samples, after the grid's blocks.
    pub blocks: Vec<(DVec2, f64)>,
    base: u32,
}

impl Borders {
    pub fn new(anchor: DVec2, base: u32) -> Self {
        Self {
            anchor,
            base,
            zones: Zeroable::zeroed(),
            zone_count: 0,
            edges: Zeroable::zeroed(),
            edge_count: 0,
            knots: 0,
            scales: Vec::new(),
            segments: Vec::new(),
            blocks: Vec::new(),
        }
    }

    fn block(&mut self, point: DVec2, span: f64) -> u32 {
        let id = self.base + self.blocks.len() as u32;
        self.blocks.push((point, span));
        id
    }

    // With `sampled`, the GPU samples heights at regular intervals along the edge.
    fn edge(&mut self, points: &[DVec2], sampled: bool) -> Result<usize, String> {
        let id = self.edge_count as usize;
        if id >= MAX_EDGES || self.segments.len() + points.len() > 8193 {
            return Err("Too many edges or segments on a terrain border".into());
        }
        let mut edge = Edge::zeroed();
        edge.first = self.segments.len() as u32;
        edge.count = points.len() as u32 - 1;
        edge.ends = [points[0], *points.last().unwrap()].map(|p| self.block(p, 0.));
        let length = points.windows(2).map(|p| p[0].distance(p[1])).sum::<f64>();
        let intervals = (length / 32.).ceil() as u32;
        let step = length / (32. * f64::from(intervals));
        let mut along = 0.;
        for pair in points.windows(2) {
            let delta = pair[1] - pair[0];
            let len = delta.length();
            let start = (pair[0] - self.anchor).as_vec2();
            let end = (pair[1] - self.anchor).as_vec2();
            if !len.is_finite()
                || len < 0.01
                || len + along > 65536.
                || start == end
                || !start.is_finite()
                || !end.is_finite()
            {
                return Err("Unresolvable segment or border longer than 65,536 m".into());
            }
            let first = self.base + self.blocks.len() as u32;
            let parts = (len / 32.).ceil() as u32;
            if sampled {
                for i in 0..parts {
                    let f = f64::from(i) / f64::from(parts);
                    self.block(pair[0] + delta * f, len / f64::from(parts));
                }
            }
            let knot = (along / step).floor() as u32;
            self.segments.push(Segment {
                start: start.to_array(),
                end: end.to_array(),
                knot,
                remainder: (along - step * f64::from(knot)) as f32,
                direction: (delta / len).as_vec2().to_array(),
                length: len as f32,
                along: along as f32,
                first,
                parts,
            });
            along += len;
        }
        edge.length = along as f32;
        edge.scale = self.scales.len() as u32;
        if sampled {
            edge.knots = self.knots;
            edge.intervals = intervals;
            self.knots += edge.intervals * 32 + 1;
        }
        self.edges[id] = edge;
        self.edge_count += 1;
        Ok(id)
    }

    pub fn open(
        &mut self,
        grid: Grid,
        border: &Border,
        sides: [&TerrainOptions; 2],
    ) -> Result<(), String> {
        let points = &border.polyline;
        if points.len() < 2 || points.len() > 1025 || points.iter().any(|p| !p.is_finite()) {
            return Err("Expected a finite border of 1–1024 segments".into());
        }
        let a = points[0];
        let b = *points.last().unwrap();
        let sign = (b.y - a.y).signum();
        if points
            .windows(2)
            .any(|p| (p[1].y - p[0].y).signum() != sign || p[1].y == p[0].y)
            || a.y.min(b.y) > grid.first.min_corner().y - grid.first.step()
            || a.y.max(b.y)
                < grid.first.min_corner().y + (f64::from(grid.depth) * 64. + 1.) * grid.first.step()
        {
            return Err("The border must be monotone in Z and span the grid and halo".into());
        }
        let mut polyline = points.clone();
        if (a.x, a.y) > (b.x, b.y) {
            polyline.reverse();
        }
        self.anchor = polyline[0];
        self.edge(&polyline, true)?;
        if self.segments.iter().any(|s| s.start[1] == s.end[1]) {
            return Err("Border segment too short to resolve".into());
        }
        let meeting = field::meeting(sides, border.meeting);
        self.scales
            .push(meeting.map(|m| [m.scales[0], m.scales[1], m.scales[2], 0.]));
        self.zone_count = 2;
        for (zone, m) in self.zones.iter_mut().zip(meeting) {
            zone.count = 1;
            zone.fade = m.fade;
            zone.strip = m.strip;
            zone.reach = m.reach;
        }
        Ok(())
    }

    /// A resolved region uses its planner's shared edge agreements. The
    /// neighbour may have a different seed or a different recipe at *each*
    /// edge, and a third terrain can set a corner pin.
    pub(super) fn planned(&mut self, plan: &field::RegionPlan) -> Result<Vec<[f32; 2]>, String> {
        let mut knots = Vec::new();
        if plan.borders.is_empty() {
            return Ok(knots);
        }
        if plan.borders.len() > MAX_EDGES {
            return Err("Too many active borders on a planned region".into());
        }
        self.anchor = plan.anchor;
        let mut zone = Zone {
            fade: plan.fade,
            strip: plan.strip,
            reach: field::border_reach(plan.fade, plan.strip),
            count: plan.borders.len() as u32,
            ..Zone::zeroed()
        };
        if !zone.valid() {
            return Err("Invalid planned border fade".into());
        }
        for (j, side) in plan.borders.iter().enumerate() {
            if side.path.len() < 2 || side.scales.len() < 2 {
                return Err("Incomplete border path or scale schedule".into());
            }
            let id = self.edge(&side.path, false)?;
            zone.edges[j] = id as u32;
            let edge = &mut self.edges[id];
            edge.steps = side.scales.len() as u32 - 1;
            for &[a, b, c] in &side.scales {
                self.scales.push([[a, b, c, 0.]; 2]);
            }
            match &side.agreement {
                field::Agreement::Shared(samples) => {
                    if samples.len() < 2 || samples.windows(2).any(|s| s[0][0] >= s[1][0]) {
                        return Err("Non-increasing terrain border profile".into());
                    }
                    edge.knots = knots.len() as u32;
                    edge.intervals = samples.len() as u32 - 1;
                    knots.extend_from_slice(samples);
                }
                field::Agreement::Relative { offsets, ramp } => {
                    edge.weights = *offsets;
                    edge.ramp = *ramp;
                }
                field::Agreement::Scales => {}
            }
        }
        // All edge parameters have been resolved already. No separate
        // octave blocks for profile construction are needed.
        self.blocks.clear();
        self.zones[0] = zone;
        self.zone_count = 1;
        Ok(knots)
    }
}
