//! Plant asset files.
use std::borrow::Cow;
use std::fmt;

use glam::Vec2;
use procgena_core::recipe::{
    Document, FILE_GROUP, Recipe, RecipeFileError, RecipeMeta, diff, from_value, to_value,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::cover::CoverBuffer;
use crate::look::{
    GroundTint, MAX_BRANCHES, MAX_PLANTS, MAX_STEMS_PER_CLUMP, MAX_STEMS_PER_PLANT, PlantAccent,
    PlantArrangement, PlantBranches, PlantParams, PlantSegment, PlantVariation, Srgb,
};
use crate::recipes::PlantRecipe;

/// The kind of a plant file: its settings sit under this key, and its name
/// ends in `.plant.yml`.
const PLANT_KIND: &str = "plant";

impl PlantParams {
    /// Reads a plant from the text of a `.plant.yml` file.
    ///
    /// The file's `name`, `description` and `group` are ignored; use
    /// [`PlantRecipe::from_yaml`] to keep them.
    ///
    /// # Errors
    ///
    /// Returns [`PlantFileError`] for text that isn't a plant file, unknown
    /// settings or base recipes, or out-of-range values.
    pub fn from_yaml(text: &str) -> Result<Self, PlantFileError> {
        Ok(PlantRecipe::from_yaml("", text)?.plant)
    }

    /// Checks every setting, as a `.plant.yml` file's are checked.
    ///
    /// # Errors
    ///
    /// Returns a [`PlantSettingsError`] naming the first value out of range.
    pub fn validate(&self) -> Result<(), PlantSettingsError> {
        validate_plant(self)
    }

    /// Writes every plant setting as the text of a `.plant.yml` file.
    ///
    /// The result names no base recipe and does not rely on one.
    #[must_use]
    pub fn to_yaml(&self) -> String {
        Document {
            settings: Some(to_value(self)),
            ..Document::default()
        }
        .to_yaml(PLANT_KIND)
    }
}

impl PlantRecipe {
    /// Reads a named plant recipe from the text of a `.plant.yml` file.
    ///
    /// The caller supplies `key`, usually the file's name without
    /// `.plant.yml`; it is not read from the text. Its name is the file's
    /// `name`, or `key`; its description is the file's `description`, or
    /// empty; its group is the file's `group`, or `"File"`.
    ///
    /// # Errors
    ///
    /// Returns [`PlantFileError`] for text that isn't a plant file, unknown
    /// settings or base recipes, or out-of-range values.
    pub fn from_yaml(key: &str, text: &str) -> Result<Self, PlantFileError> {
        let mut document = Document::parse(PLANT_KIND, text)?;
        let base = match &document.base {
            Some(base) => plant_recipe(base)?.plant,
            None => PlantParams::default(),
        };
        let file: PlantParamsFile = match document.settings.take() {
            Some(settings) => from_value(settings, PLANT_KIND)?,
            None => PlantParamsFile::default(),
        };
        let [key, name, description, group] = name_parts(key, document);
        Ok(Self {
            key,
            name,
            description,
            group,
            plant: file.resolve(base)?,
        })
    }

    /// Writes the recipe's name, description, group and settings as the
    /// text of a `.plant.yml` file that [`from_yaml`](Self::from_yaml) reads
    /// back to an equal recipe under the same key.
    ///
    /// With a `base`, the file names it and holds only the settings that
    /// differ from it; without one, only those that differ from
    /// [`PlantParams::default`]. The key is not written: it is the file's
    /// name. The group is left out when it is `"File"`.
    #[must_use]
    pub fn to_yaml(&self, base: Option<&Self>) -> String {
        let (base_key, base_plant) = match base {
            Some(base) => (Some(&*base.key), base.plant),
            None => (None, PlantParams::default()),
        };
        document(
            &self.name,
            &self.description,
            &self.group,
            base_key,
            &to_value(&base_plant),
            &to_value(&self.plant),
        )
        .to_yaml(PLANT_KIND)
    }
}

fn name_parts(key: &str, document: Document) -> [Cow<'static, str>; 4] {
    [
        Cow::Owned(key.to_owned()),
        Cow::Owned(document.name.unwrap_or_else(|| key.to_owned())),
        Cow::Owned(document.description.unwrap_or_default()),
        Cow::Owned(document.group.unwrap_or_else(|| FILE_GROUP.to_owned())),
    ]
}

/// A recipe file's parts: its name parts, the key of its base recipe if it
/// has one, and the settings in `settings` that differ from `base_settings`.
fn document(
    name: &str,
    description: &str,
    group: &str,
    base_key: Option<&str>,
    base_settings: &Value,
    settings: &Value,
) -> Document {
    Document {
        base: base_key.map(str::to_owned),
        name: Some(name.to_owned()),
        description: (!description.is_empty()).then(|| description.to_owned()),
        group: (group != FILE_GROUP).then(|| group.to_owned()),
        tags: Vec::new(),
        aliases: Vec::new(),
        settings: diff(base_settings, settings),
    }
}

/// How one setting is written in a file: `File` is what the text holds.
trait FileValue: Sized {
    type File: Copy + Serialize + for<'de> Deserialize<'de>;
    fn to_file(&self) -> Self::File;
    fn from_file(file: Self::File) -> Self;
}

impl FileValue for f32 {
    type File = f32;
    fn to_file(&self) -> f32 {
        *self
    }
    fn from_file(file: f32) -> f32 {
        file
    }
}

impl FileValue for u32 {
    type File = u32;
    fn to_file(&self) -> u32 {
        *self
    }
    fn from_file(file: u32) -> u32 {
        file
    }
}

impl FileValue for Vec2 {
    type File = (f32, f32);
    fn to_file(&self) -> (f32, f32) {
        (self.x, self.y)
    }
    fn from_file((x, y): (f32, f32)) -> Vec2 {
        Vec2::new(x, y)
    }
}

impl FileValue for Srgb {
    type File = FileColor;
    fn to_file(&self) -> FileColor {
        FileColor(*self)
    }
    fn from_file(file: FileColor) -> Srgb {
        file.0
    }
}

impl FileValue for PlantArrangement {
    type File = PlantArrangement;
    fn to_file(&self) -> PlantArrangement {
        *self
    }
    fn from_file(file: PlantArrangement) -> PlantArrangement {
        file
    }
}

/// A colour in a file: sRGB as `[0.38, 0.55, 0.16]`, or hex as `"#5c8f24"`
/// (the form colour pickers copy). Written as the list, which keeps every
/// bit of a recipe's colour.
#[derive(Debug, Clone, Copy)]
struct FileColor(Srgb);

impl Serialize for FileColor {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let Srgb([red, green, blue]) = self.0;
        (red, green, blue).serialize(serializer)
    }
}

