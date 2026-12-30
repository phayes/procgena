//! Settings for a piece of dead wood: its kind, size, shape, ends, decay,
//! colours and mesh detail.
//!
//! Start with [`DeadwoodOptions::default()`], a [`crate::DeadwoodRecipe`], or
//! a `.deadwood.yml` file read through a recipe library.
//! Creating a [`crate::Piece`] validates the settings; call
//! [`DeadwoodOptions::validate`] to check edits before that.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::colour::parse_hex;
use crate::detail::DeadwoodDetail;
use crate::shoots::LEAF_KINDS;
use crate::texture::{BARK_TEXTURE_SETS, END_TEXTURE_SETS};

/// Highest decay class. Decay runs from 0 (just fallen) to this value (a
/// soft, crumbling mound).
pub const MAX_DECAY: f32 = 5.0;
/// Largest allowed [`StubOptions::per_metre`].
pub const MAX_STUBS_PER_METRE: f32 = 20.0;
/// Largest allowed [`BranchingOptions::children`] and
/// [`BranchingOptions::twigs`].
pub const MAX_CHILDREN: u32 = 24;
/// Largest allowed [`BranchingOptions::levels`].
pub const MAX_LEVELS: u32 = 2;
/// Largest allowed [`RootOptions::lobes`].
pub const MAX_LOBES: u32 = 12;
/// Largest allowed [`RootOptions::count`].
pub const MAX_ROOTS: u32 = 16;
/// Largest allowed [`EndKind::Snapped`] `splinters`.
pub const MAX_SPLINTERS: u32 = 24;
/// Largest allowed [`LeafOptions::per_metre`].
pub const MAX_SPRAYS_PER_METRE: f32 = 20.0;
/// Largest allowed [`LeafOptions::cards`].
pub const MAX_SPRAY_CARDS: u32 = 16;
/// Largest allowed segment or side count in a [`DeadwoodDetail`].
pub const MAX_SEGMENTS: u32 = 256;
/// Largest share of the main length that both ends together take up. A
/// cut or break reaches into the wood and must leave some of it whole, so
/// ends that would take up more are shrunk to fit when the piece is built.
pub const MAX_END_SHARE: f32 = 0.8;

/// What kind of wood a piece is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PieceKind {
    /// A section of trunk lying on the ground, with optional branch stubs
    /// and a hollow core.
    #[default]
    Log,
    /// A fallen branch, from a single stick up to a limb with side branches
    /// and twigs.
    Branch,
    /// An upright stump standing in the ground, with a flared base and
    /// surface roots.
    Stump,
}

/// Everything that describes one piece of dead wood.
///
/// Lengths are in metres where the field says so; others are fractions or
/// multiples of the piece's diameter or radius, so recipes keep their
/// proportions when you change the size.
///
/// Setting fields does not check the values. Call
/// [`validate`](Self::validate), or create a [`crate::Piece`], which checks
/// them for you.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeadwoodOptions {
    /// Number that picks the random details of a piece built on its own.
    /// The same seed and settings always give the same piece; change it for
    /// a variation. An Ecotope derives seeds per entry and slot.
    pub default_seed: u32,
    /// Log, branch or stump. Files call it `piece`, since `kind` names the
    /// kind of an end.
    #[serde(rename = "piece")]
    pub kind: PieceKind,
    /// How decayed the wood is, from 0 through [`MAX_DECAY`].
    ///
    /// Foresters sort fallen wood into five decay classes, from 1 (recently
    /// fallen and still sound) to 5 (soft and crumbling into the soil). This
    /// value follows those classes, with 0 meaning just fallen. Fractions
    /// blend between neighbouring classes.
    ///
    /// - 1: bark intact, fine twigs still on, resting on its stubs.
    /// - 2: twigs falling off, starting to sag.
    /// - 3: bark mostly gone, many branches lost, sagging to the ground.
    /// - 4: no bark, stubs loose, lying fully on the ground, slightly flattened.
    /// - 5: soft, flattened and sunk into the forest floor.
    ///
    /// Decay controls bark loss, twig and stub loss, flattening, sag, burial
    /// and colour. Most of these also have their own optional setting, such
    /// as [`BarkOptions::stripped`]; when that setting is given, it is used
    /// in place of the value from decay.
    pub decay: f32,
    /// Length of the main stem in metres: along a log or branch, or the
    /// height of a stump above the ground. Must be positive.
    pub length: f32,
    /// Diameter at the base of the main stem in metres. Must be positive.
    pub diameter: f32,
    /// Diameter at the tip as a fraction of the base diameter, from 0.05
    /// through 1.
    pub taper: f32,
    /// Bends, bumps and flattening of the main stem.
    pub shape: ShapeOptions,
    /// How each end of the main stem finishes: a saw cut, a break and so on.
    pub ends: EndsOptions,
    /// Short broken-off branches sticking out of the main stem.
    pub stubs: StubOptions,
    /// Side branches and twigs. Used by [`PieceKind::Branch`] only.
    pub branching: BranchingOptions,
    /// Bark thickness, peeling and cracks.
    pub bark: BarkOptions,
    /// A hollow core. Used by logs and stumps.
    pub hollow: HollowOptions,
    /// The flared base and surface roots. Used by [`PieceKind::Stump`] only.
    pub roots: RootOptions,
    /// Leafy shoots, ferns or shelf fungi growing out of the main stem. Off by
    /// default.
    pub leaves: LeafOptions,
    /// Colours and surface appearance.
    pub material: MaterialOptions,
    /// How the piece comes to rest on the ground.
    pub settle: SettleOptions,
    /// The piece's game level: how finely its real shape is meshed. This is
    /// the mesh drawn near the camera and the shape a game uses for
    /// collisions, picking and the piece's impostor. Renderers derive a
    /// coarser mesh from it for when the piece is small on screen (see
    /// [`DeadwoodDetail::lod`]). Defaults to [`DeadwoodDetail::HIGH`]; use
    /// [`DeadwoodDetail::FULL`] for close-up work.
    #[serde(default)]
    pub game_level: DeadwoodDetail,
}

