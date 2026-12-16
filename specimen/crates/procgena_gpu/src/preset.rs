//! The editor and the GPU path share the generators' own file formats.
use procgena_core::{
    meta::{ChoiceLists, KindMeta},
    preset::{Layer, Preset, Registry, from_value, to_value},
};
use procgena_deadwood::DeadwoodPreset;
use procgena_flora::FloraPreset;
use procgena_fruit::{FlowerPreset, FruitPreset};
use procgena_mushroom::MushroomPreset;
use procgena_plant::PlantPreset;
use procgena_stone::StonePreset;
use procgena_tree::TreePreset;
use serde_json::Value;
use std::sync::{Arc, LazyLock};

pub const KINDS: [&str; 8] = [
    "tree", "flora", "mushroom", "plant", "flower", "fruit", "deadwood", "stone",
];
pub fn family(kind: &str) -> &'static str {
    match kind {
        "tree" => "Trees",
        "flora" => "Flora",
        "mushroom" => "Mushrooms",
        "plant" => "Plants",
        "flower" => "Flowers",
        "fruit" => "Fruit",
        "deadwood" => "Deadwood",
        "stone" => "Stones",
        _ => "Unknown",
    }
}

pub fn registry() -> Registry {
    let mut r = Registry::new();
    r.register::<TreePreset>()
        .register::<FloraPreset>()
        .register::<MushroomPreset>()
        .register::<PlantPreset>()
        .register::<FlowerPreset>()
        .register::<FruitPreset>()
        .register::<DeadwoodPreset>()
        .register::<StonePreset>();
    r
}
pub fn metadata(kind: &str) -> &'static (KindMeta, ChoiceLists) {
    static META: LazyLock<Vec<(KindMeta, ChoiceLists)>> = LazyLock::new(|| {
        [
            (procgena_tree::TREE_META, procgena_tree::meta_choices()),
            (procgena_flora::FLORA_META, ChoiceLists::new()),
            (
                procgena_mushroom::MUSHROOM_META,
                procgena_mushroom::meta_choices(),
            ),
            (
                procgena_deadwood::DEADWOOD_META,
                procgena_deadwood::meta_choices(),
            ),
            (procgena_stone::STONE_META, procgena_stone::meta_choices()),
            (procgena_fruit::FRUIT_META, ChoiceLists::new()),
            (procgena_fruit::FLOWER_META, ChoiceLists::new()),
            (include_str!("plant.meta.yml"), ChoiceLists::new()),
        ]
        .into_iter()
        .map(|(text, c)| (KindMeta::parse(text).expect("embedded metadata"), c))
        .collect()
    });
    META.iter()
        .find(|(m, _)| m.kind == kind)
        .expect("registered kind")
}

#[derive(Clone, Debug)]
pub struct Specimen {
    pub kind: &'static str,
    pub value: Arc<Value>,
}
impl PartialEq for Specimen {
    fn eq(&self, other: &Self) -> bool {
        self.kind == other.kind
            && (Arc::ptr_eq(&self.value, &other.value) || self.value == other.value)
    }
}
impl Default for Specimen {
    fn default() -> Self {
        Self::of(TreePreset::oak_small())
    }
}
impl Specimen {
    pub fn of<P: Preset>(p: &P) -> Self {
        Self {
            kind: P::KIND,
            value: Arc::new(to_value(p.options())),
        }
    }
    pub fn seed(&self) -> u32 {
        self.value["default_seed"].as_i64().unwrap_or(0) as u32
    }
    pub fn seeded(&self, seed: u32) -> Self {
        let mut next = self.clone();
        Arc::make_mut(&mut next.value)["default_seed"] = if self.kind == "tree" {
            (seed as i32).into()
        } else if self.kind == "flora" && seed > 999_999 {
            procgena_flora::slot_seed(seed).into()
        } else {
            seed.into()
        };
        next
    }
    pub fn resolve(r: &Registry, kind: &str, key: &str, layer: Layer) -> Result<Self, String> {
        fn read<P: Preset>(r: &Registry, key: &str, layer: Layer) -> Result<Specimen, String> {
            let p = r.resolve_from::<P>(key, layer).map_err(|e| e.to_string())?;
            Ok(Specimen::of(&*p))
        }
        match kind {
            "tree" => read::<TreePreset>(r, key, layer),
            "flora" => read::<FloraPreset>(r, key, layer),
            "mushroom" => read::<MushroomPreset>(r, key, layer),
            "flower" => read::<FlowerPreset>(r, key, layer),
            "fruit" => read::<FruitPreset>(r, key, layer),
            "deadwood" => read::<DeadwoodPreset>(r, key, layer),
            "stone" => read::<StonePreset>(r, key, layer),
            "plant" => read::<PlantPreset>(r, key, layer),
            _ => Err(format!("Unknown kind {kind}")),
        }
    }
    pub(crate) fn options<P: Preset>(&self) -> Result<P::Options, String> {
        let o = from_value((*self.value).clone(), self.kind).map_err(|e| e.to_string())?;
        P::check(&o)?;
        Ok(o)
    }
    pub fn validate(&self) -> Result<(), String> {
        match self.kind {
            "tree" => self
                .options::<TreePreset>()
                .and_then(|o| super::tree::budget(&o)),
            "mushroom" => self.options::<MushroomPreset>().map(drop),
            "flora" => self.options::<FloraPreset>().map(drop),
            "flower" => self.options::<FlowerPreset>().map(drop),
            "fruit" => self.options::<FruitPreset>().map(drop),
            "deadwood" => self.options::<DeadwoodPreset>().map(drop),
            "stone" => self.options::<StonePreset>().map(drop),
            "plant" => self.options::<PlantPreset>().map(drop),
            _ => Err(format!("Unknown kind {}", self.kind)),
        }
    }
}

/// Map a GPU part tag to a native metadata key. Branch levels use four
/// distinct tags so a hit can also open the correct generation of limbs.
pub fn part(kind: &str, tag: u32) -> Option<&'static str> {
    let parts: &[&str] = match kind {
        "tree" => &[
            "branch", "branch", "branch", "branch", "leaf", "fruit", "flower", "trellis",
        ],
        "plant" => &["stem", "primary", "secondary"],
        "flora" => &["wood", "foliage"],
        "flower" => &["cluster", "flower"],
        "fruit" => &["cluster", "fruit"],
        "mushroom" => &["cap", "stem", "annulus"],
        "deadwood" => &["wood", "branches", "roots", "leaves"],
        "stone" => &["rock"],
        _ => &[],
    };
    parts.get(tag.checked_sub(1)? as usize).copied()
}
