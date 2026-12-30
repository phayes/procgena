//! Ids for pools of specimens and for one specimen in a pool.

use crate::content_hash::{ContentHash, ContentHasher, OptionsHash};
use crate::hash::salt;
use crate::seed::specimen_seed;

/// Which generator builds a specimen: tree, stone, mushroom and so on.
///
/// It is the salt of a frozen code seed key, such as `"tree.generator.kind"`.
/// It keeps pools of different generators apart even if their options
/// hashes happen to be equal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct GeneratorKind(u32);

impl GeneratorKind {
    /// The kind named by seed key `key` (`<crate>.generator.kind`). Each
    /// generator has exactly one key, and must never change it.
    pub const fn from_key(key: &str) -> Self {
        Self(salt(key))
    }

    /// The key's salt.
    pub const fn salt(self) -> u32 {
        self.0
    }
}

/// Names a pool: every specimen that one generator builds from one set of
/// options.
///
/// A pool holds a budget of distinct specimens, its slots, and every copy
/// with these options draws one of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PoolId {
    /// The generator that builds the pool's specimens.
    pub kind: GeneratorKind,
    /// The hash of the options the specimens are built from.
    pub options: OptionsHash,
}

impl PoolId {
    /// The pool of generator `kind` with options hashed to `options`.
    pub const fn new(kind: GeneratorKind, options: OptionsHash) -> Self {
        Self { kind, options }
    }
}

/// Names one specimen: one generated variant of an asset, which many placed
/// copies can share.
///
/// Equal ids always mean the same specimen, so a cache of built specimens
/// can be keyed by it (with the detail level added for meshes).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SpecimenId {
    /// The base seed (see [`WorldSeeds`](crate::WorldSeeds)), or the asset's
    /// `default_seed` when it is built on its own, outside any World. All
    /// Worlds of one base seed share their specimens.
    pub base_seed: u32,
    /// The pool the specimen belongs to.
    pub pool: PoolId,
    /// The specimen's slot in its pool, from 0 up to the pool's budget.
    pub slot: u32,
}

impl SpecimenId {
    /// The id of the specimen in `slot` of `pool`, for base seed
    /// `base_seed`.
    pub const fn new(base_seed: u32, pool: PoolId, slot: u32) -> Self {
        Self {
            base_seed,
            pool,
            slot,
        }
    }

    /// The seed the generator builds this specimen from: the
    /// [`specimen_seed`] of its base seed and slot.
    ///
    /// The pool doesn't change it, so specimens of different pools can have
    /// equal seeds. Use the whole id to tell specimens apart.
    pub fn seed(&self) -> u32 {
        specimen_seed(self.base_seed, self.slot)
    }
}

/// Writes the kind's salt.
impl ContentHash for GeneratorKind {
    fn content_hash(&self, hasher: &mut ContentHasher) {
        hasher.write_u32(self.0);
    }
}

/// Writes the kind, then the options hash.
impl ContentHash for PoolId {
    fn content_hash(&self, hasher: &mut ContentHasher) {
        let Self { kind, options } = self;
        hasher.write(kind);
        hasher.write(options);
    }
}

/// Writes the base seed, the pool, then the slot.
impl ContentHash for SpecimenId {
    fn content_hash(&self, hasher: &mut ContentHasher) {
        let Self {
            base_seed,
            pool,
            slot,
        } = self;
        hasher.write_u32(*base_seed);
        hasher.write(pool);
        hasher.write_u32(*slot);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TREE: GeneratorKind = GeneratorKind::from_key("tree.generator.kind");
    const STONE: GeneratorKind = GeneratorKind::from_key("stone.generator.kind");

    fn id(base_seed: u32, kind: GeneratorKind, options: u64, slot: u32) -> SpecimenId {
        SpecimenId::new(base_seed, PoolId::new(kind, OptionsHash(options)), slot)
    }

    /// Reference values computed outside this crate, in Python, from the
    /// published FNV-1a, PCG and PCG3D definitions. A failure means every
    /// specimen in every World would change shape.
    #[test]
    fn seeds_match_reference_values() {
        assert_eq!(id(0, TREE, 0, 0).seed(), 0x26b9_e85b);
        assert_eq!(id(42, TREE, 0x0123_4567_89ab_cdef, 3).seed(), 0x6851_8a20);
    }

    #[test]
    fn a_slot_has_the_same_seed_in_every_pool() {
        let oak = id(42, TREE, 0x0123_4567_89ab_cdef, 3);
        for same in [id(42, TREE, 9, 3), id(42, STONE, 9, 3)] {
            assert_ne!(oak, same);
            assert_eq!(oak.seed(), same.seed());
        }
        for other in [id(43, TREE, 9, 3), id(42, TREE, 9, 4)] {
            assert_ne!(oak.seed(), other.seed(), "{other:?}");
        }
    }

    #[test]
    fn ids_compare_by_their_fields() {
        assert_eq!(id(1, TREE, 2, 3), id(1, TREE, 2, 3));
        assert_ne!(id(1, TREE, 2, 3), id(1, STONE, 2, 3));
        assert!(id(1, TREE, 2, 3) < id(2, TREE, 2, 3));
        assert_eq!(TREE.salt(), salt("tree.generator.kind"));
    }
}
