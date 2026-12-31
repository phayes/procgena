//! The editor and the GPU path share the generators' own file formats.
use procgena_core::{
    DEFAULT_BASE_SEED,
    library::{ASSETS_ENV, Layer, Library, assets_dir},
    meta::{ChoiceLists, KindMeta},
    recipe::{Recipe, from_value, to_value},
};
use procgena_deadwood::DeadwoodRecipe;
use procgena_flora::{
    FloraOptions, FloraRecipe,
    vine::{VINE_META, VineOptions, VineRecipe},
};
use procgena_fruit::{FlowerRecipe, FruitRecipe, ProduceRecipe};
use procgena_mushroom::MushroomRecipe;
use procgena_plant::PlantRecipe;
use procgena_stone::StoneRecipe;
use procgena_texture::TextureRecipe;
use serde_json::Value;
use std::sync::{Arc, LazyLock};

pub const KINDS: [&str; 10] = [
    "flora", "vine", "mushroom", "plant", "flower", "fruit", "produce", "deadwood", "stone",
    "texture",
];
pub fn family(kind: &str) -> &'static str {
    match kind {
        "flora" => "Flora",
        "vine" => "Vines",
        "mushroom" => "Mushrooms",
        "plant" => "Plants",
        "flower" => "Flowers",
        "fruit" => "Fruit",
        "produce" => "Produce",
        "deadwood" => "Deadwood",
        "stone" => "Stones",
        "texture" => "Textures",
        _ => "Unknown",
    }
}

/// A plain [`Library`] of the asset kinds in [`KINDS`], holding the built-in
/// recipes from the folder of built-in assets, [`assets_dir`], and no
/// project: the same thing an `AssetLibrary` resource holds in an app.
/// Kinds registered in it later take their built-ins from that folder too.
///
/// # Panics
///
/// If the folder of built-in assets can't be read, or isn't one: the
/// message names the folder, and says to set `PROCGENA_ASSETS` to the
/// `assets` folder of a procgena checkout.
#[must_use]
pub fn asset_library() -> Library {
    let mut r = Library::new();
    r.register::<FloraRecipe>()
        .register::<VineRecipe>()
        .register::<MushroomRecipe>()
        .register::<PlantRecipe>()
        .register::<FlowerRecipe>()
        .register::<FruitRecipe>()
        .register::<ProduceRecipe>()
        .register::<DeadwoodRecipe>()
        .register::<TextureRecipe>()
        .register::<StoneRecipe>();
    load_builtin_assets(&mut r);
    r
}

/// Loads the folder of built-in assets, [`assets_dir`], into `library`.
///
/// # Panics
///
/// If the folder can't be read, as for [`asset_library`].
fn load_builtin_assets(library: &mut Library) {
    let assets = assets_dir();
    if let Err(error) = library.load_assets(&assets) {
        panic!(
            "can't read the built-in assets folder {}: {error}. Set {ASSETS_ENV} to the \
             `assets` folder of a procgena checkout",
            assets.display()
        );
    }
}

/// The choice lists that pick a texture by its key.
const TEXTURE_SLOTS: [&str; 6] = [
    "texture_sets",
    "bark_kinds",
    "bark_textures",
    "end_textures",
    "cap_textures",
    "stem_textures",
];

/// Whether the choice list named `list` holds textures, by key: see
/// [`metadata`]. A null value among them means no texture.
#[must_use]
pub fn picks_texture(list: &str) -> bool {
    TEXTURE_SLOTS.contains(&list)
}

