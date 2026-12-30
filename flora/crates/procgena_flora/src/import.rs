//! TreeGen v1 imports and strict native recipe resolution.
use crate::{FloraOptions, Recipe};
use procgena_core::ContentHasher;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Map, Value, json};
use std::sync::LazyLock;

static DATA: LazyLock<Value> = LazyLock::new(|| {
    let mut data: Value = serde_json::from_str(include_str!("../data/profiles.json"))
        .expect("embedded TreeGen profiles");
    // Extend the native editor's tree controls without changing the upstream data.
    data["options"]["branching"] = json!(["native", "continuation"]);
    data["options"]["detail"]
        .as_array_mut()
        .unwrap()
        .push(json!(crate::sprigs::DETAIL));
    data["profiles"]["Bigleaf Maple"]["settings"]["branching"] = json!("native");
    // Golden wattles have long, sickle-shaped leaves that taper at both ends.
    let wattle = data["profiles"]["Golden Wattle"]["foliage"]
        .as_object_mut()
        .unwrap();
    wattle.insert("form".into(), json!("lance"));
    wattle.insert("width".into(), json!(0.125));
    wattle.insert("bend".into(), json!(0.47));
    wattle.insert("lengthScale".into(), json!(1.9));
    // Salmonberry has large leaves of three toothed leaflets, and small flowers.
    let salmonberry = &mut data["profiles"]["Salmonberry"];
    salmonberry["foliage"]["lengthScale"] = json!(1.5);
    salmonberry["shrub"]["flowerScale"] = json!(0.38);
    // Leaves with toothed leaflets: half their width, as a fraction of their length, and
    // their pairs of leaflets.
    for (species, width, pairs) in [
        ("Dog Rose", 0.33, 3),
        ("Japanese Rose", 0.32, 4),
        ("Red Elderberry", 0.43, 3),
        ("American Elderberry", 0.4, 3),
        ("Staghorn Sumac", 0.29, 9),
        ("European Rowan", 0.27, 7),
        ("American Mountain Ash", 0.31, 7),
        ("Boxelder", 0.41, 2),
        ("Service Tree", 0.25, 7),
        ("Golden Rain Tree", 0.31, 5),
    ] {
        let foliage = &mut data["profiles"][species]["foliage"];
        foliage["width"] = json!(width);
        foliage["pairs"] = json!(pairs);
    }
    // The same width for leaves with blunt lobes.
    for (species, width) in [
        ("Red Flowering Currant", 0.47),
        ("Guelder Rose", 0.51),
        ("American Cranberrybush", 0.51),
        ("Common Ninebark", 0.46),
    ] {
        data["profiles"][species]["foliage"]["width"] = json!(width);
    }
    // Length of the largest leaflet or lobe of these small plants, as a fraction of the
    // plant's height, and how matt they are.
    for (species, length, roughness) in [
        ("Red Raspberry", 0.085, 0.72),
        ("Blackberry Bramble", 0.09, 0.6),
        ("Wild Strawberry", 0.36, 0.7),
        ("Blackcurrant", 0.057, 0.62),
        ("Redcurrant", 0.052, 0.62),
        ("Gooseberry", 0.042, 0.62),
        ("Cloudberry", 0.21, 0.72),
    ] {
        let profile = &mut data["profiles"][species];
        profile["nature"]["width"] = json!(length);
        profile["nature"]["foldedLeaves"] = json!(true);
        profile["settings"]["roughness"] = json!(roughness);
    }
    for species in ["Garden Rose", "Grapevine"] {
        data["profiles"][species]["nature"]["foldedLeaves"] = json!(true);
    }
    data["options"]["leafCard"] = json!(
        std::iter::once("native")
            .chain(crate::LEAF_KINDS)
            .collect::<Vec<_>>()
    );
    data["integers"]
        .as_array_mut()
        .unwrap()
        .extend(["stems", "shoots", "day", "cutback", "siteDay"].map(Value::from));
    data["nullable"]
        .as_array_mut()
        .unwrap()
        .extend(["day", "cutback", "siteDay"].map(Value::from));
    data["nullable"].as_array_mut().unwrap().extend(
        [
            "stemHeight",
            "branchGirth",
            "forkAngle",
            "forkLength",
            "crownDome",
        ]
        .map(Value::from),
    );
    let mut ranges = data["bounds"].take();
    for family in ranges.as_object_mut().unwrap().values_mut() {
        for key in ["day", "cutback", "siteDay"] {
            family[key] = json!([1, 365]);
        }
    }
    ranges["tree"]["stems"] = json!([1, 16]);
    ranges["tree"]["stemAngle"] = json!([0, 90]);
    ranges["tree"]["shoots"] = json!([0, 12]);
    ranges["tree"]["crook"] = json!([0, 1]);
    ranges["tree"]["stemHeight"] = json!([0.05, 0.97]);
    ranges["tree"]["leaderGirth"] = json!([0, 0.9]);
    ranges["tree"]["branchGirth"] = json!([0.1, 1]);
    ranges["tree"]["forkAngle"] = json!([0, 120]);
    ranges["tree"]["forkLength"] = json!([0.1, 1.2]);
    ranges["tree"]["crownDome"] = json!([0, 1]);
    ranges["tree"]["barkDrift"] = json!([0, 1]);
    ranges["shrub"]["stemSpacing"] = json!([0, 0.6]);
    ranges["shrub"]["newGrowth"] = json!([0, 1]);
    data["options"]["stemForm"] = json!(["native", "wand"]);
    let native = json!({"stems": 1, "stemAngle": 20, "shoots": 0, "leafCard": "native"});
    let boughs = json!({
        "crook": 0, "stemHeight": null, "leaderGirth": 0, "branchGirth": null,
        "forkAngle": null, "forkLength": null, "crownDome": null, "barkDrift": 1,
    });
    for (species, profile) in data["profiles"].as_object_mut().unwrap() {
        if profile["plantKind"] == "tree" {
            profile["settings"]
                .as_object_mut()
                .unwrap()
                .extend(native.as_object().unwrap().clone());
        }
        if grows_boughs(profile) {
            profile["settings"]
                .as_object_mut()
                .unwrap()
                .extend(boughs.as_object().unwrap().clone());
        }
        // Shrubs whose stems grow from one swollen base can't spread them.
        if profile["plantKind"] == "shrub" && !profile["shrub"]["caudex"].is_number() {
            profile["settings"]["stemSpacing"] = json!(0);
            if !grows_canes(species) {
                profile["settings"]["stemForm"] = json!("native");
                profile["settings"]["newGrowth"] = json!(0);
            }
        }
        // Plants with a calendar can be drawn on any day of the year.
        let days = [
            ("day", crate::has_calendar(species)),
            ("cutback", crate::has_dead_stems(species)),
            ("siteDay", crate::has_dead_stems(species)),
        ];
        for (key, _) in days.into_iter().filter(|(_, applies)| *applies) {
            profile["settings"][key] = Value::Null;
        }
        // Use `closeup` by default so grasses, flowers, crops and ferns have shaped leaves.
        if profile["settings"]["planes"].is_string() {
            profile["settings"]["detail"] = json!("closeup");
        }
        // Trees and shrubs have shaped leaves too.
        if crate::sprigs::suits(profile) {
            profile["settings"]["detail"] = json!(crate::sprigs::DETAIL);
        }
        let family = profile["settings"]["asset"]
            .as_str()
            .unwrap_or_else(|| profile["plantKind"].as_str().unwrap());
        let mut bounds = ranges[family].clone();
        bounds
            .as_object_mut()
            .unwrap()
            .retain(|key, _| profile["settings"].get(key).is_some());
        profile["bounds"] = bounds;
    }
    data
});

