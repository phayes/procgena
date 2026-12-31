//! Studio composes the two GPU generators into one recipe catalogue.
//! The asset generator only needs to know about its own mesh families.
use procgena_core::{
    DEFAULT_BASE_SEED,
    library::{Layer, Library, restore_references},
    meta::{ChoiceLists, KindMeta, SectionMeta},
    recipe::{Recipe, from_value},
};
use procgena_gpu::Specimen;
use procgena_terrain::{TERRAIN_META, TerrainOptions, TerrainRecipe};
use procgena_world::{World, WorldOptions, WorldRecipe};
use serde_json::Value;
use std::sync::LazyLock;

use procgena_biome::{
    Biome, BiomeFile, BiomeOptions, BiomeRecipe, BuiltInBiomesError, Ecotope, EcotopeRecipe,
};
/// Names one recipe Studio lists: a recipe of the library, or a draft
/// that isn't one.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum RecipeId {
    /// The recipe `key` of kind `kind` in `layer`.
    Recipe {
        kind: &'static str,
        layer: Layer,
        key: String,
    },
    /// The `n`th draft of this run that isn't a recipe of the library: a
    /// TreeGen import, or a recipe whose file was removed while it had
    /// unsaved edits.
    Loose(u32),
}

impl RecipeId {
    /// The recipe `key` of kind `kind`: a built-in one if `builtin`, else
    /// the project's.
    pub fn recipe(kind: &'static str, key: &str, builtin: bool) -> Self {
        Self::Recipe {
            kind,
            layer: if builtin {
                Layer::BuiltIn
            } else {
                Layer::Project
            },
            key: key.to_owned(),
        }
    }
}

pub const BIOME: &str = BiomeFile::KIND;
pub const ECOTOPE: &str = EcotopeRecipe::KIND;
pub const WORLD: &str = WorldRecipe::KIND;
pub const TERRAIN: &str = TerrainRecipe::KIND;
pub const VINE: &str = procgena_flora::vine::VineRecipe::KIND;

/// A library of every kind Studio edits: the asset kinds of
/// [`procgena_gpu::asset_library`], with Ecotopes, Terrains, Biomes and
/// Worlds, holding the built-in recipes and no project.
///
/// # Panics
///
/// If the folder of built-in assets can't be read, as for
/// [`procgena_gpu::asset_library`].
pub fn builtin_library() -> Library {
    let mut library = procgena_gpu::asset_library();
    library
        .register::<EcotopeRecipe>()
        .register::<TerrainRecipe>()
        .register::<BiomeFile>()
        .register::<WorldRecipe>();
    library
}

pub fn kinds() -> impl Iterator<Item = &'static str> {
    procgena_gpu::KINDS
        .into_iter()
        .chain([ECOTOPE, TERRAIN, BIOME, WORLD])
}

pub fn family(kind: &str) -> &'static str {
    if kind == BIOME {
        "Biomes"
    } else if kind == ECOTOPE {
        "Ecotopes"
    } else if kind == TERRAIN {
        "Terrain"
    } else if kind == WORLD {
        "World"
    } else {
        procgena_gpu::family(kind)
    }
}

pub fn metadata(kind: &str) -> &'static (KindMeta, ChoiceLists) {
    static LAND: LazyLock<(KindMeta, ChoiceLists)> = LazyLock::new(|| {
        let mut meta = KindMeta::parse(TERRAIN_META).expect("embedded terrain metadata");
        // The GPU generates natural ground. Preserve the feature settings
        // in the document without offering controls that have no effect.
        meta.parts.retain(|(name, _)| name == "land");
        // Land, each relief layer and Borders sit one click away.
        meta.sections = meta
            .sections
            .into_iter()
            .filter(|s| s.part.as_deref() == Some("land"))
            .flat_map(|section| {
                section
                    .groups
                    .into_iter()
                    .map(move |mut group| SectionMeta {
                        title: group.title.take().unwrap_or_else(|| section.title.clone()),
                        part: section.part.clone(),
                        groups: vec![group],
                    })
            })
            .collect();
        (meta, ChoiceLists::new())
    });
    static MAP: LazyLock<(KindMeta, ChoiceLists)> = LazyLock::new(|| {
        (
            KindMeta::parse(procgena_world::WORLD_META).expect("embedded world metadata"),
            ChoiceLists::new(),
        )
    });
    if kind == WORLD {
        &MAP
    } else if kind == TERRAIN {
        &LAND
    } else {
        procgena_gpu::metadata(kind)
    }
}

pub fn resolve(r: &Library, kind: &str, key: &str, layer: Layer) -> Result<Specimen, String> {
    if kind == BIOME {
        let recipe = r
            .resolve_from::<BiomeFile>(key, layer)
            .map_err(|e| e.to_string())?;
        Ok(Specimen::of(&*recipe))
    } else if kind == ECOTOPE {
        let recipe = r
            .resolve_from::<EcotopeRecipe>(key, layer)
            .map_err(|e| e.to_string())?;
        Ok(Specimen::of(&*recipe))
    } else if kind == WORLD {
        let recipe = r
            .resolve_from::<WorldRecipe>(key, layer)
            .map_err(|e| e.to_string())?;
        Ok(Specimen::of(&*recipe))
    } else if kind == TERRAIN {
        let recipe = r
            .resolve_from::<TerrainRecipe>(key, layer)
            .map_err(|e| e.to_string())?;
        Ok(Specimen::of(&*recipe))
    } else {
        Specimen::resolve(r, kind, key, layer)
    }
}

