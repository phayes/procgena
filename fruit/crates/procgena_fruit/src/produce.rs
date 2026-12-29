//! Single pieces of fruit and vegetables that lie on a table: an apple, a
//! hand of bananas, half an avocado or a slice of watermelon.
//!
//! Unlike the clusters of [`FruitOptions`](crate::FruitOptions), a piece has
//! no host. It rests on the ground plane, the way it would settle there.
//!
//! The forms, their settings and the recipes follow ProcThreeTree 2.31.0;
//! see [`PRODUCE_NOTICE`].

use std::borrow::Cow;

use procgena_core::chain::LowerDetail;
use procgena_core::{ContentHash, ContentHasher, GeneratorKind, OptionsHash, PoolId, SpecimenId};
use serde::{Deserialize, Serialize};

use crate::OptionsError;

/// The generator kind of every piece of produce: the first half of its
/// [`PoolId`].
///
/// Its key, `"produce.generator.kind"`, is frozen: changing it would give
/// every piece a new pool and a new shape inside a World.
pub const PRODUCE_KIND: GeneratorKind = GeneratorKind::from_key("produce.generator.kind");

/// The text of `produce.meta.yml`: each produce setting's label,
/// description, range and conditions, for tools that edit produce recipes.
/// Read it with [`KindMeta::parse`](procgena_core::meta::KindMeta::parse).
pub const PRODUCE_META: &str = include_str!("produce.meta.yml");

/// The credits and licence of the work the produce generator derives from.
/// Include it with anything you distribute that contains the generator, its
/// recipes or meshes made with it.
pub const PRODUCE_NOTICE: &str = concat!(
    include_str!("../../../NOTICE-TreeGen.md"),
    "\n",
    include_str!("../../../LICENSE-TreeGen"),
);

/// Settings for one piece of fruit or a vegetable.
///
/// Lengths are in metres. Colours are sRGB values written as `0xRRGGBB`.
/// Not every form uses every setting: an orange has no stalk, and a bunch
/// of grapes can't be cut. Settings that a form doesn't use must still be in
/// range, and have no effect; [`ProduceForm`] says which ones it uses.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ProduceOptions {
    /// Decides the outline, the lean, the stalk and every mark on the skin
    /// of a piece that is built on its own. Give each piece in a crate a
    /// different one.
    pub default_seed: u32,
    /// Which fruit or vegetable it is.
    pub form: ProduceForm,
    /// Height of the whole piece as it rests, in metres, from 0.005 to 2,
    /// before the settings of [`shape`](Self::shape) stretch it. A cut piece
    /// keeps the scale of the whole one, so it is usually lower.
    pub height: f32,
    /// How ripe the piece is.
    pub condition: ProduceCondition,
    /// Main colour of the skin.
    pub color: u32,
    /// Second colour of the skin: the blush of an apple, the stripes of a
    /// watermelon, or the stalk and calyx of a pepper.
    pub accent: u32,
    /// Roughness of the skin, from 0.18 (glossy) to 1 (matte).
    pub roughness: f32,
    /// How uneven the colouring is and how irregularly the piece has grown,
    /// from 0 to 1.
    pub variation: f32,
    /// Proportions of the piece.
    pub shape: ProduceShape,
    /// Decay, from 0 (fresh) to 1 (spoilt): spots spread, the skin wrinkles
    /// and dulls, and cut flesh turns brown. It adds to
    /// [`condition`](Self::condition).
    pub ageing: f32,
    /// Soil on the skin, from 0 (clean) through dust to 1 (crusts of earth
    /// in the hollows).
    pub dirt: f32,
    /// How the piece is cut open.
    pub cut: ProduceCut,
    /// Width and height of the painted maps in pixels: 256, 512, 1024 or
    /// 2048. 512 is enough for pieces that stay small on screen.
    ///
    /// Like [`game_level`](Self::game_level), it is not part of the piece's
    /// name ([`pool_id`](Self::pool_id)).
    pub texture_size: u32,
    /// The detail the piece is drawn at up close. A coarser mesh, derived
    /// from it, is drawn when the piece is small on screen.
    ///
    /// It is not part of the piece's name ([`pool_id`](Self::pool_id)):
    /// changing it changes how finely each piece is built, not its shape.
    pub game_level: ProduceDetail,
}

