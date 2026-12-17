//! Preserve authored references for standalone saves and resolve project references via the library.
use super::*;
use procgena_core::library::{
    Library, ReferenceSlot, References, expand_slot, link, link_parts, read_link, slot_reference,
};
use procgena_core::recipe::{Recipe, RecipeFileError, from_value, merge, to_value};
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

use procgena_deadwood::DeadwoodRecipe;
use procgena_flora::FloraRecipe;
use procgena_mushroom::MushroomRecipe;
use procgena_plant::PlantRecipe;
use procgena_stone::StoneRecipe;

pub const KINDS: [&str; 5] = ["flora", "stone", "mushroom", "deadwood", "plant"];

/// The options `source` gives: a recipe reference, a map of changes over a
/// reference or the defaults, or a link, whose settings are used as they
/// are.
fn options<P: Recipe>(source: &Value) -> Result<P::Options, String> {
    // A link holds its settings in full.
    if let Some((reference, settings)) = read_link(source)? {
        if slot_reference(reference).is_none() {
            return Err(format!("Expected a {} recipe reference in a link", P::KIND));
        }
        if !settings.is_object() {
            return Err(format!("Expected {} settings in a link", P::KIND));
        }
        return parse::<P>(to_value(&P::Options::default()), settings.clone());
    }

    // A reference, changes, or both.
    if source.get("base").is_some_and(|v| !v.is_string()) {
        return Err(format!("Expected a {} recipe name in base", P::KIND));
    }
    let mut changes = source.clone();
    let value = if let Some(name) = slot_reference(source) {
        let key = name.strip_prefix("builtin:").unwrap_or(name);
        let recipe = P::named(key).ok_or_else(|| format!("Unknown {} recipe {name}", P::KIND))?;
        to_value(recipe.options())
    } else {
        to_value(&P::Options::default())
    };
    if let Some(map) = changes.as_object_mut() {
        map.remove("base");
    } else if source.is_string() {
        changes = Value::Object(serde_json::Map::new());
    } else {
        return Err(format!("Expected {} recipe or options", P::KIND));
    }
    parse::<P>(value, changes)
}

/// `changes` laid over `value`, read and checked as options of `P`.
fn parse<P: Recipe>(mut value: Value, changes: Value) -> Result<P::Options, String> {
    merge(&mut value, changes);
    let parsed = from_value(value, P::KIND).map_err(|e| e.to_string())?;
    P::check(&parsed)?;
    Ok(parsed)
}

impl Asset {
    /// The asset of kind `kind`, such as `"stone"`, that `source` names: a
    /// recipe reference such as `"boulder"`, a map of changes with or
    /// without a `base`, or a link (see [`link`](procgena_core::library::link))
    /// whose full settings are used as they are. An asset read from a link
    /// is written back as a link, with its settings in full.
    ///
    /// # Errors
    ///
    /// Returns a message for an unknown kind, an unknown recipe, settings
    /// that don't read or check as that kind's options, and a malformed
    /// link.
    pub fn new(kind: &str, source: Value) -> Result<Self, String> {
        let options = Arc::new(match kind {
            "flora" => AssetOptions::Flora(options::<FloraRecipe>(&source)?),
            "stone" => AssetOptions::Stone(options::<StoneRecipe>(&source)?),
            "mushroom" => AssetOptions::Mushroom(options::<MushroomRecipe>(&source)?),
            "deadwood" => AssetOptions::Deadwood(options::<DeadwoodRecipe>(&source)?),
            "plant" => AssetOptions::Plant(options::<PlantRecipe>(&source)?),
            _ => return Err(format!("Unknown asset kind {kind}")),
        });
        let (source, linked) = match link_parts(&source) {
            Some((reference, _)) => (reference.clone(), true),
            None => (source, false),
        };
        Ok(Self {
            source,
            options,
            linked,
        })
    }
    pub fn kind(&self) -> &'static str {
        match &*self.options {
            AssetOptions::Flora(_) => "flora",
            AssetOptions::Stone(_) => "stone",
            AssetOptions::Mushroom(_) => "mushroom",
            AssetOptions::Deadwood(_) => "deadwood",
            AssetOptions::Plant(_) => "plant",
        }
    }
    /// Whether a placement is a tree, including mixed flora layers.
    pub fn is_tree(&self) -> bool {
        match self.options() {
            AssetOptions::Flora(o) => {
                procgena_flora::profile(&o.recipe.species).is_some_and(|p| p["plantKind"] == "tree")
            }
            _ => false,
        }
    }
    pub fn options(&self) -> &AssetOptions {
        &self.options
    }
    pub fn settings(&self) -> Value {
        match &*self.options {
            AssetOptions::Flora(o) => to_value(o),
            AssetOptions::Stone(o) => to_value(o),
            AssetOptions::Mushroom(o) => to_value(o),
            AssetOptions::Deadwood(o) => to_value(o),
            AssetOptions::Plant(o) => to_value(o),
        }
    }
    /// What the author wrote for this asset: a recipe reference, a map of
    /// changes, or both. For an asset read from a link, the link's
    /// reference.
    pub fn source(&self) -> &Value {
        &self.source
    }
    /// The asset as an Ecotope file's entry holds it: what the author
    /// wrote, or for an asset read from a link, a link to its full settings.
    fn data(&self) -> Value {
        if self.linked {
            link(self.source.clone(), self.settings())
        } else {
            self.source.clone()
        }
    }
}

impl Serialize for Entry {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let mut value = to_value(&self.placement);
        value[self.asset.kind()] = self.asset.data();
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
                D::Error::custom("Expected flora, stone, deadwood, mushroom or plant")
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
fn expand(v: &mut Value, r: &Library) -> Result<(), RecipeFileError> {
    for slot in slots(v) {
        // Keep built-in names editable. Project definitions must be resolved
        // through this library before the generator can use them.
        if matches!(
            r.find(slot.kind, &slot.reference),
            Ok((procgena_core::library::Layer::BuiltIn, _))
        ) {
            continue;
        }
        let mut value = &mut *v;
        for k in slot.path.split('.') {
            value = &mut value[k];
        }
        match slot.kind {
            "flora" => expand_slot::<FloraRecipe>(value, r).map(drop),
            "stone" => expand_slot::<StoneRecipe>(value, r).map(drop),
            "mushroom" => expand_slot::<MushroomRecipe>(value, r).map(drop),
            "deadwood" => expand_slot::<DeadwoodRecipe>(value, r).map(drop),
            "plant" => expand_slot::<PlantRecipe>(value, r).map(drop),
            _ => unreachable!(),
        }
        .map_err(|e| e.at(&slot.path))?;
    }
    Ok(())
}