/// Bends, bumps and flattening of the main stem.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShapeOptions {
    /// How far the middle of the stem bows sideways, as a fraction of its
    /// length, from 0 (straight) through 0.5.
    pub bend: f32,
    /// Small random kinks along the stem, as a fraction of the diameter,
    /// from 0 through 1. On short stems such as stumps, the kinks are kept
    /// small enough that the stem never bends sharply.
    pub wobble: f32,
    /// Height of broad bumps on the surface, as a fraction of the radius,
    /// from 0 (smooth) through 0.4.
    pub lumps: f32,
    /// Roughly how many bumps fit around the stem. Must be positive.
    pub lump_scale: f32,
    /// How much the cross-section is squashed toward the ground, from 0
    /// (round) through 0.6 (the height is 40% of the width). `None` takes it
    /// from [`DeadwoodOptions::decay`]: round until class 3, then flattening
    /// toward class 5. Stumps are never flattened.
    pub ovality: Option<f32>,
    /// How far a stump leans from upright, in degrees, from 0 through 45.
    /// The direction comes from the seed. Logs and branches ignore it.
    pub lean: f32,
}

/// How each end of the main stem finishes.
///
/// When the two ends together would take up more than [`MAX_END_SHARE`] of
/// the stem (see [`EndKind::span`]), the piece is built with both shrunk
/// by the same amount until they fit: less tilt, step, jaggedness and
/// slant, and a blunter axe wedge. An axe cut or natural tip that still
/// doesn't fit a very short stem becomes a flat saw cut. The options keep
/// the values given.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EndsOptions {
    /// The base end: the thick end of a log or branch. Stumps ignore it,
    /// since their base is under the ground.
    pub base: EndKind,
    /// The tip end: the thin end of a log or branch, or the top of a stump.
    pub tip: EndKind,
}

/// The shape of one end of a stem.
///
/// In a `.deadwood.yml` file, an end is a group with a `kind` setting, such
/// as `{ kind: saw, tilt: 10 }`. The "defaults in a file" noted on each
/// field apply when the file gives an end a different kind from the base's
/// end and leaves that field out. If the file names the same kind as the
/// base's end, a field left out keeps the base end's value instead. For
/// example, the default base is a saw cut tilted 6°, so
/// `ends: { base: { kind: saw } }` keeps the 6° tilt.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum EndKind {
    /// A flat saw cut, showing the growth rings in the cut face.
    Saw {
        /// Angle of the cut away from square (straight across the stem), in
        /// degrees, from 0 through 45. Defaults to 0 in a file.
        #[serde(default)]
        tilt: f32,
    },
    /// A chainsaw felling cut: two flat faces at slightly different
    /// heights, with a small step between them. The step is where the last
    /// strip of uncut wood (the hinge) tore as the tree fell.
    Chainsaw {
        /// Angle of the cut away from square, in degrees, from 0 through 30.
        /// Defaults to 0 in a file.
        #[serde(default)]
        tilt: f32,
        /// Height of the step as a fraction of the diameter, from 0 through
        /// 0.3. Defaults to 0.1 in a file.
        #[serde(default = "default_step")]
        step: f32,
    },
    /// An axe cut: two faces meeting in a ridge, like a wedge.
    Axe {
        /// Angle between the two faces, in degrees, from 30 through 150.
        /// Smaller angles give a longer, sharper point. Defaults to 60 in a
        /// file.
        #[serde(default = "default_axe_angle")]
        angle: f32,
    },
    /// A snapped, jagged break with splinters.
    Snapped {
        /// How rough the break is, as a fraction of the diameter, from 0
        /// through 1. Defaults to 0.35 in a file.
        #[serde(default = "default_jaggedness")]
        jaggedness: f32,
        /// Number of long splinters sticking out of the break, from 0 up to
        /// [`MAX_SPLINTERS`]. Defaults to 6 in a file.
        #[serde(default = "default_splinters")]
        splinters: u32,
        /// How much the break slants to one side, from 0 (even) through 1.
        /// Defaults to 0.4 in a file.
        #[serde(default = "default_one_sided")]
        one_sided: f32,
    },
    /// A natural, rounded tip covered in bark, as at the end of a twig. It
    /// has no settings, and a file that gives it any is refused.
    Taper {},
}

/// Short broken-off branches sticking out of the main stem.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StubOptions {
    /// Stubs per metre of main stem, from 0 (none) through
    /// [`MAX_STUBS_PER_METRE`].
    pub per_metre: f32,
    /// Stub length as a multiple of the main diameter, from 0.05 through 3.
    pub length: f32,
    /// Stub radius as a fraction of the main stem's radius where it grows,
    /// from 0.05 through 0.8.
    pub radius: f32,
    /// Angle between a stub and the main stem, in degrees, from 10 through
    /// 90.
    pub angle: f32,
    /// Fraction of the stubs still attached, from 0 through 1. `None` takes
    /// it from decay: all of them until class 2, most gone by class 4.
    pub keep: Option<f32>,
}

/// Side branches and twigs of a fallen [`PieceKind::Branch`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BranchingOptions {
    /// How many levels of side branches grow on each other, from 0 (a bare
    /// stick) through [`MAX_LEVELS`]. Twigs come on top of these.
    pub levels: u32,
    /// Side branches per branch, from 0 up to [`MAX_CHILDREN`].
    pub children: u32,
    /// Length of a side branch as a fraction of its parent's length, from
    /// 0.05 through 1.
    pub length: f32,
    /// Radius of a side branch as a fraction of its parent's radius where it
    /// grows, from 0.1 through 0.9.
    pub radius: f32,
    /// Angle between a side branch and its parent, in degrees, from 5
    /// through 90.
    pub angle: f32,
    /// Twigs on each of the thinnest branches, from 0 up to
    /// [`MAX_CHILDREN`].
    pub twigs: u32,
    /// Twig length as a fraction of the branch it grows on, from 0.02
    /// through 0.6.
    pub twig_length: f32,
    /// Fraction of side branches still attached, from 0 through 1. `None`
    /// takes it from decay: all of them until class 2, many gone by class 4.
    pub keep: Option<f32>,
    /// Fraction of twigs still attached, from 0 through 1. `None` takes it
    /// from decay: all of them when fresh, none by class 2.
    pub twig_keep: Option<f32>,
}