/// Proportions of a piece. The defaults leave it as it grew.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ProduceShape {
    /// Stretch from the foot to the stalk, from 0.5 to 1.8. The thickness
    /// and the stalk keep their size.
    pub length: f32,
    /// Stretch across, from 0.5 to 1.7. The length keeps its size.
    pub girth: f32,
    /// Moves the weight towards the foot (-1) or towards the stalk (1).
    pub taper: f32,
    /// Narrows (-1) or widens (1) the end at the stalk, such as the head of
    /// a carrot.
    pub shoulder: f32,
    /// Curves the piece along its length, one way (-1) or the other (1).
    pub bend: f32,
    /// Unevenness, from 0 (perfectly even) through 1 (as it grew) to 3
    /// (knobbly).
    pub bumps: f32,
    /// Length of the stalk, from 0 (no stalk) through 1 (as it grew) to 2.5.
    pub stem: f32,
    /// Amount of fine roots, or of a coconut's fibres, from 0 (none) through
    /// 1 (as it grew) to 3.
    pub hairs: f32,
    /// Length of the thin end of a root, from 0 (none) through 1 (as it
    /// grew) to 2.5.
    pub tail: f32,
}

/// How a piece is cut open.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ProduceCut {
    /// Which part the knife leaves.
    pub kind: CutKind,
    /// Where the knife goes for [`CutKind::Across`] and [`CutKind::Slice`],
    /// as a share of the way from the foot to the stalk, from 0.2 to 0.8.
    pub at: f32,
    /// Width of a [`CutKind::Wedge`] as a share of a full turn, or thickness
    /// of a [`CutKind::Slice`] as a share of the length, from 0.05 to 0.5.
    pub size: f32,
}

/// Which part of a piece is left after cutting it. What is left is still
/// one closed solid, with its flesh painted on the cut faces.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CutKind {
    /// All of it: no cut.
    #[default]
    Whole,
    /// One of two halves, cut from end to end.
    Half,
    /// One of two parts, cut across.
    Across,
    /// A wedge, cut twice from end to end.
    Wedge,
    /// A slice, cut twice across.
    Slice,
}

/// How ripe a piece is.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProduceCondition {
    /// Ripe.
    #[default]
    Natural,
    /// Unripe: paler or greener.
    Young,
    /// Old: darker and wrinkled, with bruises and spots.
    Aged,
}

/// How finely a piece is built. Every level keeps the outline, the pose and
/// the size of [`Full`](Self::Full).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProduceDetail {
    /// For close-ups: about twice the triangles of `Full`, and more loose
    /// fibres and leaves.
    Closeup,
    /// 3,000 to 23,000 triangles.
    #[default]
    Full,
    /// About a sixth of `Full`.
    Game,
    /// About a fifteenth of `Full`: 230 to 2,700 triangles.
    Mobile,
}

impl LowerDetail for ProduceDetail {
    fn lower(&self) -> Self {
        match self {
            Self::Closeup | Self::Full => Self::Game,
            Self::Game | Self::Mobile => Self::Mobile,
        }
    }
}

