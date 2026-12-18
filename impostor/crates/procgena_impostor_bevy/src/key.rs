//! Names for impostors that stay the same from run to run, so baked
//! impostors can be found again, and the settings each one is baked with.

use std::fmt;
use std::sync::LazyLock;

use procgena_core::{ContentHash, ContentHasher, PoolId, SpecimenId};

use procgena_impostor::{FINISHER_SHADERS, Normals, ViewCoverage};

/// How one impostor is baked: how many views its atlas holds, how many
/// pixels each view has, which viewer elevations the views cover, and how
/// its normals are stored.
///
/// More views switch less visibly as the camera moves round; more pixels
/// keep detail closer to the camera. Both make the atlas larger. A wider
/// coverage spreads the same views over more directions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BakeSettings {
    /// Views along each side of the atlas; the atlas holds `frames²` views.
    /// At least 1.
    pub frames: u32,
    /// Pixels along each side of one view. At least 1.
    pub frame_size: u32,
    /// The viewer elevations the views cover.
    pub coverage: ViewCoverage,
    /// Whether the impostor also has a material texture: roughness,
    /// reflectance, metallic and occlusion at half the atlas size, drawn by
    /// each part's [`BakeOutput::Material`](crate::BakeOutput::Material)
    /// copy. `frame_size` must then be even and at least 16; otherwise the
    /// request is logged as an error and not baked.
    pub material: bool,
    /// How the atlas stores normals averaged from several. With
    /// [`Normals::Averaged`], the impostor shader lights each texel as the
    /// spread of surfaces it stands for, so far-off foliage and rough
    /// shapes keep their brightness; with [`Normals::Unit`], as one smooth
    /// surface.
    pub normals: Normals,
    /// How coverage is carried into the atlas's smaller levels, which are
    /// drawn when the impostor is small on screen.
    pub level_coverage: LevelCoverage,
}

/// How an impostor's smaller levels keep coverage, the share of each texel
/// the object covers. The impostor shader cuts out texels below half
/// coverage.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum LevelCoverage {
    /// Each smaller view keeps as many texels above the cut-out as the
    /// full-size view, so thin parts don't vanish with distance.
    #[default]
    Kept,
    /// Each smaller texel takes the mean coverage of the texels it
    /// replaces, so thin parts fade with distance.
    Averaged,
}

impl BakeSettings {
    /// Settings with `frames` views along each side, each `frame_size`
    /// pixels square, covering every direction ([`ViewCoverage::SPHERE`]),
    /// without a material texture, with averaged normals
    /// ([`Normals::Averaged`]), and with coverage kept in the smaller levels
    /// ([`LevelCoverage::Kept`]).
    pub const fn new(frames: u32, frame_size: u32) -> Self {
        Self {
            frames,
            frame_size,
            coverage: ViewCoverage::SPHERE,
            material: false,
            normals: Normals::Averaged,
            level_coverage: LevelCoverage::Kept,
        }
    }

    /// These settings with coverage carried into the smaller levels as
    /// `level_coverage` says.
    pub const fn with_level_coverage(self, level_coverage: LevelCoverage) -> Self {
        Self {
            level_coverage,
            ..self
        }
    }

    /// These settings with their views covering `coverage`.
    pub const fn with_coverage(self, coverage: ViewCoverage) -> Self {
        Self { coverage, ..self }
    }

    /// These settings with a material texture as well.
    pub const fn with_material(self) -> Self {
        Self {
            material: true,
            ..self
        }
    }

    /// These settings with normals stored as `normals` says.
    pub const fn with_normals(self, normals: Normals) -> Self {
        Self { normals, ..self }
    }

    /// Pixels along each side of the whole atlas.
    pub const fn atlas_size(&self) -> u32 {
        self.frames * self.frame_size
    }
}

/// 8 × 8 views of 128 pixels, a 1024-pixel atlas, covering every direction,
/// with averaged normals.
impl Default for BakeSettings {
    fn default() -> Self {
        Self::new(8, 128)
    }
}

/// Writes the view count, the view size, the coverage's lowest elevation as
/// bits, whether there is a material texture, 0 for unit normals or 1 for
/// averaged ones, then 0 for coverage kept in the smaller levels or 1 for
/// averaged.
impl ContentHash for BakeSettings {
    fn content_hash(&self, hasher: &mut ContentHasher) {
        let Self {
            frames,
            frame_size,
            coverage,
            material,
            normals,
            level_coverage,
        } = self;
        hasher.write_u32(*frames);
        hasher.write_u32(*frame_size);
        hasher.write_u32(coverage.lowest_elevation_deg().to_bits());
        hasher.write_u32(u32::from(*material));
        hasher.write_u32(match normals {
            Normals::Unit => 0,
            Normals::Averaged => 1,
        });
        hasher.write_u32(match level_coverage {
            LevelCoverage::Kept => 0,
            LevelCoverage::Averaged => 1,
        });
    }
}