/// The settings metadata of `kind` and its choice lists. A choice list
/// that [picks a texture](picks_texture) gives each texture's key as its
/// label; look the key up in a library for its name.
///
/// # Panics
///
/// For a kind that isn't one of [`KINDS`].
pub fn metadata(kind: &str) -> &'static (KindMeta, ChoiceLists) {
    static META: LazyLock<Vec<(KindMeta, ChoiceLists)>> = LazyLock::new(|| {
        [
            (procgena_flora::FLORA_META, ChoiceLists::new()),
            (VINE_META, ChoiceLists::new()),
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
            (procgena_fruit::PRODUCE_META, ChoiceLists::new()),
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
    /// The base seed of the project it grows in, set with
    /// [`with_base_seed`](Self::with_base_seed).
    base_seed: u32,
}
impl PartialEq for Specimen {
    fn eq(&self, other: &Self) -> bool {
        self.kind == other.kind
            && self.base_seed == other.base_seed
            && (Arc::ptr_eq(&self.value, &other.value) || self.value == other.value)
    }
}
impl Specimen {
    /// The specimen of asset kind `kind` with the settings `value`, as a
    /// recipe file of that kind holds them. It has the default base seed.
    pub fn new(kind: &'static str, value: impl Into<Arc<Value>>) -> Self {
        Self {
            kind,
            value: value.into(),
            base_seed: DEFAULT_BASE_SEED,
        }
    }
    /// The specimen that `p` describes, with the default base seed. For a
    /// plant with another one, use [`plant`](Self::plant).
    pub fn of<P: Recipe>(p: &P) -> Self {
        Self::new(P::KIND, to_value(p.options()))
    }
    /// The tree or shrub with the settings `options` and their base seed.
    pub fn plant(options: &FloraOptions) -> Self {
        Self::new(FloraRecipe::KIND, to_value(options)).with_base_seed(options.base_seed)
    }
    pub fn seed(&self) -> u32 {
        self.value["default_seed"].as_i64().unwrap_or(0) as u32
    }
    pub fn seeded(&self, seed: u32) -> Self {
        let mut next = self.clone();
        Arc::make_mut(&mut next.value)["default_seed"] = if self.kind == "flora" && seed > 999_999 {
            procgena_flora::slot_seed(seed).into()
        } else {
            seed.into()
        };
        next
    }
    /// The base seed this specimen's twigs come from. It isn't in
    /// [`value`](Self::value), so add it to the key of anything kept from the
    /// specimen. Always the default for kinds without twigs.
    pub fn base_seed(&self) -> u32 {
        self.base_seed
    }
    /// This specimen as it grows in a project with base seed `base_seed`. Only
    /// a tree or shrub changes: its twigs come from the base seed, not from
    /// its own [`seed`](Self::seed).
    pub fn with_base_seed(&self, base_seed: u32) -> Self {
        let mut next = self.clone();
        if self.kind == FloraRecipe::KIND {
            next.base_seed = base_seed;
        }
        next
    }
    pub fn resolve(r: &Library, kind: &str, key: &str, layer: Layer) -> Result<Self, String> {
        fn read<P: Recipe>(r: &Library, key: &str, layer: Layer) -> Result<Specimen, String> {
            let p = r.resolve_from::<P>(key, layer).map_err(|e| e.to_string())?;
            Ok(Specimen::of(&*p))
        }
        match kind {
            "flora" => read::<FloraRecipe>(r, key, layer),
            "vine" => read::<VineRecipe>(r, key, layer),
            "texture" => read::<TextureRecipe>(r, key, layer),
            "mushroom" => read::<MushroomRecipe>(r, key, layer),
            "flower" => read::<FlowerRecipe>(r, key, layer),
            "fruit" => read::<FruitRecipe>(r, key, layer),
            "produce" => read::<ProduceRecipe>(r, key, layer),
            "deadwood" => read::<DeadwoodRecipe>(r, key, layer),
            "stone" => read::<StoneRecipe>(r, key, layer),
            "plant" => read::<PlantRecipe>(r, key, layer),
            _ => Err(format!("Unknown kind {kind}")),
        }
    }
    /// The settings of a vine.
    ///
    /// # Errors
    ///
    /// When this specimen isn't a vine, and when its settings can't be read
    /// or are out of range.
    pub fn vine(&self) -> Result<VineOptions, String> {
        if self.kind != VineRecipe::KIND {
            return Err(format!("Expected a vine, not {}", self.kind));
        }
        self.options::<VineRecipe>()
    }
    /// The settings of a tree or shrub, with its base seed.
    pub(crate) fn flora(&self) -> Result<FloraOptions, String> {
        Ok(FloraOptions {
            base_seed: self.base_seed,
            ..self.options::<FloraRecipe>()?
        })
    }
    pub(crate) fn options<P: Recipe>(&self) -> Result<P::Options, String> {
        let o = from_value((*self.value).clone(), self.kind).map_err(|e| e.to_string())?;
        P::check(&o)?;
        Ok(o)
    }
    pub fn validate(&self) -> Result<(), String> {
        match self.kind {
            "mushroom" => self.options::<MushroomRecipe>().map(drop),
            "flora" => self.options::<FloraRecipe>().map(drop),
            "vine" => self.options::<VineRecipe>().map(drop),
            "texture" => self.options::<TextureRecipe>().map(drop),
            "flower" => self.options::<FlowerRecipe>().map(drop),
            "fruit" => self.options::<FruitRecipe>().map(drop),
            "produce" => self.options::<ProduceRecipe>().map(drop),
            "deadwood" => self.options::<DeadwoodRecipe>().map(drop),
            "stone" => self.options::<StoneRecipe>().map(drop),
            "plant" => self.options::<PlantRecipe>().map(drop),
            _ => Err(format!("Unknown kind {}", self.kind)),
        }
    }

    /// The names of the textures this specimen is painted with, as its
    /// settings write them. Empty for a kind that names none, such as a
    /// plant or a texture itself.
    ///
    /// Add them to the key of anything kept from the specimen with
    /// [`texture_fingerprint`](crate::flora_maps::texture_fingerprint), since
    /// a texture's own settings aren't part of the specimen's.
    ///
    /// # Errors
    ///
    /// When the settings can't be read as the specimen's kind.
    pub fn texture_names(&self) -> Result<Vec<String>, String> {
        let owned = |names: Vec<&str>| names.into_iter().map(str::to_owned).collect();
        Ok(match self.kind {
            "flora" => owned(self.options::<FloraRecipe>()?.texture_names()),
            "stone" => owned(self.options::<StoneRecipe>()?.texture_names()),
            "mushroom" => owned(self.options::<MushroomRecipe>()?.texture_names()),
            "deadwood" => owned(self.options::<DeadwoodRecipe>()?.texture_names()),
            _ => Vec::new(),
        })
    }
}

/// Map a botanical or material class to its inspector section.
pub fn part(kind: &str, tag: u32) -> Option<&'static str> {
    let parts: &[&str] = match kind {
        "plant" => &["stem", "primary", "secondary"],
        "flora" => match tag {
            1..=5 | 15 => return Some("wood"),
            6..=14 | 16..=17 => return Some("foliage"),
            _ => return None,
        },
        "vine" => &["stems", "leaves", "flowers"],
        "flower" => &["cluster", "flower"],
        "fruit" => &["cluster", "fruit"],
        "produce" => &["piece", "stalk", "flesh"],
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

#[test]
fn surface_pickers_store_the_keys_of_named_textures() {
    let library = asset_library();
    let textures = library.entries(TextureRecipe::KIND);
    for (kind, slot, key, title) in [
        (
            "stone",
            "texture_sets",
            "weathered_marble",
            "Weathered Marble",
        ),
        (
            "deadwood",
            "bark_textures",
            "reticulate_willow_bark",
            "Reticulate Willow Bark",
        ),
        (
            "mushroom",
            "stem_textures",
            "pale_reticulate_stipe",
            "Pale Reticulate Stipe",
        ),
    ] {
        assert!(picks_texture(slot));
        let list = metadata(kind).1.get(slot).unwrap();
        assert!(list.iter().any(|item| item.value == key));
        let entry = textures.iter().find(|entry| entry.key == key).unwrap();
        assert_eq!(entry.name, title);
    }
    assert!(!picks_texture("end_shapes"));
    let stems = metadata("mushroom").1.get("stem_textures").unwrap();
    assert_eq!(stems[0].label, "None");
    assert!(stems[0].value.is_null());
}