/// Bark thickness, peeling and cracks.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BarkOptions {
    /// Bark thickness as a fraction of the radius, from 0.01 through 0.3.
    /// Where bark has peeled off, the surface sinks by this much.
    pub thickness: f32,
    /// Fraction of the bark that has peeled off, from 0 (all there) through
    /// 1 (bare wood). `None` takes it from decay: intact until class 1.5,
    /// gone by class 4.
    pub stripped: Option<f32>,
    /// Typical size of a peeled patch, in metres. Must be positive.
    pub patch_size: f32,
    /// Depth of the cracks between bark plates, from 0 (smooth bark) through
    /// 1 (cracks reach through the bark).
    pub cracks: f32,
    /// Typical width of a bark plate, in metres. Plates are about three
    /// times longer along the stem. Must be positive.
    pub plate_size: f32,
}

/// A hollow core, as left by rot inside an old log or stump.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HollowOptions {
    /// Whether the piece is hollow. Branches are never hollow.
    pub enabled: bool,
    /// Radius of the hollow as a fraction of the outer radius, from 0.2
    /// through 0.85.
    pub radius: f32,
    /// Whether the hollow opens at the base end. Stumps ignore this.
    pub open_base: bool,
    /// Whether the hollow opens at the tip end (the top of a stump).
    pub open_tip: bool,
    /// How deep the hollow reaches from an open end, from 0.05 through 1,
    /// as a fraction of the stem between the two ends' cuts. At 1 it reaches
    /// as deep as it can while the far end stays closed. When both ends are
    /// open it runs all the way through, whatever this is.
    pub depth: f32,
    /// How uneven the hollow's wall is, from 0 (smooth) through 0.5.
    pub roughness: f32,
}

/// The flared base and surface roots of a stump.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RootOptions {
    /// How much wider the stump is at the ground than higher up, as a
    /// fraction of its radius, from 0 through 2.
    pub flare: f32,
    /// Height of the flare above the ground, as a multiple of the diameter,
    /// from 0.05 through 3.
    pub flare_height: f32,
    /// Number of buttresses: ridges where roots join the trunk, from 0 up
    /// to [`MAX_LOBES`].
    pub lobes: u32,
    /// How strongly the buttresses stand out, from 0 through 1.
    pub lobe_depth: f32,
    /// Number of roots running out over the ground, from 0 up to
    /// [`MAX_ROOTS`].
    pub count: u32,
    /// Root length as a multiple of the diameter, from 0.1 through 6.
    pub length: f32,
    /// Root radius at the trunk as a fraction of the trunk radius, from 0.05
    /// through 0.6.
    pub radius: f32,
    /// How steeply the roots dive into the soil, in degrees below level,
    /// from 0 through 60.
    pub pitch: f32,
    /// How far the trunk reaches below the ground, as a multiple of the
    /// diameter, from 0.05 through 2.
    pub depth: f32,
}

/// Leaves, ferns or shelf fungi growing out of the main stem.
///
/// Each is a small plant modelled from triangles, called a shoot here: a
/// twig with its leaves, a tuft of fronds or a few tiers of a fungus. Its
/// kind is [`texture`](Self::texture), and its colours are vertex colours.
/// On a piece with a great many shoots, each is plainer, and some are left
/// out if they still don't fit in the memory of the graphics card.
///
/// Shoots grow in sprays: small fans of [`cards`](Self::cards) shoots from
/// one point on the main stem's surface. Placement is worked out after the
/// piece has come to rest, so "up" means up in the world. Points below the
/// ground, or below the suggested burial depth, get no spray.
///
/// Shelf fungi always stick out level, mostly from the sides of the wood.
/// For them, [`up`](Self::up), [`flatten`](Self::flatten),
/// [`top`](Self::top) and [`crossed`](Self::crossed) have no effect.
///
/// Decay does not change the leaves. Leaves don't affect how a piece
/// settles, and aren't part of [`crate::Piece::specimen`], so nothing grows
/// on them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LeafOptions {
    /// Number of sprays per metre of the main stem's visible length, from 0
    /// (no leaves, the default) through [`MAX_SPRAYS_PER_METRE`]. Sprays
    /// that find no free spot above ground are left out, so a piece can
    /// get fewer.
    pub per_metre: f32,
    /// What grows, one of [`crate::LEAF_KINDS`] such as `"maple"`.
    pub texture: String,
    /// Shoots in each spray, from 1 through [`MAX_SPRAY_CARDS`].
    pub cards: u32,
    /// Length of a shoot, in metres. Must be positive.
    pub size: f32,
    /// Random size variation as a fraction of [`size`](Self::size), from 0
    /// through 0.9. For example, 0.3 makes shoots from 70% to 130% of the
    /// size.
    pub size_variance: f32,
    /// How far each shoot in a spray fans out from the spray's centre line,
    /// in degrees, from 0 (all upright together) through 90 (spread flat).
    pub spread: f32,
    /// Largest random tilt of a spray's centre line away from straight out
    /// of the surface, in degrees, from 0 through 90.
    pub lean: f32,
    /// How far each spray turns from straight out of the surface toward
    /// pointing straight up, from 0 through 1, as shoots grow toward the
    /// light.
    pub up: f32,
    /// How far each shoot turns toward lying level with its face up, from 0
    /// through 1.
    pub flatten: f32,
    /// Preference for the upper side of the stem, from 0 (anywhere around
    /// it) through 1 (mostly on top). Undersides of a lying log get few
    /// sprays at 1.
    pub top: f32,
    /// Share of sprays gathered near the two ends of the main stem, from 0
    /// through 1. For a stump, that is near the top and near the flared
    /// base.
    pub ends: f32,
    /// Adds a second shoot in the place of each, turned at right angles to
    /// it, so sprays look fuller, at twice the triangles.
    pub crossed: bool,
    /// Colour multiplied with the leaves, as `"#rrggbb"`; `"#ffffff"` keeps
    /// their own colours.
    pub tint: String,
}

