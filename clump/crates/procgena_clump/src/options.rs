//! Settings for one clump generation pass.
//!
//! Lengths are in metres, like the input surface, and are multiplied by
//! [`ClumpOptions::scale`].

use std::fmt;

use procgena_specimen::{SpecimenError, SurfaceError, TagFilter, TagSet, tags};
use serde::{Deserialize, Serialize};

use crate::material::{MaterialOptions, texture_set};

/// Settings for one generation pass, such as a snow cap.
///
/// Start from [`Self::default()`] or a [`crate::ClumpRecipe`] and edit
/// fields, or read a `.clump.yml` file with
/// [`crate::ClumpRecipe::from_yaml`]. Assigning fields does not check them;
/// call [`validate`](Self::validate) or build a [`crate::Clump`] to do so.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClumpOptions {
    /// Seed for every random choice when the clump is built on its own. The
    /// same seed and settings give the same clumps.
    pub default_seed: u32,
    /// Directions the material arrives from, such as falling snow or wind.
    /// Each one covers the surfaces that face into it and are open toward it.
    /// Their coverage adds up, capped at full thickness, and becomes one
    /// mesh. Must hold from 1 to [`MAX_DIRECTIONS`] directions.
    pub directions: Vec<Direction>,
    /// Makes the whole clump bigger or smaller by multiplying every length in
    /// these settings; 1 uses the lengths as given. Must be greater than 0.
    pub scale: f32,
    /// Where on the surface clumps may grow.
    pub mask: MaskOptions,
    /// Whether to cover the surface as one layer or grow separate clumps.
    pub placement: PlacementOptions,
    /// Size and profile of the clump.
    pub shape: ShapeOptions,
    /// How the clump is turned into triangles.
    pub mesh: MeshOptions,
    /// Which parts of a [`Specimen`](procgena_specimen::Specimen) the clump grows on,
    /// by their tags, when built with [`Clump::on`](crate::Clump::on).
    pub grows_on: TagFilter,
    /// The tags the clump's own part carries in
    /// [`Clump::specimen`](crate::Clump::specimen), such as `clump` and `snow`.
    pub tags: TagSet,
    /// How the clump looks.
    pub material: MaterialOptions,
}

impl Default for ClumpOptions {
    /// The [`ClumpRecipe::fresh_snow_cap`](crate::ClumpRecipe::fresh_snow_cap) settings.
    fn default() -> Self {
        Self {
            default_seed: 0,
            directions: vec![Direction::default()],
            scale: 1.0,
            mask: MaskOptions::default(),
            placement: PlacementOptions::default(),
            shape: ShapeOptions::default(),
            mesh: MeshOptions::default(),
            grows_on: TagFilter::any_of([
                tags::ROCK,
                tags::BARK,
                tags::WOOD,
                tags::GROUND,
                tags::MOSS,
            ])
            .excluding([tags::CARD]),
            tags: [tags::CLUMP, tags::SNOW].into(),
            material: MaterialOptions::default(),
        }
    }
}

/// Most entries allowed in [`ClumpOptions::directions`].
pub const MAX_DIRECTIONS: usize = 8;

/// A direction material arrives from, and how much it contributes.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Direction {
    /// The way the material travels, in world space. `[0, -1, 0]` is falling
    /// straight down; `[1, 0, 0]` is wind blowing toward +X, which coats
    /// surfaces facing -X. Doesn't need to be normalized, but must not be zero.
    pub vector: [f32; 3],
    /// How much this direction contributes, where 1 is full coverage on
    /// surfaces facing straight into it. Must be 0 or more.
    pub strength: f32,
}

impl Direction {
    /// Material falling straight down at full strength. This is the default.
    pub const DOWN: Self = Self::new([0.0, -1.0, 0.0]);

    /// Creates a direction travelling along `vector`, at full strength (1).
    pub const fn new(vector: [f32; 3]) -> Self {
        Self {
            vector,
            strength: 1.0,
        }
    }
}

impl Default for Direction {
    /// [`Direction::DOWN`]: straight down, strength 1.
    fn default() -> Self {
        Self::DOWN
    }
}