#[derive(Debug)]
pub struct Import {
    pub options: FloraOptions,
    pub diagnostics: Vec<String>,
    pub omitted_shader: bool,
}
/// Exact upstream name, controls, catalogue metadata and growth profile.
pub fn profile(name: &str) -> Option<&'static Value> {
    DATA["profiles"].get(name)
}

/// Whether a shrub sends up tall canes from its base, with leaves all along them. These
/// species have no `stemForm` or `newGrowth` setting.
pub fn grows_canes(species: &str) -> bool {
    matches!(
        species,
        "Serviceberry"
            | "Staghorn Sumac"
            | "Common Ninebark"
            | "American Elderberry"
            | "Black Chokeberry"
            | "Winterberry"
    )
}

// Whether a plant is a tree with ordinary limbs, forks and shoots along its stems. Palms, trees
// that end in rosettes and those whose stems split into arms first, such as gums, are not.
fn grows_boughs(profile: &Value) -> bool {
    let crown = &profile["crown"];
    let palm = profile["frond"].is_object()
        || matches!(
            profile["settings"]["shape"].as_str(),
            Some("frond" | "pleated" | "paddle")
        );
    let own = ["draw", "tuft", "rosette"]
        .iter()
        .any(|key| !crown[key].is_null());
    profile["plantKind"] == "tree" && !palm && !own && !profile["scaffold"].is_object()
}

