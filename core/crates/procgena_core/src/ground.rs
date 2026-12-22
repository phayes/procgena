//! Ground shapes for scattering things over land: a height and a slope for
//! each World position in X and Z, with Y up.
//!
//! Generators that spread copies over ground, such as sticks or trees, take
//! a [`Ground`]. Use [`FlatGround`], any closure `Fn(DVec2) -> f32`, or a
//! [`HeightGrid`] sampled from a function or from another generator's mesh.

use glam::{DVec2, I64Vec2, Vec2, Vec3};

/// Distance in metres on each side of a point that [`Ground::gradient`]'s
/// default looks at to work out the slope.
pub const GRADIENT_STEP: f64 = 0.5;

/// The ground at one point: its height and how fast it rises.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GroundSample {
    /// Height in metres, or NaN where there is no ground.
    pub height: f32,
    /// How much the height rises per metre along X (`x`) and along Z (`y`).
    /// NaN where the ground can't say, such as at a spot with no ground or
    /// between two holes.
    pub gradient: Vec2,
}

impl GroundSample {
    /// Returns the ground's upward unit normal. NaN where the gradient is.
    pub fn normal(&self) -> Vec3 {
        Vec3::new(-self.gradient.x, 1.0, -self.gradient.y).normalize()
    }

    /// Returns the steepest slope at this point, in degrees from 0 (level)
    /// up to 90 (a wall). NaN where the gradient is.
    pub fn slope_degrees(&self) -> f32 {
        self.gradient.length().atan().to_degrees()
    }
}

/// The shape of the ground: a height for each World position in X and Z,
/// with Y up.
///
/// Positions are World positions in metres, as `DVec2` (`x` is X, `y` is
/// Z), so the ground stays exact far from the origin. Heights and slopes
/// are `f32`.
///
/// Any closure `Fn(DVec2) -> f32` that is `Send + Sync` can be used as
/// ground. [`FlatGround`] and [`HeightGrid`] are ready-made grounds.
pub trait Ground: Send + Sync {
    /// Returns the ground's height in metres at World position `p`, or NaN
    /// where there is no ground; nothing is placed there.
    fn height(&self, p: DVec2) -> f32;

    /// Returns how much the height rises per metre along X and Z at `p`.
    ///
    /// The default compares heights [`GRADIENT_STEP`] metres to each side
    /// of `p` (central differences). Where only one side has ground, such
    /// as at the edge of the ground or of a hole, it compares that side with
    /// `p` instead. On an axis where neither side has ground, or where `p`
    /// has none and needs to be compared, the slope along that axis is NaN.
    fn gradient(&self, p: DVec2) -> Vec2 {
        central_differences(self, p, GRADIENT_STEP)
    }

    /// Returns the height and the gradient at `p` together. Grounds that can
    /// work out both at once override it; callers that need both should
    /// use it.
    fn sample(&self, p: DVec2) -> GroundSample {
        GroundSample {
            height: self.height(p),
            gradient: self.gradient(p),
        }
    }

    /// Returns the whole ground in a form that can be copied, such as to the
    /// GPU, or [`GroundShape::Asked`] if it can only be asked point by point.
    ///
    /// A ground that returns anything else must give that shape's height and
    /// gradient at every point.
    fn shape(&self) -> GroundShape<'_> {
        GroundShape::Asked
    }
}

/// A whole [`Ground`], as [`Ground::shape`] gives it.
#[derive(Debug, Clone, Copy)]
pub enum GroundShape<'a> {
    /// Level ground at height 0, everywhere.
    Flat,
    /// The heights of a grid.
    Grid(&'a HeightGrid),
    /// Ground that is only known by asking for each point.
    Asked,
}

/// Returns the gradient of `ground` at `p` from heights `step` metres to
/// each side along X and Z.
///
/// On an axis where only one side has ground, it compares that side with
/// `p` itself instead. An axis is NaN where neither side has ground, or
/// where only one side does and `p` has none.
fn central_differences<G: Ground + ?Sized>(ground: &G, p: DVec2, step: f64) -> Vec2 {
    // Ask for the height at `p` only if an axis needs it, and only once.
    let mut here = None;
    let mut along = |axis: DVec2| {
        let ahead = ground.height(p + axis * step);
        let behind = ground.height(p - axis * step);
        let here = || *here.get_or_insert_with(|| ground.height(p));
        slope(behind, here, ahead, step)
    };
    Vec2::new(along(DVec2::X), along(DVec2::Y))
}