/// Where on the surface clumps may grow.
///
/// For each [`Direction`], the mask is a facing term (how directly the surface
/// faces into the direction) times an exposure term (how open the surface is
/// toward it), times the direction's strength. The directions' masks add up.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MaskOptions {
    /// Whether clumps grow on every side of the surface, whichever way it
    /// faces. When true the facing term is 1 everywhere, so `facing_min` and
    /// `facing_full` have no effect; use it for growths such as burls on a
    /// trunk. Each direction's strength and exposure still apply.
    pub any_facing: bool,
    /// Facing value (cosine of the angle between the surface normal and the
    /// direction the material comes from) below which nothing grows. From -1
    /// to 1, and less than `facing_full`.
    pub facing_min: f32,
    /// Facing value at and above which the facing term is 1. From -1 to 1.
    pub facing_full: f32,
    /// Number of rays cast from each surface vertex toward each direction's
    /// source, to measure how exposed the vertex is to it (how much of the
    /// way toward the source is unblocked). This is usually most of the build
    /// time, so it is the main setting for trading look against speed: fewer
    /// rays are faster but measure exposure in coarser steps, so the edges of
    /// sheltered areas get blockier. 0 skips the test and treats every point
    /// as fully exposed.
    pub exposure_rays: u32,
    /// Exponent applied to exposure (0 to 1). Higher values push clumps
    /// further out of sheltered spots, and 0 ignores shelter. Must be 0 or more.
    pub exposure_power: f32,
}

impl Default for MaskOptions {
    fn default() -> Self {
        Self {
            any_facing: false,
            facing_min: 0.3,
            facing_full: 0.7,
            exposure_rays: 64,
            exposure_power: 1.0,
        }
    }
}

/// How clumps are laid out on the surface. Files name them `everywhere` and
/// `scatter`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Placement {
    /// One continuous layer over everything the mask allows, such as a snow
    /// cap or a moss carpet. This is the default.
    #[default]
    Everywhere,
    /// A set number of separate, rounded clumps, such as moss cushions or
    /// burls. Each is its own closed blob, partly sunk into the surface.
    Scatter,
}

/// Whether to cover the surface as one layer or grow separate clumps, and
/// how many.
///
/// Every field except `mode` applies only to [`Placement::Scatter`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlacementOptions {
    /// One layer, or separate clumps.
    pub mode: Placement,
    /// Number of clumps to grow. Fewer are grown when the surface has no
    /// room for more at `min_spacing`, so check the mesh if the exact number
    /// matters. Must be at least 1.
    pub count: u32,
    /// Typical distance from a clump's centre to its edge, along the surface.
    /// Must be greater than 0.
    pub radius: f32,
    /// How much clump sizes vary, from 0 (all the same size) to 1 (from
    /// nothing up to twice the typical size). Applies to radius and height
    /// together.
    pub size_variation: f32,
    /// Closest two clump centres may be. A spacing of at least twice the
    /// largest radius keeps clumps from touching. Must be 0 or more.
    pub min_spacing: f32,
}

impl Default for PlacementOptions {
    fn default() -> Self {
        Self {
            mode: Placement::Everywhere,
            count: 1,
            radius: 0.15,
            size_variation: 0.3,
            min_spacing: 0.3,
        }
    }
}

/// Size and profile of the clump.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShapeOptions {
    /// Height of the clump above the surface where the mask is 1, not
    /// counting lumps. For scattered clumps, the height of a typical clump.
    /// Must be greater than 0.
    pub thickness: f32,
    /// Depth below the surface that the clump's edges sink to, so no seam
    /// shows where the clump ends. Must be 0 or more.
    pub sink: f32,
    /// Steepest the clump's sides may be, as rise over run: 1 is 45°, and
    /// larger values allow steeper, cliff-like edges. Heights are lowered
    /// where they would be steeper. Must be greater than 0.
    pub max_slope: f32,
    /// Thinnest the input may be for a clump to grow on it, measured straight
    /// through the input at each point. Where the input is thinner (fine
    /// twigs, thin lips) no clump is made, and those parts aren't processed
    /// at all. Whatever this is set to, no clump grows on parts of the input
    /// that lie inside other parts, or where parts overlap (such as a branch
    /// joining its trunk), because clumps there would fold and cross. Elsewhere
    /// a clump is at most half as thick as the input under it, so thin parts
    /// get a thin layer. 0 skips nothing else. Must be 0 or more.
    pub min_support: f32,
    /// How tall the rounded lumps on the clump's surface are, from 0 (smooth)
    /// to 1 (lumps as tall as they are wide, like moss cushions). Lumps rise
    /// above `thickness` and shrink toward the clump's edges.
    pub lumpiness: f32,
    /// Typical width of a lump. Must be greater than 0.
    pub lump_size: f32,
    /// How much a scattered clump narrows where it meets the surface, from 0
    /// (a dome sitting flat) to 0.9 (a ball on a thin stalk). Values above 0
    /// make the clump bulge out past its base, like a burl. Has no effect on
    /// [`Placement::Everywhere`].
    pub neck: f32,
}