/// All canonical botanical names in this release, excluding aliases and scenery.
pub fn species() -> impl Iterator<Item = &'static str> {
    DATA["profiles"]
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
}

/// Returns the choices for a TreeGen setting such as `detail`, or `None` if the key
/// has no list of choices. Variants depend on the species. Check [`has_sprigs`](crate::has_sprigs)
/// before offering `sprigs` for a particular species.
pub fn choices(key: &str) -> Option<&'static [Value]> {
    DATA["options"][key].as_array().map(Vec::as_slice)
}

/// Controls copied by a TreeGen barkSource or leafSource selection.
pub fn donor_keys(source: &str) -> impl Iterator<Item = &'static str> {
    let keys = match source {
        "barkSource" => DATA["barkKeys"].as_array(),
        "leafSource" => DATA["bladeKeys"].as_array(),
        _ => None,
    };
    keys.into_iter().flatten().filter_map(Value::as_str)
}

pub fn is_integer(key: &str) -> bool {
    DATA["integers"]
        .as_array()
        .unwrap()
        .iter()
        .any(|k| k == key)
}

fn require_profile(name: &str) -> Result<&'static Value, String> {
    profile(name).ok_or_else(|| format!("Unsupported recipe.species {name:?}"))
}
fn name(v: &Value) -> Result<&str, String> {
    v["species"]
        .as_str()
        .ok_or_else(|| "Expected recipe.species".to_owned())
}
fn normalized(v: &Recipe) -> Value {
    let mut value = serde_json::to_value(v).expect("recipe");
    let defaults = &DATA["profiles"][&v.species]["settings"];
    value
        .as_object_mut()
        .unwrap()
        .retain(|key, _| key != "seed" && defaults.get(key).is_some());
    value
}
pub(super) fn serialize_recipe<S: Serializer>(recipe: &Recipe, s: S) -> Result<S::Ok, S::Error> {
    normalized(recipe).serialize(s)
}
pub(super) fn deserialize_recipe<'de, D: Deserializer<'de>>(d: D) -> Result<Recipe, D::Error> {
    let input = Value::deserialize(d)?;
    let defaults = &require_profile(name(&input).map_err(serde::de::Error::custom)?)
        .map_err(serde::de::Error::custom)?["settings"];
    let mut settings = defaults.clone();
    settings.as_object_mut().unwrap().remove("seed");
    for (key, v) in input.as_object().unwrap() {
        if settings.get(key).is_none() {
            return Err(serde::de::Error::custom(format!(
                "unsupported recipe.{key}"
            )));
        }
        settings[key] = v.clone();
    }
    let mut recipe: Recipe = serde_json::from_value(settings).map_err(serde::de::Error::custom)?;

    if input.get("detail").is_none() {
        recipe = or_cards(recipe);
    }
    Ok(recipe)
}

// Some settings show leaves that sprigs can't. A recipe that has sprigs only by default
// then gets leaf cards instead.
fn or_cards(recipe: Recipe) -> Recipe {
    if crate::sprigs::fit(&recipe) {
        return recipe;
    }
    recipe.with_cards()
}
pub(super) fn hash(recipe: &Recipe, h: &mut ContentHasher) {
    // Use the same order even when a consumer enables serde_json's preserve_order.
    let effective = normalized(recipe);
    let mut fields: Vec<_> = effective.as_object().unwrap().iter().collect();
    fields.sort_unstable_by_key(|(name, _)| *name);
    for (key, v) in fields {
        // Adding optional native controls must not reseed existing pools.
        if matches!(
            key.as_str(),
            "stems"
                | "stemAngle"
                | "stemSpacing"
                | "stemForm"
                | "newGrowth"
                | "shoots"
                | "crook"
                | "stemHeight"
                | "leaderGirth"
                | "branchGirth"
                | "forkAngle"
                | "forkLength"
                | "crownDome"
                | "barkDrift"
                | "leafCard"
                | "branching"
                | "day"
                | "cutback"
                | "siteDay"
                | "cutHeight"
                | "cutAngle"
                | "cutBranches"
                | "cutColour"
                | "cutWeathering"
                | "regrowthYears"
                | "heightCap"
                | "widthCap"
                | "depthCap"
                | "vigour"
                | "leafLow"
                | "leafHigh"
        ) && (v == &DATA["profiles"][&recipe.species]["settings"][key]
            || (v.is_number()
                && v.as_f64() == DATA["profiles"][&recipe.species]["settings"][key].as_f64()))
        {
            continue;
        }
        h.write_str(key);
        match v {
            Value::Number(n) => h.write_f64(n.as_f64().unwrap()),
            Value::String(s) => h.write_str(s),
            Value::Null => h.write_str("null"),
            _ => unreachable!(),
        }
    }
}
fn check_field(key: &str, value: &Value, profile: &Value, authored: bool) -> bool {
    if key == "leafSize" && authored {
        return value.as_f64().is_some_and(|x| (0.04..=0.9).contains(&x));
    }
    let default = &profile["settings"][key];
    if value == default || (value.is_number() && value.as_f64() == default.as_f64()) {
        return true;
    }
    if value.is_null() {
        return DATA["nullable"]
            .as_array()
            .unwrap()
            .iter()
            .any(|k| k == key);
    }
    if let Some(range) = profile["bounds"][key].as_array() {
        return value.as_f64().is_some_and(|n| {
            n >= range[0].as_f64().unwrap()
                && n <= range[1].as_f64().unwrap()
                && (n.fract() == 0. || !is_integer(key))
        });
    }
    if key == "variant" {
        return profile["catalogue"]["variants"]
            .as_array()
            .is_some_and(|values| values.contains(value));
    }
    if let Some(values) = choices(key) {
        return values.iter().any(|choice| {
            value == choice || (value.is_number() && value.as_f64() == choice.as_f64())
        });
    }
    default.as_str().is_some_and(|s| s.starts_with('#'))
        && value.as_str().is_some_and(|text| {
            text.len() == 7
                && text.starts_with('#')
                && text[1..].bytes().all(|c| c.is_ascii_hexdigit())
        })
}