/// Returns the slope from the heights `step` metres to each side, or from
/// the side that isn't NaN and the height at the point itself.
fn slope(behind: f32, here: impl FnOnce() -> f32, ahead: f32, step: f64) -> f32 {
    match (ahead.is_nan(), behind.is_nan()) {
        (false, false) => (ahead - behind) / (2.0 * step) as f32,
        (true, true) => f32::NAN,
        (false, true) => (ahead - here()) / step as f32,
        (true, false) => (here() - behind) / step as f32,
    }
}

/// Flat ground at `y = 0`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct FlatGround;

impl Ground for FlatGround {
    fn height(&self, _p: DVec2) -> f32 {
        0.0
    }

    fn gradient(&self, _p: DVec2) -> Vec2 {
        Vec2::ZERO
    }

    fn shape(&self) -> GroundShape<'_> {
        GroundShape::Flat
    }
}

impl<F: Fn(DVec2) -> f32 + Send + Sync> Ground for F {
    fn height(&self, p: DVec2) -> f32 {
        self(p)
    }
}

/// Ground heights sampled on a regular grid in X and Z, blended smoothly
/// between samples.
///
/// Sampling once and reusing the grid is useful when the real ground is
/// slow to query, such as a mesh. Outside the grid there is no ground, and
/// neither is there where any of the four surrounding samples has none.
///
/// Its gradient compares heights one cell to each side. Within one cell of
/// the grid's edge, or of a spot with no ground, it compares the side that
/// has ground with the point itself, so the slope is known everywhere the
/// height is, except in a gap less than two cells wide between holes.
#[derive(Debug, Clone, PartialEq)]
pub struct HeightGrid {
    origin: DVec2,
    cell: f64,
    columns: u32,
    rows: u32,
    heights: Vec<f32>,
}

impl HeightGrid {
    /// Samples `height` every `cell` metres over the rectangle from `min`
    /// to `max` (World positions, `x` and Z). `height` may return NaN where
    /// there is no ground.
    ///
    /// # Panics
    ///
    /// Panics if `cell` is less than a millionth of a metre or more than a
    /// million metres, or `max` is not above `min` in both directions.
    pub fn from_fn(min: DVec2, max: DVec2, cell: f64, height: impl Fn(DVec2) -> f32) -> Self {
        assert!((1.0e-6..=1.0e6).contains(&cell) && max.x > min.x && max.y > min.y);
        let columns = ((max.x - min.x) / cell).ceil() as u32 + 1;
        let rows = ((max.y - min.y) / cell).ceil() as u32 + 1;
        let heights = (0..rows)
            .flat_map(|r| (0..columns).map(move |c| (c, r)))
            .map(|(c, r)| height(min + DVec2::new(f64::from(c), f64::from(r)) * cell))
            .collect();
        Self::from_samples(min, cell, columns, rows, heights)
    }

    /// Builds a grid from heights you already sampled: `columns` along X by
    /// `rows` along Z, `cell` metres apart, with the first at World position
    /// `origin`. `heights` lists them row by row (Z outer, X inner), and may
    /// hold NaN where there is no ground.
    ///
    /// # Panics
    ///
    /// Panics if `cell` is less than a millionth of a metre or more than a
    /// million metres, `columns` or `rows` is 0, or `heights` does not hold
    /// `columns * rows` values.
    pub fn from_samples(
        origin: DVec2,
        cell: f64,
        columns: u32,
        rows: u32,
        heights: Vec<f32>,
    ) -> Self {
        assert!((1.0e-6..=1.0e6).contains(&cell));
        assert!(columns > 0 && rows > 0);
        assert_eq!(heights.len() as u64, u64::from(columns) * u64::from(rows));
        Self {
            origin,
            cell,
            columns,
            rows,
            heights,
        }
    }

    /// The World position of the first sample.
    pub fn origin(&self) -> DVec2 {
        self.origin
    }

    /// The distance between samples, in metres.
    pub fn cell(&self) -> f64 {
        self.cell
    }

    /// The number of samples along X and along Z.
    pub fn size(&self) -> [u32; 2] {
        [self.columns, self.rows]
    }

    /// Every sample's height, row by row (Z outer, X inner). NaN where there
    /// is no ground.
    pub fn heights(&self) -> &[f32] {
        &self.heights
    }

    /// How many samples 1/256 m spans, in units of 1/2⁶⁴.
    pub fn pitch(&self) -> i128 {
        (2f64.powi(56) / self.cell).round() as i128
    }

