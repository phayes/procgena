//! Reduced meshes for woody plants, sampled from the original growth grids.

use std::collections::HashMap;

use glam::{DVec3, Vec3};

use crate::{Plan, Recipe, Surface};

/// Vertex columns less one on a foliage card: left edge, crease, right edge.
const CARD_COLS: usize = 2;

/// Low-discrepancy step which picks the surviving leaves.
const LEAF_SEQUENCE: f64 = 0.618_033_988_75;

/// A source grid of `rows` by `cols` quads, resampled to `h` by `w`.
#[derive(Clone, Copy)]
struct Grid {
    start: usize,
    rows: usize,
    cols: usize,
    h: usize,
    w: usize,
}

impl Grid {
    /// First source vertex of the ring drawn at reduced row `y`.
    fn ring(&self, y: usize) -> usize {
        self.start + sample(y, self.rows, self.h) * (self.cols + 1)
    }

    /// Centre of a drawn ring, leaving out the duplicated seam vertex.
    fn centre(&self, pos: &[[f32; 3]], y: usize) -> DVec3 {
        let first = self.ring(y);
        let sum: DVec3 = pos[first..first + self.cols]
            .iter()
            .map(|&p| point(p))
            .sum();
        sum * (1.0 / self.cols as f64)
    }

    /// Record the retained source vertices and write the quads between them.
    fn emit(&self, picks: &mut Vec<usize>, out: &mut Surface) {
        for y in 0..=self.h {
            let row = self.ring(y);
            for x in 0..=self.w {
                let id = picks.len();
                picks.push(row + sample(x, self.cols, self.w));
                if x > 0 && y > 0 {
                    let a = id - self.w - 2;
                    out.quad(a, a + 1, id, id - 1);
                }
            }
        }
    }
}

/// Reduce a tree or shrub to roughly `factor` of its triangles.
///
/// `links` and `blades` keep the grid ids of the source plan, so they do not
/// index the reduced `grids`. Frames follow their reduced support and scale.
pub(crate) fn reduce(p: &Recipe, src: &Plan, factor: f64) -> Plan {
    assert!(factor > 0.0 && factor < 1.0, "invalid mesh detail");
    let mut out = Plan::default();
    let paths = reduce_wood(p, src, factor, &mut out);
    reduce_foliage(p, src, factor, &paths, &mut out);
    out
}

/// Returns the sampling of each source grid, or `None` where it was dropped.
fn reduce_wood(p: &Recipe, src: &Plan, factor: f64, out: &mut Plan) -> Vec<Option<Grid>> {
    let step = factor.sqrt();
    let distant = factor < 0.03;
    let mut paths = Vec::with_capacity(src.grids.len());
    let mut picks = Vec::new();
    let mut next_start = 0;
    let mut next_face = first_tip_face(src);

    for (id, &[rows, cols, level]) in src.grids.iter().enumerate() {
        // Keep walking the source offsets, even for omitted twigs and their tips.
        let start = next_start;
        next_start += (rows + 1) * (cols + 1);
        let cap = src.tip_caps.get(id).copied().unwrap_or(false);
        let face = next_face.filter(|_| cap);
        if cap {
            next_face = next_face.map(|first| first + cols + 1);
        }

        // Fine shoots disappear first. Preserve the main branch skeleton.
        if distant && level >= 3 {
            paths.push(None);
            continue;
        }

        let (min_rows, min_sides) = match (level, distant) {
            (0, false) => (9, 8),
            (0, true) => (5, 5),
            (1, false) => (3, 5),
            (1, true) => (2, 3),
            _ => (1, 3),
        };
        let mut h = scaled(rows, step).max(min_rows).min(rows);
        let mut w = scaled(cols, step).max(min_sides).min(cols);
        if p.surface_roots > 0.0 && src.links[id][0] < 0.0 {
            // Preserve the ground seam, opposite crest and centre fork anchor.
            // Odd ring counts skip the fork on curved roots at low detail.
            h = if level == 1 {
                (h + h % 2).max(6)
            } else {
                h.max(3)
            };
            w = (w - w % 2).max(4);
        }

        let grid = Grid {
            start,
            rows,
            cols,
            h,
            w,
        };
        grid.emit(&mut picks, &mut out.wood);
        if cap {
            // Prefer the duplicated planar tip face; otherwise fan the side rim.
            if let Some(face) = face {
                picks.extend((0..=w).map(|x| face + sample(x, cols, w)));
            }
            let rim = picks.len() - (w + 1);
            for x in 1..w - 1 {
                out.wood.tri(rim, rim + x, rim + x + 1);
            }
        }

        paths.push(Some(grid));
        out.grids.push([h, w, level]);
        out.links.push(src.links[id]);
        out.tip_caps.push(cap);
    }

    copy_attributes(&src.wood, &picks, &mut out.wood);
    out.skin = picks
        .iter()
        .map(|&pick| src.skin.get(pick).copied().unwrap_or(0.0))
        .collect();
    // Joints are a sparse list keyed by vertex, so move them to the new ids.
    let joints: HashMap<usize, [f32; 3]> = src
        .joints
        .iter()
        .map(|&[vertex, x, y, z]| (vertex as usize, [x, y, z]))
        .collect();
    out.joints = picks
        .iter()
        .enumerate()
        .filter_map(|(id, pick)| joints.get(pick).map(|&[x, y, z]| [id as f32, x, y, z]))
        .collect();
    paths
}