/// The colour `text` writes as hexadecimal sRGB: `#rgb`, `#rgba`, `#rrggbb`
/// or `#rrggbbaa`, with or without the `#`. Alpha is read and dropped.
fn hex_color(text: &str) -> Option<Srgb> {
    let digits = text.strip_prefix('#').unwrap_or(text);
    if !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let nibble = |i: usize| u8::from_str_radix(&digits[i..=i], 16).ok();
    let byte = |i: usize| u8::from_str_radix(&digits[i..i + 2], 16).ok();
    let [r, g, b] = match digits.len() {
        // One digit per channel stands for that digit twice: `a` is `aa`.
        3 | 4 => [nibble(0)? * 17, nibble(1)? * 17, nibble(2)? * 17],
        6 | 8 => [byte(0)?, byte(2)?, byte(4)?],
        _ => return None,
    };
    Some(Srgb([r, g, b].map(|channel| f32::from(channel) / 255.0)))
}

impl<'de> Deserialize<'de> for FileColor {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct ColorVisitor;

        impl<'de> serde::de::Visitor<'de> for ColorVisitor {
            type Value = FileColor;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(
                    "a colour: [red, green, blue] in sRGB, or a hex string like \"#5c8f24\"",
                )
            }

            fn visit_str<E: serde::de::Error>(self, text: &str) -> Result<FileColor, E> {
                hex_color(text).map(FileColor).ok_or_else(|| {
                    E::custom(format!("{text:?} is not a hex colour; write \"#rrggbb\""))
                })
            }