    /// Where World position `p` is, in samples from the first one along X
    /// and along Z, in units of 1/2⁶⁴. A spot `n` times 1/256 m further
    /// along an axis is exactly `n` times [`pitch`](Self::pitch) further, as
    /// long as both spots are whole multiples of 1/256 m.
    ///
    /// An axis on which `p` is not a number, or 2³⁰ samples or more away,
    /// gives a position before the first sample instead.
    pub fn position(&self, p: DVec2) -> [i128; 2] {
        const FAR: i128 = 1 << 30;
        let pitch = self.pitch();
        let along = |p: f64, origin: f64| {
            let near = ((p - origin) / self.cell).abs() < FAR as f64;
            if !near {
                return -FAR << 64;
            }
            // In units of 1/2⁶⁰ m, which holds 1/256 m and any origin that
            // isn't within millimetres of zero exactly.
            let [p, origin] = [p, origin].map(|n| (n * 2f64.powi(60)).round() as i128);
            let distance = p - origin;

            // Multiply in two parts, as the product can take 146 bits.
            let [high, low] = [distance >> 20, distance & ((1 << 20) - 1)];
            (high * pitch + ((low * pitch) >> 20)) >> 32
        };
        [along(p.x, self.origin.x), along(p.y, self.origin.y)]
    }

    /// The column and row of the sample before `p` on each axis, and how far
    /// past it `p` is, from 0 up to 1 cell. Rounded to 1/2²⁴ of a cell, so
    /// that a spot on a sample is found there however its position was
    /// worked out.
    fn locate(&self, p: DVec2) -> (I64Vec2, Vec2) {
        let [(column, x), (row, z)] = self.position(p).map(|at| {
            let rounded = (at + (1 << 39)) >> 40;
            let rest = (rounded & 0xff_ffff) as f32 / (1 << 24) as f32;
            ((rounded >> 24) as i64, rest)
        });
        (I64Vec2::new(column, row), Vec2::new(x, z))
    }

    /// The height `rest` of the way from sample `cell` to the next on each
    /// axis, or NaN where there is no ground.
    fn blend(&self, mut cell: I64Vec2, mut rest: Vec2) -> f32 {
        // The far edge belongs to the cell before it.
        let last = I64Vec2::new(self.columns.into(), self.rows.into()) - 1;
        for axis in 0..2 {
            if cell[axis] == last[axis] && rest[axis] == 0.0 {
                cell[axis] -= 1;
                rest[axis] = 1.0;
            }
        }
        if cell.min_element() < 0 || cell.cmpge(last).any() {
            return f32::NAN;
        }

        // Blend the four surrounding samples.
        let first = cell.y as usize * self.columns as usize + cell.x as usize;
        let below = first + self.columns as usize;
        let row = |i: usize| self.heights[i] + (self.heights[i + 1] - self.heights[i]) * rest.x;
        let [top, bottom] = [first, below].map(row);
        top + (bottom - top) * rest.y
    }
}

impl Ground for HeightGrid {
    fn height(&self, p: DVec2) -> f32 {
        let (cell, rest) = self.locate(p);
        self.blend(cell, rest)
    }

    fn gradient(&self, p: DVec2) -> Vec2 {
        self.sample(p).gradient
    }

    fn sample(&self, p: DVec2) -> GroundSample {
        // One cell to each side is the same spot of the next cell.
        let (cell, rest) = self.locate(p);
        let height = self.blend(cell, rest);
        let along = |axis: I64Vec2| {
            let [behind, ahead] = [cell - axis, cell + axis].map(|c| self.blend(c, rest));
            slope(behind, || height, ahead, self.cell)
        };
        GroundSample {
            height,
            gradient: Vec2::new(along(I64Vec2::X), along(I64Vec2::Y)),
        }
    }