/// Identifies one impostor: what was baked, how it was baked, and
/// everything else that changes how it looks. Two requests with the same
/// key share one bake.
///
/// Build it with [`ImpostorKey::specimen`] for a whole specimen, or with
/// [`ImpostorKey::pool_part`] for a part shared by every specimen of a
/// pool. The key is the same on every run and platform, so it can name
/// files.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ImpostorKey {
    hash: u64,
    bake: BakeSettings,
}

impl ImpostorKey {
    /// The key of specimen `specimen`'s impostor, baked with `bake`.
    ///
    /// `extra` holds every other setting that changes the picture, such as
    /// the detail level baked, texture choices, a revision number raised
    /// whenever the generator's CPU code changes the result, and the
    /// [`shader_fingerprint`] of the shaders that generate it and that its
    /// bake copies draw with.
    /// The impostor crate's own bake version and bake shaders are mixed in,
    /// so impostors baked by an older bake are never reused.
    pub fn specimen(specimen: SpecimenId, bake: BakeSettings, extra: &[&[u8]]) -> Self {
        Self::build(0, |hasher| hasher.write(&specimen), bake, extra)
    }

    /// The key of a part named `part`, such as `"fruit_cluster"`, that
    /// every specimen of `pool` shares, baked with `bake`. `extra` is as for
    /// [`specimen`](Self::specimen).
    pub fn pool_part(pool: PoolId, part: &str, bake: BakeSettings, extra: &[&[u8]]) -> Self {
        Self::build(
            1,
            |hasher| {
                hasher.write(&pool);
                hasher.write_str(part);
            },
            bake,
            extra,
        )
    }

    /// Hashes the bake version and shaders, what is baked (after its
    /// `subject` tag), the bake settings and every `extra` part.
    fn build(
        subject: u32,
        write_subject: impl FnOnce(&mut ContentHasher),
        bake: BakeSettings,
        extra: &[&[u8]],
    ) -> Self {
        let mut hasher = ContentHasher::new();
        hasher.write_u32(BAKE_VERSION);
        hasher.write_bytes(&*BAKE_SHADERS);
        hasher.write_u32(subject);
        write_subject(&mut hasher);
        hasher.write(&bake);
        hasher.write_usize(extra.len());
        for part in extra {
            hasher.write_bytes(part);
        }
        Self {
            hash: hasher.finish(),
            bake,
        }
    }

    /// The key as a number, the same on every run.
    pub fn value(self) -> u64 {
        self.hash
    }

    /// The settings the impostor is baked with.
    pub fn bake(self) -> BakeSettings {
        self.bake
    }

    /// A key for tests: slot `slot` of a test pool, with default bake
    /// settings.
    #[cfg(test)]
    pub(crate) fn test(slot: u32) -> Self {
        let pool = PoolId::new(
            procgena_core::GeneratorKind::from_key("impostor.test.kind"),
            procgena_core::OptionsHash(0),
        );
        Self::specimen(SpecimenId::new(0, pool, slot), BakeSettings::default(), &[])
    }
}

impl fmt::Debug for ImpostorKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ImpostorKey({:016x})", self.hash)
    }
}

impl fmt::Display for ImpostorKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:016x}", self.hash)
    }
}

/// A fingerprint of shader sources `sources`, for the `extra` of an
/// [`ImpostorKey`]: pass the text of every shader a generator's bake copies
/// draw with, so its impostors are baked again whenever one changes. The
/// same sources in the same order give the same fingerprint on every run
/// and platform.
pub fn shader_fingerprint(sources: &[&str]) -> [u8; 8] {
    let mut hasher = ContentHasher::new();
    hasher.write_usize(sources.len());
    for source in sources {
        hasher.write_str(source);
    }
    hasher.finish().to_le_bytes()
}

/// The fingerprint of the crate's bake shader, the bake output functions
/// that generators' own bake shaders call, the drawing functions those
/// call, and the finisher's shaders.
static BAKE_SHADERS: LazyLock<[u8; 8]> = LazyLock::new(|| {
    let mut sources = vec![
        include_str!("shaders/bake.wesl"),
        include_str!("shaders/bake_output.wesl"),
        procgena_impostor::shaders::DRAWING,
    ];
    sources.extend(FINISHER_SHADERS);
    shader_fingerprint(&sources)
});

/// Raised whenever baking or the atlas layout changes in a way the bake
/// shaders' text doesn't show, so keys made before no longer match.
///
/// - 2: bake cameras no longer see grove trees (version 1 bakes made next
///   to a grove could show its trees in some views).
/// - 3: keys name a specimen or a pool's part, and carry their bake
///   settings.
/// - 4: the octahedral layout covers a declared range of viewer
///   elevations, the whole sphere by default.
/// - 5: bakes are filled and their smaller levels made on the GPU, whose
///   bytes may differ from the CPU's by 1.
/// - 6: the bake settings no longer name a layout, since the octahedral
///   one is the only one.
/// - 7: the bake settings say whether there is a material texture.
/// - 8: the bake settings say how normals are stored, averaged by
///   default.
/// - 9: the bake settings say how the smaller levels carry coverage, kept
///   by default.
/// - 10: saved impostors keep depth in a file of their own.
const BAKE_VERSION: u32 = 10;