/// The fruit and vegetables a piece can be.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProduceForm {
    /// A round fruit with a stalk in a hollow and a blush.
    #[default]
    Apple,
    /// Broad at the foot, with a long neck.
    Pear,
    /// Round and downy, with a seam down one side.
    Peach,
    /// Round citrus fruit.
    Orange,
    /// Citrus fruit with a point at each end.
    Lemon,
    /// Small citrus fruit with short points.
    Lime,
    /// Five or six bananas on one crown.
    BananaHand,
    /// One banana.
    BananaFinger,
    /// A pineapple with its crown of leaves.
    Pineapple,
    /// Lopsided stone fruit.
    Mango,
    /// Pebbled dark skin over soft flesh and a large stone.
    Avocado,
    /// A husked nut with loose fibres and three pores.
    Coconut,
    /// Leathery fruit with a crown of dry sepals.
    Pomegranate,
    /// Seeds in pits, and a ruff of green sepals.
    Strawberry,
    /// A large striped fruit on its side.
    Watermelon,
    /// Ribbed, with a crooked angular stalk.
    Pumpkin,
    /// A squash with a long neck.
    Butternut,
    /// Glossy, with a star of green sepals.
    Tomato,
    /// Long and glossy, with a thick calyx.
    Aubergine,
    /// A hollow bell pepper with four lobes.
    Pepper,
    /// Long and green, with blunt warts.
    Cucumber,
    /// Like a cucumber, with an angular stalk.
    Courgette,
    /// An ear of maize with its husk stripped back.
    Maize,
    /// An uneven tuber with eyes.
    Potato,
    /// A tapering root with grooves and fine side roots.
    Carrot,
    /// A round root with cut leaf stalks.
    Beetroot,
    /// A bulb in dry scales, with a tuft of roots.
    Onion,
    /// A ribbed bulb in papery skin.
    Garlic,
    /// A head of wrapped leaves.
    Cabbage,
    /// Clusters of flower buds on branching stalks.
    Broccoli,
    /// Brown and downy, with green flesh.
    Kiwi,
    /// Pink, with green-tipped scales.
    DragonFruit,
    /// Small, with a bumpy red shell.
    Lychee,
    /// Pear-shaped and ribbed.
    Fig,
    /// A bunch of berries on a forked stalk.
    Grapes,
    /// A thin curved pepper.
    Chilli,
    /// A long pod, swollen by its seeds.
    BeanPod,
    /// A white shaft with flat green leaves.
    Leek,
    /// A button mushroom with a rounded cap.
    Mushroom,
}

impl ProduceForm {
    /// Every form, in the order of [`number`](Self::number).
    pub const ALL: [Self; 39] = [
        Self::Apple,
        Self::Pear,
        Self::Peach,
        Self::Orange,
        Self::Lemon,
        Self::Lime,
        Self::BananaHand,
        Self::BananaFinger,
        Self::Pineapple,
        Self::Mango,
        Self::Avocado,
        Self::Coconut,
        Self::Pomegranate,
        Self::Strawberry,
        Self::Watermelon,
        Self::Pumpkin,
        Self::Butternut,
        Self::Tomato,
        Self::Aubergine,
        Self::Pepper,
        Self::Cucumber,
        Self::Courgette,
        Self::Maize,
        Self::Potato,
        Self::Carrot,
        Self::Beetroot,
        Self::Onion,
        Self::Garlic,
        Self::Cabbage,
        Self::Broccoli,
        Self::Kiwi,
        Self::DragonFruit,
        Self::Lychee,
        Self::Fig,
        Self::Grapes,
        Self::Chilli,
        Self::BeanPod,
        Self::Leek,
        Self::Mushroom,
    ];

    /// A number that stands for the form in content hashes and shaders. It
    /// never changes.
    pub const fn number(self) -> u32 {
        self as u32
    }

    /// Whether the form is several pieces in one: a hand of bananas, a bunch
    /// of grapes or a head of broccoli. These can't be cut, tapered or bent.
    pub const fn is_heap(self) -> bool {
        matches!(self, Self::BananaHand | Self::Broccoli | Self::Grapes)
    }

    /// Whether [`ProduceShape::length`] and [`ProduceShape::girth`] have an
    /// effect.
    pub const fn stretches(self) -> bool {
        !matches!(self, Self::Cabbage | Self::Broccoli)
    }

    /// Whether [`ProduceShape::taper`], [`ProduceShape::shoulder`] and
    /// [`ProduceShape::bend`] have an effect.
    pub const fn has_outline(self) -> bool {
        !self.is_heap() && !matches!(self, Self::Cabbage)
    }

    /// Whether [`ProduceShape::stem`] has an effect: on the stalk, and on the
    /// husk of maize.
    pub const fn has_stem(self) -> bool {
        !matches!(
            self,
            Self::Potato
                | Self::Coconut
                | Self::Kiwi
                | Self::Garlic
                | Self::Cabbage
                | Self::Lychee
                | Self::Orange
                | Self::Lemon
                | Self::Lime
                | Self::Mushroom
                | Self::Leek
                | Self::BananaFinger
                | Self::Broccoli
                | Self::DragonFruit
                | Self::Onion
        )
    }

