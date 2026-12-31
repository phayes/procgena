//! The seeds of Worlds, specimens and places, all made from one base seed,
//! and the keys that name the parts of recipes.

use std::borrow::Cow;
use std::fmt;

use crate::hash::{derive_seed, pcg2, pcg3d, salt, seed_for};
use crate::{AddressPrefix, RegionId};

/// The most bytes a [`ChildKey`] may have.
pub const CHILD_KEY_MAX_LEN: usize = 32;

/// The name of one child within its parent: a layer in an Ecotope, an
/// Ecotope in a Biome, or an asset in a layer's mix.
///
/// A key is 1 to 32 bytes: a lower-case ASCII letter, then lower-case
/// letters, digits or `_` (for example `pines` or `pine_floor`). It has no
/// dots, so it can never be mistaken for a code seed key.
///
/// The key is the child's identity: the places and ids of its copies come
/// from it. Keys must be unique within their parent, and are frozen once
/// worlds are built from them. Renaming a key moves its copies elsewhere,
/// but keeps the specimens they show.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ChildKey(Cow<'static, str>);

impl ChildKey {
    /// Makes a key from a string known at compile time.
    ///
    /// # Panics
    ///
    /// Panics if `key` is not a well-formed key (see [`ChildKey`]). Used in
    /// a `const` item, a bad key fails the build.
    pub const fn from_static(key: &'static str) -> Self {
        if let Err(error) = check(key) {
            error.panic();
        }
        Self(Cow::Borrowed(key))
    }

    /// Makes a key from a string read at run time, such as from a recipe
    /// file or a hook.
    ///
    /// # Errors
    ///
    /// Returns [`KeyError`] if `key` is not a well-formed key (see
    /// [`ChildKey`]).
    pub fn new(key: impl Into<String>) -> Result<Self, KeyError> {
        let key = key.into();
        check(&key)?;
        Ok(Self(Cow::Owned(key)))
    }

    /// The key as a string.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The key's salt: the same [`salt`] that code seed keys use.
    ///
    /// Two different keys can share a salt. A parent that holds several
    /// keys must reject such a pair, since the salt is what reaches seeds
    /// and copy ids.
    pub fn salt(&self) -> u32 {
        salt(&self.0)
    }
}

impl fmt::Display for ChildKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// A key is written as its string.
impl serde::Serialize for ChildKey {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0)
    }
}

/// A key is read from a string, and a malformed one is an error.
impl<'de> serde::Deserialize<'de> for ChildKey {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let key = String::deserialize(deserializer)?;
        Self::new(key).map_err(serde::de::Error::custom)
    }
}

/// Why a string is not a well-formed [`ChildKey`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyError {
    /// The string is empty.
    Empty,
    /// The string is longer than [`CHILD_KEY_MAX_LEN`] bytes.
    TooLong,
    /// The first character is not a lower-case ASCII letter.
    BadStart,
    /// The byte at this index is not a lower-case ASCII letter, a digit or
    /// `_`.
    BadByte(usize),
}

impl KeyError {
    /// Panics with this error's message, in a form usable in `const fn`.
    const fn panic(self) -> ! {
        match self {
            Self::Empty => panic!("a child key must not be empty"),
            Self::TooLong => panic!("a child key must be at most 32 bytes"),
            Self::BadStart => panic!("a child key must start with a lower-case letter"),
            Self::BadByte(_) => {
                panic!("a child key may hold only lower-case letters, digits and `_`")
            }
        }
    }
}

impl fmt::Display for KeyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("a child key must not be empty"),
            Self::TooLong => write!(f, "a child key must be at most {CHILD_KEY_MAX_LEN} bytes"),
            Self::BadStart => f.write_str("a child key must start with a lower-case letter"),
            Self::BadByte(i) => write!(
                f,
                "a child key may hold only lower-case letters, digits and `_` (byte {i})"
            ),
        }
    }
}

impl std::error::Error for KeyError {}

/// Checks the form of a [`ChildKey`].
const fn check(key: &str) -> Result<(), KeyError> {
    let bytes = key.as_bytes();
    if bytes.is_empty() {
        return Err(KeyError::Empty);
    }
    if bytes.len() > CHILD_KEY_MAX_LEN {
        return Err(KeyError::TooLong);
    }
    if !bytes[0].is_ascii_lowercase() {
        return Err(KeyError::BadStart);
    }
    let mut i = 1;
    while i < bytes.len() {
        let b = bytes[i];
        if !(b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_') {
            return Err(KeyError::BadByte(i));
        }
        i += 1;
    }
    Ok(())
}

