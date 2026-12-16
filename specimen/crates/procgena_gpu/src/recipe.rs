//! The editor and the GPU path share the generators' own file formats.
use procgena_core::{
    meta::{ChoiceLists, KindMeta},
    recipe::{Layer, Recipe, Registry, from_value, to_value},
};
use procgena_deadwood::DeadwoodRecipe;
use procgena_flora::FloraRecipe;
use procgena_fruit::{FlowerRecipe, FruitRecipe};
use procgena_mushroom::MushroomRecipe;
use procgena_plant::PlantRecipe;
use procgena_stone::StoneRecipe;
use procgena_texture::TextureRecipe;
use procgena_tree::TreeRecipe;
use serde_json::Value;
use std::sync::{Arc, LazyLock};

pub const KINDS: [&str; 9] = [
    "tree", "flora", "mushroom", "plant", "flower", "fruit", "deadwood", "stone", "texture",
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
        "texture" => "Textures",
        _ => "Unknown",
    }
}

pub fn registry() -> Registry {
    let mut r = Registry::new();
    r.register::<TreeRecipe>()
        .register::<FloraRecipe>()
        .register::<MushroomRecipe>()
        .register::<PlantRecipe>()
        .register::<FlowerRecipe>()
        .register::<FruitRecipe>()
        .register::<DeadwoodRecipe>()
        .register::<TextureRecipe>()
        .register::<StoneRecipe>();
    r
}
pub fn metadata(kind: &str) -> &'static (KindMeta, ChoiceLists) {
    static META: LazyLock<Vec<(KindMeta, ChoiceLists)>> = LazyLock::new(|| {
        [
            (procgena_tree::TREE_META, procgena_tree::meta_choices()),
            (procgena_flora::FLORA_META, ChoiceLists::new()),
            (procgena_texture::TEXTURE_META, ChoiceLists::new()),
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
        Self::of(TreeRecipe::oak_small())
    }
}
impl Specimen {
    pub fn of<P: Recipe>(p: &P) -> Self {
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
        fn read<P: Recipe>(r: &Registry, key: &str, layer: Layer) -> Result<Specimen, String> {
            let p = r.resolve_from::<P>(key, layer).map_err(|e| e.to_string())?;
            Ok(Specimen::of(&*p))
        }
        match kind {
            "tree" => read::<TreeRecipe>(r, key, layer),
            "flora" => read::<FloraRecipe>(r, key, layer),
            "texture" => read::<TextureRecipe>(r, key, layer),
            "mushroom" => read::<MushroomRecipe>(r, key, layer),
            "flower" => read::<FlowerRecipe>(r, key, layer),
            "fruit" => read::<FruitRecipe>(r, key, layer),
            "deadwood" => read::<DeadwoodRecipe>(r, key, layer),
            "stone" => read::<StoneRecipe>(r, key, layer),
            "plant" => read::<PlantRecipe>(r, key, layer),
            _ => Err(format!("Unknown kind {kind}")),
        }
    }
    pub(crate) fn options<P: Recipe>(&self) -> Result<P::Options, String> {
        let o = from_value((*self.value).clone(), self.kind).map_err(|e| e.to_string())?;
        P::check(&o)?;
        Ok(o)
    }
    pub fn validate(&self) -> Result<(), String> {
        match self.kind {
            "tree" => self
                .options::<TreeRecipe>()
                .and_then(|o| super::tree::budget(&o)),
            "mushroom" => self.options::<MushroomRecipe>().map(drop),
            "flora" => self.options::<FloraRecipe>().map(drop),
            "texture" => self.options::<TextureRecipe>().map(drop),
            "flower" => self.options::<FlowerRecipe>().map(drop),
            "fruit" => self.options::<FruitRecipe>().map(drop),
            "deadwood" => self.options::<DeadwoodRecipe>().map(drop),
            "stone" => self.options::<StoneRecipe>().map(drop),
            "plant" => self.options::<PlantRecipe>().map(drop),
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
        "flora" => match tag {
            1..=5 | 15 => return Some("wood"),
            6..=14 => return Some("foliage"),
            _ => return None,
        },
        "flower" => &["cluster", "flower"],
        "fruit" => &["cluster", "fruit"],
        "mushroom" => &["cap", "stem", "annulus"],
        "deadwood" => &["wood", "branches", "roots", "leaves"],
        "stone" => &["rock"],
        _ => &[],
    };
    parts.get(tag.checked_sub(1)? as usize).copied()
}

/// Display the generated surface on a unit square.
/// The card shader uses the same UV orientation as the TreeGen painter.
pub(super) fn texture(spec: &Specimen, out: &mut super::plan::Plan) -> Result<(), String> {
    let o = spec.options::<TextureRecipe>()?;
    out.materials.leaf = Some(o.reference());
    out.materials.cutoff = 0.0;
    out.materials.projection[0] = -1.0;
    out.patch(super::plan::CARD, [1, 0], [1, 1], 0);
    out.data
        .extend([[0., 0., 0., 1.], [0., 0., 0., 1.], [1.; 4], [0.; 4]]);
    Ok(())
}

/// Keep the selector as an ID until the renderer has the project's library.
/// The old case-sensitive Bark001 selectors map to lowercase recipe keys.
pub(super) fn surface(key: &str) -> Result<String, String> {
    let id = key.strip_prefix("builtin:").unwrap_or(key);
    if id.is_empty()
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        return Err(format!("Invalid texture key {key:?}"));
    }
    Ok(format!("texture/{}", key.to_ascii_lowercase()))
}