/// Colours and surface appearance.
///
/// Colours are written as `"#rrggbb"` hex strings (the `#` is optional) in
/// the usual sRGB colour space, as in image editors. They end up in the mesh
/// as per-vertex colours, which renderers multiply with any texture.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MaterialOptions {
    /// Bark colour of freshly fallen wood.
    pub bark: String,
    /// Bark colour after weathering. Bark blends toward it with decay.
    pub bark_weathered: String,
    /// Colour of the outer wood under the bark, where bark has peeled off
    /// and in the outer rings of a cut end.
    pub sapwood: String,
    /// Colour of the core of a cut end.
    pub heartwood: String,
    /// Colour of rotten wood. Everything blends toward it with decay, and
    /// the inside of a hollow uses it.
    pub rot: String,
    /// Name of the bark texture set a renderer should use, one of
    /// [`crate::BARK_TEXTURE_SETS`] such as `"lichen_flecked_grey_bark"`, or `None`
    /// for vertex colours only.
    pub bark_texture: Option<String>,
    /// Width of bark, in metres, that one repeat of the bark texture
    /// covers on the main stem. Must be positive. The texture wraps a whole
    /// number of times around each stem, so the actual width is rounded to
    /// fit, and thinner side stems get proportionally finer bark.
    pub bark_texture_size: f32,
    /// Name of the end-grain texture set a renderer should draw on sawn
    /// ends, one of [`crate::END_TEXTURE_SETS`] such as `"checked_end_grain"`, or
    /// `None` for drawn growth rings only. The photo is stretched to fit
    /// each sawn end; broken and axe-cut ends don't use it.
    pub end_texture: Option<String>,
    /// Surface roughness for lighting, from 0 (glossy) through 1 (matte).
    pub roughness: f32,
}

/// How a piece comes to rest on the ground.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SettleOptions {
    /// Turns the piece onto a stable resting position, as if dropped on flat
    /// ground, so it lies on its stubs, branches or bumps. When false, the
    /// piece keeps its generated position and is only lifted to the ground.
    /// Stumps never settle.
    pub settle: bool,
    /// How far the piece sags between its supports, from 0 (stiff) through
    /// 1 (lies fully on the ground). `None` takes it from decay: stiff until
    /// class 1, fully sagged by class 4. Stumps ignore it.
    pub sag: Option<f32>,
    /// Burial as a fraction of the base diameter, from 0 through 0.5.
    /// An explicit fraction applies to every piece regardless of taper or decay.
    /// With `None`, logs and branches sink by at least 0.05, rising with decay
    /// to 0.3 at class 5. Stumps stay at their built depth.
    /// Lower the resting piece by [`crate::RestingPose::burial`] metres.
    pub burial: Option<f32>,
}

impl Default for DeadwoodOptions {
    fn default() -> Self {
        Self {
            default_seed: 1,
            kind: PieceKind::Log,
            decay: 1.0,
            length: 3.0,
            diameter: 0.35,
            taper: 0.75,
            shape: ShapeOptions::default(),
            ends: EndsOptions::default(),
            stubs: StubOptions::default(),
            branching: BranchingOptions::default(),
            bark: BarkOptions::default(),
            hollow: HollowOptions::default(),
            roots: RootOptions::default(),
            leaves: LeafOptions::default(),
            material: MaterialOptions::default(),
            settle: SettleOptions::default(),
            game_level: DeadwoodDetail::default(),
        }
    }
}

impl Default for ShapeOptions {
    fn default() -> Self {
        Self {
            bend: 0.04,
            wobble: 0.15,
            lumps: 0.06,
            lump_scale: 3.0,
            ovality: None,
            lean: 4.0,
        }
    }
}

impl Default for EndsOptions {
    fn default() -> Self {
        Self {
            base: EndKind::Saw { tilt: 6.0 },
            tip: EndKind::Snapped {
                jaggedness: 0.35,
                splinters: 6,
                one_sided: 0.4,
            },
        }
    }
}

impl Default for StubOptions {
    fn default() -> Self {
        Self {
            per_metre: 1.5,
            length: 0.35,
            radius: 0.25,
            angle: 55.0,
            keep: None,
        }
    }
}

impl Default for BranchingOptions {
    fn default() -> Self {
        Self {
            levels: 1,
            children: 4,
            length: 0.4,
            radius: 0.5,
            angle: 40.0,
            twigs: 4,
            twig_length: 0.15,
            keep: None,
            twig_keep: None,
        }
    }
}

impl Default for BarkOptions {
    fn default() -> Self {
        Self {
            thickness: 0.08,
            stripped: None,
            patch_size: 0.25,
            cracks: 0.4,
            plate_size: 0.05,
        }
    }
}

impl Default for HollowOptions {
    fn default() -> Self {
        Self {
            enabled: false,
            radius: 0.6,
            open_base: true,
            open_tip: false,
            depth: 0.5,
            roughness: 0.2,
        }
    }
}

impl Default for RootOptions {
    fn default() -> Self {
        Self {
            flare: 0.5,
            flare_height: 0.6,
            lobes: 5,
            lobe_depth: 0.5,
            count: 4,
            length: 1.5,
            radius: 0.25,
            pitch: 18.0,
            depth: 0.4,
        }
    }
}

impl Default for LeafOptions {
    fn default() -> Self {
        Self {
            per_metre: 0.0,
            texture: "maple".into(),
            cards: 5,
            size: 0.25,
            size_variance: 0.3,
            spread: 50.0,
            lean: 20.0,
            up: 0.6,
            flatten: 0.0,
            top: 0.7,
            ends: 0.3,
            crossed: false,
            tint: "#ffffff".into(),
        }
    }
}