pub(super) fn validate(p: &Recipe) -> Result<(), String> {
    let info = require_profile(&p.species)?;
    if p.asset != info["settings"]["asset"].as_str().unwrap_or_default() {
        return Err(format!("Unsupported recipe.asset for {}", p.species));
    }
    for (key, v) in normalized(p).as_object().unwrap() {
        if !check_field(key, v, info, p.uses_card()) {
            return Err(format!("Unsupported recipe.{key} = {v}"));
        }
    }
    crate::sprigs::validate(p)
}

/// Read a TreeGen plant project or a sparse API recipe without touching the input file.
/// Report unsupported fields together so callers can reject them before editing.
pub fn import_treegen(text: &str) -> Result<Import, String> {
    read(text, false)
}

/// Read a saved plant's base recipe even when the editor applied a custom
/// shader. Callers must surface the omission before accepting the draft.
pub fn import_treegen_base(text: &str) -> Result<Import, String> {
    read(text, true)
}

// TreeGen keeps the day of a plant and that of its spring cut together in `phenology`, and
// passes over those that don't apply to the plant.
fn read_dates(
    dates: &Value,
    info: &Value,
    input: &mut Map<String, Value>,
    diagnostics: &mut Vec<String>,
) -> Result<(), String> {
    if matches!(dates, Value::Null | Value::Bool(false)) {
        return Ok(());
    }
    if !dates["day"].is_number() {
        return Err("Expected a number at recipe.phenology.day".into());
    }
    for key in ["day", "cutback", "siteDay"] {
        let value = match &dates[key] {
            Value::Null | Value::Bool(false) => continue,
            // The usual day of the cut is 20 March.
            Value::Bool(true) if key == "cutback" => json!(79),
            value => value.clone(),
        };
        if info["settings"].get(key).is_some() {
            input.insert(key.into(), value);
        } else {
            diagnostics.push(format!(
                "Ignored recipe.phenology.{key}, which doesn't change this plant"
            ));
        }
    }
    Ok(())
}

