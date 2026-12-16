//! Named landscapes and scale classes for [`WorldOptions`].
//!
//! [`WorldPreset::all`] lists the built-in presets, and [`WorldPreset::named`] looks one up by its key. A
//! `.world.yml` file loads as a preset with [`WorldPreset::from_yaml`].

use std::borrow::Cow;

use procgena_terrain::{BorderWarp, RegionGraphOptions};

use crate::options::{
    BiomeCompatibility, BiomeSelectionOptions, BiomeSuitability, CompatibilityPair,
    FieldPreference, WorldOptions, WorldScale,
};

/// A named World with tuned settings.
///
/// The landscape presets use weighted selection. The scale classes range
/// from Minecraft-like small worlds to real-life ones. They share the same elevation, selector
/// fields and Biome rules at reference scale, and differ in their
/// [`scale`](WorldOptions::scale), region size and border warp. Reference
/// scale 1 is the Valheim-like medium-small class, which is also
/// [`WorldOptions::default`]. Terrain presets are not stretched by the
/// scale yet, so the larger classes build Valheim-sized relief on their
/// larger regions. Their numbers are first drafts, to be tuned. Built-in
/// scale presets use seed 0.
#[derive(Debug, Clone, PartialEq)]
pub struct WorldPreset {
    /// The preset's key, such as `"medium"`, or a loaded file's name.
    pub key: Cow<'static, str>,
    /// A short display name, such as `"Medium"`.
    pub name: Cow<'static, str>,
    /// What the World is like, in a sentence or two.
    pub description: Cow<'static, str>,
    /// The group it is listed under, such as `"Scale classes"`, or
    /// `"File"` for a loaded file.
    pub group: Cow<'static, str>,
    /// The World's settings.
    pub world: WorldOptions,
}

procgena_core::catalogue! {
    WorldPreset {
        world: WorldOptions,
        check: |options| options.validate().map_err(|error| error.to_string()),
    }
    "Landscapes" {
        archipelago {
            name: "Archipelago",
            description: "Broken chains of islands surrounded by tidal flats, shallow shelves and deep channels.",
        } => archipelago();
        rain_shadow {
            name: "Rain shadow",
            description: "Dry dunes give way to desert ridges, incised badlands and high mountains.",
        } => rain_shadow();
        headlands {
            name: "Headlands",
            description: "Mountainous coasts, broad rolling uplands and offshore islands.",
        } => headlands();
    }
    "Scale classes" {
        small {
            name: "Small",
            description: "Minecraft-like: land at half of reference scale, \
                with the smallest regions today's terrain allows (2 km).",
        } => class(0.5, 0.5, 2000.0, BorderWarp::default());
        medium_small {
            name: "Medium-small",
            description: "Valheim-like: reference scale, with 2 km regions. The default.",
        } => class(1.0, 1.0, 2000.0, BorderWarp::default());
        medium {
            name: "Medium",
            description: "Skyrim-like: twice reference scale, with 4 km regions.",
        } => class(2.0, 2.0, 4000.0, WIDE_WARP);
        large {
            name: "Large",
            description: "The largest open worlds: six times as wide and four times as high \
                as reference scale, with 8 km regions.",
        } => class(6.0, 4.0, 8000.0, WIDE_WARP);
        real_life {
            name: "Real life",
            description: "Earth-like: twenty times as wide and eight times as high as reference \
                scale, with 16 km regions. A stretch goal: rivers don't grow across regions yet.",
        } => class(20.0, 8.0, 16_000.0, WIDE_WARP);
    }
}

/// The border warp of the classes with regions of 4 km and more: up to
/// 100 m over 800 m wiggles.
const WIDE_WARP: BorderWarp = BorderWarp {
    amplitude: 100.0,
    wavelength: 800.0,
};

/// The default World at scale `horizontal` × `vertical`, with regions
/// `size` metres across whose borders are warped by `warp`.
fn class(horizontal: f64, vertical: f64, size: f64, warp: BorderWarp) -> WorldOptions {
    WorldOptions {
        scale: WorldScale {
            horizontal,
            vertical,
        },
        regions: RegionGraphOptions {
            size,
            warp,
            ..RegionGraphOptions::default()
        },
        ..WorldOptions::default()
    }
}