    /// Whether [`ProduceShape::hairs`] has an effect.
    pub const fn has_hairs(self) -> bool {
        matches!(
            self,
            Self::Coconut | Self::Carrot | Self::Beetroot | Self::Onion | Self::Leek
        )
    }

    /// Whether [`ProduceShape::tail`] has an effect.
    pub const fn has_tail(self) -> bool {
        matches!(self, Self::Carrot | Self::Beetroot)
    }

    /// Whether [`ProduceCut`] has an effect.
    pub const fn can_be_cut(self) -> bool {
        !self.is_heap()
    }
}

impl Default for ProduceOptions {
    /// A ripe apple, 7.5 cm high.
    fn default() -> Self {
        Self {
            default_seed: 41017,
            form: ProduceForm::Apple,
            height: 0.075,
            condition: ProduceCondition::Natural,
            color: 0xc8ab4c,
            accent: 0x98191d,
            roughness: 0.36,
            variation: 0.62,
            shape: ProduceShape::default(),
            ageing: 0.0,
            dirt: 0.0,
            cut: ProduceCut::default(),
            texture_size: 1024,
            game_level: ProduceDetail::default(),
        }
    }
}

impl Default for ProduceShape {
    fn default() -> Self {
        Self {
            length: 1.0,
            girth: 1.0,
            taper: 0.0,
            shoulder: 0.0,
            bend: 0.0,
            bumps: 1.0,
            stem: 1.0,
            hairs: 1.0,
            tail: 1.0,
        }
    }
}

impl Default for ProduceCut {
    /// No cut. A later choice of [`kind`](Self::kind) cuts in the middle.
    fn default() -> Self {
        Self {
            kind: CutKind::Whole,
            at: 0.5,
            size: 0.17,
        }
    }
}

impl ProduceOptions {
    /// Checks every setting's range, including those the form doesn't use.
    ///
    /// # Errors
    ///
    /// Returns the first setting that is out of range.
    pub fn validate(&self) -> Result<(), OptionsError> {
        let check = |ok: bool, field: &str, requirement| {
            ok.then_some(())
                .ok_or_else(|| OptionsError::InvalidSetting {
                    field: field.to_owned(),
                    requirement,
                })
        };
        let unit =
            |value: f32, field| check((0.0..=1.0).contains(&value), field, "between 0 and 1");
        let signed =
            |value: f32, field| check((-1.0..=1.0).contains(&value), field, "between -1 and 1");

        // The piece and its skin.
        check(
            (0.005..=2.0).contains(&self.height),
            "height",
            "between 0.005 and 2",
        )?;
        check(
            (0.18..=1.0).contains(&self.roughness),
            "roughness",
            "between 0.18 and 1",
        )?;
        unit(self.variation, "variation")?;
        unit(self.ageing, "ageing")?;
        unit(self.dirt, "dirt")?;

        // Its proportions.
        let s = &self.shape;
        check(
            (0.5..=1.8).contains(&s.length),
            "shape.length",
            "between 0.5 and 1.8",
        )?;
        check(
            (0.5..=1.7).contains(&s.girth),
            "shape.girth",
            "between 0.5 and 1.7",
        )?;
        signed(s.taper, "shape.taper")?;
        signed(s.shoulder, "shape.shoulder")?;
        signed(s.bend, "shape.bend")?;
        check(
            (0.0..=3.0).contains(&s.bumps),
            "shape.bumps",
            "between 0 and 3",
        )?;
        check(
            (0.0..=2.5).contains(&s.stem),
            "shape.stem",
            "between 0 and 2.5",
        )?;
        check(
            (0.0..=3.0).contains(&s.hairs),
            "shape.hairs",
            "between 0 and 3",
        )?;
        check(
            (0.0..=2.5).contains(&s.tail),
            "shape.tail",
            "between 0 and 2.5",
        )?;

        // The knife and the maps.
        let c = &self.cut;
        check((0.2..=0.8).contains(&c.at), "cut.at", "between 0.2 and 0.8")?;
        check(
            (0.05..=0.5).contains(&c.size),
            "cut.size",
            "between 0.05 and 0.5",
        )?;
        check(
            matches!(self.texture_size, 256 | 512 | 1024 | 2048),
            "texture_size",
            "256, 512, 1024 or 2048",
        )
    }

