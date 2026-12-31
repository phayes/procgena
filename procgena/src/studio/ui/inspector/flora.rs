//! TreeGen inspector. Visibility, ranges, donors and variant choices all come
//! from the same species profile used when reading a native document.
use super::*;
use procgena_flora::{
    Recipe, StemCount, choices, donor_keys, has_effect, has_sprigs, is_integer, most_stems,
    profile, stem_count,
};

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Tab {
    #[default]
    Shape,
    Material,
    Lods,
    Raw,
}

struct Section {
    tab: Tab,
    part: &'static str,
    title: &'static str,
    fields: &'static str,
}

const fn section(
    tab: Tab,
    part: &'static str,
    title: &'static str,
    fields: &'static str,
) -> Section {
    Section {
        tab,
        part,
        title,
        fields,
    }
}

// For plants that change through the year.
const SEASON: Section = section(Tab::Shape, "", "Time of year", "day cutback siteDay");

const SECTIONS: &[Section] = &[
    section(
        Tab::Shape,
        "wood",
        "Growth & conditions",
        "habit variant height heightMode radius stems stemForm stemSpacing stemAngle bend lean",
    ),
    SEASON,
    section(
        Tab::Shape,
        "wood",
        "Crown & branches",
        "branches forks shoots start spread lift twist irregularity tipRadius crook crownDome",
    ),
    section(
        Tab::Shape,
        "foliage",
        "Foliage",
        "density leafOpacity leafSize droop newGrowth frondWidth frondArch unfurl",
    ),
    section(
        Tab::Shape,
        "wood",
        "Trunk & roots",
        "trunkNoise trunkNoiseScale trunkSmooth flare surfaceRoots",
    ),
    section(
        Tab::Shape,
        "wood",
        "Coastal growth",
        "coastalExposure windAngle",
    ),
    section(
        Tab::Shape,
        "wood",
        "Cut & prune",
        "cutHeight cutAngle cutBranches regrowthYears cutColour cutWeathering heightCap widthCap depthCap vigour leafLow leafHigh",
    ),
    section(
        Tab::Shape,
        "foliage",
        "Arrangement",
        "arrangement whorlSize leafSpacing leafAge leafCurl leafTwist leafFold leafCup",
    ),
    section(
        Tab::Material,
        "foliage",
        "Leaves",
        "leafCard leafSource shape leaf tips autumn autumnColour leafRoughness",
    ),
    section(
        Tab::Material,
        "wood",
        "Bark",
        "bark_texture barkSource barkType bark youngBark ridges barkScale roughness",
    ),
    section(
        Tab::Material,
        "wood",
        "Grain & ageing",
        "grooveScale grooveDepth grainLean peelLift peelAmount weathering lichen scars barkTransition twigSmooth",
    ),
    section(
        Tab::Material,
        "foliage",
        "Blade",
        "leafForm leafWidth leafBend leafLobes lobeDepth margin leafTeeth toothDepth taper asymmetry apex splitTip basalNotch",
    ),
    section(
        Tab::Material,
        "foliage",
        "Leaflets & needles",
        "leafPairs pinnae terminalLeaf leafFingers needleBundle needleRise scaleRows",
    ),
    section(
        Tab::Material,
        "foliage",
        "Veins & finish",
        "venation leafRibs veinWidth veins variation spots underside undersideMix transmission",
    ),
    section(
        Tab::Material,
        "foliage",
        "Flowers, fruit & cones",
        "organ organColour organDensity organSize",
    ),
    section(
        Tab::Lods,
        "",
        "Mesh detail",
        "game_level detail curveRes ringRes planes",
    ),
    section(Tab::Lods, "", "Texture size", "resolution barkResolution"),
];

// Non-woody TreeGen presets share several serialised defaults with trees.
// Only expose the controls their card and nature generators actually use.
const PATCH_SECTIONS: &[Section] = &[
    section(
        Tab::Shape,
        "",
        "Growth & form",
        "variant planes height spread lean density variation",
    ),
    SEASON,
    section(
        Tab::Shape,
        "foliage",
        "Fern crown",
        "unfurl frondArch frondWidth",
    ),
    section(
        Tab::Material,
        "foliage",
        "Foliage",
        "leaf tips roughness veins spots variation",
    ),
    section(Tab::Lods, "", "Mesh detail", "game_level detail"),
    section(Tab::Lods, "", "Texture size", "resolution"),
];

/// Hold uncommitted JSON outside undo history. A valid Apply is one ordinary
/// draft edit. Changing a slider while the editor is hidden must not silently
/// overwrite a pending text edit when the editor is reopened.
pub(super) struct RawRecipe {
    source: Arc<Value>,
    text: String,
    dirty: bool,
    error: Option<String>,
}