/// The base seed to use when nobody has set one. It is a seed like any
/// other.
pub const DEFAULT_BASE_SEED: u32 = 0;

/// The base seed of a project, together with the seed of one of its Worlds.
///
/// All Worlds of a project have the same specimens, but each has its own
/// land and its own places for them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WorldSeeds {
    /// The base seed, which the whole project shares. Specimens are seeded
    /// from it: see [`specimen_seed`].
    pub base: u32,
    /// The World seed. The land, the choice of Biomes and the places of
    /// copies come from it. For an Ecotope or a Biome placed on its own, it
    /// is that asset's own seed.
    pub world: u32,
}

impl WorldSeeds {
    /// The seeds of the World whose own seed is `own`, in a project with
    /// base seed `base`: see [`world_seed`].
    pub fn new(base: u32, own: u32) -> Self {
        Self {
            base,
            world: world_seed(base, own),
        }
    }
}

/// The World seed of the World whose own seed is `own`, in a project with
/// base seed `base`. Worlds with different own seeds have different land.
pub fn world_seed(base: u32, own: u32) -> u32 {
    pcg2(role_root(base, WORLD_SEED), own)
}

/// The seed that slot `slot` of any recipe is generated from, for base seed
/// `base`.
///
/// It doesn't depend on the recipe. Slot 3 of an oak and slot 3 of a boulder
/// have equal seeds, and changing a recipe's settings keeps the seeds of
/// its specimens. An asset shown on its own has no slot: it grows from its
/// `default_seed` instead.
pub fn specimen_seed(base: u32, slot: u32) -> u32 {
    pcg2(role_root(base, SPECIMEN_SEED), slot)
}

/// The root that the shared twigs of trees and shrubs are seeded from, for
/// base seed `base`: sprig `s` (one model of a twig, leaf or flower) grows
/// from `pcg2(sprig_root(base), s)`.
///
/// It doesn't depend on any specimen's own seed, so every specimen of a
/// recipe has the same sprigs, whether it is placed or shown on its own.
pub fn sprig_root(base: u32) -> u32 {
    role_root(base, SPRIG_SEED)
}

/// The root that base seed `base` gives to one role, named by a code seed
/// key.
///
/// Different base seeds always have different roots for the same role,
/// because [`pcg`](crate::hash::pcg) never maps two integers to one.
/// [`seed_for`] gives no such promise.
fn role_root(base: u32, role: &str) -> u32 {
    pcg2(salt(role), base)
}

/// The seed that places the copies of one layer in the World with seed
/// `world`.
///
/// `prefix` names the region, the Ecotope and the layer. Without `entry`
/// the seed is for draws that the whole layer shares, such as where its
/// candidates stand. With the key of one of the layer's entries, it is for
/// draws of that entry's own, such as the scale of its copies.
pub fn placement_seed(world: u32, prefix: AddressPrefix, entry: Option<&ChildKey>) -> u32 {
    let role = match entry {
        None => PLACEMENT_LAYER,
        Some(_) => PLACEMENT_ENTRY,
    };
    let AddressPrefix {
        region: RegionId(region),
        ecotope,
        layer,
    } = prefix;
    let mut seed = pcg3d([seed_for(world, role), (region >> 32) as u32, region as u32])[0];
    seed = pcg3d([seed, ecotope, layer])[0];
    entry.map_or(seed, |key| derive_seed(seed, key.salt()))
}

/// The seed of one region of a World for one role, such as its Terrain's
/// own per-region choices.
///
/// `world` is the World seed and `role` a code seed key naming what the
/// seed is for, such as `"terrain.region.local"`. Every region gets its own
/// seed for each role, worked out from the World seed and the region's id
/// alone, so it never depends on which regions were built first. Two
/// regions can still get equal seeds by chance.
pub fn region_seed(world: u32, role: &str, region: RegionId) -> u32 {
    let id = region.0;
    pcg3d([seed_for(world, role), (id >> 32) as u32, id as u32])[0]
}