impl Default for MaterialOptions {
    fn default() -> Self {
        Self {
            bark: "#5a4a3c".into(),
            bark_weathered: "#7d776e".into(),
            sapwood: "#bfae94".into(),
            heartwood: "#9c7350".into(),
            rot: "#5b3a24".into(),
            bark_texture: Some("lichen_flecked_grey_bark".into()),
            bark_texture_size: 0.5,
            end_texture: Some("checked_end_grain".into()),
            roughness: 0.85,
        }
    }
}

impl Default for SettleOptions {
    fn default() -> Self {
        Self {
            settle: true,
            sag: None,
            burial: None,
        }
    }
}

/// A setting that is out of its allowed range.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum OptionsError {
    /// A compute device or GPU buffer was unavailable.
    Gpu(String),
    /// A whole-number setting is outside `min..=max`.
    IntOutOfRange {
        /// The setting's name, such as `"roots.count"` or
        /// `"ends.tip.splinters"`.
        field: &'static str,
        /// The value given.
        value: u32,
        /// Smallest allowed value.
        min: u32,
        /// Largest allowed value.
        max: u32,
    },
    /// A decimal setting is not a finite number, or breaks a rule such as
    /// "positive".
    FloatOutOfRange {
        /// The setting's name.
        field: &'static str,
        /// The value given.
        value: f32,
        /// What the value must be, such as `"positive"`.
        requirement: &'static str,
    },
    /// A decimal setting is outside `min..=max`, or not a finite number.
    FloatNotInRange {
        /// The setting's name, such as `"decay"` or `"ends.base.tilt"`.
        field: &'static str,
        /// The value given.
        value: f32,
        /// Smallest allowed value.
        min: f32,
        /// Largest allowed value.
        max: f32,
    },
    /// A colour is not a `"#rrggbb"` hex string.
    Colour {
        /// The setting's name.
        field: &'static str,
        /// The text given.
        value: String,
    },
    /// [`MaterialOptions::bark_texture`] names a set that isn't in
    /// [`crate::BARK_TEXTURE_SETS`].
    BarkTexture {
        /// The name given.
        value: String,
    },
    /// [`MaterialOptions::end_texture`] names a set that isn't in
    /// [`crate::END_TEXTURE_SETS`].
    EndTexture {
        /// The name given.
        value: String,
    },
    /// [`LeafOptions::texture`] names a kind that isn't in
    /// [`crate::LEAF_KINDS`].
    LeafTexture {
        /// The name given.
        value: String,
    },
}

impl fmt::Display for OptionsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            OptionsError::Gpu(message) => write!(f, "deadwood GPU generation failed: {message}"),
            OptionsError::IntOutOfRange {
                field,
                value,
                min,
                max,
            } => write!(
                f,
                "{field} is {value}, but must be from {min} through {max}"
            ),
            OptionsError::FloatOutOfRange {
                field,
                value,
                requirement,
            } => write!(
                f,
                "{field} is {value}, but must be finite and {requirement}"
            ),
            OptionsError::FloatNotInRange {
                field,
                value,
                min,
                max,
            } => write!(
                f,
                "{field} is {value}, but must be from {min} through {max}"
            ),
            OptionsError::Colour { field, value } => write!(
                f,
                "{field} is {value:?}, but must be a colour such as \"#a0522d\""
            ),
            OptionsError::BarkTexture { value } => write!(
                f,
                "material.bark_texture is {value:?}, but must be one of the names in \
                 BARK_TEXTURE_SETS"
            ),
            OptionsError::EndTexture { value } => write!(
                f,
                "material.end_texture is {value:?}, but must be one of the names in \
                 END_TEXTURE_SETS"
            ),
            OptionsError::LeafTexture { value } => write!(
                f,
                "leaves.texture is {value:?}, but must be one of the names in \
                 LEAF_KINDS"
            ),
        }
    }
}

impl std::error::Error for OptionsError {}

impl DeadwoodOptions {
    /// The names of the procedural textures a renderer paints for this
    /// piece: the bark and end-grain sets [`MaterialOptions::bark_texture`]
    /// and [`MaterialOptions::end_texture`] name, when set. Leaves are drawn
    /// in plain colours, so they have none. Pass them to the texture fingerprint of
    /// anything that keeps the piece's painted pixels, such as an impostor.
    #[must_use]
    pub fn texture_names(&self) -> Vec<&str> {
        [&self.material.bark_texture, &self.material.end_texture]
            .into_iter()
            .flatten()
            .map(String::as_str)
            .collect()
    }

