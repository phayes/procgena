//! TreeGen v1 imports and strict native recipe resolution.
use crate::{FloraOptions, Recipe};
use procgena_core::ContentHasher;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Map, Value};
use std::sync::LazyLock;

static DATA: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../data/profiles.json")).expect("embedded TreeGen profiles")
});

#[derive(Debug)]
pub struct Import {
    pub options: FloraOptions,
    pub diagnostics: Vec<String>,
    pub omitted_shader: bool,
}
fn profile(name: &str) -> Result<&'static Value, String> {
    DATA["profiles"]
        .get(name)
        .ok_or_else(|| format!("Unsupported recipe.species {name:?}"))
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
    let defaults = &profile(name(&input).map_err(serde::de::Error::custom)?)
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
    serde_json::from_value(settings).map_err(serde::de::Error::custom)
}
pub(super) fn hash(recipe: &Recipe, h: &mut ContentHasher) {
    // Use the same order even when a consumer enables serde_json's preserve_order.
    let effective = normalized(recipe);
    let mut fields: Vec<_> = effective.as_object().unwrap().iter().collect();
    fields.sort_unstable_by_key(|(name, _)| *name);
    for (key, v) in fields {
        h.write_str(key);
        match v {
            Value::Number(n) => h.write_f64(n.as_f64().unwrap()),
            Value::String(s) => h.write_str(s),
            Value::Null => h.write_str("null"),
            _ => unreachable!(),
        }
    }
}
fn check_field(key: &str, value: &Value, profile: &Value) -> bool {
    let default = &profile["settings"][key];
    if value == default || (value.is_number() && value.as_f64() == default.as_f64()) {
        return true;
    }
    if matches!(
        key,
        "leafOpacity"
            | "leafAge"
            | "leafPairs"
            | "leafFingers"
            | "needleBundle"
            | "needleRise"
            | "scaleRows"
            | "pinnae"
            | "peelLift"
            | "peelAmount"
            | "undersideMix"
            | "transmission"
            | "apex"
            | "basalNotch"
            | "splitTip"
            | "asymmetry"
            | "toothDepth"
            | "taper"
            | "organDensity"
            | "organSize"
            | "organColour"
            | "underside"
    ) {
        return false;
    }
    if let Some(range) = profile["bounds"][key].as_array() {
        return value.as_f64().is_some_and(|n| {
            n >= range[0].as_f64().unwrap()
                && n <= range[1].as_f64().unwrap()
                && (n.fract() == 0.
                    || !DATA["integers"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|k| k == key))
        });
    }
    if let Some(n) = value.as_f64() {
        return (key == "resolution" && n == 128.)
            || (key == "barkResolution" && n == 0.)
            || (matches!(key, "resolution" | "barkResolution")
                && [256., 512., 1024., 2048., 4096.].contains(&n));
    }
    let Some(text) = value.as_str() else {
        return false;
    };
    match key {
        "detail" => matches!(text, "balanced" | "closeup"),
        "planes" => matches!(text, "flat" | "cross" | "star" | "hash"),
        "heightMode" => matches!(text, "natural" | "legacy"),
        "habit" => {
            profile["settings"].get("variant").is_none()
                && matches!(
                    text,
                    "natural" | "sapling" | "old" | "windswept" | "winter" | "pruned"
                )
        }
        "variant" if profile["settings"]["species"] == "Salal" => {
            matches!(text, "natural" | "sparse" | "compact" | "spreading")
        }
        "variant" => matches!(text, "natural" | "lush" | "sparse" | "dry" | "unfurling"),
        "arrangement" => matches!(text, "native" | "alternate" | "opposite" | "whorled"),
        "organ" => matches!(text, "native" | "none"),
        "leafSource" | "barkSource" => {
            matches!(text, "native" | "English Oak" | "Salal" | "Douglas Fir")
        }
        "shape" => matches!(text, "oak" | "bloom" | "needle"),
        "barkType" => matches!(text, "furrowed" | "scaly"),
        _ => {
            default.as_str().is_some_and(|s| s.starts_with('#'))
                && text.len() == 7
                && text.starts_with('#')
                && text[1..].bytes().all(|c| c.is_ascii_hexdigit())
        }
    }
}
pub(super) fn validate(p: &Recipe) -> Result<(), String> {
    let info = profile(&p.species)?;
    if p.detail == "closeup" && p.planes.is_empty() {
        return Err(
            "Unsupported recipe.detail for woody close-up canopy solids. Use balanced detail."
                .into(),
        );
    }
    for (key, v) in normalized(p).as_object().unwrap() {
        if !check_field(key, v, info) {
            return Err(format!("Unsupported recipe.{key} = {v}"));
        }
    }
    Ok(())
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
    let species = input
        .get("species")
        .and_then(Value::as_str)
        .ok_or("Expected recipe.species")?;
    let info = profile(species)?;
    let mut resolved = info["settings"].clone();
    let unknown: Vec<_> = input
        .keys()
        .filter(|k| resolved.get(*k).is_none())
        .map(|k| format!("recipe.{k}"))
        .collect();
    if !unknown.is_empty() {
        return Err(format!("Unsupported TreeGen fields {}", unknown.join(", ")));
    }
    for (source, keys) in [("barkSource", "barkKeys"), ("leafSource", "bladeKeys")] {
        if let Some(donor) = input
            .get(source)
            .and_then(Value::as_str)
            .filter(|s| *s != "native")
        {
            let donor =
                profile(donor).map_err(|_| format!("Unsupported recipe.{source} {donor:?}"))?;
            for key in DATA[keys].as_array().unwrap() {
                let key = key.as_str().unwrap();
                resolved[key] = donor["settings"][key].clone();
            }
        }
    }
    for (key, value) in &input {
        let mut value = value.clone();
        if let Some(range) = info["bounds"][key].as_array()
            && !value.is_null()
        {
            let raw = value
                .as_f64()
                .ok_or_else(|| format!("Expected number at recipe.{key}"))?;
            let integer = DATA["integers"]
                .as_array()
                .unwrap()
                .iter()
                .any(|k| k == key);
            let n = if integer { raw.round() } else { raw };
            let n = n.clamp(range[0].as_f64().unwrap(), range[1].as_f64().unwrap());
            if raw != n {
                diagnostics.push(format!("Adjusted recipe.{key} from {raw} to {n}"))
            }
            value = if integer {
                Value::from(n as i64)
            } else {
                Value::from(n)
            };
        }
        if !check_field(key, &value, info) {
            return Err(format!("Unsupported recipe.{key} = {value}"));
        }
        if matches!(key.as_str(), "resolution" | "barkResolution") {
            // JavaScript represents an integer-valued float and an integer alike.
            value = Value::from(value.as_f64().unwrap() as u32);
        }
        resolved[key] = value;
    }
    if let Some(source) = resolved["leafSource"].as_str().filter(|s| *s != "native") {
        resolved["shape"] = profile(source)?["settings"]["shape"].clone();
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
    let recipe = serde_json::from_value(resolved).map_err(|e| e.to_string())?;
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