impl RawRecipe {
    fn from_specimen(s: &Specimen) -> Self {
        Self {
            source: s.value.clone(),
            text: serde_json::to_string_pretty(&*s.value).expect("JSON settings"),
            dirty: false,
            error: None,
        }
    }

    fn read(&self) -> Result<Specimen, String> {
        let value: Value = serde_json::from_str(&self.text).map_err(|e| e.to_string())?;
        let options: procgena_flora::FloraOptions =
            procgena_core::recipe::from_value(value, "flora").map_err(|e| e.to_string())?;
        options.validate()?;
        let result = Specimen {
            kind: "flora",
            value: Arc::new(procgena_core::recipe::to_value(&options)),
        };
        result.validate()?;
        Ok(result)
    }

    fn show(&mut self, ui: &mut Ui, next: &mut Specimen) {
        if !self.dirty && self.source != next.value {
            *self = Self::from_specimen(next);
        }
        ui.horizontal_wrapped(|ui| {
            if ui.add_enabled(self.dirty, Button::new("Apply")).clicked() {
                match self.read() {
                    Ok(value) => {
                        *next = value;
                        *self = Self::from_specimen(next);
                    }
                    Err(e) => self.error = Some(e),
                }
            }
            if ui
                .button("Reload")
                .on_hover_text("Replace the text with the current draft")
                .clicked()
            {
                *self = Self::from_specimen(next);
            }
            if ui.button("Copy").clicked() {
                ui.ctx().copy_text(self.text.clone());
            }
        });
        if let Some(error) = &self.error {
            ui.colored_label(Color32::LIGHT_RED, error);
        } else if self.source != next.value {
            ui.colored_label(
                LIME,
                "Draft changed. Apply will replace the current settings.",
            );
        } else if self.dirty {
            ui.weak("Apply to update the specimen.");
        } else {
            ui.weak("Resolved flora recipe");
        }
        ScrollArea::vertical()
            .id_salt("recipe-json")
            .max_height((ui.available_height() - 46.).max(70.))
            .show(ui, |ui| {
                if ui
                    .add(
                        TextEdit::multiline(&mut self.text)
                            .code_editor()
                            .desired_rows(12)
                            .desired_width(ui.available_width()),
                    )
                    .changed()
                {
                    self.dirty = true;
                    self.error = None;
                }
            });
    }
}

// Optional controls adopt the selected leaf donor's field when enabled.
fn donor_default(next: &Specimen, info: &Value, key: &str, lo: f64, hi: f64) -> f64 {
    let donor = next.value["recipe"]["leafSource"]
        .as_str()
        .and_then(profile)
        .unwrap_or(info);
    let name = match key {
        "leafWidth" => "width",
        "leafBend" => "bend",
        "leafRibs" => "ribs",
        "leafTeeth" => "teeth",
        "leafLobes" => "lobes",
        "lobeDepth" => "depth",
        "leafPairs" => "pairs",
        "leafFingers" => "fingers",
        "needleBundle" => "tuft",
        "needleRise" => "rise",
        "scaleRows" => "rows",
        other => other,
    };
    donor["foliage"][name]
        .as_f64()
        .unwrap_or((lo + hi) * 0.5)
        .clamp(lo, hi)
}

/// Whether the plant `s` has settings for its wood as well as its foliage, as
/// trees and shrubs do. False if its species is unknown.
pub(super) fn is_woody(s: &Specimen) -> bool {
    s.value["recipe"]["species"]
        .as_str()
        .and_then(profile)
        .is_some_and(|info| info["settings"].get("leafSource").is_some())
}

pub(super) fn identity(ui: &mut Ui, item: &Draft, inspector: &mut Inspector) {
    let Some(info) = item.current.value["recipe"]["species"]
        .as_str()
        .and_then(profile)
    else {
        return;
    };
    let catalog = &info["catalogue"];
    trailing_row(ui, |ui| {
        super::super::library::favourite(ui, item);
        let raw = inspector.tab == Tab::Raw;
        if ui
            .selectable_label(raw, "JSON")
            .on_hover_text("Inspect and edit the resolved recipe")
            .clicked()
        {
            inspector.tab = if raw { Tab::Shape } else { Tab::Raw };
            inspector.search.clear();
            inspector.changed = false;
            inspector.inherited = false;
        }
        let latin = catalog["botanicalName"].as_str().unwrap_or_default();
        let recipe = &item.current.value["recipe"];
        let mut sources = Vec::new();
        for (key, name) in [("barkSource", "bark"), ("leafSource", "leaves")] {
            if let Some(source) = recipe[key]
                .as_str()
                .filter(|s| *s != "native" && *s != recipe["species"])
            {
                sources.push(format!("{source} {name}"));
            }
        }
        let name = if sources.is_empty() {
            latin.to_owned()
        } else {
            sources.join(" · ")
        };
        ui.add(Label::new(RichText::new(&name).italics().color(MUTED)).truncate())
            .on_hover_text(if name == latin {
                name
            } else {
                format!("{latin}\n{name}")
            });
    });
    if let Some(tags) = catalog["tags"].as_array() {
        let words = tags
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join("  ·  ");
        ui.add(Label::new(RichText::new(&words).size(12.).color(LIME)).truncate())
            .on_hover_text(&words);
    }
}