/// Largest allowed [`ShapeOptions::neck`].
pub const MAX_NECK: f32 = 0.9;

impl Default for ShapeOptions {
    fn default() -> Self {
        Self {
            thickness: 0.12,
            sink: 0.03,
            max_slope: 1.0,
            min_support: 0.0,
            lumpiness: 0.3,
            lump_size: 0.25,
            neck: 0.0,
        }
    }
}

/// How the clump is turned into triangles.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MeshOptions {
    /// Target triangle edge length in the clump mesh, and the main setting
    /// for trading detail against triangle count and build time. Finer input
    /// is simplified up to this length before the clump is grown, and larger
    /// input triangles are split until they fit, so no edge of the top is
    /// longer. Halving it gives about four times the triangles. Where the
    /// input is simplified, the clump is raised over bumps the simpler shape
    /// cuts through, so coarse clumps sit a little higher on rough input.
    /// Must be greater than 0.
    pub edge_length: f32,
    /// Whether to close the clump into a watertight solid. When true, each
    /// clump gets an underside, buried `shape.sink` plus a quarter of
    /// `shape.thickness` below the input surface, joined to the top by side
    /// walls along its border. Use a closed clump for physics bodies, volume
    /// and mass, or voxelizing. When false, the clump is only its visible
    /// top: an open sheet with about half the triangles, enough for drawing
    /// and static collision.
    ///
    /// A closed clump overlaps the input under it. For a solid that sits
    /// exactly on the input instead, subtract the input from the clump with
    /// a boolean (CSG) tool afterwards; turn on `strict` first.
    pub closed: bool,
    /// Whether to make sure no part of the clump passes through another part.
    /// When true, the finished mesh is checked for triangles that cross each
    /// other, and the clump is thinned around any crossing until none remain.
    /// Turn it on before signed distance fields, booleans (CSG) or other tools
    /// that need a clean solid. It costs extra build time. Crossings between
    /// parts of the input that themselves overlap, such as a branch entering
    /// a trunk, may not be removable; [`BuildStats::crossings`] reports any
    /// that remain.
    ///
    /// [`BuildStats::crossings`]: crate::BuildStats::crossings
    pub strict: bool,
}

impl Default for MeshOptions {
    fn default() -> Self {
        Self {
            edge_length: 0.04,
            closed: true,
            strict: false,
        }
    }
}