    /// Checks every setting, including [`game_level`](Self::game_level), and reports
    /// the first problem found.
    ///
    /// # Errors
    ///
    /// Returns an [`OptionsError`] naming the first invalid setting. Ends
    /// too long for the stem are not an error; see [`EndsOptions`].
    pub fn validate(&self) -> Result<(), OptionsError> {
        within("decay", self.decay, 0.0, MAX_DECAY)?;
        positive("length", self.length)?;
        positive("diameter", self.diameter)?;
        within("taper", self.taper, 0.05, 1.0)?;

        let s = &self.shape;
        within("shape.bend", s.bend, 0.0, 0.5)?;
        within("shape.wobble", s.wobble, 0.0, 1.0)?;
        within("shape.lumps", s.lumps, 0.0, 0.4)?;
        positive("shape.lump_scale", s.lump_scale)?;
        optional_within("shape.ovality", s.ovality, 0.0, 0.6)?;
        within("shape.lean", s.lean, 0.0, 45.0)?;

        self.ends.base.validate(&BASE_FIELDS)?;
        self.ends.tip.validate(&TIP_FIELDS)?;

        let st = &self.stubs;
        within("stubs.per_metre", st.per_metre, 0.0, MAX_STUBS_PER_METRE)?;
        within("stubs.length", st.length, 0.05, 3.0)?;
        within("stubs.radius", st.radius, 0.05, 0.8)?;
        within("stubs.angle", st.angle, 10.0, 90.0)?;
        optional_within("stubs.keep", st.keep, 0.0, 1.0)?;

        let b = &self.branching;
        int_range("branching.levels", b.levels, 0, MAX_LEVELS)?;
        int_range("branching.children", b.children, 0, MAX_CHILDREN)?;
        within("branching.length", b.length, 0.05, 1.0)?;
        within("branching.radius", b.radius, 0.1, 0.9)?;
        within("branching.angle", b.angle, 5.0, 90.0)?;
        int_range("branching.twigs", b.twigs, 0, MAX_CHILDREN)?;
        within("branching.twig_length", b.twig_length, 0.02, 0.6)?;
        optional_within("branching.keep", b.keep, 0.0, 1.0)?;
        optional_within("branching.twig_keep", b.twig_keep, 0.0, 1.0)?;

        let k = &self.bark;
        within("bark.thickness", k.thickness, 0.01, 0.3)?;
        optional_within("bark.stripped", k.stripped, 0.0, 1.0)?;
        positive("bark.patch_size", k.patch_size)?;
        within("bark.cracks", k.cracks, 0.0, 1.0)?;
        positive("bark.plate_size", k.plate_size)?;

        let h = &self.hollow;
        within("hollow.radius", h.radius, 0.2, 0.85)?;
        within("hollow.depth", h.depth, 0.05, 1.0)?;
        within("hollow.roughness", h.roughness, 0.0, 0.5)?;

        let r = &self.roots;
        within("roots.flare", r.flare, 0.0, 2.0)?;
        within("roots.flare_height", r.flare_height, 0.05, 3.0)?;
        int_range("roots.lobes", r.lobes, 0, MAX_LOBES)?;
        within("roots.lobe_depth", r.lobe_depth, 0.0, 1.0)?;
        int_range("roots.count", r.count, 0, MAX_ROOTS)?;
        within("roots.length", r.length, 0.1, 6.0)?;
        within("roots.radius", r.radius, 0.05, 0.6)?;
        within("roots.pitch", r.pitch, 0.0, 60.0)?;
        within("roots.depth", r.depth, 0.05, 2.0)?;

        let l = &self.leaves;
        within("leaves.per_metre", l.per_metre, 0.0, MAX_SPRAYS_PER_METRE)?;
        if !LEAF_KINDS.contains(&l.texture.as_str()) {
            return Err(OptionsError::LeafTexture {
                value: l.texture.clone(),
            });
        }
        int_range("leaves.cards", l.cards, 1, MAX_SPRAY_CARDS)?;
        positive("leaves.size", l.size)?;
        within("leaves.size_variance", l.size_variance, 0.0, 0.9)?;
        within("leaves.spread", l.spread, 0.0, 90.0)?;
        within("leaves.lean", l.lean, 0.0, 90.0)?;
        within("leaves.up", l.up, 0.0, 1.0)?;
        within("leaves.flatten", l.flatten, 0.0, 1.0)?;
        within("leaves.top", l.top, 0.0, 1.0)?;
        within("leaves.ends", l.ends, 0.0, 1.0)?;
        if parse_hex(&l.tint).is_none() {
            return Err(OptionsError::Colour {
                field: "leaves.tint",
                value: l.tint.clone(),
            });
        }

        let m = &self.material;
        for (field, value) in [
            ("material.bark", &m.bark),
            ("material.bark_weathered", &m.bark_weathered),
            ("material.sapwood", &m.sapwood),
            ("material.heartwood", &m.heartwood),
            ("material.rot", &m.rot),
        ] {
            if parse_hex(value).is_none() {
                return Err(OptionsError::Colour {
                    field,
                    value: value.clone(),
                });
            }
        }
        if let Some(set) = &m.bark_texture
            && !BARK_TEXTURE_SETS.contains(&set.as_str())
        {
            return Err(OptionsError::BarkTexture { value: set.clone() });
        }
        if let Some(set) = &m.end_texture
            && !END_TEXTURE_SETS.contains(&set.as_str())
        {
            return Err(OptionsError::EndTexture { value: set.clone() });
        }
        positive("material.bark_texture_size", m.bark_texture_size)?;
        within("material.roughness", m.roughness, 0.0, 1.0)?;

        let se = &self.settle;
        optional_within("settle.sag", se.sag, 0.0, 1.0)?;
        optional_within("settle.burial", se.burial, 0.0, 0.5)?;

        self.game_level.validate()
    }

    /// Radius at the base of the main stem, in metres.
    pub fn base_radius(&self) -> f32 {
        self.diameter * 0.5
    }

    /// Radius at the tip of the main stem, in metres.
    pub fn tip_radius(&self) -> f32 {
        self.diameter * 0.5 * self.taper
    }
}

/// The setting names one end's values are reported under in errors.
struct EndFields {
    tilt: &'static str,
    step: &'static str,
    angle: &'static str,
    jaggedness: &'static str,
    splinters: &'static str,
    one_sided: &'static str,
}

/// Setting names for [`EndsOptions::base`].
const BASE_FIELDS: EndFields = EndFields {
    tilt: "ends.base.tilt",
    step: "ends.base.step",
    angle: "ends.base.angle",
    jaggedness: "ends.base.jaggedness",
    splinters: "ends.base.splinters",
    one_sided: "ends.base.one_sided",
};

/// Setting names for [`EndsOptions::tip`].
const TIP_FIELDS: EndFields = EndFields {
    tilt: "ends.tip.tilt",
    step: "ends.tip.step",
    angle: "ends.tip.angle",
    jaggedness: "ends.tip.jaggedness",
    splinters: "ends.tip.splinters",
    one_sided: "ends.tip.one_sided",
};

impl EndKind {
    /// Checks this end's settings, reporting a bad value under its name in
    /// `names`.
    fn validate(&self, names: &EndFields) -> Result<(), OptionsError> {
        match *self {
            EndKind::Saw { tilt } => within(names.tilt, tilt, 0.0, 45.0),
            EndKind::Chainsaw { tilt, step } => {
                within(names.tilt, tilt, 0.0, 30.0)?;
                within(names.step, step, 0.0, 0.3)
            }
            EndKind::Axe { angle } => within(names.angle, angle, 30.0, 150.0),
            EndKind::Snapped {
                jaggedness,
                splinters,
                one_sided,
            } => {
                within(names.jaggedness, jaggedness, 0.0, 1.0)?;
                int_range(names.splinters, splinters, 0, MAX_SPLINTERS)?;
                within(names.one_sided, one_sided, 0.0, 1.0)
            }
            EndKind::Taper {} => Ok(()),
        }
    }