pub(super) fn show(
    ui: &mut Ui,
    inspector: &mut Inspector,
    pickers: &mut Pickers,
    key: &str,
    next: &mut Specimen,
    saved: &Specimen,
) {
    let Some(info) = next.value["recipe"]["species"].as_str().and_then(profile) else {
        return;
    };
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 3.;
        ui.spacing_mut().button_padding = vec2(6., 4.);
        for (tab, label) in [
            (Tab::Shape, "Shape"),
            (Tab::Material, "Material"),
            (Tab::Lods, "LODs"),
        ] {
            if ui
                .selectable_value(&mut inspector.tab, tab, label)
                .clicked()
            {
                inspector.search.clear();
                inspector.changed = false;
                inspector.inherited = false;
            }
        }
    });
    let query = inspector.search.trim().to_lowercase();
    let changed = inspector.changed || inspector.inherited;
    let filtered = changed || !query.is_empty();
    if inspector.tab == Tab::Raw && !filtered {
        inspector
            .raw
            .get_or_insert_with(|| RawRecipe::from_specimen(next))
            .show(ui, next);
        return;
    }
    let listed = inspector.listed_part(next);
    let id = (key, inspector.tab, listed, filtered);
    ui.spacing_mut().item_spacing.y = 4.;
    ScrollArea::vertical()
        .id_salt(("flora", id))
        .max_height((ui.available_height() - 46.).max(80.))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let mut found = false;
            let woody = is_woody(next);
            let sections = if woody { SECTIONS } else { PATCH_SECTIONS };
            let recipe = recipe(next);
            for section in sections {
                if !filtered && section.tab != inspector.tab {
                    continue;
                }
                // A search, Changed and Overrides cover both parts. Sections
                // without a part, such as the time of year, belong to the
                // whole plant.
                if !filtered
                    && !section.part.is_empty()
                    && listed.is_some_and(|part| part != section.part)
                {
                    continue;
                }
                let fields = section
                    .fields
                    .split_whitespace()
                    .filter(|&k| {
                        if (k == "variation" && filtered && !woody && section.tab == Tab::Material)
                            || !available(info, k)
                        {
                            return false;
                        }
                        // Leave out settings that would do nothing, unless one shows up among
                        // the changes, where it can be restored. A tree that decides on its
                        // stems itself says so in place of the slider.
                        let edited = changed && get(next, k) != get(saved, k);
                        if let Some(recipe) = &recipe
                            && !edited
                            && !has_effect(recipe, k)
                            && (k != "stems" || stems_note(recipe).is_none())
                        {
                            return false;
                        }
                        // These do nothing without the setting they go by.
                        let goes_by = match k {
                            "cutback" => Some("day"),
                            "siteDay" => Some("cutback"),
                            _ => None,
                        };
                        if get(next, k).is_null()
                            && goes_by.is_some_and(|other| get(next, other).is_null())
                        {
                            return false;
                        }
                        if changed && get(next, k) == get(saved, k) {
                            return false;
                        }
                        query.is_empty()
                            || format!("{} {} {k}", section.title, label(k))
                                .to_lowercase()
                                .contains(&query)
                    })
                    .collect::<Vec<_>>();
                if fields.is_empty() {
                    continue;
                }
                let count = fields
                    .iter()
                    .filter(|k| get(next, k) != get(saved, k))
                    .count();
                let title = heading(section, next, count, woody);
                CollapsingHeader::new(
                    RichText::new(title).strong().size(16.).color(if count > 0 {
                        LIME
                    } else {
                        TEXT
                    }),
                )
                .id_salt((id, section.title))
                .default_open(
                    !found
                        || matches!(
                            section.title,
                            "Bark" | "Foliage" | "Mesh detail" | "Texture size"
                        ),
                )
                .open(filtered.then_some(true))
                .show_unindented(ui, |ui| {
                    if !filtered && let Some(hint) = section_hint(section, next) {
                        ui.weak(hint);
                    }
                    for field in fields {
                        ui.push_id((key, field), |ui| {
                            row(ui, field, info, pickers, next, saved)
                        });
                    }
                    if !filtered {
                        let donor = match section.title {
                            "Bark" => Some(("barkSource", "Restore species bark")),
                            "Leaves" => Some(("leafSource", "Restore species leaves")),
                            _ => None,
                        };
                        if let Some((source, label)) = donor
                            && available(info, source)
                            && ui.small_button(label).clicked()
                        {
                            apply(next, source, "native".into());
                        }
                    }
                });
                ui.separator();
                found = true;
            }
            if !found {
                ui.weak(if changed {
                    "No matching changes"
                } else {
                    "No settings found"
                });
                if ui.button("Show all").clicked() {
                    inspector.clear();
                }
            }
        });
}