fn read(text: &str, allow_base: bool) -> Result<Import, String> {
    if text.len() > 3 * 1024 * 1024 {
        return Err("TreeGen project exceeds 3 MiB".into());
    }
    let mut input: Map<String, Value> = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let saved = input.remove("kind");
    if saved.as_ref().is_some_and(|k| k != "treegen-plant") {
        return Err("Expected kind treegen-plant".into());
    }
    if input.remove("version").is_some_and(|v| v != 1) {
        return Err("Expected TreeGen version 1".into());
    }
    let mut diagnostics = vec![];
    let omitted_shader = allow_base
        && saved.is_some()
        && input.get("shader").is_some_and(|graph| {
            graph["version"] == 1
                && ["leaf", "bark", "vertex"]
                    .iter()
                    .any(|key| graph[*key].is_array())
        });
    if omitted_shader {
        input.remove("shader");
        diagnostics.push("Imported the base plant without the TreeGen shader graph.".into());
    }
    if let Some(lod) = input.remove("lod") {
        if !lod.is_object() {
            return Err("Expected lod export settings".into());
        }
        diagnostics.push("Ignored TreeGen export settings in lod".into());
    }
    // Leaves are modelled here, so the settings of TreeGen's leaf cards do nothing.
    for key in DATA["ignored"].as_array().into_iter().flatten() {
        let key = key.as_str().unwrap();
        if input.remove(key).is_some() {
            diagnostics.push(format!("Ignored recipe.{key}, a setting for leaf cards"));
        }
    }
    for field in ["species", "leafSource", "barkSource"] {
        if let Some(v) = input.get_mut(field)
            && let Some(canonical) = v.as_str().and_then(|s| DATA["aliases"].get(s))
        {
            *v = canonical.clone();
        }
    }
    let species = input
        .get("species")
        .and_then(Value::as_str)
        .ok_or("Expected recipe.species")?;
    let info = require_profile(species)?;
    if let Some(dates) = input.remove("phenology") {
        read_dates(&dates, info, &mut input, &mut diagnostics)?;
    }
    let mut resolved = info["settings"].clone();
    let unknown: Vec<_> = input
        .keys()
        .filter(|k| resolved.get(*k).is_none())
        .map(|k| format!("recipe.{k}"))
        .collect();
    if !unknown.is_empty() {
        return Err(format!("Unsupported TreeGen fields {}", unknown.join(", ")));
    }
    for source in ["barkSource", "leafSource"] {
        if let Some(donor) = input
            .get(source)
            .and_then(Value::as_str)
            .filter(|s| *s != "native")
        {
            let donor = profile(donor)
                .filter(|p| p["foliage"].is_object())
                .ok_or_else(|| format!("Unsupported recipe.{source} {donor:?}"))?;
            for key in donor_keys(source) {
                resolved[key] = donor["settings"][key].clone();
            }
        }
    }
    let authored = input
        .get("leafCard")
        .and_then(Value::as_str)
        .is_some_and(crate::authored_card);
    for (key, value) in &input {
        let mut value = value.clone();
        if let Some(range) = info["bounds"][key].as_array()
            && !value.is_null()
        {
            let raw = value
                .as_f64()
                .ok_or_else(|| format!("Expected number at recipe.{key}"))?;
            let integer = is_integer(key);
            let n = if integer { raw.round() } else { raw };
            let limit = if authored && key == "leafSize" {
                0.9
            } else {
                range[1].as_f64().unwrap()
            };
            let n = n.clamp(range[0].as_f64().unwrap(), limit);
            if raw != n {
                diagnostics.push(format!("Adjusted recipe.{key} from {raw} to {n}"))
            }
            value = if integer {
                Value::from(n as i64)
            } else {
                Value::from(n)
            };
        }
        if !check_field(key, &value, info, authored) {
            return Err(format!("Unsupported recipe.{key} = {value}"));
        }
        if matches!(key.as_str(), "resolution" | "barkResolution") {
            // JavaScript represents an integer-valued float and an integer alike.
            value = Value::from(value.as_f64().unwrap() as u32);
        }
        resolved[key] = value;
    }
    if let Some(source) = resolved["leafSource"].as_str().filter(|s| *s != "native") {
        resolved["shape"] = require_profile(source)?["settings"]["shape"].clone();
    }
    if saved.is_some()
        && resolved.get("heightMode").is_some()
        && !input.contains_key("heightMode")
        && resolved["height"].as_f64() != info["settings"]["height"].as_f64()
    {
        resolved["heightMode"] = "legacy".into();
    }
    if resolved.get("leafRoughness").is_some()
        && !input.contains_key("leafRoughness")
        && ["roughness", "barkType", "shape", "resolution", "spots"]
            .iter()
            .all(|k| input.contains_key(*k))
    {
        resolved["leafRoughness"] = (0.31 + 0.29 * resolved["roughness"].as_f64().unwrap()).into();
    }
    let default_seed = resolved
        .as_object_mut()
        .unwrap()
        .remove("seed")
        .unwrap()
        .as_u64()
        .unwrap() as u32;
    let mut recipe: Recipe = serde_json::from_value(resolved).map_err(|e| e.to_string())?;
    if !input.contains_key("detail") {
        recipe = or_cards(recipe);
    }
    let options = FloraOptions {
        recipe,
        default_seed,
        ..Default::default()
    };
    options.validate()?;
    Ok(Import {
        options,
        diagnostics,
        omitted_shader,
    })
}