    /// Returns the furthest this end's surface can lie from the end's
    /// reference cross-section (a flat slice across the stem where the end
    /// is placed), measured along the stem in metres, for a stem of the
    /// given `radius`.
    ///
    /// Depending on its kind, an end can stick out past that slice or dip
    /// in behind it, so the end can take up twice this much of the stem's
    /// length; see [`span`](Self::span).
    pub fn reach(&self, radius: f32) -> f32 {
        let diameter = 2.0 * radius;
        match *self {
            EndKind::Saw { tilt } => tilt.to_radians().tan() * radius,
            EndKind::Chainsaw { tilt, step } => {
                tilt.to_radians().tan() * radius + 0.5 * step * diameter
            }
            EndKind::Axe { angle } => 0.5 * radius / (0.5 * angle.to_radians()).tan() * 1.1,
            EndKind::Snapped {
                jaggedness,
                one_sided,
                ..
            } => jaggedness * diameter * (SNAP_BASE + SNAP_SPIKE + one_sided),
            EndKind::Taper {} => radius,
        }
    }

    /// Returns how much of the stem's length, in metres, this end can take
    /// up for a stem of the given `radius`. This is twice its
    /// [`reach`](Self::reach).
    pub fn span(&self, radius: f32) -> f32 {
        2.0 * self.reach(radius)
    }
}

/// File default for [`EndKind::Chainsaw`]'s `step`.
fn default_step() -> f32 {
    0.1
}

/// File default for [`EndKind::Axe`]'s `angle`.
fn default_axe_angle() -> f32 {
    60.0
}

/// File default for [`EndKind::Snapped`]'s `jaggedness`.
fn default_jaggedness() -> f32 {
    0.35
}

/// File default for [`EndKind::Snapped`]'s `splinters`.
fn default_splinters() -> u32 {
    6
}

/// File default for [`EndKind::Snapped`]'s `one_sided`.
fn default_one_sided() -> f32 {
    0.4
}

/// Largest height of a snapped break's rough surface, before splinters and
/// slant, as a multiple of its jaggedness times the diameter.
pub(crate) const SNAP_BASE: f32 = 0.5;
/// Largest splinter height, as a multiple of a break's jaggedness times the
/// diameter.
pub(crate) const SNAP_SPIKE: f32 = 1.5;

/// Checks that whole number `value` of setting `field` is in `min..=max`.
pub(crate) fn int_range(
    field: &'static str,
    value: u32,
    min: u32,
    max: u32,
) -> Result<(), OptionsError> {
    if (min..=max).contains(&value) {
        Ok(())
    } else {
        Err(OptionsError::IntOutOfRange {
            field,
            value,
            min,
            max,
        })
    }
}

/// Checks that `value` is finite and above zero.
pub(crate) fn positive(field: &'static str, value: f32) -> Result<(), OptionsError> {
    if value.is_finite() && value > 0.0 {
        Ok(())
    } else {
        Err(OptionsError::FloatOutOfRange {
            field,
            value,
            requirement: "positive",
        })
    }
}

/// Checks that `value` is finite and zero or more.
pub(crate) fn non_negative(field: &'static str, value: f32) -> Result<(), OptionsError> {
    if value.is_finite() && value >= 0.0 {
        Ok(())
    } else {
        Err(OptionsError::FloatOutOfRange {
            field,
            value,
            requirement: "zero or more",
        })
    }
}

/// Checks that `value` is finite and in `min..=max`.
pub(crate) fn within(
    field: &'static str,
    value: f32,
    min: f32,
    max: f32,
) -> Result<(), OptionsError> {
    if value.is_finite() && (min..=max).contains(&value) {
        Ok(())
    } else {
        Err(OptionsError::FloatNotInRange {
            field,
            value,
            min,
            max,
        })
    }
}