            fn visit_seq<A: serde::de::SeqAccess<'de>>(
                self,
                mut seq: A,
            ) -> Result<FileColor, A::Error> {
                let mut channel = |name: &'static str| -> Result<f32, A::Error> {
                    seq.next_element()?
                        .ok_or_else(|| serde::de::Error::custom(format!("a colour needs {name}")))
                };
                let (r, g, b) = (channel("red")?, channel("green")?, channel("blue")?);
                Ok(FileColor(Srgb::new(r, g, b)))
            }
        }

        deserializer.deserialize_any(ColorVisitor)
    }
}

/// Defines optional file settings and their read/write helpers together. Listing each
/// setting once keeps serialisation and application in sync.
///
/// Settings in `extra` are written after the plain settings and resolved
/// separately. Plain settings map directly to fields of `$ty`.
macro_rules! settings_file {
    (
        $(#[$meta:meta])*
        struct $file:ident for $ty:ty {
            $( $name:ident : $vty:ty ),* $(,)?
        }
        extra {
            $( $(#[$emeta:meta])* $ename:ident : $ety:ty ),* $(,)?
        }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Default, Serialize, Deserialize)]
        #[serde(deny_unknown_fields)]
        pub(crate) struct $file {
            $(
                #[serde(default, skip_serializing_if = "Option::is_none")]
                $name: Option<<$vty as FileValue>::File>,
            )*
            $( $(#[$emeta])* $ename: $ety, )*
        }

        impl $file {
            /// Copies all plain settings from `value`, leaving the others unset.
            fn plain_from(value: &$ty) -> Self {
                let mut file = Self::default();
                $( file.$name = Some(<$vty as FileValue>::to_file(&value.$name)); )*
                file
            }

            /// Applies only explicitly supplied plain settings, preserving other
            /// values.
            fn apply_plain(&self, value: &mut $ty) {
                $(
                    if let Some(file) = self.$name {
                        value.$name = <$vty as FileValue>::from_file(file);
                    }
                )*
            }
        }
    };
}

settings_file! {
    /// A main stem's or branch level's `segment` settings in a file, and how
    /// a [`PlantSegment`] is serialised.
    struct PlantSegmentFile for PlantSegment {
        profile: f32,
        stiffness: f32,
        droop: f32,
        twist: f32,
        fold: f32,
        root_color: Srgb,
        tip_color: Srgb,
    }
    extra {}
}

settings_file! {
    /// One entry in a plant's `levels` list in a file, and how a
    /// [`PlantBranches`] is serialised.
    struct PlantBranchesFile for PlantBranches {
        count: u32,
        arrangement: PlantArrangement,
        attachment_start: f32,
        length: f32,
        length_envelope: f32,
        width: f32,
        angle: f32,
        spread: f32,
    }
    extra {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        segment: Option<PlantSegmentFile>,
    }
}

settings_file! {
    /// A plant's settings in a file: under `plant:` in a `.plant.yml` file,
    /// or written inline in a cover layer file, and how a [`PlantParams`] is
    /// serialised.
    struct PlantParamsFile for PlantParams {
        default_seed: u32,
        density: f32,
        height: Vec2,
        width: f32,
        lean: f32,
        crowns_per_clump: u32,
        clump_radius: f32,
        stems_per_plant: u32,
        root_occlusion: f32,
        translucency: f32,
        specular: f32,
        head_length: f32,
        head_width: f32,
        head_color: Srgb,
        tufts: f32,
        tuft_size: f32,
    }
    extra {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        segment: Option<PlantSegmentFile>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        levels: Option<Vec<PlantBranchesFile>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        accent: Option<PlantAccentFile>,
    }
}

settings_file! {
    /// A plant's `accent` settings in a file, and how a [`PlantAccent`] is
    /// serialised.
    struct PlantAccentFile for PlantAccent {
        share: f32,
        height: Vec2,
        width: f32,
        lean: f32,
        translucency: f32,
        head_length: f32,
        head_width: f32,
        head_color: Srgb,
    }
    extra {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        segment: Option<PlantSegmentFile>,
    }
}

settings_file! {
    /// A cover layer's `variation` settings in a file, and how a
    /// [`PlantVariation`] is serialised.
    struct PlantVariationFile for PlantVariation {
        patch_color: Srgb,
        patch_amount: f32,
        patch_size: f32,
        dry_tips: f32,
        dead_share: f32,
        bare_share: f32,
        bare_patch_size: f32,
    }
    extra {}
}

settings_file! {
    /// A cover layer's `ground_tint` settings in a file, and how a
    /// [`GroundTint`] is serialised.
    struct GroundTintFile for GroundTint {
        color: Srgb,
        amount: f32,
    }
    extra {}
}

impl PlantSegmentFile {
    /// Applies supplied segment settings without replacing omitted values.
    fn apply(&self, segment: &mut PlantSegment) {
        self.apply_plain(segment);
    }
}

impl PlantBranchesFile {
    /// Captures every branch setting, including its segment, for serialisation.
    fn from_branches(branches: &PlantBranches) -> Self {
        Self {
            segment: Some(PlantSegmentFile::plain_from(&branches.segment)),
            ..Self::plain_from(branches)
        }
    }

    /// Applies branch and segment overrides while preserving omitted values.
    fn apply(&self, branches: &mut PlantBranches) {
        self.apply_plain(branches);
        if let Some(segment) = &self.segment {
            segment.apply(&mut branches.segment);
        }
    }
}

impl PlantAccentFile {
    /// Captures every accent setting, including its segment, for serialisation.
    fn from_accent(accent: &PlantAccent) -> Self {
        Self {
            segment: Some(PlantSegmentFile::plain_from(&accent.segment)),
            ..Self::plain_from(accent)
        }
    }

    /// Applies accent and segment overrides while preserving omitted values.
    fn apply(&self, accent: &mut PlantAccent) {
        self.apply_plain(accent);
        if let Some(segment) = &self.segment {
            segment.apply(&mut accent.segment);
        }
    }
}

impl PlantParamsFile {
    /// Captures every plant setting, including both levels and the accent,
    /// so the file does not rely on a base recipe.
    fn from_plant(plant: &PlantParams) -> Self {
        Self {
            segment: Some(PlantSegmentFile::plain_from(&plant.segment)),
            levels: Some(
                plant
                    .levels
                    .iter()
                    .map(PlantBranchesFile::from_branches)
                    .collect(),
            ),
            accent: Some(PlantAccentFile::from_accent(&plant.accent)),
            ..Self::plain_from(plant)
        }
    }

    /// Applies the file's settings over `plant`, then validates the result.
    ///
    /// The `levels` list applies entry by entry: its first entry over the
    /// first level, its second over the second.
    fn resolve(&self, mut plant: PlantParams) -> Result<PlantParams, PlantFileError> {
        self.apply_plain(&mut plant);
        if let Some(segment) = &self.segment {
            segment.apply(&mut plant.segment);
        }
        if let Some(levels) = &self.levels {
            if levels.len() > plant.levels.len() {
                return Err(PlantFileError::Invalid(
                    "a plant has at most 2 levels of branches",
                ));
            }
            for (file, level) in levels.iter().zip(&mut plant.levels) {
                file.apply(level);
            }
        }
        if let Some(accent) = &self.accent {
            accent.apply(&mut plant.accent);
        }
        validate_plant(&plant)?;
        Ok(plant)
    }
}

/// Checks a cover layer's plants, each entry's scale and clustering, and the
/// cover layer-wide settings.
pub(crate) fn validate_cover(buffer: &CoverBuffer) -> Result<(), PlantSettingsError> {
    // Check the plants and how each one is mixed in.
    if buffer.plants.len() > MAX_PLANTS {
        return Err(PlantSettingsError("a cover layer grows at most 16 plants"));
    }
    for entry in buffer.plants.iter() {
        validate_entry(entry.density_scale, entry.clustering)?;
        validate_plant(&entry.plant)?;
    }

    // Check the cover layer-wide settings.
    if !buffer.plants.iter().any(|entry| entry.density() > 0.0) {
        return Err(PlantSettingsError(
            "a cover layer needs a plant with a density above 0",
        ));
    }
    if buffer.density_scale < 0.0 || !buffer.density_scale.is_finite() {
        return Err(PlantSettingsError("density_scale must be at least 0"));
    }
    if buffer.wind_scale < 0.0 || buffer.wind_scale.is_nan() {
        return Err(PlantSettingsError("wind_scale must be at least 0"));
    }
    if !(0.0..=90.0).contains(&buffer.max_slope) {
        return Err(PlantSettingsError("max_slope must be from 0 to 90"));
    }
    validate_variation(&buffer.variation)
}

/// Checks one cover layer entry's density scale and clustering.
fn validate_entry(density_scale: f32, clustering: f32) -> Result<(), PlantSettingsError> {
    if density_scale < 0.0 || !density_scale.is_finite() {
        return Err(PlantSettingsError(
            "a plant's density_scale must be at least 0",
        ));
    }
    if !(0.0..=1.0).contains(&clustering) {
        return Err(PlantSettingsError(
            "a plant's clustering must be from 0 to 1",
        ));
    }
    Ok(())
}

/// Looks up a plant recipe by key, reporting an unknown key as an error.
fn plant_recipe(key: &str) -> Result<&'static PlantRecipe, PlantFileError> {
    PlantRecipe::named(key).ok_or_else(|| PlantFileError::UnknownPlant(key.to_owned()))
}

impl From<PlantParams> for PlantParamsFile {
    fn from(plant: PlantParams) -> Self {
        Self::from_plant(&plant)
    }
}

impl TryFrom<PlantParamsFile> for PlantParams {
    type Error = PlantFileError;
    fn try_from(file: PlantParamsFile) -> Result<Self, PlantFileError> {
        file.resolve(Self::default())
    }
}

impl From<PlantSegment> for PlantSegmentFile {
    fn from(segment: PlantSegment) -> Self {
        Self::plain_from(&segment)
    }
}

impl TryFrom<PlantSegmentFile> for PlantSegment {
    type Error = PlantFileError;
    fn try_from(file: PlantSegmentFile) -> Result<Self, PlantFileError> {
        let mut segment = Self::default();
        file.apply(&mut segment);
        validate_segment(&segment)?;
        Ok(segment)
    }
}

impl From<PlantBranches> for PlantBranchesFile {
    fn from(branches: PlantBranches) -> Self {
        Self::from_branches(&branches)
    }
}

impl TryFrom<PlantBranchesFile> for PlantBranches {
    type Error = PlantFileError;
    fn try_from(file: PlantBranchesFile) -> Result<Self, PlantFileError> {
        let mut branches = Self::default();
        file.apply(&mut branches);
        validate_branches(&branches)?;
        Ok(branches)
    }
}

impl From<PlantAccent> for PlantAccentFile {
    fn from(accent: PlantAccent) -> Self {
        Self::from_accent(&accent)
    }
}

impl TryFrom<PlantAccentFile> for PlantAccent {
    type Error = PlantFileError;
    fn try_from(file: PlantAccentFile) -> Result<Self, PlantFileError> {
        let mut accent = Self::default();
        file.apply(&mut accent);
        validate_accent(&accent)?;
        Ok(accent)
    }
}

impl From<PlantVariation> for PlantVariationFile {
    fn from(variation: PlantVariation) -> Self {
        Self::plain_from(&variation)
    }
}

impl TryFrom<PlantVariationFile> for PlantVariation {
    type Error = PlantFileError;
    fn try_from(file: PlantVariationFile) -> Result<Self, PlantFileError> {
        let mut variation = Self::default();
        file.apply_plain(&mut variation);
        validate_variation(&variation)?;
        Ok(variation)
    }
}

impl From<GroundTint> for GroundTintFile {
    fn from(tint: GroundTint) -> Self {
        Self::plain_from(&tint)
    }
}

impl TryFrom<GroundTintFile> for GroundTint {
    type Error = PlantFileError;
    fn try_from(file: GroundTintFile) -> Result<Self, PlantFileError> {
        let mut tint = Self::default();
        file.apply_plain(&mut tint);
        Ok(tint)
    }
}

/// Checks supported plant dimensions, stem counts and shape settings.
/// Accepts height limits in either order and keeps valid settings for hidden
/// branches or heads so they can be used again when enabled.
fn validate_plant(plant: &PlantParams) -> Result<(), PlantSettingsError> {
    if plant.density < 0.0 || !plant.density.is_finite() {
        return Err(PlantSettingsError("density must be at least 0"));
    }
    let (shortest, tallest) = plant.height_range();
    if !(shortest >= 0.0 && tallest > 0.0) {
        return Err(PlantSettingsError(
            "height must be two lengths of at least 0, one of them above 0",
        ));
    }
    if plant.width.is_nan() || plant.width <= 0.0 {
        return Err(PlantSettingsError("width must be above 0"));
    }
    if !(0.0..0.9).contains(&plant.head_length) {
        return Err(PlantSettingsError(
            "head_length must be at least 0 and below 0.9",
        ));
    }
    if !plant.clump_radius.is_finite() || plant.clump_radius <= 0.0 {
        return Err(PlantSettingsError(
            "clump_radius must be finite and above 0",
        ));
    }
    if !(1..=MAX_STEMS_PER_PLANT).contains(&plant.stems_per_plant) {
        return Err(PlantSettingsError("stems_per_plant must be from 1 to 8"));
    }
    if !(1..=MAX_STEMS_PER_CLUMP / plant.stems_per_plant).contains(&plant.crowns_per_clump) {
        return Err(PlantSettingsError(
            "crowns_per_clump must be positive and the clump must fit 256 stems",
        ));
    }
    if !(0.0..=1.0).contains(&plant.tufts) {
        return Err(PlantSettingsError("tufts must be from 0 to 1"));
    }
    if plant.tuft_size <= 0.0 || plant.tuft_size.is_nan() {
        return Err(PlantSettingsError("tuft_size must be above 0"));
    }
    validate_segment(&plant.segment)?;
    for level in &plant.levels {
        validate_branches(level)?;
    }
    validate_accent(&plant.accent)
}

/// Checks an accent's share, and, as for a plant, its size, head and shape.
fn validate_accent(accent: &PlantAccent) -> Result<(), PlantSettingsError> {
    if !(0.0..=1.0).contains(&accent.share) {
        return Err(PlantSettingsError("an accent's share must be from 0 to 1"));
    }
    let (shortest, tallest) = (accent.height.min_element(), accent.height.max_element());
    if !(shortest >= 0.0 && tallest > 0.0) {
        return Err(PlantSettingsError(
            "an accent's height must be two lengths of at least 0, one of them above 0",
        ));
    }
    if accent.width.is_nan() || accent.width <= 0.0 {
        return Err(PlantSettingsError("an accent's width must be above 0"));
    }
    if !(0.0..0.9).contains(&accent.head_length) {
        return Err(PlantSettingsError(
            "an accent's head_length must be at least 0 and below 0.9",
        ));
    }
    validate_segment(&accent.segment)
}

/// Checks the segment profile range for main stems and both branch levels.
fn validate_segment(segment: &PlantSegment) -> Result<(), PlantSettingsError> {
    if !(0.0..=1.0).contains(&segment.profile) {
        return Err(PlantSettingsError("profile must be from 0 to 1"));
    }
    Ok(())
}

/// Checks branch counts, attachment positions, dimensions and segment settings.
fn validate_branches(branches: &PlantBranches) -> Result<(), PlantSettingsError> {
    if branches.count > MAX_BRANCHES {
        return Err(PlantSettingsError(
            "a level of branches has a count of at most 32",
        ));
    }
    if !(0.0..1.0).contains(&branches.attachment_start) {
        return Err(PlantSettingsError(
            "attachment_start must be at least 0 and below 1",
        ));
    }
    if ![branches.length_envelope, branches.angle, branches.spread]
        .iter()
        .all(|value| (0.0..=1.0).contains(value))
    {
        return Err(PlantSettingsError(
            "length_envelope, angle and spread must be from 0 to 1",
        ));
    }
    if !(branches.length >= 0.0 && branches.width >= 0.0) {
        return Err(PlantSettingsError(
            "a level's length and width must be at least 0",
        ));
    }
    validate_segment(&branches.segment)
}

/// Checks that the variation's patch sizes are above 0.
fn validate_variation(variation: &PlantVariation) -> Result<(), PlantSettingsError> {
    if !(variation.patch_size > 0.0 && variation.bare_patch_size > 0.0) {
        return Err(PlantSettingsError(
            "patch_size and bare_patch_size must be above 0",
        ));
    }
    Ok(())
}

/// An error reading plant or cover layer settings from a YAML file or through
/// serde.
///
/// Distinguishes unreadable files, text that isn't a recipe file, unknown
/// recipes and invalid setting values.
#[derive(Debug)]
#[non_exhaustive]
pub enum PlantFileError {
    /// The file could not be read.
    Io(std::io::Error),
    /// The text is not a plant or cover layer file: it isn't YAML (the message
    /// gives the line and column), it has a top-level key other than
    /// `base`, `name`, `description`, `group`, `tags`, `aliases` and its
    /// kind, `tags` or `aliases` is not a list of text, or a setting is
    /// unknown or of the wrong type (the message names its path, such as
    /// `plant.segment.tip_colour`).
    File(RecipeFileError),
    /// A plant's `base`, or a plant given by key, names no [`PlantRecipe`].
    UnknownPlant(String),
    /// A value is out of range.
    Invalid(&'static str),
}

/// A plant or cover layer setting out of range, from
/// [`PlantParams::validate`] or
/// [`CoverBuffer::validate`](crate::CoverBuffer::validate).
///
/// It says which setting and what range it must be in, such as
/// "tufts must be from 0 to 1".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlantSettingsError(pub &'static str);

impl fmt::Display for PlantSettingsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid plant settings: {}", self.0)
    }
}

impl std::error::Error for PlantSettingsError {}

impl From<PlantSettingsError> for PlantFileError {
    fn from(error: PlantSettingsError) -> Self {
        Self::Invalid(error.0)
    }
}

impl From<RecipeFileError> for PlantFileError {
    fn from(error: RecipeFileError) -> Self {
        Self::File(error)
    }
}

impl fmt::Display for PlantFileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let keys =
            |keys: &mut dyn Iterator<Item = &'static str>| keys.collect::<Vec<_>>().join(", ");
        match self {
            Self::Io(error) => write!(f, "could not read the grass file: {error}"),
            Self::File(error) => write!(f, "not a grass file: {error}"),
            Self::UnknownPlant(key) => write!(
                f,
                "no plant recipe called {key:?}; the plant recipes are {}",
                keys(&mut PlantRecipe::all().map(|recipe| &*recipe.key))
            ),
            Self::Invalid(why) => write!(f, "invalid grass file: {why}"),
        }
    }
}

impl std::error::Error for PlantFileError {}

impl Recipe for PlantRecipe {
    type Options = PlantParams;
    const KIND: &'static str = PLANT_KIND;

    fn key(&self) -> &str {
        &self.key
    }
    fn name(&self) -> &str {
        &self.name
    }
    fn description(&self) -> &str {
        &self.description
    }
    fn group(&self) -> &str {
        &self.group
    }
    fn options(&self) -> &PlantParams {
        &self.plant
    }
    fn into_options(self) -> PlantParams {
        self.plant
    }
    fn from_parts(meta: RecipeMeta, plant: PlantParams, _base: Option<&'static Self>) -> Self {
        Self {
            key: Cow::Owned(meta.key),
            name: Cow::Owned(meta.name),
            description: Cow::Owned(meta.description),
            group: Cow::Owned(meta.group),
            plant,
        }
    }
    fn all() -> impl Iterator<Item = &'static Self> {
        PlantRecipe::all()
    }
    fn check(plant: &PlantParams) -> Result<(), String> {
        validate_plant(plant).map_err(|error| error.to_string())
    }
}

#[cfg(test)]
mod tests;