fn heading(section: &Section, next: &Specimen, count: usize, woody: bool) -> String {
    if count > 0 {
        return format!("{}  ·  {count}", section.title);
    }
    let r = &next.value["recipe"];
    match section.title {
        "Crown & branches" => {
            let used = |key| recipe(next).is_none_or(|recipe| has_effect(&recipe, key));
            if !used("branches") {
                section.title.to_string()
            } else if used("forks") {
                format!("Branches  ·  {} × {} forks", r["branches"], r["forks"])
            } else {
                format!("Branches  ·  {}", r["branches"])
            }
        }
        "Foliage" if woody => format!(
            "Foliage  ·  {:.2} density",
            r["density"].as_f64().unwrap_or_default()
        ),
        _ => section.title.to_string(),
    }
}

fn section_hint(section: &Section, next: &Specimen) -> Option<&'static str> {
    match section.title {
        "Leaves"
            if next.value["recipe"]["leafCard"]
                .as_str()
                .is_some_and(procgena_flora::authored_card) =>
        {
            Some("Choose a leaf source or profile to replace the authored card.")
        }
        "Bark"
            if next.value["bark_texture"]
                .as_str()
                .is_some_and(|s| !s.is_empty()) =>
        {
            Some("Choose a bark source or surface to replace the texture recipe.")
        }
        _ => None,
    }
}

fn available(info: &Value, k: &str) -> bool {
    if k == "game_level" {
        return true;
    }
    if k == "bark_texture" {
        return info["settings"].get("barkSource").is_some();
    }
    if k == "habit" && info["plantKind"] != "tree" {
        return false;
    }
    if info["settings"].get(k).is_none() {
        return false;
    }
    if info["settings"].get("leafSource").is_none()
        && !matches!(
            k,
            "detail" | "resolution" | "planes" | "variant" | "leaf" | "tips" | "bark"
        )
    {
        // Non-woody recipes inherit a common set of fields, but only a
        // subset controls the geometry and material for this asset type.
        return info["bounds"].get(k).is_some();
    }
    true
}

/// The settings of the plant, or `None` if they don't make a recipe.
fn recipe(s: &Specimen) -> Option<Recipe> {
    serde_json::from_value(s.value["recipe"].clone()).ok()
}

/// What decides how many stems a tree has, in short and in full, if the Stems setting doesn't.
fn stems_note(recipe: &Recipe) -> Option<(&'static str, &'static str)> {
    match stem_count(&recipe.species) {
        StemCount::Branches => Some((
            "Set by Branches",
            "Each branch of this tree is a stem of its own. Change Branches to grow more or fewer.",
        )),
        StemCount::Species { varies: true } => Some((
            "Set by species and seed",
            "This species decides how many stems it has, and the number also changes with the seed.",
        )),
        StemCount::Species { varies: false } => Some((
            "Set by the species",
            "This species decides how many stems it has.",
        )),
        StemCount::Recipe
            if recipe.habit == "pollarded"
                && recipe.stem_form == "slender"
                && !has_effect(recipe, "stems") =>
        {
            Some((
                "One, as it is pollarded",
                "Pollarding leaves one slender stem. Full trunks can still be more than one.",
            ))
        }
        StemCount::Recipe => None,
    }
}