/// Checks an optional override with [`within`]; `None` is always valid.
fn optional_within(
    field: &'static str,
    value: Option<f32>,
    min: f32,
    max: f32,
) -> Result<(), OptionsError> {
    value.map_or(Ok(()), |v| within(field, v, min, max))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DeadwoodRecipe;

    #[test]
    fn defaults_are_valid() {
        DeadwoodOptions::default().validate().unwrap();
    }

    #[test]
    fn texture_names_list_bark_and_end_grain_but_not_leaves() {
        let mut leafy = DeadwoodOptions::default();
        leafy.leaves.per_metre = 4.0;
        assert_eq!(
            leafy.texture_names(),
            ["lichen_flecked_grey_bark", "checked_end_grain"]
        );
        assert_eq!(
            crate::test_library::recipe("felled_stump")
                .deadwood
                .texture_names(),
            ["lichen_flecked_grey_bark", "split_heartwood"]
        );
        assert_eq!(
            crate::test_library::recipe("birch_log")
                .deadwood
                .texture_names(),
            ["checked_end_grain"]
        );
    }

    /// Reads the options of a `.deadwood.yml` file with no base.
    fn read(text: &str) -> Result<DeadwoodOptions, procgena_core::recipe::RecipeFileError> {
        crate::test_library::library()
            .read::<DeadwoodRecipe>("test", text)
            .map(|recipe| recipe.deadwood)
    }

    #[test]
    fn a_partial_file_keeps_nested_defaults() {
        let o = read("deadwood:\n  bark:\n    cracks: 0.8\n  decay: 3\n").unwrap();
        assert_eq!(o.bark.cracks, 0.8);
        assert_eq!(o.decay, 3.0);
        assert_eq!(o.bark.thickness, BarkOptions::default().thickness);
        let recipe = DeadwoodRecipe {
            deadwood: o.clone(),
            ..(*crate::test_library::recipe("fresh_cut_log")).clone()
        };
        assert_eq!(read(&recipe.to_yaml(None)).unwrap(), o);
    }

    #[test]
    fn a_file_can_switch_end_kind() {
        let o = read("deadwood:\n  ends:\n    tip: { kind: saw }\n").unwrap();
        assert_eq!(o.ends.tip, EndKind::Saw { tilt: 0.0 });
        let o = read("deadwood:\n  ends:\n    tip: { kind: snapped, splinters: 2 }\n").unwrap();
        assert_eq!(
            o.ends.tip,
            EndKind::Snapped {
                jaggedness: 0.35,
                splinters: 2,
                one_sided: 0.4
            }
        );
        o.validate().unwrap();
        // The same kind as the base's end keeps the base end's values.
        let o = read("deadwood:\n  ends:\n    base: { kind: saw }\n").unwrap();
        assert_eq!(o.ends.base, EndKind::Saw { tilt: 6.0 });
        // A taper has no settings, and is written as its kind alone.
        let o = read("deadwood:\n  ends:\n    tip: { kind: taper }\n").unwrap();
        assert_eq!(o.ends.tip, EndKind::Taper {});
        let text = serde_json::to_string(&o.ends.tip).unwrap();
        assert_eq!(text, r#"{"kind":"taper"}"#);
    }

    #[test]
    fn a_file_can_switch_piece_and_keep_the_rest_of_its_base() {
        let base = crate::test_library::recipe("fresh_cut_log");
        let o = read("base: fresh_cut_log\ndeadwood:\n  piece: stump\n").unwrap();
        assert_eq!(o.kind, PieceKind::Stump);
        assert_eq!(o.decay, base.deadwood.decay);
        assert_eq!(o.ends, base.deadwood.ends);
    }

    #[test]
    fn a_file_changes_its_base_and_optional_settings() {
        let o =
            read("base: fresh_cut_log\ndeadwood:\n  material:\n    bark: \"#102030\"\n").unwrap();
        assert_eq!(o.material.bark, "#102030");
        assert_eq!(o.decay, 0.5);
        let o = read("deadwood:\n  shape:\n    ovality: 0.3\n").unwrap();
        assert_eq!(o.shape.ovality, Some(0.3));
    }

    #[test]
    fn a_file_rejects_unknown_names() {
        for text in [
            "deadwood:\n  seed: 7\n",
            "deadwood:\n  bark:\n    note: 1\n",
            "deadwood:\n  ends:\n    tip: { kind: saw, bogus: 1 }\n",
            "deadwood:\n  ends:\n    tip: { kind: taper, bogus: 1 }\n",
            "deadwood:\n  game_level:\n    bogus: 1\n",
            "deadwood:\n  detail:\n    sides: 8\n",
            "labels: [a]\n",
        ] {
            assert!(read(text).is_err(), "accepted {text}");
        }
    }

    #[test]
    fn a_file_rejects_bad_values() {
        for text in [
            "deadwood:\n  default_seed: twelve\n",
            "deadwood:\n  default_seed: -1\n",
            "deadwood:\n  ends:\n    tip: { kind: sawn }\n",
            "deadwood:\n  bark: 3\n",
            "[1, 2]\n",
            "deadwood: {default_seed: 1\n",
            "deadwood:\n  decay: 9.0\n",
            "deadwood:\n  material:\n    rot: brown\n",
        ] {
            assert!(read(text).is_err(), "accepted {text}");
        }
    }

    #[test]
    fn rejects_out_of_range() {
        let mut o = DeadwoodOptions {
            decay: 6.0,
            ..Default::default()
        };
        assert!(matches!(
            o.validate(),
            Err(OptionsError::FloatNotInRange { field: "decay", .. })
        ));
        o.decay = 1.0;
        o.material.rot = "brown".into();
        assert!(matches!(o.validate(), Err(OptionsError::Colour { .. })));
    }

    #[test]
    fn end_errors_name_the_bad_value() {
        let mut o = DeadwoodOptions::default();
        o.ends.tip = EndKind::Snapped {
            jaggedness: 0.2,
            splinters: MAX_SPLINTERS + 1,
            one_sided: 0.2,
        };
        assert!(matches!(
            o.validate(),
            Err(OptionsError::IntOutOfRange {
                field: "ends.tip.splinters",
                ..
            })
        ));
        o.ends.tip = EndKind::Taper {};
        o.ends.base = EndKind::Saw { tilt: 50.0 };
        assert!(matches!(
            o.validate(),
            Err(OptionsError::FloatNotInRange {
                field: "ends.base.tilt",
                ..
            })
        ));
    }

    #[test]
    fn bark_texture_must_be_a_known_set() {
        let mut o = DeadwoodOptions::default();
        o.material.bark_texture = Some("no_such_bark".into());
        assert!(matches!(
            o.validate(),
            Err(OptionsError::BarkTexture { value }) if value == "no_such_bark"
        ));
        o.material.bark_texture = None;
        o.validate().unwrap();
        o.material.bark_texture_size = 0.0;
        assert!(o.validate().is_err());
    }

    #[test]
    fn end_texture_must_be_a_known_set() {
        let mut o = DeadwoodOptions::default();
        o.material.end_texture = Some("no_such_end".into());
        assert!(matches!(
            o.validate(),
            Err(OptionsError::EndTexture { value }) if value == "no_such_end"
        ));
        o.material.end_texture = None;
        o.validate().unwrap();
    }

    #[test]
    fn accepts_ends_longer_than_the_stem() {
        // The piece shrinks them to fit when built; see the build tests.
        let o = DeadwoodOptions {
            length: 0.3,
            ends: EndsOptions {
                base: EndKind::Axe { angle: 30.0 },
                tip: EndKind::Snapped {
                    jaggedness: 1.0,
                    splinters: 4,
                    one_sided: 1.0,
                },
            },
            ..Default::default()
        };
        o.validate().unwrap();
    }
}
