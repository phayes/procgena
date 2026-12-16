//! Preserve authored references for standalone saves and resolve project references via the registry.
use super::*;
use procgena_core::preset::{
    Preset, PresetFileError, ReferenceSlot, References, Registry, expand_slot, from_value, merge,
    slot_reference, to_value,
};
use serde::{Deserializer, Serializer, de::Error as _};
use serde_json::Value;

pub(crate) mod keyed {
    use super::*;

    pub(crate) fn serialize<S: Serializer, T: Serialize>(
        entries: &BTreeMap<ChildKey, T>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.collect_map(entries.iter().map(|(key, entry)| (key.as_str(), entry)))
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
        deserializer: D,
    ) -> Result<BTreeMap<ChildKey, T>, D::Error> {
        let raw = BTreeMap::<String, Option<T>>::deserialize(deserializer)?;
        raw.into_iter()
            .filter_map(|(key, entry)| Some((key, entry?)))
            .map(|(key, entry)| match ChildKey::new(key.as_str()) {
                Ok(key) => Ok((key, entry)),
                Err(error) => Err(D::Error::custom(format!("key {key:?}: {error}"))),
            })
            .collect()
    }
}

use procgena_deadwood::DeadwoodPreset;
use procgena_flora::FloraPreset;
use procgena_mushroom::MushroomPreset;
use procgena_plant::PlantPreset;
use procgena_stone::StonePreset;
use procgena_tree::TreePreset;

pub const KINDS: [&str; 6] = ["tree", "flora", "stone", "mushroom", "deadwood", "plant"];

fn options<P: Preset>(source: &Value) -> Result<P::Options, String> {
    if source.get("base").is_some_and(|v| !v.is_string()) {
        return Err(format!("Expected a {} preset name in base", P::KIND));
    }
    let mut changes = source.clone();
    let mut value = if let Some(name) = slot_reference(source) {
        let key = name.strip_prefix("builtin:").unwrap_or(name);
        let preset = P::named(key).ok_or_else(|| format!("Unknown {} preset {name}", P::KIND))?;
        to_value(preset.options())
    } else {
        to_value(&P::Options::default())
    };
    if let Some(map) = changes.as_object_mut() {
        map.remove("base");
        merge(&mut value, changes);
    } else if !source.is_string() {
        return Err(format!("Expected {} preset or options", P::KIND));
    }
    let parsed = from_value(value, P::KIND).map_err(|e| e.to_string())?;
    P::check(&parsed)?;
    Ok(parsed)
}

impl Asset {
    pub fn new(kind: &str, source: Value) -> Result<Self, String> {
        let options = Arc::new(match kind {
            "tree" => AssetOptions::Tree(options::<TreePreset>(&source)?),
            "flora" => AssetOptions::Flora(options::<FloraPreset>(&source)?),
            "stone" => AssetOptions::Stone(options::<StonePreset>(&source)?),
            "mushroom" => AssetOptions::Mushroom(options::<MushroomPreset>(&source)?),
            "deadwood" => AssetOptions::Deadwood(options::<DeadwoodPreset>(&source)?),
            "plant" => AssetOptions::Plant(options::<PlantPreset>(&source)?),
            _ => return Err(format!("Unknown asset kind {kind}")),
        });
        Ok(Self { source, options })
    }
    pub fn kind(&self) -> &'static str {
        match &*self.options {
            AssetOptions::Tree(_) => "tree",
            AssetOptions::Flora(_) => "flora",
            AssetOptions::Stone(_) => "stone",
            AssetOptions::Mushroom(_) => "mushroom",
            AssetOptions::Deadwood(_) => "deadwood",
            AssetOptions::Plant(_) => "plant",
        }
    }
    pub fn options(&self) -> &AssetOptions {
        &self.options
    }
    pub fn settings(&self) -> Value {
        match &*self.options {
            AssetOptions::Tree(o) => to_value(o),
            AssetOptions::Flora(o) => to_value(o),
            AssetOptions::Stone(o) => to_value(o),
            AssetOptions::Mushroom(o) => to_value(o),
            AssetOptions::Deadwood(o) => to_value(o),
            AssetOptions::Plant(o) => to_value(o),
        }
    }
    pub fn source(&self) -> &Value {
        &self.source
    }
}

impl Serialize for Entry {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let mut value = to_value(&self.placement);
        value[self.asset.kind()] = self.asset.source.clone();
        value.serialize(s)
    }
}
impl<'de> Deserialize<'de> for Entry {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let mut value = Value::deserialize(d)?;
        let map = value
            .as_object_mut()
            .ok_or_else(|| D::Error::custom("Expected entry map"))?;
        let (kind, source) = KINDS
            .into_iter()
            .find_map(|k| map.remove(k).map(|v| (k, v)))
            .ok_or_else(|| {
                D::Error::custom("Expected tree, flora, stone, deadwood, mushroom or plant")
            })?;
        let asset = Asset::new(kind, source).map_err(D::Error::custom)?;
        if kind == "plant" {
            map.entry("variants").or_insert(4.into());
        }
        let placement = from_value(value, "placement").map_err(D::Error::custom)?;
        Ok(Self { asset, placement })
    }
}
pub(super) const REFERENCES: References = References { slots, expand };

fn slots(v: &Value) -> Vec<ReferenceSlot> {
    let mut result = Vec::new();
    for (layer, l) in v["layers"].as_object().into_iter().flatten() {
        for (key, e) in l["entries"].as_object().into_iter().flatten() {
            for kind in KINDS {
                if let Some(r) = slot_reference(&e[kind]) {
                    result.push(ReferenceSlot {
                        path: format!("layers.{layer}.entries.{key}.{kind}"),
                        kind,
                        reference: r.to_owned(),
                    });
                }
            }
        }
    }
    result
}
fn expand(v: &mut Value, r: &Registry) -> Result<(), PresetFileError> {
    for slot in slots(v) {
        // Keep built-in names editable. Project definitions must be resolved
        // through this registry before the generator can use them.
        if matches!(
            r.find(slot.kind, &slot.reference),
            Ok((procgena_core::preset::Layer::BuiltIn, _))
        ) {
            continue;
        }
        let mut value = &mut *v;
        for k in slot.path.split('.') {
            value = &mut value[k];
        }
        match slot.kind {
            "tree" => expand_slot::<TreePreset>(value, r).map(drop),
            "flora" => expand_slot::<FloraPreset>(value, r).map(drop),
            "stone" => expand_slot::<StonePreset>(value, r).map(drop),
            "mushroom" => expand_slot::<MushroomPreset>(value, r).map(drop),
            "deadwood" => expand_slot::<DeadwoodPreset>(value, r).map(drop),
            "plant" => expand_slot::<PlantPreset>(value, r).map(drop),
            _ => unreachable!(),
        }
        .map_err(|e| e.at(&slot.path))?;
    }
    Ok(())
}