fn label(key: &str) -> String {
    match key {
        "game_level" => "Game level".into(),
        "bark_texture" => "Texture recipe".into(),
        "curveRes" => "Curve detail".into(),
        "ringRes" => "Ring detail".into(),
        "detail" => "Full detail".into(),
        "shape" => "Leaf profile".into(),
        "leafSource" => "Leaf source".into(),
        "barkSource" => "Bark source".into(),
        "barkType" => "Surface".into(),
        "radius" => "Base radius".into(),
        "planes" => "Card layout".into(),
        "forks" => "Forks per limb".into(),
        "lift" => "Upward growth".into(),
        "variant" => "Growth variant".into(),
        "start" => "Crown start".into(),
        "habit" => "Growth form".into(),
        "heightMode" => "Height mode".into(),
        "density" => "Leaf density".into(),
        "leaf" => "Leaf colour".into(),
        "tips" => "Tips".into(),
        "leafCard" => "Leaf card".into(),
        "bark" => "Bark colour".into(),
        "youngBark" => "Young bark".into(),
        "resolution" => "Foliage".into(),
        "barkResolution" => "Bark".into(),
        "cutback" => "Cut back on".into(),
        "siteDay" => "Local day".into(),
        "cutBranches" => "Side branches".into(),
        "cutColour" => "Cut wood colour".into(),
        "heightCap" => "Prune to height".into(),
        "widthCap" => "Prune to width".into(),
        "depthCap" => "Prune to depth".into(),
        "leafLow" => "Leaves from".into(),
        "leafHigh" => "Leaves up to".into(),
        _ => {
            let mut text = String::new();
            for (i, c) in key.chars().enumerate() {
                if i == 0 {
                    text.push(c.to_ascii_uppercase());
                } else if c == '_' {
                    text.push(' ');
                } else {
                    if c.is_ascii_uppercase() {
                        text.push(' ');
                    }
                    text.push(c.to_ascii_lowercase());
                }
            }
            text
        }
    }
}

fn get<'a>(s: &'a Specimen, k: &str) -> &'a Value {
    match k {
        "game_level" | "bark_texture" => &s.value[k],
        _ => &s.value["recipe"][k],
    }
}

pub(super) fn apply(next: &mut Specimen, key: &str, value: Value) {
    let data = Arc::make_mut(&mut next.value);
    if matches!(key, "barkSource" | "barkType") {
        data["bark_texture"] = "".into();
    }
    if matches!(key, "game_level" | "bark_texture") {
        if key == "game_level" && value != "full" {
            data["recipe"]["detail"] = "balanced".into();
        }
        data[key] = value;
        return;
    }
    if key == "detail" && value != "balanced" {
        data["game_level"] = "full".into();
    }
    let r = &mut data["recipe"];
    if matches!(key, "leafSource" | "shape") && r.get("leafCard").is_some_and(|c| c != "native") {
        r["leafCard"] = "native".into();
        native_leaf_colours(r);
        if r["leafSize"].as_f64().is_some_and(|n| n > 0.8) {
            r["leafSize"] = 0.8.into();
        }
    }
    if matches!(key, "leafSource" | "barkSource") {
        let species = if value == "native" {
            &r["species"]
        } else {
            &value
        };
        if let Some(donor) = species.as_str().and_then(profile) {
            for k in donor_keys(key) {
                r[k] = donor["settings"][k].clone();
            }
            if key == "leafSource" {
                r["shape"] = donor["settings"]["shape"].clone();
            }
        }
    }
    if key == "shape" && r.get("leafSource").is_some() {
        r["leafSource"] = "native".into();
        if let Some(host) = r["species"].as_str().and_then(profile) {
            for field in donor_keys("leafSource") {
                r[field] = host["settings"][field].clone();
            }
        }
    }
    if key == "leafCard"
        && let Some(size) = r["leafSize"].as_f64()
    {
        let limit = if value == "native" { 0.8 } else { 0.9 };
        r["leafSize"] = size.clamp(0.04, limit).into();
    }
    if key == "leafCard" {
        if value == "native" {
            native_leaf_colours(r);
        } else {
            // The leaf colours tint an authored card, so white shows its own.
            for colour in ["leaf", "tips"] {
                r[colour] = "#ffffff".into();
            }
        }
    }
    r[key] = value;
}

/// Gives the leaves of `recipe` the colours that its species has.
fn native_leaf_colours(recipe: &mut Value) {
    if let Some(host) = recipe["species"].as_str().and_then(profile) {
        for colour in ["leaf", "tips"] {
            recipe[colour] = host["settings"][colour].clone();
        }
    }
}

// Days of the year that the date settings start on when they are switched on.
const MIDSUMMER: f64 = 180.;
const EARLY_SPRING: f64 = 79.;

/// Whether the setting is a day of the year, from 1 to 365.
fn is_day(key: &str) -> bool {
    matches!(key, "day" | "cutback" | "siteDay")
}

const MONTHS: [(&str, u32); 12] = [
    ("Jan", 31),
    ("Feb", 28),
    ("Mar", 31),
    ("Apr", 30),
    ("May", 31),
    ("Jun", 30),
    ("Jul", 31),
    ("Aug", 31),
    ("Sep", 30),
    ("Oct", 31),
    ("Nov", 30),
    ("Dec", 31),
];