pub fn terrain(spec: &Specimen) -> Result<TerrainOptions, String> {
    let options = from_value((*spec.value).clone(), TERRAIN).map_err(|e| e.to_string())?;
    TerrainRecipe::check(&options)?;
    Ok(options)
}

pub fn world(spec: &Specimen) -> Result<WorldOptions, String> {
    from_value((*spec.value).clone(), WORLD).map_err(|e| e.to_string())
}

pub fn ecotope(spec: &Specimen) -> Result<Ecotope, String> {
    let eco: Ecotope = from_value((*spec.value).clone(), ECOTOPE).map_err(|e| e.to_string())?;
    eco.validate()?;
    Ok(eco)
}

/// The settings of `spec` as a file writes them: links replaced by the
/// references their authors wrote.
pub fn document_value(spec: &Specimen) -> Value {
    let mut value = (*spec.value).clone();
    restore_references(&mut value);
    value
}

pub fn biome(spec: &Specimen) -> Result<Biome, String> {
    let options: BiomeOptions =
        from_value((*spec.value).clone(), BIOME).map_err(|e| e.to_string())?;
    options.resolve()
}

/// The names of every texture a picture of `spec` is painted with: those
/// its settings name, and for an Ecotope or Biome those of every asset it
/// places. Each name appears once, in sorted order.
///
/// # Errors
///
/// When the settings, or those of an asset placed, can't be read.
pub fn texture_names(spec: &Specimen) -> Result<Vec<String>, String> {
    use procgena_biome::AssetOptions;
    // The textures of each Ecotope's assets.
    let placed = |ecotopes: &mut dyn Iterator<Item = &Ecotope>| -> Vec<String> {
        ecotopes
            .flat_map(|eco| eco.layers.values())
            .flat_map(|layer| layer.entries.values())
            .flat_map(|entry| match entry.asset.options() {
                AssetOptions::Flora(o) => o.texture_names(),
                AssetOptions::Stone(o) => o.texture_names(),
                AssetOptions::Mushroom(o) => o.texture_names(),
                AssetOptions::Deadwood(o) => o.texture_names(),
                AssetOptions::Plant(_) => Vec::new(),
            })
            .map(str::to_owned)
            .collect()
    };
    let mut names = if spec.kind == ECOTOPE {
        placed(&mut std::iter::once(&ecotope(spec)?))
    } else if spec.kind == BIOME {
        let biome = biome(spec)?;
        placed(&mut biome.ecotope_rules.iter().map(|rule| &rule.ecotope))
    } else {
        spec.texture_names()?
    };
    names.sort();
    names.dedup();
    Ok(names)
}

/// The Biomes a World can name, or why the built-in ones couldn't be read.
pub type Biomes = Result<Vec<BiomeRecipe>, BuiltInBiomesError>;

/// The Biomes of `library` that a World can name: the built-in ones, then
/// the project's under their qualified keys. The project Biomes that can't
/// be read are left out, and `issues` says why.
pub fn biomes(library: &Library, issues: &mut Vec<String>) -> Biomes {
    let mut biomes = BiomeRecipe::built_in(library)?;
    for biome in BiomeRecipe::of_project(library)? {
        match biome {
            Ok(biome) => biomes.push(biome),
            Err(error) => issues.push(error.to_string()),
        }
    }
    Ok(biomes)
}

/// Whether `options` name the Biome `key` anywhere.
fn names_biome(options: &WorldOptions, key: &str) -> bool {
    options.pins.iter().any(|pin| pin.biome == key)
        || options.biomes.fallback == key
        || options.biomes.rules.iter().any(|rule| rule.biome == key)
        || options.biome_selection.as_ref().is_some_and(|s| {
            s.suitability.contains_key(key)
                || s.compatibility
                    .pairs
                    .iter()
                    .any(|pair| pair.a == key || pair.b == key)
        })
}

/// The World for `options`, choosing among `biomes`, in a project with base
/// seed `base_seed`.
///
/// # Errors
///
/// Why `biomes` couldn't be read, or why the World can't be made.
pub fn world_of(options: WorldOptions, biomes: &Biomes, base_seed: u32) -> Result<World, String> {
    let biomes = biomes.as_ref().map_err(ToString::to_string)?;

    // A World is shaped by every Biome it is given, used or not, so a
    // project Biome joins only the Worlds that name it.
    let wanted = biomes
        .iter()
        .filter(|biome| !biome.key.contains(':') || names_biome(&options, &biome.key))
        .cloned()
        .collect();
    World::with_biomes(options, wanted, base_seed).map_err(|e| e.to_string())
}