impl ClumpOptions {
    /// Checks that every setting is in range.
    pub fn validate(&self) -> Result<(), OptionsError> {
        let check = |ok: bool, field: &'static str, requirement: &'static str| {
            if ok {
                Ok(())
            } else {
                Err(OptionsError { field, requirement })
            }
        };
        let finite_positive = |v: f32| v.is_finite() && v > 0.0;

        // Directions.
        check(
            (1..=MAX_DIRECTIONS).contains(&self.directions.len()),
            "directions",
            "must hold from 1 to MAX_DIRECTIONS (8) directions",
        )?;
        for d in &self.directions {
            let v = glam::Vec3::from(d.vector);
            check(
                v.is_finite() && v.length_squared() > 0.0,
                "directions.vector",
                "must be finite and not zero",
            )?;
            check(
                d.strength.is_finite() && d.strength >= 0.0,
                "directions.strength",
                "must be 0 or more",
            )?;
        }
        check(
            finite_positive(self.scale),
            "scale",
            "must be greater than 0",
        )?;

        // Mask.
        let m = &self.mask;
        check(
            (-1.0..=1.0).contains(&m.facing_min),
            "mask.facing_min",
            "must be from -1 to 1",
        )?;
        check(
            (-1.0..=1.0).contains(&m.facing_full),
            "mask.facing_full",
            "must be from -1 to 1",
        )?;
        check(
            m.facing_min < m.facing_full,
            "mask.facing_min",
            "must be less than mask.facing_full",
        )?;
        check(
            m.exposure_power >= 0.0 && m.exposure_power.is_finite(),
            "mask.exposure_power",
            "must be 0 or more",
        )?;

        // Placement.
        let p = &self.placement;
        check(p.count >= 1, "placement.count", "must be at least 1")?;
        check(
            finite_positive(p.radius),
            "placement.radius",
            "must be greater than 0",
        )?;
        check(
            (0.0..=1.0).contains(&p.size_variation),
            "placement.size_variation",
            "must be from 0 to 1",
        )?;
        check(
            p.min_spacing.is_finite() && p.min_spacing >= 0.0,
            "placement.min_spacing",
            "must be 0 or more",
        )?;

        // Shape.
        let s = &self.shape;
        check(
            (0.0..=MAX_NECK).contains(&s.neck),
            "shape.neck",
            "must be from 0 to MAX_NECK (0.9)",
        )?;
        check(
            finite_positive(s.thickness),
            "shape.thickness",
            "must be greater than 0",
        )?;
        check(
            (0.0..=1.0).contains(&s.lumpiness),
            "shape.lumpiness",
            "must be from 0 to 1",
        )?;
        check(
            finite_positive(s.lump_size),
            "shape.lump_size",
            "must be greater than 0",
        )?;
        check(
            s.sink.is_finite() && s.sink >= 0.0,
            "shape.sink",
            "must be 0 or more",
        )?;
        check(
            finite_positive(s.max_slope),
            "shape.max_slope",
            "must be greater than 0",
        )?;
        check(
            s.min_support.is_finite() && s.min_support >= 0.0,
            "shape.min_support",
            "must be 0 or more",
        )?;

        // Mesh.
        check(
            finite_positive(self.mesh.edge_length),
            "mesh.edge_length",
            "must be greater than 0",
        )?;

        // Material.
        let m = &self.material;
        check(
            m.texture
                .as_deref()
                .is_none_or(|t| texture_set(t).is_some()),
            "material.texture",
            "must name one of TEXTURE_SETS, or be None",
        )?;
        check(
            m.color.iter().all(|c| c.is_finite() && *c >= 0.0),
            "material.color",
            "must have every channel 0 or more",
        )?;
        check(
            (0.0..=1.0).contains(&m.roughness),
            "material.roughness",
            "must be from 0 to 1",
        )?;
        check(
            finite_positive(m.texture_size),
            "material.texture_size",
            "must be greater than 0",
        )?;
        Ok(())
    }
}

/// A setting that is out of range.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OptionsError {
    /// Dotted path of the setting, such as `"shape.thickness"`.
    pub field: &'static str,
    /// What the setting must satisfy.
    pub requirement: &'static str,
}

impl fmt::Display for OptionsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.field, self.requirement)
    }
}

impl std::error::Error for OptionsError {}

/// Why a clump couldn't be generated.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum ClumpError {
    /// The GPU could not produce a complete clump.
    Gpu(String),
    /// The input surface is invalid.
    Surface(SurfaceError),
    /// The input specimen is invalid.
    Specimen(SpecimenError),
    /// A setting is out of range.
    Options(OptionsError),
}

impl fmt::Display for ClumpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Gpu(e) => write!(f, "clump generation unavailable: {e}"),
            Self::Surface(e) => write!(f, "invalid surface: {e}"),
            Self::Specimen(e) => write!(f, "invalid specimen: {e}"),
            Self::Options(e) => write!(f, "invalid options: {e}"),
        }
    }
}

impl std::error::Error for ClumpError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Gpu(_) => None,
            Self::Surface(e) => Some(e),
            Self::Specimen(e) => Some(e),
            Self::Options(e) => Some(e),
        }
    }
}

impl From<SpecimenError> for ClumpError {
    fn from(e: SpecimenError) -> Self {
        Self::Specimen(e)
    }
}

impl From<SurfaceError> for ClumpError {
    fn from(e: SurfaceError) -> Self {
        Self::Surface(e)
    }
}