// Seed keys owned by this crate, named `<crate>.<area>.<role>`. They are
// frozen: renaming one changes every world built from it. Add a new key for
// a new role, and list it in `KEYS`.

/// The root of a base seed's Worlds (see [`world_seed`]).
const WORLD_SEED: &str = "core.world.seed";
/// The root of a base seed's specimens (see [`specimen_seed`]).
const SPECIMEN_SEED: &str = "core.specimen.seed";
/// The root of a base seed's shared twigs (see [`sprig_root`]).
const SPRIG_SEED: &str = "core.sprig.seed";
/// Placement draws that a whole layer shares (see [`placement_seed`]).
const PLACEMENT_LAYER: &str = "core.placement.layer";
/// Placement draws of one entry (see [`placement_seed`]).
const PLACEMENT_ENTRY: &str = "core.placement.entry";

/// Every seed key in this crate, for the test that they are all different.
#[cfg(test)]
const KEYS: &[&str] = &[
    WORLD_SEED,
    SPECIMEN_SEED,
    SPRIG_SEED,
    PLACEMENT_LAYER,
    PLACEMENT_ENTRY,
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seed_keys_and_their_salts_are_all_different() {
        for (i, a) in KEYS.iter().enumerate() {
            assert!(a.starts_with("core."), "{a}");
            assert_eq!(a.split('.').count(), 3, "{a} isn't <crate>.<area>.<role>");
            for b in &KEYS[i + 1..] {
                assert_ne!(a, b);
                assert_ne!(salt(a), salt(b), "{a} and {b} share a salt");
            }
        }
    }

    #[test]
    fn well_formed_keys_are_accepted() {
        for key in [
            "a",
            "pines",
            "pine_floor",
            "z9_",
            "abcdefghijklmnopqrstuvwxyz012345",
        ] {
            let parsed = ChildKey::new(key).unwrap();
            assert_eq!(parsed.as_str(), key);
            assert_eq!(parsed, ChildKey::from_static(key));
        }
    }

    #[test]
    fn malformed_keys_are_rejected() {
        assert_eq!(ChildKey::new(""), Err(KeyError::Empty));
        assert_eq!(
            ChildKey::new("abcdefghijklmnopqrstuvwxyz0123456"),
            Err(KeyError::TooLong)
        );
        assert_eq!(ChildKey::new("Pines"), Err(KeyError::BadStart));
        assert_eq!(ChildKey::new("9pines"), Err(KeyError::BadStart));
        assert_eq!(ChildKey::new("_pines"), Err(KeyError::BadStart));
        assert_eq!(ChildKey::new("pine.floor"), Err(KeyError::BadByte(4)));
        assert_eq!(ChildKey::new("pineS"), Err(KeyError::BadByte(4)));
        assert_eq!(ChildKey::new("pine-floor"), Err(KeyError::BadByte(4)));
        assert_eq!(ChildKey::new("pinë"), Err(KeyError::BadByte(3)));
    }

    #[test]
    #[should_panic(expected = "lower-case letter")]
    fn from_static_panics_on_a_bad_key() {
        let _ = ChildKey::from_static("Pines");
    }

    #[test]
    fn from_static_works_in_const_items() {
        const PINES: ChildKey = ChildKey::from_static("pines");
        assert_eq!(PINES.as_str(), "pines");
    }

    #[test]
    fn keys_read_and_write_as_strings() {
        let key: ChildKey = serde_json::from_str("\"pines\"").unwrap();
        assert_eq!(key.as_str(), "pines");
        assert_eq!(serde_json::to_string(&key).unwrap(), "\"pines\"");
        let error = serde_json::from_str::<ChildKey>("\"Pines\"").unwrap_err();
        assert!(error.to_string().contains("lower-case letter"), "{error}");
    }

    #[test]
    fn a_key_salts_like_a_code_seed_key() {
        assert_eq!(ChildKey::from_static("hills").salt(), 0xefc6_4c5b);
    }

    /// Reference values computed outside this crate, in Python, from the
    /// published FNV-1a and PCG3D definitions.
    #[test]
    fn seeds_from_the_base_seed_match_reference_values() {
        assert_eq!(world_seed(0, 0), 0x83f6_1ee1);
        assert_eq!(world_seed(42, 0), 0x1879_b37d);
        assert_eq!(world_seed(42, 3), 0x400e_7000);
        assert_eq!(specimen_seed(0, 0), 0xa43e_aad5);
        assert_eq!(specimen_seed(42, 0), 0x71c7_96f7);
        assert_eq!(specimen_seed(42, 3), 0x89de_44ac);
        assert_eq!(pcg2(sprig_root(0), 0), 0xea7b_ead7);
        assert_eq!(pcg2(sprig_root(42), 0), 0x2d17_faad);
        assert_eq!(pcg2(sprig_root(42), 3), 0x31b7_bc82);
        assert_eq!(
            WorldSeeds::new(42, 3),
            WorldSeeds {
                base: 42,
                world: 0x400e_7000
            }
        );
    }

    /// Reference values computed as above, for region (3, −2).
    #[test]
    fn placement_seed_matches_reference_values() {
        let prefix = AddressPrefix {
            region: RegionId(0x3_ffff_fffe),
            ecotope: salt("pine_floor"),
            layer: salt("canopy"),
        };
        let pines = ChildKey::from_static("pines");
        assert_eq!(placement_seed(0, AddressPrefix::ALONE, None), 0x9dc6_9cf3);
        assert_eq!(placement_seed(42, prefix, None), 0xf22c_e6a8);
        assert_eq!(placement_seed(42, prefix, Some(&pines)), 0xf162_bcb1);
    }

    /// Reference values computed outside this crate, in Python, from the
    /// published FNV-1a and PCG3D definitions. The region ids are lattice
    /// cells (0, 0), (3, −2) and (−1, 5), packed as x in the high half and
    /// z in the low half.
    #[test]
    fn region_seed_matches_reference_values() {
        let biome = "biome.region.local";
        let terrain = "terrain.region.local";
        assert_eq!(region_seed(0, biome, RegionId(0)), 0x3520_9441);
        assert_eq!(region_seed(42, biome, RegionId(0x3_ffff_fffe)), 0x2e49_3036);
        assert_eq!(
            region_seed(42, terrain, RegionId(0x3_ffff_fffe)),
            0x2d9a_d2c9
        );
        assert_eq!(
            region_seed(7, terrain, RegionId(0xffff_ffff_0000_0005)),
            0xd5b1_4158
        );
    }

    /// Pairs of base seeds that `seed_for` maps to one value, for the key of
    /// each role.
    #[test]
    fn different_base_seeds_never_share_a_root() {
        for own in 0..32 {
            assert_ne!(world_seed(82_022, own), world_seed(103_495, own));
            assert_ne!(specimen_seed(20_655, own), specimen_seed(78_583, own));
        }
        assert_ne!(sprig_root(2_284), sprig_root(12_339));

        // Nor do any of the first base seeds.
        let roles: [fn(u32) -> u32; 3] =
            [|b| world_seed(b, 0), |b| specimen_seed(b, 0), sprig_root];
        for role in roles {
            let seeds: std::collections::HashSet<u32> = (0..200_000).map(role).collect();
            assert_eq!(seeds.len(), 200_000);
        }
    }

    #[test]
    fn slots_and_worlds_of_a_base_seed_all_differ() {
        for seed in [specimen_seed, world_seed] {
            let mut seeds: Vec<u32> = (0..256).map(|i| seed(42, i)).collect();
            seeds.push(seed(43, 0));
            seeds.sort_unstable();
            seeds.dedup();
            assert_eq!(seeds.len(), 257);
        }
        assert_ne!(specimen_seed(42, 0), world_seed(42, 0));
    }

    #[test]
    fn every_part_of_an_address_moves_its_copies() {
        let pines = ChildKey::from_static("pines");
        let firs = ChildKey::from_static("firs");
        let here = AddressPrefix {
            region: RegionId(5),
            ecotope: 7,
            layer: 9,
        };
        let region = RegionId(5 << 32);
        let seeds = [
            placement_seed(1, here, None),
            placement_seed(2, here, None),
            placement_seed(1, AddressPrefix { region, ..here }, None),
            placement_seed(1, AddressPrefix { ecotope: 9, ..here }, None),
            placement_seed(1, AddressPrefix { layer: 7, ..here }, None),
            placement_seed(1, here, Some(&pines)),
            placement_seed(1, here, Some(&firs)),
        ];
        for (i, a) in seeds.iter().enumerate() {
            assert!(!seeds[i + 1..].contains(a), "{i}");
        }
    }
}