/// A day of the year as a date, such as `15 May` for 135. Days outside the year give its first
/// or last date.
fn date(day: u32) -> String {
    let mut left = day.clamp(1, 365);
    for (month, days) in MONTHS {
        if left <= days {
            return format!("{left} {month}");
        }
        left -= days;
    }
    unreachable!("the months have 365 days")
}

/// The day of the year for a date like `15 May`, `may 15` or the number of the day itself.
fn parse_date(text: &str) -> Option<u32> {
    let words: Vec<_> = text.split_whitespace().collect();
    let (day, month) = match words[..] {
        [day] => return day.parse().ok(),
        [a, b] if a.starts_with(char::is_numeric) => (a, b),
        [a, b] => (b, a),
        _ => return None,
    };
    let month = month.to_lowercase();
    let index = MONTHS
        .iter()
        .position(|(name, _)| month.starts_with(&name.to_lowercase()))?;
    let day: u32 = day.parse().ok()?;
    let before: u32 = MONTHS[..index].iter().map(|(_, days)| days).sum();
    (1..=MONTHS[index].1).contains(&day).then_some(before + day)
}

fn row(
    ui: &mut Ui,
    key: &str,
    info: &Value,
    pickers: &mut Pickers,
    next: &mut Specimen,
    saved: &Specimen,
) {
    let current = get(next, key);
    let altered = current != get(saved, key);
    let mut value = current.clone();
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.), Sense::hover());
    let split = rect.left() + (rect.width() * 0.37).clamp(80., 150.);
    let reset = rect.right() - RESTORE_SIZE;
    let mut cell = |a: f32, b: f32| {
        let rect = Rect::from_x_y_ranges(a..=b, rect.y_range());
        let mut field = ui.new_child(
            UiBuilder::new()
                .max_rect(rect)
                .layout(Layout::left_to_right(Align::Center)),
        );
        field.shrink_clip_rect(rect.expand(1.));
        field.spacing_mut().item_spacing.x = 4.;
        field.spacing_mut().button_padding = vec2(4., 3.);
        field
    };
    let recipe = &next.value["recipe"];
    let authored = recipe["detail"] != "sprigs"
        && recipe["leafCard"]
            .as_str()
            .is_some_and(procgena_flora::authored_card);
    let title = match (key, info["plantKind"].as_str()) {
        ("leafSize", _) if authored => "Card size".to_owned(),
        ("leafSize", _) => "Leaf scale".to_owned(),
        ("tips", Some("fern")) => "New growth".to_owned(),
        ("tips", Some("flower")) => "Flower colour".to_owned(),
        ("tips", Some("grass")) => "Seed heads".to_owned(),
        ("tips", Some("crop")) => "Produce".to_owned(),
        _ => label(key),
    };
    let hint = match key {
        "habit" => "Apply an age, growth habit or weather condition to the current tree",
        "leafSource" => "Borrow the blade, shape and arrangement from another species",
        "barkSource" => "Borrow the bark colours and structure from another species",
        "leafSize" if authored => "Length of the authored foliage card in metres",
        "leafSize" => "Scale of generated leaves relative to the plant’s height",
        "variant" => "Species-specific growth form",
        "heightMode" => {
            "Natural changes the proportions as the plant grows. Uniform scales all dimensions together."
        }
        "surfaceRoots" => "Extend exposed roots and their forks from the trunk flare",
        "peelLift" | "peelAmount" => {
            "Applies to paper, scroll, ribbon, fibrous, stringybark and shaggy bark"
        }
        "start" => "Fraction of the stem below the crown",
        "stems" => "How many stems the tree has, up to its number of branches",
        "crook" => "How much branches turn at random as they grow. Stems turn the least.",
        "crownDome" => {
            "How far the crown is rounded off. At zero, branches end wherever they grow to."
        }
        "stemAngle" => "Maximum angle of the stems from vertical",
        "stemSpacing" if info["plantKind"] == "tree" => {
            "Distance between neighbouring stems. At zero they share one base."
        }
        "stemSpacing" => {
            "Distance between neighbouring stems. Raise it to spread the shrub like ground cover."
        }
        "stemForm" if info["plantKind"] == "tree" => {
            "Slender stems lean out with a part of the crown each. Full trunks are as thick as a single one and share the crown."
        }
        "stemForm" => {
            "Wands are long stems that hardly fork. Forks per limb sets how many short leafy branches each has."
        }
        "newGrowth" => "How bright and yellow the young leaves are at the ends of wands",
        "cutHeight" => "Height at which the stems are sawn off. Set to zero to leave them whole.",
        "cutAngle" => "Slope of the cut from level",
        "cutBranches" => "Keep or clear the branches that grow below the cut",
        "cutWeathering" => "How grey and cracked the cut wood is",
        "regrowthYears" => "Years of new shoots since the cut",
        "heightCap" | "widthCap" | "depthCap" => {
            "Size of the box that the plant is pruned to. Set to zero to leave this side free."
        }
        "vigour" => "How well the plant grows. Weak plants are smaller and thinner.",
        "leafLow" | "leafHigh" => {
            "Leafy twigs grow only between these two shares of the plant’s height. The trunk and main limbs stay."
        }
        "shoots" => "Shoots per fork. Set to zero for the species default.",
        "day" => {
            "Draw the plant as it looks on this day: in bud, in flower, in fruit, in autumn colour or bare. Without a day, it shows everything at its best."
        }
        "cutback" => "Cut last year’s dead stems down to stubble on this day in spring",
        "siteDay" => {
            "The day where the plant grows, if the plant is ahead of its neighbours or behind them. It decides whether the dead stems are cut yet."
        }
        "bark_texture" => "Select a texture recipe or use the species bark settings",
        "leafCard" => "The species’ own leaves, or the leaves and colours in a picture",
        "detail" => "Sprigs and Close-up model every leaf. Balanced draws leaves as cut-out cards.",
        _ => &title,
    };
    cell(rect.left(), split)
        .add(Label::new(RichText::new(&title).color(if altered { LIME } else { TEXT })).truncate())
        .on_hover_text(format!("{hint}\n{key}"));
    let mut field = cell(split + 4., reset - 4.);
    let recipe = (key == "stems").then(|| self::recipe(next)).flatten();
    if key == "bark_texture" {
        bark_picker(&mut field, pickers, &mut value);
    } else if let Some((short, full)) = recipe.as_ref().and_then(stems_note) {
        field
            .add(Label::new(RichText::new(short).weak()).truncate())
            .on_hover_text(full);
    } else if let Some(bounds) = info["bounds"][key].as_array() {
        let lo = bounds[0].as_f64().unwrap();
        let hi = if key == "leafSize"
            && next.value["recipe"]["leafCard"]
                .as_str()
                .is_some_and(procgena_flora::authored_card)
        {
            0.9
        } else if let Some(recipe) = &recipe {
            most_stems(recipe).into()
        } else {
            bounds[1].as_f64().unwrap()
        };
        if info["settings"][key].is_null() {
            let mut on = !value.is_null();
            if field
                .checkbox(&mut on, "")
                .on_hover_text(if is_day(key) {
                    "Choose a day"
                } else {
                    "Override species value"
                })
                .changed()
            {
                let n = match key {
                    "day" => MIDSUMMER,
                    "cutback" => EARLY_SPRING,
                    "siteDay" => get(next, "day").as_f64().unwrap_or(MIDSUMMER),
                    _ => donor_default(next, info, key, lo, hi),
                };
                value = if !on {
                    Value::Null
                } else if is_integer(key) {
                    (n.round() as i64).into()
                } else {
                    n.into()
                };
            }
        }
        if let Some(mut n) = value.as_f64() {
            let percent = key == "leafOpacity";
            let multiplier = if percent { 100. } else { 1. };
            n *= multiplier;
            if key == "stems" {
                // The recipe may ask for more than the tree can grow.
                n = n.min(hi);
            }
            let integer = is_integer(key);
            let suffix = match key {
                "height" | "radius" | "stemSpacing" => " m",
                "cutHeight" | "heightCap" | "widthCap" | "depthCap" => " m",
                "leafSize" if authored => " m",
                "leafOpacity" => "%",
                "curveRes" | "ringRes" | "barkScale" | "grooveScale" => "×",
                "stemAngle" | "windAngle" | "cutAngle" => "°",
                _ => "",
            };
            let step = if integer || percent || matches!(key, "stemAngle" | "windAngle") {
                1.
            } else if matches!(
                key,
                "height" | "radius" | "leafSize" | "tipRadius" | "stemSpacing"
            ) {
                0.001
            } else {
                0.01
            };
            field.spacing_mut().interact_size = vec2(53., 22.);
            field.spacing_mut().slider_width = (field.available_width() - 58.).max(18.);
            let mut slider = Slider::new(&mut n, lo * multiplier..=hi * multiplier)
                .clamping(SliderClamping::Edits)
                .step_by(step)
                .max_decimals(if integer { 0 } else { 3 })
                .suffix(suffix)
                .update_while_editing(false);
            if is_day(key) {
                slider = slider
                    .custom_formatter(|day, _| date(day as u32))
                    .custom_parser(|text| parse_date(text).map(f64::from));
            }
            if field.add(slider).changed() {
                value = if integer {
                    (n.round() as i64).into()
                } else {
                    (n / multiplier).clamp(lo, hi).into()
                };
            }
        } else {
            field.weak(match key {
                "day" => "Any, at its best",
                "cutback" => "Never",
                "siteDay" => "Same as the plant’s",
                _ => "Species default",
            });
        }
    } else if value.as_str().is_some_and(|s| s.starts_with('#')) {
        widgets::colour(&mut field, &mut value, false);
        field.weak(value.as_str().unwrap_or_default());
    } else {
        let levels = [
            Value::from("full"),
            Value::from("game"),
            Value::from("mobile"),
        ];
        let values = match key {
            "variant" | "habit" => info["catalogue"]["variants"].as_array().map(Vec::as_slice),
            "game_level" => Some(levels.as_slice()),
            _ => info["choices"][key]
                .as_array()
                .map(Vec::as_slice)
                .or_else(|| choices(key)),
        };
        // Show `sprigs` in the detail menu only for species that support it.
        let sprigs = next.value["recipe"]["species"]
            .as_str()
            .is_some_and(has_sprigs);
        let details: Vec<_> = choices("detail")
            .into_iter()
            .flatten()
            .filter(|v| sprigs || **v != "sprigs")
            .cloned()
            .collect();
        let values = if key == "detail" {
            Some(details.as_slice())
        } else {
            values
        };
        if let Some(values) = values {
            enum_picker(&mut field, &mut value, values);
        }
    }
    if altered && restore(&mut cell(reset, rect.right())) {
        value = get(saved, key).clone();
    }
    if value != *current {
        apply(next, key, value);
    }
}