    /// The content hash of these settings, leaving out
    /// [`default_seed`](Self::default_seed). It is the same on every run and
    /// platform.
    pub fn options_hash(&self) -> OptionsHash {
        OptionsHash::of(self)
    }

    /// The pool of these settings: every piece grown from them, whatever its
    /// seed.
    pub fn pool_id(&self) -> PoolId {
        PoolId::new(PRODUCE_KIND, self.options_hash())
    }

    /// Specimen `slot` of this pool in a World with seed `world_seed`. Set
    /// [`default_seed`](Self::default_seed) to the id's
    /// [`seed`](SpecimenId::seed) to build it.
    pub fn specimen_id(&self, world_seed: u32, slot: u32) -> SpecimenId {
        SpecimenId::new(world_seed, self.pool_id(), slot)
    }

    /// The same piece with every setting its form doesn't use put back to
    /// its default. Two settings that build the same piece compare equal
    /// afterwards, unless they differ only in a setting of the cut that its
    /// kind ignores.
    #[must_use]
    pub fn resolved(&self) -> Self {
        let mut options = self.clone();
        let usual = ProduceShape::default();
        let shape = &mut options.shape;
        if !self.form.stretches() {
            shape.length = usual.length;
            shape.girth = usual.girth;
        }
        if !self.form.has_outline() {
            shape.taper = usual.taper;
            shape.shoulder = usual.shoulder;
            shape.bend = usual.bend;
        }
        if !self.form.has_stem() {
            shape.stem = usual.stem;
        }
        if !self.form.has_hairs() {
            shape.hairs = usual.hairs;
        }
        if !self.form.has_tail() {
            shape.tail = usual.tail;
        }
        if !self.form.can_be_cut() {
            options.cut = ProduceCut::default();
        }
        options
    }
}

// Each impl lists every field without `..`, so a new setting fails to
// compile until it is hashed.

/// Every setting except the seed, the map size and the game level, which say
/// how a piece is drawn rather than what it is.
impl ContentHash for ProduceOptions {
    fn content_hash(&self, hasher: &mut ContentHasher) {
        let Self {
            default_seed: _,
            form,
            height,
            condition,
            color,
            accent,
            roughness,
            variation,
            shape,
            ageing,
            dirt,
            cut,
            texture_size: _,
            game_level: _,
        } = self;
        hasher.write_u32(form.number());
        hasher.write_f32(*height);
        hasher.write_u32(match condition {
            ProduceCondition::Natural => 0,
            ProduceCondition::Young => 1,
            ProduceCondition::Aged => 2,
        });
        hasher.write_u32(*color);
        hasher.write_u32(*accent);
        hasher.write_f32(*roughness);
        hasher.write_f32(*variation);
        hasher.write(shape);
        hasher.write_f32(*ageing);
        hasher.write_f32(*dirt);
        hasher.write(cut);
    }
}

impl ContentHash for ProduceShape {
    fn content_hash(&self, hasher: &mut ContentHasher) {
        let Self {
            length,
            girth,
            taper,
            shoulder,
            bend,
            bumps,
            stem,
            hairs,
            tail,
        } = self;
        for value in [
            length, girth, taper, shoulder, bend, bumps, stem, hairs, tail,
        ] {
            hasher.write_f32(*value);
        }
    }
}

impl ContentHash for ProduceCut {
    fn content_hash(&self, hasher: &mut ContentHasher) {
        let Self { kind, at, size } = self;
        hasher.write_u32(match kind {
            CutKind::Whole => 0,
            CutKind::Half => 1,
            CutKind::Across => 2,
            CutKind::Wedge => 3,
            CutKind::Slice => 4,
        });
        hasher.write_f32(*at);
        hasher.write_f32(*size);
    }
}