impl From<OptionsError> for ClumpError {
    fn from(e: OptionsError) -> Self {
        Self::Options(e)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_valid() {
        ClumpOptions::default().validate().unwrap();
    }

    /// Reads the options of a `.clump.yml` file with no base.
    fn read(text: &str) -> Result<ClumpOptions, procgena_core::recipe::RecipeFileError> {
        crate::ClumpRecipe::from_yaml("test", text).map(|recipe| recipe.clump)
    }

    #[test]
    fn a_partial_file_keeps_nested_defaults() {
        let options = read("clump:\n  default_seed: 7\n  placement:\n    mode: scatter\n").unwrap();
        let mut expected = ClumpOptions {
            default_seed: 7,
            ..ClumpOptions::default()
        };
        expected.placement.mode = Placement::Scatter;
        assert_eq!(options, expected);
    }

    #[test]
    fn a_file_list_replaces_the_whole_list() {
        let options = read(
            "clump:\n  directions:\n    - { vector: [1.0, 0.0, 0.0], strength: 0.5 }\n  \
             tags: [moss]\n  grows_on:\n    any_of: [bark]\n",
        )
        .unwrap();
        assert_eq!(
            options.directions,
            [Direction {
                vector: [1.0, 0.0, 0.0],
                strength: 0.5,
            }]
        );
        assert_eq!(options.tags, [tags::MOSS].into());
        assert_eq!(
            options.grows_on,
            TagFilter::any_of([tags::BARK]).excluding([tags::CARD])
        );
    }

    #[test]
    fn a_file_round_trips() {
        let mut options = ClumpOptions {
            default_seed: 12345,
            directions: vec![Direction::DOWN, Direction::new([1.0, -0.3, 0.2])],
            ..ClumpOptions::default()
        };
        options.placement.mode = Placement::Scatter;
        options.material.texture = Some("speckled_moss".to_owned());
        let recipe = crate::ClumpRecipe {
            clump: options.clone(),
            ..(*crate::test_library::recipe("fresh_snow_cap")).clone()
        };
        let text = recipe.to_yaml(None);
        assert!(text.contains("mode: scatter"), "{text}");
        assert!(text.contains("texture: speckled_moss"), "{text}");
        assert_eq!(read(&text).unwrap(), options);
    }

    #[test]
    fn a_file_rejects_unknown_names() {
        for text in [
            "clump:\n  name: snow\n",
            "clump:\n  shape:\n    note: 1\n",
            "clump:\n  directions:\n    - { vector: [0.0, -1.0, 0.0], gust: 1.0 }\n",
            "labels: [a]\n",
        ] {
            assert!(read(text).is_err(), "accepted {text}");
        }
    }

    #[test]
    fn a_file_rejects_bad_values() {
        for text in [
            "clump:\n  default_seed: twelve\n",
            "clump:\n  default_seed: -1\n",
            "clump:\n  placement:\n    mode: everywhere_else\n",
            "clump:\n  shape: 3\n",
            "[1, 2]\n",
            "clump: {default_seed: 1\n",
            "clump:\n  shape:\n    thickness: 0.0\n",
            "clump:\n  material:\n    texture: striated_grey_granite\n",
        ] {
            assert!(read(text).is_err(), "accepted {text}");
        }
    }

    #[test]
    fn out_of_range_settings_are_named() {
        let mut options = ClumpOptions::default();
        options.shape.sink = -0.01;
        assert_eq!(options.validate().unwrap_err().field, "shape.sink");

        let mut options = ClumpOptions::default();
        options.mesh.edge_length = 0.0;
        assert_eq!(options.validate().unwrap_err().field, "mesh.edge_length");

        // Material settings.
        let material = |change: fn(&mut MaterialOptions)| {
            let mut options = ClumpOptions::default();
            change(&mut options.material);
            options.validate().unwrap_err().field
        };
        assert_eq!(
            material(|m| m.texture = Some("striated_grey_granite".to_owned())),
            "material.texture"
        );
        assert_eq!(material(|m| m.color[2] = -0.1), "material.color");
        assert_eq!(material(|m| m.roughness = f32::NAN), "material.roughness");
        assert_eq!(material(|m| m.texture_size = 0.0), "material.texture_size");

        // No texture is allowed, and so is a known texture.
        let mut options = ClumpOptions::default();
        options.material.texture = None;
        options.validate().unwrap();
        options.material.texture = Some("twig_strewn_snow".to_owned());
        options.validate().unwrap();
    }
}
