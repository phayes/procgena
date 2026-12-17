//! Studio composes the two GPU generators into one recipe catalogue.
//! The asset generator only needs to know about its own mesh families.
use procgena_core::{
    library::{Layer, Library},
    meta::{ChoiceLists, KindMeta, SectionMeta},
    recipe::{Recipe, from_value},
};
use procgena_gpu::Specimen;
use procgena_terrain::{TERRAIN_META, TerrainOptions, TerrainRecipe};
use procgena_world::{World, WorldOptions, WorldRecipe};
use serde_json::{Value, json};
use std::sync::{Arc, LazyLock};

use procgena_biome::{Biome, BiomeFile, BiomeOptions, Ecotope, EcotopeRecipe};
pub const BIOME: &str = BiomeFile::KIND;
pub const ECOTOPE: &str = EcotopeRecipe::KIND;
pub const WORLD: &str = WorldRecipe::KIND;
pub const TERRAIN: &str = TerrainRecipe::KIND;

pub fn registry() -> Library {
    let mut library = procgena_gpu::registry();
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
        let mut spec = Specimen::of(&*recipe);
        if layer == Layer::Project {
            let doc = &r
                .project_recipe(kind, key)
                .ok_or("Missing project Biome")?
                .document;
            let authored = r
                .document_settings(kind, key, doc)
                .map_err(|e| e.to_string())?;
            visit_sources(Arc::make_mut(&mut spec.value), |key, source| {
                let original = match key {
                    Some(key) => &authored["ecotopes"][key]["ecotope"],
                    None => &authored["terrain"],
                };
                if source.is_object() && procgena_core::library::slot_reference(original).is_some()
                {
                    *source = biome_link(original, source);
                }
            });
        }
        Ok(spec)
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

// The render thread cannot access the project library. Keep the named
// source beside its resolved snapshot in the draft and undo history only.
pub fn biome_link(reference: &Value, resolved: &Value) -> Value {
    json!({"$reference":reference,"$resolved":resolved})
}

fn visit_sources(value: &mut Value, mut visit: impl FnMut(Option<&str>, &mut Value)) {
    visit(None, &mut value["terrain"]);
    if let Some(rules) = value["ecotopes"].as_object_mut() {
        for (key, rule) in rules {
            visit(Some(key), &mut rule["ecotope"]);
        }
    }
}

pub fn document_value(spec: &Specimen) -> Value {
    let mut value = (*spec.value).clone();
    if spec.kind == BIOME {
        visit_sources(&mut value, |_, source| {
            if let Some(authored) = source.get_mut("$reference") {
                *source = authored.take();
            }
        });
    }
    value
}

pub fn biome(spec: &Specimen) -> Result<Biome, String> {
    let mut value = (*spec.value).clone();
    visit_sources(&mut value, |_, source| {
        if let Some(resolved) = source.get_mut("$resolved") {
            *source = resolved.take();
        }
    });
    let options: BiomeOptions = from_value(value, BIOME).map_err(|e| e.to_string())?;
    options.resolve()
}

pub fn validate(spec: &Specimen) -> Result<(), String> {
    if spec.kind == BIOME {
        biome(spec).map(drop)
    } else if spec.kind == ECOTOPE {
        ecotope(spec).map(drop)
    } else if spec.kind == WORLD {
        World::new(world(spec)?)
            .map(drop)
            .map_err(|e| e.to_string())
    } else if spec.kind == TERRAIN {
        terrain(spec).map(drop)
    } else {
        spec.validate()
    }
}

#[test]
fn terrain_inspector_covers_every_relief_and_border_control() {
    let spec = Specimen::of(TerrainRecipe::mountains());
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
        ]
    );
    let mut invalid = spec;
    std::sync::Arc::make_mut(&mut invalid.value)["edges"]["stiffness"] = 0.0.into();
    assert!(validate(&invalid).unwrap_err().contains("edges.stiffness"));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How the built-in recipes of one kind read back through a library.
    struct ReadBack {
        kind: &'static str,
        /// How many recipes were compared.
        compared: usize,
        /// How many of them refer to no other recipe.
        without_references: usize,
        /// Each recipe that differs, and how.
        problems: Vec<String>,
    }

    /// Compares each built-in recipe of `P` read through `library` with its
    /// code recipe. They must be equal, except that every bare reference in
    /// the code recipe's settings is written as `builtin:key` in the one
    /// read.
    fn read_back<P: Recipe + PartialEq + std::fmt::Debug>(library: &Library) -> ReadBack {
        use procgena_core::library::{BUILTIN, Reference, ReferenceSlot, setting_mut};
        use procgena_core::recipe::{RecipeMeta, to_value};

        let slots = P::references().slots;
        let mut result = ReadBack {
            kind: P::KIND,
            compared: 0,
            without_references: 0,
            problems: Vec::new(),
        };
        for recipe in P::all() {
            result.compared += 1;
            let key = recipe.key();
            let read = match library.resolve::<P>(&format!("{BUILTIN}:{key}")) {
                Ok(read) => read,
                Err(error) => {
                    result.problems.push(format!("{}/{key}: {error}", P::KIND));
                    continue;
                }
            };

            // Each reference the code recipe writes, with the namespace a
            // built-in reference must have.
            let mut expected = to_value(recipe.options());
            let qualified: Vec<ReferenceSlot> = slots(&expected)
                .into_iter()
                .map(|slot| {
                    let bare =
                        Reference::parse(&slot.reference).is_ok_and(|r| r.namespace.is_none());
                    let reference = if bare {
                        Reference::qualified(BUILTIN, &slot.reference)
                    } else {
                        slot.reference.clone()
                    };
                    ReferenceSlot { reference, ..slot }
                })
                .collect();
            if qualified.is_empty() {
                result.without_references += 1;
            }
            let read_tree = to_value(read.options());
            if slots(&read_tree) != qualified {
                let found = slots(&read_tree);
                result.problems.push(format!(
                    "{}/{key}: references {found:?} != {qualified:?}",
                    P::KIND
                ));
                continue;
            }

            // Everything else is the same, in the tree and in the typed
            // recipe.
            for slot in &qualified {
                let reference = Value::String(slot.reference.clone());
                match setting_mut(&mut expected, &slot.path) {
                    Some(Value::Object(map)) => {
                        map.insert("base".to_owned(), reference);
                    }
                    Some(text) => *text = reference,
                    None => unreachable!("a slot names a setting in its own tree"),
                }
            }
            if read_tree != expected {
                result.problems.push(format!(
                    "{}/{key}: settings {read_tree} != {expected}",
                    P::KIND
                ));
                continue;
            }
            let options = match from_value(expected, P::KIND) {
                Ok(options) => options,
                Err(error) => {
                    result.problems.push(format!("{}/{key}: {error}", P::KIND));
                    continue;
                }
            };
            let meta = RecipeMeta {
                key: key.to_owned(),
                name: recipe.name().to_owned(),
                description: recipe.description().to_owned(),
                group: recipe.group().to_owned(),
                ..RecipeMeta::default()
            };
            let rebuilt = P::from_parts(meta, options, Some(recipe));
            if rebuilt != *read {
                result
                    .problems
                    .push(format!("{}/{key}: {read:?} != {rebuilt:?}", P::KIND));
            }
        }
        result
    }

    /// The kinds the asset generators register are checked in
    /// `procgena_gpu`; these are the ones the Studio adds.
    #[test]
    fn every_studio_built_in_reads_back_through_its_settings() {
        let r = registry();
        let results = [
            read_back::<EcotopeRecipe>(&r),
            read_back::<TerrainRecipe>(&r),
            read_back::<BiomeFile>(&r),
            read_back::<WorldRecipe>(&r),
        ];
        let added: Vec<&str> = r
            .kinds()
            .filter(|kind| !procgena_gpu::KINDS.contains(kind))
            .collect();
        let kinds: Vec<&str> = results.iter().map(|result| result.kind).collect();
        assert_eq!(added, kinds);
        let problems: Vec<&String> = results.iter().flat_map(|r| &r.problems).collect();
        assert!(problems.is_empty(), "{problems:#?}");
        let counts: Vec<(&str, usize, usize)> = results
            .iter()
            .map(|r| (r.kind, r.compared, r.without_references))
            .collect();
        assert_eq!(
            counts,
            [
                ("ecotope", 58, 16),
                ("terrain", 10, 10),
                ("biome", 13, 0),
                ("world", 8, 8)
            ]
        );
    }
}
