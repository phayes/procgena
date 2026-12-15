//! Studio composes the two GPU generators into one preset catalogue.
//! The asset generator only needs to know about its own mesh families.
use procgena_core::{
    meta::{ChoiceLists, KindMeta, SectionMeta},
    preset::{Layer, Preset, Registry, from_value},
};
use procgena_gpu::Specimen;
use procgena_terrain::{TERRAIN_META, TerrainOptions, TerrainPreset};
use std::sync::LazyLock;

pub const TERRAIN: &str = TerrainPreset::KIND;

pub fn registry() -> Registry {
    let mut registry = procgena_gpu::registry();
    registry.register::<TerrainPreset>();
    registry
}

pub fn kinds() -> impl Iterator<Item = &'static str> {
    procgena_gpu::KINDS.into_iter().chain([TERRAIN])
}

pub fn family(kind: &str) -> &'static str {
    if kind == TERRAIN {
        "Terrain"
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
    if kind == TERRAIN {
        &LAND
    } else {
        procgena_gpu::metadata(kind)
    }
}

pub fn resolve(r: &Registry, kind: &str, key: &str, layer: Layer) -> Result<Specimen, String> {
    if kind == TERRAIN {
        let preset = r
            .resolve_from::<TerrainPreset>(key, layer)
            .map_err(|e| e.to_string())?;
        Ok(Specimen::of(&*preset))
    } else {
        Specimen::resolve(r, kind, key, layer)
    }
}

pub fn terrain(spec: &Specimen) -> Result<TerrainOptions, String> {
    let options = from_value((*spec.value).clone(), TERRAIN).map_err(|e| e.to_string())?;
    TerrainPreset::check(&options)?;
    Ok(options)
}

pub fn validate(spec: &Specimen) -> Result<(), String> {
    if spec.kind == TERRAIN {
        terrain(spec).map(drop)
    } else {
        spec.validate()
    }
}

#[test]
fn terrain_inspector_covers_every_relief_and_border_control() {
    let spec = Specimen::of(TerrainPreset::mountains());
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
