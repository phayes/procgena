//! Sampling descriptors shared by the reference terrain and GPU backends.
//! All lengths and heights are already in world metres. Preparing a descriptor
//! does not evaluate noise, sample elevation or build any geometry.

use crate::{
    ElevationOptions, NoiseLayer, TerrainOptions,
    calibration::{MASK_OCTAVES, NOISE_STD, RIDGED_OCTAVES, mask_threshold},
    hash::{self, derive_seed, seed_for},
    noise::{LACUNARITY, Octaves, octave_rotation},
    relief::RANGE_SCALE,
};
use glam::DVec2;

/// One rotated octave in the terrain's global noise lattice.
#[derive(Debug, Clone, Copy)]
pub struct Octave {
    pub seed: u32,
    pub weight: f32,
    /// Complex multiplier taking metre offsets into lattice offsets.
    pub transform: DVec2,
}

/// One sum in a natural height field. A disabled layer has no octaves.
#[derive(Debug, Clone)]
pub struct Band {
    pub octaves: Vec<Octave>,
    pub normalization: f32,
    pub amount: f32,
}

impl Band {
    fn new(seed: u32, wavelength: f64, settings: Octaves, amount: f32, ridge: bool) -> Self {
        let mut weight = 1.;
        let mut frequency = 1.;
        let mut octaves = Vec::new();
        if amount != 0. {
            for i in 0..settings.count {
                octaves.push(Octave {
                    seed: derive_seed(seed, i),
                    weight,
                    transform: octave_rotation(i) * (frequency / wavelength),
                });
                weight *= settings.gain;
                frequency *= LACUNARITY;
            }
        }
        let normalization = if ridge {
            octaves.iter().map(|o| o.weight).sum::<f32>().max(1.)
        } else {
            NOISE_STD * settings.rms_amplitude()
        };
        Self {
            octaves,
            normalization,
            amount,
        }
    }

    fn rolling(seed: u32, key: &str, layer: &NoiseLayer) -> Self {
        Self::new(
            seed_for(seed, key),
            layer.wavelength.into(),
            Octaves {
                count: layer.octaves,
                gain: layer.roughness,
            },
            0.5 * layer.height,
            false,
        )
    }
}

/// Elevation uses the world seed, even in regions with distinct relief seeds.
/// Supply validated, world-scaled options throughout.
pub fn elevation_bands(seed: u32, e: &ElevationOptions) -> [Band; 2] {
    [
        Band::rolling(seed, hash::ELEVATION_CONTINENTS, &e.continents),
        Band::rolling(seed, hash::ELEVATION_UPLIFT, &e.uplift),
    ]
}

/// Swells, hills, mountain mask and ridges, and the mask threshold for the
/// requested coverage. Supply validated, world-scaled options.
pub fn relief_bands(terrain: &TerrainOptions) -> ([Band; 4], f32) {
    let seed = terrain.default_seed;
    let b = &terrain.base;
    let m = &b.mountains;
    let enabled = m.height != 0. && m.coverage > 0.;
    let bands = [
        Band::rolling(seed, hash::RELIEF_SWELLS, &b.swells),
        Band::rolling(seed, hash::RELIEF_HILLS, &b.hills),
        Band::new(
            seed_for(seed, hash::RELIEF_MOUNTAIN_MASK),
            f64::from(m.wavelength) * RANGE_SCALE,
            MASK_OCTAVES,
            if enabled { 1. } else { 0. },
            false,
        ),
        Band::new(
            seed_for(seed, hash::RELIEF_RIDGES),
            m.wavelength.into(),
            Octaves {
                count: m.octaves,
                ..RIDGED_OCTAVES
            },
            if enabled { m.height } else { 0. },
            true,
        ),
    ];
    (bands, mask_threshold(1. - m.coverage))
}

/// One side of a two-region edge with no additional corner contributors.
#[derive(Clone, Copy, Debug)]
pub struct Meeting {
    pub scales: [f32; 3],
    pub fade: f32,
    pub strip: f32,
    pub reach: f32,
}

/// Prepare the convergence of two validated regions at a shared edge.
/// The negotiated quantities depend only on the settings and exponent.
/// The height profile itself still has to be sampled on the edge.
pub fn meeting(sides: [&TerrainOptions; 2], exponent: f32) -> [Meeting; 2] {
    use crate::{
        border::{REACH_FACTOR, middle_scales},
        converge::{BLEND_RATE, fade_distance, total_spread},
        relief::Relief,
        relief_target,
    };
    let relief = sides.map(Relief::new);
    let spreads = relief.each_ref().map(Relief::spreads);
    let amplitude = relief_target(&spreads.map(total_spread), exponent);
    let scales = spreads.map(|s| middle_scales(s, amplitude));
    let means = [0, 1].map(|i| relief[i].mean_height(scales[i]));
    let [a, b] = sides.map(|s| f64::from(s.edges.stiffness));
    let mean = (a * means[0] + b * means[1]) / (a + b);
    [0, 1].map(|i| {
        let margin = f64::from(sides[i].edges.margin);
        let fade = margin.max(fade_distance(spreads[i], amplitude));
        let strip = margin.max((mean - means[i]).abs() / BLEND_RATE);
        Meeting {
            scales: scales[i],
            fade: fade as f32,
            strip: strip as f32,
            reach: (REACH_FACTOR * fade.max(strip)) as f32,
        }
    })
}

/// Total spread of the relief layers before they converge at the border.
pub fn relief_amplitude(terrain: &TerrainOptions) -> f32 {
    crate::converge::total_spread(crate::relief::Relief::new(terrain).spreads())
}

/// Convergence parameters for one terrain along a shared edge. The GPU
/// interpolates these equally spaced scales, including both endpoints.
/// No field values or corner heights are evaluated here.
pub struct EdgeSettings {
    pub scales: Vec<[f32; 3]>,
    pub fade: f32,
    pub pin_ramp: f32,
}

/// Use the same layer schedule, fade and corner ramp as the region planner.
/// Supply a validated terrain, target and positive edge length in metres.
pub fn edge_settings(
    terrain: &TerrainOptions,
    target: &crate::EdgeTarget,
    length: f64,
) -> EdgeSettings {
    use crate::{
        border::{EdgeScales, pin_ramp},
        converge::fade_width,
        relief::Relief,
    };
    let spreads = Relief::new(terrain).spreads();
    let scales = EdgeScales::new(spreads, target, length);
    EdgeSettings {
        scales: scales
            .samples
            .into_iter()
            .map(|s| s.map(|v| v as f32))
            .collect(),
        fade: fade_width(
            spreads,
            std::slice::from_ref(target),
            terrain.edges.margin.into(),
        ) as f32,
        pin_ramp: pin_ramp(length) as f32,
    }
}

/// Distance at which a segment drops out of the border blend entirely.
pub fn border_reach(fade: f32, strip: f32) -> f32 {
    crate::border::REACH_FACTOR as f32 * fade.max(strip)
}
