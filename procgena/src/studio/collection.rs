//! Studio variations are ordinary generator files. Load them separately so
//! a user's project can never shadow a base or accidentally depend on a
//! private namespace. Saving records differences from the native ancestor.
use super::library::Draft;
use crate::recipes::{registry, resolve};
use procgena_core::recipe::Layer;

const RECIPES: &[(&str, &str, &str)] = &[
    (
        "tree",
        "copper_beech",
        include_str!("../../recipes/tree/copper_beech.tree.yml"),
    ),
    (
        "tree",
        "field_maple",
        include_str!("../../recipes/tree/field_maple.tree.yml"),
    ),
    (
        "tree",
        "wild_cherry",
        include_str!("../../recipes/tree/wild_cherry.tree.yml"),
    ),
    (
        "tree",
        "black_spruce",
        include_str!("../../recipes/tree/black_spruce.tree.yml"),
    ),
    (
        "tree",
        "alpine_fir",
        include_str!("../../recipes/tree/alpine_fir.tree.yml"),
    ),
    (
        "mushroom",
        "honey_fungus",
        include_str!("../../recipes/mushroom/honey_fungus.mushroom.yml"),
    ),
    (
        "mushroom",
        "porcelain_ring",
        include_str!("../../recipes/mushroom/porcelain_ring.mushroom.yml"),
    ),
    (
        "mushroom",
        "violet_ink",
        include_str!("../../recipes/mushroom/violet_ink.mushroom.yml"),
    ),
    (
        "plant",
        "agave",
        include_str!("../../recipes/plant/agave.plant.yml"),
    ),
    (
        "plant",
        "sedge",
        include_str!("../../recipes/plant/sedge.plant.yml"),
    ),
    (
        "flower",
        "cosmos",
        include_str!("../../recipes/flower/cosmos.flower.yml"),
    ),
    (
        "flower",
        "marigold",
        include_str!("../../recipes/flower/marigold.flower.yml"),
    ),
    (
        "flower",
        "crocus",
        include_str!("../../recipes/flower/crocus.flower.yml"),
    ),
    (
        "fruit",
        "red_currant",
        include_str!("../../recipes/fruit/red_currant.fruit.yml"),
    ),
    (
        "fruit",
        "damson",
        include_str!("../../recipes/fruit/damson.fruit.yml"),
    ),
    (
        "deadwood",
        "driftwood",
        include_str!("../../recipes/deadwood/driftwood.deadwood.yml"),
    ),
    (
        "stone",
        "basalt",
        include_str!("../../recipes/stone/basalt.stone.yml"),
    ),
    (
        "stone",
        "sandstone",
        include_str!("../../recipes/stone/sandstone.stone.yml"),
    ),
];

pub fn variations() -> Result<Vec<Draft>, String> {
    let mut r = registry();
    for &(kind, key, text) in RECIPES {
        r.add(kind, key, text, None).map_err(|e| e.to_string())?;
    }
    let mut items = Vec::new();
    for kind in r.kinds() {
        for entry in r
            .entries(kind)
            .into_iter()
            .filter(|e| e.layer == Layer::Project)
        {
            let s = resolve(&r, kind, &entry.key, Layer::Project)
                .map_err(|e| format!("{} {e}", entry.key))?;
            let base = entry
                .base
                .as_deref()
                .and_then(|s| s.strip_prefix("builtin:"))
                .ok_or("Studio recipe needs a native base")?
                .to_owned();
            let mut draft = Draft::new(entry, s);
            draft.builtin = true;
            draft.prototype = Some(base);
            items.push(draft);
        }
    }
    Ok(items)
}