/// Planar tip faces follow every side grid, in grid order, at the end of the
/// wood. Returns the first one, or `None` if the source has only side rims.
fn first_tip_face(src: &Plan) -> Option<usize> {
    let sides: usize = src
        .grids
        .iter()
        .map(|[rows, cols, _]| (rows + 1) * (cols + 1))
        .sum();
    let faces: usize = src
        .grids
        .iter()
        .zip(&src.tip_caps)
        .filter(|&(_, &cap)| cap)
        .map(|([_, cols, _], _)| cols + 1)
        .sum();
    let count = src.wood.count();
    (faces > 0 && count >= sides + faces).then(|| count - faces)
}

fn reduce_foliage(p: &Recipe, src: &Plan, factor: f64, paths: &[Option<Grid>], out: &mut Plan) {
    if src.leaves == 0 {
        return;
    }
    let stride = src.foliage.count() / src.leaves;
    let rows = stride / (CARD_COLS + 1) - 1;
    let h = scaled(rows, factor.sqrt()).max(1);
    let w = if factor > 0.35 { 2 } else { 1 };
    let keep = (factor.powf(0.65) * 1.3).min(1.0);
    // Compensate projected area as sprays are thinned. Limit enlargement
    // at the last two levels to keep individual cards inside the crown.
    let scale = keep.powf(-0.43).min(2.52);
    let anchored = p.shape == "needle"
        && (p.leaf_source == "Douglas Fir"
            || (p.species == "Douglas Fir" && p.leaf_source == "native"));

    let mut picks = Vec::new();
    let mut pos = Vec::new();
    for leaf in 0..src.leaves {
        // Nested subsets preserve both seed layout and atlas quadrant choices.
        if (leaf as f64 * LEAF_SEQUENCE).fract() >= keep {
            continue;
        }
        let start = leaf * stride;
        let card = Grid {
            start,
            rows,
            cols: CARD_COLS,
            h,
            w,
        };
        let first = picks.len();
        card.emit(&mut picks, &mut out.foliage);

        // Grow the card about the middle of its base, then carry it to the
        // reduced twig. The tip moves less, which keeps the crown outline.
        let base = point(src.foliage.pos[start + 1]);
        let support = if anchored {
            shoot_anchor(src, paths, leaf)
        } else {
            None
        };
        for (n, &pick) in picks[first..].iter().enumerate() {
            let mut moved = (base + (point(src.foliage.pos[pick]) - base) * scale).as_vec3();
            if let Some(support) = support {
                let y = n / (w + 1);
                let weight = 1.0 - (0.35 * y as f64) / h as f64;
                moved = (moved.as_dvec3() + (support - base) * weight).as_vec3();
            }
            pos.push(moved.to_array());
        }

        out.leaves += 1;
        out.blades.extend(src.blades.get(leaf));
        if let Some(&frame) = src.frames.get(leaf) {
            out.frames.push(crate::Blade {
                base: support.map_or(frame.base, |v| v.as_vec3().to_array()),
                size: frame.size * scale as f32,
                ..frame
            });
        }
    }
    copy_attributes(&src.foliage, &picks, &mut out.foliage);
    out.foliage.pos = pos;
}

/// A reduced twig can lose its arch, or disappear altogether on Mobile.
/// Find the point on the surviving twig or fork which now carries a leaf.
fn shoot_anchor(src: &Plan, paths: &[Option<Grid>], leaf: usize) -> Option<DVec3> {
    let &[id, t] = src.blades.get(leaf)?;
    let (path, t) = match path_at(paths, id) {
        Some(path) => (path, t),
        None => {
            let &[parent, t, _] = src.links.get(id as usize)?;
            (path_at(paths, parent)?, t)
        }
    };
    let row = f64::from(t) * path.h as f64;
    let below = path.centre(&src.wood.pos, row.floor() as usize);
    let above = path.centre(&src.wood.pos, row.ceil() as usize);
    Some(below + (above - below) * row.fract())
}

/// Look up a source grid id. Pinned roots have a parent of -1.
fn path_at(paths: &[Option<Grid>], id: f32) -> Option<Grid> {
    if id < 0.0 {
        return None;
    }
    paths.get(id as usize).copied().flatten()
}

/// Copy every vertex attribute from the retained source vertices.
fn copy_attributes(src: &Surface, picks: &[usize], out: &mut Surface) {
    out.pos = gather(&src.pos, picks);
    out.nor = gather(&src.nor, picks);
    out.tint = gather(&src.tint, picks);
    out.uv = gather(&src.uv, picks);
    out.wind = gather(&src.wind, picks);
    out.instance = gather(&src.instance, picks);
}

/// Optional attributes stay empty.
fn gather<T: Copy>(values: &[T], picks: &[usize]) -> Vec<T> {
    if values.is_empty() {
        return Vec::new();
    }
    picks.iter().map(|&pick| values[pick]).collect()
}

/// Source index nearest to step `i` of `steps`, rounding half up.
fn sample(i: usize, total: usize, steps: usize) -> usize {
    (2 * i * total + steps) / (2 * steps)
}

/// Grid size scaled along one axis, before the silhouette minimum applies.
fn scaled(size: usize, step: f64) -> usize {
    (size as f64 * step).round() as usize
}

fn point(p: [f32; 3]) -> DVec3 {
    Vec3::from(p).as_dvec3()
}
