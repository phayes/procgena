//! Built-in plant specimens. Cover recipes live in Ecotope files.
use std::borrow::Cow;

#[cfg(feature = "reflect")]
use bevy_reflect::Reflect;
use glam::Vec2;

use crate::look::{PlantAccent, PlantArrangement, PlantBranches, PlantParams, PlantSegment, Srgb};

/// A named plant preset, ready to add to a cover layer.
///
/// Every built-in plant is a constant here and on [`PlantParams`], with the same
/// name: `PlantPreset::FERN.plant == PlantParams::FERN`. Mix them into a cover layer
/// with [`crate::CoverEntry::new`]. A `.plant.yml` file reads as one of these, keyed
/// by its filename without the `.plant.yml` extension.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "reflect", derive(Reflect), reflect(Debug, PartialEq))]
pub struct PlantPreset {
    /// The constant's name in lower case, such as `"fern"`, or a loaded
    /// file's name without its extension.
    pub key: Cow<'static, str>,
    /// A short display name, such as `"Fern"`.
    pub name: Cow<'static, str>,
    /// What the plant looks like, in a sentence or two.
    pub description: Cow<'static, str>,
    /// The group it is listed under, such as `"Ground cover"`, or `"File"` for
    /// a loaded file.
    pub group: Cow<'static, str>,
    /// The plant itself.
    pub plant: PlantParams,
}

/// The ASCII lower-case bytes of `name`, which must be `N` bytes long: a
/// preset constant's name made into its key.
const fn lower_case<const N: usize>(name: &str) -> [u8; N] {
    let bytes = name.as_bytes();
    let mut lower = [0; N];
    let mut i = 0;
    while i < N {
        lower[i] = bytes[i].to_ascii_lowercase();
        i += 1;
    }
    lower
}

/// The key of the preset constant named `$name`: the name in lower case.
macro_rules! preset_key {
    ($name:ident) => {{
        const KEY: [u8; stringify!($name).len()] = crate::presets::lower_case(stringify!($name));
        match std::str::from_utf8(&KEY) {
            Ok(key) => key,
            Err(_) => panic!("a constant's name is ASCII"),
        }
    }};
}

macro_rules! preset_group {
    (@count) => { 0 };
    (@count $head:ident $($tail:ident)*) => {
        1 + preset_group!(@count $($tail)*)
    };
}

/// Declares plant constants, named presets and their catalogue group together.
/// The same description supplies the rustdoc and shipped preset metadata.
macro_rules! plant_preset_group {
    (
        $(#[$group_attr:meta])*
        $group:ident $group_name:literal {
            $(
                $key:ident { name: $name:literal, description: $description:literal $(,)? }
                    => $value:expr;
            )*
        }
    ) => {
        impl PlantParams {
            $(
                #[doc = $description]
                pub const $key: Self = $value;
            )*
        }

        impl PlantPreset {
            $(
                #[doc = $description]
                pub const $key: Self = Self {
                    key: Cow::Borrowed(preset_key!($key)),
                    name: Cow::Borrowed($name),
                    description: Cow::Borrowed($description),
                    group: Cow::Borrowed($group_name),
                    plant: PlantParams::$key,
                };
            )*

            $(#[$group_attr])*
            pub const $group: [Self; preset_group!(@count $($key)*)] = [
                $( Self::$key, )*
            ];
        }

        pub(crate) const PLANTS: &[PlantPreset] = &PlantPreset::$group;
    };
}

mod blades;
mod grasses;
mod shrubs;
mod understory;
impl PlantPreset {
    /// Built-in plant presets grouped for browsing.
    ///
    /// Groups and their presets appear in the same order as [`Self::all`].
    pub const GROUPS: &'static [&'static [Self]] = &[
        grasses::PLANTS,
        blades::PLANTS,
        understory::PLANTS,
        shrubs::PLANTS,
    ];

    /// Lists every built-in plant preset in group order.
    ///
    /// Uses [`Self::GROUPS`]. Presets loaded from files are not included.
    pub fn all() -> impl Iterator<Item = &'static Self> {
        Self::GROUPS.iter().flat_map(|group| group.iter())
    }

    /// Finds a built-in plant preset by its exact key.
    ///
    /// For example, `"fern"` matches; a display name or upper-case spelling
    /// does not. Returns `None` for unknown keys, including loaded file assets.
    #[must_use]
    pub fn named(key: &str) -> Option<&'static Self> {
        Self::all().find(|preset| preset.key == key)
    }
}

#[cfg(test)]
mod tests;