#[cfg(test)]
mod tests {
    use procgena_core::{GeneratorKind, OptionsHash};

    use super::*;

    const TREE: GeneratorKind = GeneratorKind::from_key("tree.generator.kind");
    const STONE: GeneratorKind = GeneratorKind::from_key("stone.generator.kind");

    fn id(kind: GeneratorKind, options: u64, slot: u32) -> SpecimenId {
        SpecimenId::new(7, PoolId::new(kind, OptionsHash(options)), slot)
    }

    #[test]
    fn every_ingredient_changes_the_key() {
        let bake = BakeSettings::default();
        let key = |specimen, bake, extra: &[&[u8]]| ImpostorKey::specimen(specimen, bake, extra);
        let base = key(id(TREE, 1, 0), bake, &[b"level 1", b"bc7"]);
        assert_eq!(base, key(id(TREE, 1, 0), bake, &[b"level 1", b"bc7"]));
        assert_ne!(base, key(id(STONE, 1, 0), bake, &[b"level 1", b"bc7"]));
        assert_ne!(base, key(id(TREE, 2, 0), bake, &[b"level 1", b"bc7"]));
        assert_ne!(base, key(id(TREE, 1, 1), bake, &[b"level 1", b"bc7"]));
        assert_ne!(base, key(id(TREE, 1, 0), bake, &[b"level 2", b"bc7"]));
        assert_ne!(base, key(id(TREE, 1, 0), bake, &[b"level 1"]));
        let small = BakeSettings::new(4, 64);
        assert_ne!(base, key(id(TREE, 1, 0), small, &[b"level 1", b"bc7"]));
        let slope = bake.with_coverage(ViewCoverage::from_lowest_elevation(-45.0));
        assert_ne!(base, key(id(TREE, 1, 0), slope, &[b"level 1", b"bc7"]));
        let material = bake.with_material();
        assert_ne!(base, key(id(TREE, 1, 0), material, &[b"level 1", b"bc7"]));
        let unit = bake.with_normals(Normals::Unit);
        assert_ne!(base, key(id(TREE, 1, 0), unit, &[b"level 1", b"bc7"]));
        assert_eq!(
            key(id(TREE, 1, 0), small, &[]).bake(),
            small,
            "the key carries its bake settings"
        );

        // Splitting the same bytes differently is a different key.
        assert_ne!(
            key(id(TREE, 1, 0), bake, &[b"ab", b"c"]),
            key(id(TREE, 1, 0), bake, &[b"a", b"bc"])
        );

        // A pool's part never shares a key with a specimen, nor with the
        // pool's other parts.
        let pool = PoolId::new(TREE, OptionsHash(1));
        let fruit = ImpostorKey::pool_part(pool, "fruit", bake, &[]);
        assert_eq!(fruit, ImpostorKey::pool_part(pool, "fruit", bake, &[]));
        assert_ne!(fruit, ImpostorKey::pool_part(pool, "flower", bake, &[]));
        assert_ne!(fruit, key(id(TREE, 1, 0), bake, &[]));
    }

    #[test]
    fn keys_are_the_same_on_every_run() {
        // A fixed value: if this changes, every saved impostor is orphaned,
        // so raise BAKE_VERSION on purpose instead.
        let key = ImpostorKey::specimen(id(TREE, 1, 0), BakeSettings::default(), &[]);
        assert_eq!(key.to_string(), format!("{:016x}", key.value()));
        assert_eq!(key.value(), {
            let mut h = ContentHasher::new();
            h.write_u32(BAKE_VERSION);
            h.write_bytes(&*BAKE_SHADERS);
            h.write_u32(0);
            h.write(&id(TREE, 1, 0));
            h.write(&BakeSettings::default());
            h.write_usize(0);
            h.finish()
        });
    }

    #[test]
    fn shader_fingerprints_change_with_any_source() {
        let base = shader_fingerprint(&["fn a() {}", "fn b() {}"]);
        assert_eq!(base, shader_fingerprint(&["fn a() {}", "fn b() {}"]));
        assert_ne!(base, shader_fingerprint(&["fn a() {}", "fn b() { }"]));
        assert_ne!(base, shader_fingerprint(&["fn b() {}", "fn a() {}"]));
        assert_ne!(base, shader_fingerprint(&["fn a() {}fn b() {}"]));

        // The crate's own bake shaders are in every key.
        assert_ne!(*BAKE_SHADERS, shader_fingerprint(&[]));
    }
}