/// Checks the settings of `spec`. A World is checked against `biomes`, the
/// Biomes it chooses among.
pub fn validate(spec: &Specimen, biomes: &Biomes) -> Result<(), String> {
    if spec.kind == BIOME {
        biome(spec).map(drop)
    } else if spec.kind == ECOTOPE {
        ecotope(spec).map(drop)
    } else if spec.kind == WORLD {
        world_of(world(spec)?, biomes, DEFAULT_BASE_SEED).map(drop)
    } else if spec.kind == TERRAIN {
        terrain(spec).map(drop)
    } else {
        spec.validate()
    }
}

#[test]
fn terrain_inspector_covers_every_relief_and_border_control() {
    let mountains = builtin_library()
        .resolve::<TerrainRecipe>("mountains")
        .unwrap();
    let spec = Specimen::of(&*mountains);
    let (meta, _) = metadata(TERRAIN);
    let rows = meta
        .layout(&spec.value)
        .into_iter()
        .flat_map(|section| section.groups)
        .flat_map(|group| group.settings)
        .filter(|row| row.shown)
        .map(|row| row.path.to_string())
        .collect::<Vec<_>>();
    assert_eq!(
        rows,
        [
            "base.elevation",
            "base.erosion",
            "base.swells.height",
            "base.swells.wavelength",
            "base.swells.octaves",
            "base.swells.roughness",
            "base.hills.height",
            "base.hills.wavelength",
            "base.hills.octaves",
            "base.hills.roughness",
            "base.mountains.height",
            "base.mountains.wavelength",
            "base.mountains.coverage",
            "base.mountains.octaves",
            "edges.stiffness",
            "edges.margin",
            "edges.blend",
        ]
    );
    let mut invalid = spec;
    std::sync::Arc::make_mut(&mut invalid.value)["edges"]["stiffness"] = 0.0.into();
    assert!(
        validate(&invalid, &Ok(Vec::new()))
            .unwrap_err()
            .contains("edges.stiffness")
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The whole folder of built-in assets reads without a problem, and
    /// every recipe in it reads, for every kind Studio edits. Studio edits
    /// every kind with a folder there except clumps and trees, whose own
    /// crates check their folders.
    #[test]
    fn the_whole_assets_folder_loads_without_a_problem() {
        use std::collections::BTreeSet;
        let library = builtin_library();
        assert_eq!(library.problems(), &[], "the assets folder reads cleanly");

        // Every kind with a folder is Studio's, but clumps and trees.
        let recipes = procgena_core::library::assets_dir().join("recipes");
        let folders: BTreeSet<String> = std::fs::read_dir(&recipes)
            .unwrap()
            .map(|entry| entry.unwrap())
            .filter(|entry| entry.file_type().unwrap().is_dir())
            .map(|entry| entry.file_name().into_string().unwrap())
            .collect();
        let kinds: BTreeSet<String> = library.kinds().map(str::to_owned).collect();
        let skipped: Vec<&String> = folders.difference(&kinds).collect();
        assert_eq!(skipped, ["clump", "tree"]);

        // Every recipe reads.
        let mut problems = Vec::new();
        for kind in library.kinds() {
            for entry in library.entries(kind) {
                if let Err(error) = resolve(&library, kind, &entry.key, entry.layer) {
                    problems.push(format!("{kind}/{}: {error}", entry.key));
                }
            }
        }
        assert!(problems.is_empty(), "{problems:#?}");
    }

    /// Saving a built-in recipe unchanged as a new project recipe, as the
    /// Studio does, keeps it as its base and writes no settings of its own:
    /// the settings the Studio holds read back as the base's full settings.
    #[test]
    fn a_built_in_saved_unchanged_keeps_its_base() {
        use procgena_core::recipe::Document;
        let library = builtin_library();
        let mut checked = 0;
        let mut problems = Vec::new();
        for kind in library.kinds() {
            for entry in library.entries(kind) {
                let key = &entry.key;
                checked += 1;
                let spec = match resolve(&library, kind, key, Layer::BuiltIn) {
                    Ok(spec) => spec,
                    Err(error) => {
                        problems.push(format!("{kind}/{key}: {error}"));
                        continue;
                    }
                };
                let settings = document_value(&spec);
                let document = Document {
                    base: Some(library.base_for(kind, key, Layer::BuiltIn, key)),
                    settings: Some(settings.clone()),
                    ..Document::default()
                };
                match library.document_settings(kind, key, &document) {
                    Ok(read) if read == settings => {}
                    Ok(read) => problems.push(format!("{kind}/{key}: {read} != {settings}")),
                    Err(error) => problems.push(format!("{kind}/{key}: {error}")),
                }
                let text = library.file_text(kind, key, &document).unwrap();
                if text.contains(&format!("{kind}:")) {
                    problems.push(format!("{kind}/{key} saves settings:\n{text}"));
                }
            }
        }
        assert!(problems.is_empty(), "{problems:#?}");
        assert_eq!(checked, 2359);
    }
}
