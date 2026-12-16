//! Tiling value noise for generated textures.
//!
//! `u` and `v` span one tile over `[0, 1)`, and `w` and `h` are the number of
//! lattice cells across it. Both must be between 1 and [`SIDE`].

use crate::flora_reference::rng::Rng;

/// Width and height of the random lattice.
const SIDE: usize = 256;

pub(crate) struct Noise {
    /// `SIDE * SIDE` random values, stored by row. They are `f32` because the
    /// source's rounding to single precision affects the results.
    data: Vec<f32>,
}

impl Noise {
    pub(crate) fn new(seed: u32) -> Self {
        let mut rng = Rng::new(seed);
        Self {
            data: (0..SIDE * SIDE).map(|_| rng.next_f64() as f32).collect(),
        }
    }

    /// Smoothly interpolated value noise in `[0, 1]`.
    pub(crate) fn noise(&self, u: f64, v: f64, w: usize, h: usize) -> f64 {
        debug_assert!((1..=SIDE).contains(&w) && (1..=SIDE).contains(&h));
        let (x, y) = (u * w as f64, v * h as f64);
        let (ix, iy) = (x.floor(), y.floor());
        let (a, b) = (smooth(x - ix), smooth(y - iy));

        let left = wrap(ix, w);
        let right = if left + 1 == w { 0 } else { left + 1 };
        let row = wrap(iy, h);
        let next_row = if row + 1 == h { 0 } else { row + 1 };

        let value = |row: usize, column: usize| f64::from(self.data[row * SIDE + column]);
        mix(
            mix(value(row, left), value(row, right), a),
            mix(value(next_row, left), value(next_row, right), a),
            b,
        )
    }
}

fn smooth(x: f64) -> f64 {
    x * x * (3.0 - 2.0 * x)
}

fn mix(a: f64, b: f64, k: f64) -> f64 {
    a + (b - a) * k
}

/// Wraps a whole number into `0..size`. Most samples are already inside the
/// tile, so only the others pay for the division.
fn wrap(i: f64, size: usize) -> usize {
    let (i, size) = (i as i64, size as i64);
    let wrapped = if (0..size).contains(&i) {
        i
    } else {
        i.rem_euclid(size)
    };
    wrapped as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lattice_points_return_the_rounded_random_values() {
        let noise = Noise::new(334);
        let mut rng = Rng::new(334);
        let first = f64::from(rng.next_f64() as f32);
        let second = f64::from(rng.next_f64() as f32);
        assert_eq!(noise.noise(0.0, 0.0, 4, 4), first);
        assert_eq!(noise.noise(0.25, 0.0, 4, 4), second);
        assert_eq!(noise.noise(0.125, 0.0, 4, 4), mix(first, second, 0.5));
    }

    // The coordinates are binary fractions, so shifting them by whole tiles is
    // exact and the results must be equal.
    #[test]
    fn noise_repeats_outside_the_tile() {
        let noise = Noise::new(334);
        for (u, v) in [(0.0, 0.0), (0.3125, 0.6875), (0.96875, 0.96875)] {
            let value = noise.noise(u, v, 4, 8);
            for (du, dv) in [(-1.0, 0.0), (0.0, 1.0), (2.0, -3.0)] {
                assert_eq!(noise.noise(u + du, v + dv, 4, 8), value);
            }
        }
    }
}