fn prefer(centre: f64, spread: f64) -> Option<FieldPreference> {
    Some(FieldPreference { centre, spread })
}

fn landscape<const N: usize>(
    seed: u32,
    candidates: [(&str, BiomeSuitability); N],
    transitions: &[(&str, &str)],
) -> WorldOptions {
    let mut pairs: Vec<_> = candidates
        .iter()
        .map(|(k, _)| CompatibilityPair {
            a: (*k).into(),
            b: (*k).into(),
            weight: 1.6,
        })
        .collect();
    pairs.extend(transitions.iter().map(|&(a, b)| CompatibilityPair {
        a: a.into(),
        b: b.into(),
        weight: 1.0,
    }));
    WorldOptions {
        seed,
        biome_selection: Some(BiomeSelectionOptions {
            version: crate::BIOME_SELECTION_VERSION,
            iterations: 3,
            temperature: 0.62,
            neighbour_strength: 1.85,
            suitability: candidates
                .into_iter()
                .map(|(k, s)| (k.to_owned(), s))
                .collect(),
            compatibility: BiomeCompatibility {
                default: 0.16,
                pairs,
            },
        }),
        ..WorldOptions::default()
    }
}

fn archipelago() -> WorldOptions {
    let band = |height, spread| BiomeSuitability {
        elevation: prefer(height, spread),
        ..Default::default()
    };
    let mut world = landscape(
        27,
        [
            ("deep_ocean", band(-17., 9.)),
            ("shallow_ocean", band(-4., 6.)),
            ("islands", band(5., 6.)),
            ("tidal_flats", band(11., 4.)),
            ("rolling_hills", band(19., 7.)),
        ],
        &[
            ("deep_ocean", "shallow_ocean"),
            ("shallow_ocean", "islands"),
            ("islands", "tidal_flats"),
            ("tidal_flats", "rolling_hills"),
        ],
    );
    // Short, low swells let the islands' own ridges break the surface.
    world.elevation.continents.height = 10.;
    world.elevation.continents.wavelength = 32_000.;
    world.elevation.uplift.height = 14.;
    world.elevation.uplift.wavelength = 8_000.;
    world
}

fn rain_shadow() -> WorldOptions {
    let dry = |moisture, ruggedness| BiomeSuitability {
        moisture: prefer(moisture, 0.48),
        ruggedness: prefer(ruggedness, 0.54),
        ..Default::default()
    };
    let mut world = landscape(
        42,
        [
            ("desert", dry(-0.22, 0.0)),
            ("dunes", dry(-0.55, -0.62)),
            ("badlands", dry(0.05, 0.56)),
            ("mountains", dry(0.48, 1.05)),
            ("plains", dry(0.78, -0.22)),
        ],
        &[
            ("dunes", "desert"),
            ("desert", "badlands"),
            ("mountains", "badlands"),
            ("plains", "desert"),
        ],
    );
    world.elevation.continents.height = 12.;
    world.elevation.uplift.height = 10.;
    world.fields.moisture.wavelength = 14500.;
    world
}

fn headlands() -> WorldOptions {
    let band = |height, rough| BiomeSuitability {
        elevation: prefer(height, 38.),
        ruggedness: prefer(rough, 0.66),
        ..Default::default()
    };
    landscape(
        12,
        [
            ("deep_ocean", band(-145., 0.)),
            ("shallow_ocean", band(-64., -0.2)),
            ("islands", band(-12., 0.45)),
            ("plains", band(21., -0.5)),
            ("rolling_hills", band(64., 0.2)),
            ("mountains", band(110., 0.72)),
        ],
        &[
            ("deep_ocean", "shallow_ocean"),
            ("shallow_ocean", "islands"),
            ("islands", "plains"),
            ("plains", "rolling_hills"),
            ("rolling_hills", "mountains"),
        ],
    )
}
