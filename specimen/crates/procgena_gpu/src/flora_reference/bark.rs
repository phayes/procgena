//! Furrowed and scaly bark, translated from ProcThreeTree.
//!
//! One periodic height field drives both the trunk mesh and the texture maps.
//! Whole-number periods keep it seamless along both UV axes.

use std::f64::consts::TAU;

use crate::flora_reference::Recipe;
use crate::flora_reference::noise::Noise;

/// Cells around and along the trunk that may each hold one branch socket.
const SOCKET_COLUMNS: usize = 4;
const SOCKET_ROWS: usize = 3;

/// Strength of the transverse cracks in furrowed bark.
const CHECKS: f64 = 0.24;
/// Raggedness of the furrow edges.
const ROUGH: f64 = 0.83;

/// Divisor for the grain lean. The source uses this rounded value rather than
/// a full-precision tau, and the output has to match it.
#[allow(clippy::approx_constant)]
const LEAN_DIVISOR: f64 = 6.283185;

/// Smoothstep over the unit interval.
fn smooth(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Distance to the nearest whole number, scaled to the unit interval.
fn ridge(t: f64) -> f64 {
    (t - t.round()).abs() * 2.0
}

/// A soft notch that is 1 at `d == 0` and fades out at `width`.
fn cut(d: f64, width: f64) -> f64 {
    smooth(1.0 - d.abs() / width)
}

/// Scales a feature count by the groove size, keeping it a whole period.
fn period(count: f64, scale: f64) -> usize {
    (count / scale).round().max(2.0) as usize
}

/// A healed branch socket, positioned within its own cell.
struct Socket {
    x: f64,
    y: f64,
    /// Zero where the cell has no socket.
    size: f64,
    slant: f64,
    stretch: f64,
}

/// Scatters sparse sockets. Each one fits inside its cell, so the bent fibres
/// and the raised rim both tile without seams.
fn sockets(noise: &Noise, amount: f64) -> [Socket; SOCKET_COLUMNS * SOCKET_ROWS] {
    std::array::from_fn(|index| {
        let column = index % SOCKET_COLUMNS;
        let row = index / SOCKET_COLUMNS;
        let rand = |k: usize| {
            noise.noise(
                (column + k * 5) as f64 / 89.0,
                (row + k * 7) as f64 / 67.0,
                89,
                67,
            )
        };
        Socket {
            x: 0.36 + rand(2) * 0.28,
            y: 0.38 + rand(3) * 0.24,
            size: (0.38 + 0.62 * rand(4)) * smooth((amount - rand(1)) * 6.0),
            slant: (rand(5) - 0.5) * 0.7,
            stretch: 0.81 + rand(6) * 0.34,
        }
    })
}

/// Bark structure with its periods around and along the trunk.
enum Pattern {
    Furrowed {
        columns: usize,
        rows: usize,
        forks: usize,
    },
    Scaly {
        columns: usize,
        rows: usize,
    },
}

/// The bark at one point of the trunk.
pub(crate) struct Sample {
    /// Height of the surface, including any branch socket.
    pub(crate) relief: f64,
    /// Trunk coordinates after bending the fibres.
    x: f64,
    y: f64,
    /// Noise from the broadest to the finest scale, centred on zero.
    drift: f64,
    grain: f64,
    chip: f64,
    grit: f64,
    /// Noise along the fibres, from 0 to 1.
    face: f64,
    /// Height contributed by the socket alone.
    scar: f64,
    /// Depth of the cracks, from 0 to 1.
    groove: f64,
    /// Brightness offset.
    stain: f64,
    /// Amount of exposed inner bark.
    fleck: f64,
}

/// The bark height field of one recipe.
pub(crate) struct Bark {
    noise: Noise,
    pattern: Pattern,
    sockets: [Socket; SOCKET_COLUMNS * SOCKET_ROWS],
    face_periods: [usize; 2],
    depth: f64,
    lean: f64,
}

impl Bark {
    /// Prepares the field. `seed` is the noise seed, already offset from the
    /// recipe's seed.
    ///
    /// # Panics
    ///
    /// Panics if the bark type is neither `furrowed` nor `scaly`.
    pub(crate) fn new(p: &Recipe, seed: u32) -> Self {
        let scale = p.groove_scale;
        let structure_period = |count| period(count, scale).min(255);
        let pattern = match p.bark_type.as_str() {
            "furrowed" => Pattern::Furrowed {
                columns: structure_period(18.0),
                rows: structure_period(5.0),
                forks: structure_period(32.0),
            },
            "scaly" => Pattern::Scaly {
                columns: structure_period(13.0),
                rows: structure_period(9.0),
            },
            other => panic!("unsupported bark type {other:?}"),
        };
        let noise = Noise::new(seed);
        Self {
            sockets: sockets(&noise, p.scars),
            noise,
            pattern,
            face_periods: [period(24.0, scale), period(5.0, scale)],
            depth: p.groove_depth,
            lean: p.grain_lean,
        }
    }

    /// Evaluates the bark at `u` around and `v` along the trunk. Both wrap at
    /// whole numbers.
    pub(crate) fn sample(&mut self, u: f64, v: f64) -> Sample {
        let noise = &self.noise;
        let drift = noise.noise(u, v, 5, 3) - 0.5;
        let grain = noise.noise(u, v, 15, 8) - 0.5;
        let chip = noise.noise(u, v, 47, 31) - 0.5;
        let grit = noise.noise(u, v, 133, 119) - 0.5;
        let mut x = u + 0.061 * drift + 0.024 * grain + 0.009 * chip + 0.003 * grit;
        x += (self.lean * (TAU * v).sin()) / LEAN_DIVISOR;
        let mut y = v + 0.058 * grain + 0.016 * chip + 0.005 * grit;

        let mut wound = 0.0;
        let mut core = 0.0;
        let mut collar = 0.0;
        let across = (u - u.floor()) * SOCKET_COLUMNS as f64;
        let along = (v - v.floor()) * SOCKET_ROWS as f64;
        // A tiny negative coordinate can round up to the far edge of the last cell.
        let column = (across as usize).min(SOCKET_COLUMNS - 1);
        let row = (along as usize).min(SOCKET_ROWS - 1);
        let site = &self.sockets[row * SOCKET_COLUMNS + column];
        if site.size > 0.0 {
            let dy = (along - row as f64 - site.y) / site.size;
            let dx = (across - column as f64 - site.x) / site.size + dy * site.slant;
            let d2 = 1.44 * dx * dx + site.stretch * dy * dy;
            if d2 < 0.105 {
                // Bend the fibres outwards around the socket.
                let bend = 1.0 - smooth(d2 / 0.105);
                x -= dx * bend * site.size * 0.188;
                y += dy * bend * site.size * 0.054;
                let d = (d2.sqrt() * 7.6 + chip * 0.29 + grit * 0.17).max(0.0);
                core = 1.0 - smooth((d - 0.27) * 2.6);
                wound = 1.0 - smooth((d - 0.53).abs() * 6.0);
                collar = (1.0 - smooth((d - 0.86).abs() * 2.75)) * (0.91 + grain);
            }
        }

        let [face_columns, face_rows] = self.face_periods;
        let scar = 0.41 * collar - 0.39 * wound - 0.32 * core;
        let mut sample = Sample {
            relief: scar,
            x,
            y,
            drift,
            grain,
            chip,
            grit,
            face: noise.noise(x, y, face_columns, face_rows),
            scar,
            groove: 0.0,
            stain: 0.0,
            fleck: 0.0,
        };
        match self.pattern {
            Pattern::Furrowed {
                columns,
                rows,
                forks,
            } => self.furrow(&mut sample, columns, rows, forks),
            Pattern::Scaly { columns, rows } => self.scale(&mut sample, columns, rows),
        }
        sample
    }

    /// Opens long splits along the trunk. Their width and depth vary
    /// independently, so one split can taper out while its neighbour opens.
    fn furrow(&self, s: &mut Sample, columns: usize, rows: usize, forks: usize) {
        let &mut Sample {
            x,
            y,
            drift,
            grain,
            chip,
            grit,
            face,
            ..
        } = s;
        let splinter = self.noise.noise(x, y, 83, 14) - 0.5;
        let ragged = ROUGH * (0.15 * chip + 0.078 * grit + 0.16 * splinter);
        let bend = self.noise.noise(x, y, columns, rows) - 0.5;
        let axis = x * columns as f64 + 0.94 * bend + ragged + 0.33 * grain;
        let gap = (axis - axis.round()).abs();
        let width = 0.235 * (1.13 + 0.78 * grain + 0.52 * chip + 0.6 * splinter);
        let open = (0.78 + 1.55 * (face - 0.5) + 0.75 * chip).clamp(0.0, 1.0);
        let seam = cut(gap, width) * open;
        let lip = cut(gap - width, width) * open;

        // Narrower forks join the main splits, and short cross-checks arrest
        // them at uneven heights.
        let fork = x * forks as f64 + 1.54 * grain - 0.83 * bend + ragged;
        let branch =
            cut(ridge(fork), 0.41) * (0.54 - 1.23 * (face - 0.5) + 0.62 * chip).clamp(0.0, 1.0);
        let cross =
            self.noise.noise(x, y + 0.016 * bend, columns, 32) + 0.097 * grit + 0.09 * splinter;
        let check = cut(cross - 0.48, 0.105) * (0.64 + 1.08 * chip - 0.63 * grain).clamp(0.0, 1.0);
        let split = seam.max(0.63 * branch).max(CHECKS * check);
        let splinters = cut(splinter + 0.19 * grit, 0.127) * (0.5 + grain + chip).clamp(0.0, 1.0);
        let channel = (split + 0.2 * splinters).clamp(0.0, 1.0);
        let lift = 0.18 * lip + 0.23 * splinter + 0.19 * bend + 0.17 * ROUGH * chip;

        s.groove = channel;
        s.relief = s.scar + self.depth * (lift + 0.18 * (face - 0.5) - 0.64 * channel);
        s.stain = 0.17 * grain + 0.12 * drift + 0.12 * splinter;
        s.fleck = CHECKS * check;
    }

    /// Lays out staggered scales with raised lips and narrow gaps between them.
    fn scale(&self, s: &mut Sample, columns: usize, rows: usize) {
        let v = s.y * rows as f64;
        let (sin, cos) = (TAU * v).sin_cos();
        let side = ridge(s.x * columns as f64 + 0.26 * sin);
        let lip = ridge(v + 0.39 * (side * side) + 0.22 * s.chip);
        let channel = cut(lip, 0.26).max(0.62 * cut(side, 0.23));
        let lift = 0.19 * s.face + 0.17 * cut(lip - 0.32, 0.31);

        s.groove = channel.clamp(0.0, 1.0);
        s.relief = s.scar + self.depth * (lift - 0.56 * channel + 0.1 * (s.face - 0.5));
        s.stain = 0.14 * cos;
    }
}