/// A named, ready-made piece of fruit or a vegetable, such as an apple or a
/// carrot.
///
/// Clone its [`produce`](Self::produce) options to change them.
#[derive(Debug, Clone, PartialEq)]
pub struct ProduceRecipe {
    /// The recipe's key, such as `"apple_fruit"`, or a loaded file's name.
    pub key: Cow<'static, str>,
    /// A short display name, such as `"Apple Fruit"`.
    pub name: Cow<'static, str>,
    /// What the piece looks like, in a sentence or two.
    pub description: Cow<'static, str>,
    /// The group it is listed under, such as `"Roots, bulbs and heads"`, or
    /// `"File"` for a file that names none.
    pub group: Cow<'static, str>,
    /// The piece's settings. They are always valid for a recipe read from a
    /// file.
    pub produce: ProduceOptions,
}

procgena_core::recipe_type! {
    ProduceRecipe {
        produce: ProduceOptions,
        check: |options| options.validate().map_err(|error| error.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_follow_the_list_of_forms() {
        for (number, form) in ProduceForm::ALL.into_iter().enumerate() {
            assert_eq!(form.number() as usize, number, "{form:?}");
        }
    }

    #[test]
    fn the_seed_and_the_detail_leave_the_pool_alone() {
        let apple = ProduceOptions::default();
        let redrawn = ProduceOptions {
            default_seed: 5,
            texture_size: 512,
            game_level: ProduceDetail::Mobile,
            ..apple.clone()
        };
        assert_eq!(apple.pool_id(), redrawn.pool_id());

        // Every other setting makes another pool.
        let changes: [fn(&mut ProduceOptions); 21] = [
            |o| o.form = ProduceForm::Pear,
            |o| o.height = 0.08,
            |o| o.condition = ProduceCondition::Aged,
            |o| o.color = 0,
            |o| o.accent = 0,
            |o| o.roughness = 0.5,
            |o| o.variation = 0.5,
            |o| o.shape.length = 1.1,
            |o| o.shape.girth = 1.1,
            |o| o.shape.taper = 0.1,
            |o| o.shape.shoulder = 0.1,
            |o| o.shape.bend = 0.1,
            |o| o.shape.bumps = 1.1,
            |o| o.shape.stem = 1.1,
            |o| o.shape.hairs = 1.1,
            |o| o.shape.tail = 1.1,
            |o| o.ageing = 0.1,
            |o| o.dirt = 0.1,
            |o| o.cut.kind = CutKind::Half,
            |o| o.cut.at = 0.4,
            |o| o.cut.size = 0.2,
        ];
        let mut pools = vec![apple.pool_id()];
        for change in changes {
            let mut other = apple.clone();
            change(&mut other);
            assert!(!pools.contains(&other.pool_id()), "{other:?}");
            pools.push(other.pool_id());
        }
    }

    #[test]
    fn settings_out_of_range_are_named() {
        let named = |change: fn(&mut ProduceOptions)| {
            let mut options = ProduceOptions::default();
            change(&mut options);
            options.validate().unwrap_err().to_string()
        };
        assert!(named(|o| o.height = f32::NAN).contains("height"));
        assert!(named(|o| o.shape.tail = 2.6).contains("shape.tail"));
        assert!(named(|o| o.cut.at = 0.1).contains("cut.at"));
        assert!(named(|o| o.texture_size = 1000).contains("texture_size"));
        assert_eq!(ProduceOptions::default().validate(), Ok(()));
    }

    #[test]
    fn unused_settings_are_put_back() {
        let mut grapes = ProduceOptions {
            form: ProduceForm::Grapes,
            ..Default::default()
        };
        grapes.cut.kind = CutKind::Half;
        grapes.shape.length = 1.4;
        grapes.shape.bend = 0.5;
        grapes.shape.tail = 2.0;
        let resolved = grapes.resolved();
        assert_eq!(resolved.cut, ProduceCut::default());
        assert_eq!(resolved.shape.length, 1.4);
        assert_eq!(resolved.shape.bend, 0.0);
        assert_eq!(resolved.shape.tail, 1.0);
    }
}