fn choice_label(v: &Value) -> String {
    match v.as_str() {
        Some("native") => "Native".into(),
        Some("trunks") => "Full trunks".into(),
        Some("legacy") => "Uniform scaling".into(),
        Some("natural") => "Natural".into(),
        Some("closeup") => "Close-up".into(),
        Some(s) if s.contains(' ') || s.starts_with(char::is_uppercase) => s.into(),
        Some(s) => label(s),
        None if v == 0 => "Automatic".into(),
        None => v.to_string(),
    }
}

fn enum_picker(ui: &mut Ui, value: &mut Value, options: &[Value]) {
    ComboBox::from_id_salt("option")
        .width(ui.available_width())
        .selected_text(choice_label(value))
        .truncate()
        .show_ui(ui, |ui| {
            let query = if options.len() > 20 {
                search_picker(ui, "Filter options")
            } else {
                String::new()
            };
            for opt in options {
                if !query.is_empty() && !choice_label(opt).to_lowercase().contains(&query) {
                    continue;
                }
                if ui
                    .selectable_label(value == opt, choice_label(opt))
                    .clicked()
                {
                    *value = opt.clone();
                }
            }
        });
}

/// Picks the bark texture `value` names, or the species' own bark when it is
/// empty.
fn bark_picker(ui: &mut Ui, pickers: &mut Pickers, value: &mut Value) {
    let library = pickers.library;
    let suggested = || {
        library
            .pickable("texture")
            .map(|(entry, _)| entry)
            .filter(|entry| entry.group == "Bark" || entry.layer == Layer::Project)
            .map(recipe_id)
            .collect()
    };
    let choice = pickers.texture(
        ui,
        Id::new("flora bark"),
        value.as_str().filter(|key| !key.is_empty()),
        Current::Extra(0),
        || {
            Scope::new("Bark", &["texture"])
                .limit(Limit::Suggest(suggested()))
                .extra("Species bark")
        },
    );
    match choice {
        Some(Choice::Recipe(id)) => {
            if let Some(entry) = library.entry(&id) {
                *value = library.reference(entry).into();
            }
        }
        Some(Choice::Extra(_)) => *value = "".into(),
        None => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_read_back_from_their_dates() {
        assert_eq!(date(1), "1 Jan");
        assert_eq!(date(135), "15 May");
        assert_eq!(date(365), "31 Dec");
        for day in 1..=365 {
            assert_eq!(parse_date(&date(day)), Some(day));
        }
        assert_eq!(parse_date("may 15"), Some(135));
        assert_eq!(parse_date("15 September"), Some(258));
        assert_eq!(parse_date("200"), Some(200));
        assert_eq!(parse_date("31 Feb"), None);
        assert_eq!(parse_date("soon"), None);
    }
}