    fn shape(&self) -> GroundShape<'_> {
        GroundShape::Grid(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// About a thousand kilometres from the origin, where `f32` positions
    /// would be a few centimetres apart.
    const FAR: DVec2 = DVec2::new(1.0e6, -1.0e6);

    /// A plane rising 0.3 m per metre along X and falling 0.1 along Z,
    /// at height 0 at `anchor`.
    fn tilted(anchor: DVec2) -> impl Fn(DVec2) -> f32 {
        move |p: DVec2| (0.3 * (p.x - anchor.x) - 0.1 * (p.y - anchor.y)) as f32
    }

    fn close(a: Vec2, b: Vec2) -> bool {
        (a - b).abs().max_element() < 1e-5
    }

    #[test]
    fn height_grid_blends_and_has_edges() {
        let g = HeightGrid::from_fn(DVec2::splat(-1.0), DVec2::splat(1.0), 0.5, |p| p.x as f32);
        assert!((g.height(DVec2::new(0.3, 0.2)) - 0.3).abs() < 1e-5);
        assert!(g.height(DVec2::new(5.0, 0.0)).is_nan());
        // The far edge and far corner were sampled, so they have ground.
        assert!((g.height(DVec2::new(1.0, 0.0)) - 1.0).abs() < 1e-5);
        assert!((g.height(DVec2::new(1.0, 1.0)) - 1.0).abs() < 1e-5);
        assert!(g.height(DVec2::new(1.01, 0.0)).is_nan());
    }

    #[test]
    fn height_grid_finds_samples_whose_positions_were_rounded() {
        // A hole just past the sample at 0.6 m. In `f64`, 0.5 + 0.1 falls
        // short of it.
        let heights = (0..13)
            .flat_map(|_| [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, f32::NAN])
            .collect();
        let g = HeightGrid::from_samples(DVec2::ZERO, 0.1, 8, 13, heights);
        let s = g.sample(DVec2::new(0.5, 0.94));
        assert_eq!(s.height, 0.0);
        assert_eq!(s.gradient, Vec2::ZERO);

        // The far edge of a grid whose cell is no power of two.
        let g = HeightGrid::from_samples(DVec2::ZERO, 1.75, 4, 4, vec![2.0; 16]);
        assert_eq!(g.height(DVec2::new(5.25, 0.9)), 2.0);
        assert_eq!(g.gradient(DVec2::new(5.25, 0.9)), Vec2::ZERO);
        assert!(g.height(DVec2::new(5.2501, 0.9)).is_nan());

        // Positions add up exactly, from blocks of any size.
        let g = HeightGrid::from_samples(DVec2::new(10000.182, -7.3), 0.006, 2, 2, vec![0.0; 4]);
        let at = |n: i32| g.position(DVec2::new(9984.0 + f64::from(n) / 256.0, 0.0))[0];
        for n in [1, 4224, 16383] {
            assert_eq!(at(n), at(0) + i128::from(n) * g.pitch());
        }

        // Far edges at zero, of grids whose origins and cells were rounded.
        for (origin, cell, columns) in [
            (-11000.0, 0.011, 1_000_001),
            (-131.288, 0.004, 32823),
            (-0.001, 0.001, 2),
        ] {
            let heights = vec![2.0; 2 * columns as usize];
            let g = HeightGrid::from_samples(DVec2::new(origin, 0.0), cell, columns, 2, heights);
            assert_eq!(g.height(DVec2::ZERO), 2.0, "{origin} {cell}");
        }

        // Grids that are nowhere.
        for origin in [f64::NAN, f64::INFINITY, 1.0e300] {
            let g = HeightGrid::from_samples(DVec2::splat(origin), 1.0, 3, 3, vec![2.0; 9]);
            assert!(g.height(DVec2::ZERO).is_nan(), "{origin}");
        }

        // Positions that are nowhere, and a grid too narrow for any ground.
        let g = HeightGrid::from_samples(DVec2::ZERO, 1.75, 4, 4, vec![2.0; 16]);
        assert!(g.height(DVec2::NAN).is_nan());
        assert!(g.height(DVec2::INFINITY).is_nan());
        let line = HeightGrid::from_samples(DVec2::ZERO, 1.0, 1, 4, vec![2.0; 4]);
        assert!(line.height(DVec2::new(0.0, 1.0)).is_nan());
    }

    #[test]
    fn closures_and_flat_ground_are_grounds() {
        let slope = |p: DVec2| 0.5 * p.x as f32;
        assert_eq!(slope.height(DVec2::new(2.0, 7.0)), 1.0);
        assert_eq!(FlatGround.height(DVec2::new(3.0, -4.0)), 0.0);
    }

    #[test]
    fn flat_ground_is_level() {
        let s = FlatGround.sample(FAR);
        assert_eq!(s.height, 0.0);
        assert_eq!(s.gradient, Vec2::ZERO);
        assert_eq!(s.normal(), Vec3::Y);
        assert_eq!(s.slope_degrees(), 0.0);
    }

    #[test]
    fn closures_get_their_slope_from_central_differences() {
        let ground = tilted(DVec2::ZERO);
        let s = ground.sample(DVec2::new(2.0, 3.0));
        assert!((s.height - 0.3).abs() < 1e-6);
        assert!(close(s.gradient, Vec2::new(0.3, -0.1)));

        // A curved ground: the default's error is the step squared times
        // the third derivative over 6, which is zero for a parabola.
        let bowl = |p: DVec2| (p.x * p.x + 2.0 * p.y * p.y) as f32;
        assert!(close(
            bowl.gradient(DVec2::new(1.0, -0.5)),
            Vec2::new(2.0, -2.0)
        ));
    }

    #[test]
    fn a_missing_neighbour_uses_the_side_that_has_ground() {
        // A tilted plane that ends just past x = 0.2.
        let plane = tilted(DVec2::ZERO);
        let cliff = move |p: DVec2| if p.x > 0.2 { f32::NAN } else { plane(p) };
        let s = cliff.sample(DVec2::ZERO);
        assert_eq!(s.height, 0.0);
        assert!(close(s.gradient, Vec2::new(0.3, -0.1)));

        // Past the edge there is no ground, so no slope either.
        assert!(cliff.gradient(DVec2::new(0.5, 0.0)).x.is_nan());
    }

    #[test]
    fn an_interior_hole_makes_the_slope_nan_only_with_no_neighbour_on_an_axis() {
        // Holes at x = ±0.5 on the row z = 0 only, so at the origin neither
        // neighbour along X has ground, but both along Z do.
        let plane = tilted(DVec2::ZERO);
        let holes = move |p: DVec2| {
            if (p.x.abs() - 0.5).abs() < 1e-9 && p.y.abs() < 1e-9 {
                f32::NAN
            } else {
                plane(p)
            }
        };
        let s = holes.sample(DVec2::ZERO);
        assert!(s.gradient.x.is_nan());
        assert!((s.gradient.y + 0.1).abs() < 1e-5);
        assert!(s.normal().is_nan());
        assert!(s.slope_degrees().is_nan());

        // Beside a single hole the other side is used.
        let s = holes.sample(DVec2::new(1.0, 0.0));
        assert!(close(s.gradient, Vec2::new(0.3, -0.1)));
    }

    #[test]
    fn a_tilted_height_grid_has_the_planes_slope() {
        let grid = HeightGrid::from_fn(
            DVec2::splat(-4.0),
            DVec2::splat(4.0),
            0.5,
            tilted(DVec2::ZERO),
        );
        // Bilinear blending is exact on a plane, so the slope is too, on
        // and between samples.
        for p in [
            DVec2::new(0.0, 0.0),
            DVec2::new(1.3, -2.1),
            DVec2::new(-3.4, 3.4),
        ] {
            assert!(close(grid.gradient(p), Vec2::new(0.3, -0.1)), "{p}");
        }
        // Within one cell of the edge, and at the corners, the side inside
        // the grid gives the same slope.
        for p in [
            DVec2::new(3.8, 0.0),
            DVec2::new(-4.0, 1.0),
            DVec2::new(4.0, 4.0),
            DVec2::new(-3.9, -3.9),
        ] {
            assert!(close(grid.gradient(p), Vec2::new(0.3, -0.1)), "{p}");
        }
        // Outside the grid there is no slope.
        assert!(grid.gradient(DVec2::new(4.6, 0.0)).x.is_nan());
    }

    #[test]
    fn the_normal_and_slope_angle_follow_the_gradient() {
        let s = GroundSample {
            height: 0.0,
            gradient: Vec2::new(1.0, 0.0),
        };
        assert!((s.slope_degrees() - 45.0).abs() < 1e-5);
        let n = s.normal();
        assert!((n - Vec3::new(-1.0, 1.0, 0.0).normalize()).length() < 1e-6);
    }

    #[test]
    fn slope_stays_exact_far_from_the_origin() {
        let ground = tilted(FAR);
        assert!(close(ground.gradient(FAR), Vec2::new(0.3, -0.1)));
        assert!(close(
            ground.gradient(FAR + DVec2::new(0.25, 0.75)),
            Vec2::new(0.3, -0.1)
        ));

        let grid = HeightGrid::from_fn(FAR - 5.0, FAR + 5.0, 1.0, tilted(FAR));
        assert!(grid.height(FAR).abs() < 1e-6);
        assert!(close(
            grid.gradient(FAR + DVec2::new(0.4, -1.3)),
            Vec2::new(0.3, -0.1)
        ));
        assert_eq!(FlatGround.gradient(FAR), Vec2::ZERO);
    }
}
