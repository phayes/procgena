//! Links in Ecotope entries, Biome rules and a Biome's Terrain: read as the
//! settings they hold, written back as links, and saved as references.

use glam::{DVec2, Vec2};
use procgena_biome::{
    Asset, BiomeFile, BiomeOptions, Ecotope, EcotopeRecipe, EcotopeSource, PlacementArea,
    PlacementInput,
};
use procgena_core::FlatGround;
use procgena_core::library::link;
use procgena_core::recipe::{self, RecipeMeta};
use procgena_core::recipe::{from_value, to_value};
use procgena_terrain::TerrainRecipe;
use serde_json::{Value, json};

/// One built-in recipe of each asset kind.
const ASSETS: [(&str, &str); 5] = [
    ("flora", "tg_bigleaf_maple"),
    ("stone", "boulder"),
    ("mushroom", "fly_agaric"),
    ("deadwood", "mossy_log"),
    ("plant", "moss"),
];

mod support;
use support::{library, linked};

/// The full settings that `source`, what an entry of asset kind `kind`
/// names, reads as, given inline without a link.
fn inline(kind: &str, source: Value) -> Value {
    linked(kind, source)["$resolved"].take()
}

/// `settings` of `kind`, written as the text of a file.
fn file_text(kind: &str, settings: Value) -> String {
    recipe::to_yaml(&json!({ kind: settings }))
}

/// The layer an entry of asset kind `kind` goes in.
fn layer_of(kind: &str) -> &'static str {
    if kind == "plant" { "ground" } else { "things" }
}

/// An Ecotope holding `entries`, each an entry's settings as a file holds
/// them: plants in a cover layer, everything else in a points layer.
fn ecotope(entries: Value) -> Ecotope {
    let (mut things, mut ground) = (serde_json::Map::new(), serde_json::Map::new());
    for (key, entry) in entries.as_object().unwrap() {
        let layer = if entry.get("plant").is_some() {
            &mut ground
        } else {
            &mut things
        };
        layer.insert(key.clone(), entry.clone());
    }
    let mut layers = json!({
        "things": { "priority": 10, "algorithm": "points", "entries": things },
        "ground": { "priority": 5, "algorithm": "cover", "entries": ground },
    });
    layers
        .as_object_mut()
        .unwrap()
        .retain(|_, l| !l["entries"].as_object().unwrap().is_empty());
    from_value(json!({ "default_seed": 9, "layers": layers }), "ecotope").unwrap()
}

/// The entries of every asset kind, each its built-in recipe with
/// `wrap` applied to what its author wrote.
fn every_kind(wrap: impl Fn(&str, Value) -> Value) -> Value {
    let mut entries = serde_json::Map::new();
    for (kind, key) in ASSETS {
        let mut entry = json!({ kind: wrap(kind, json!(key)), "density": 0.05 });
        if kind != "plant" {
            entry["spacing"] = json!(1.0);
        }
        entries.insert(kind.to_owned(), entry);
    }
    Value::Object(entries)
}

#[test]
fn every_asset_kind_reads_a_link_as_the_settings_it_names() {
    let library = library();
    for (kind, key) in ASSETS {
        let named = library.settings(kind, key).unwrap();
        let in_full = Asset::new(kind, named.clone()).unwrap();
        let from_link = Asset::new(kind, link(json!(key), named.clone())).unwrap();
        assert_eq!(from_link.options(), in_full.options(), "{kind}");
        assert_eq!(from_link.source(), &json!(key), "{kind}");
        assert_eq!(from_link.settings(), in_full.settings(), "{kind}");
        assert_eq!(from_link.settings(), named, "{kind}");
    }
}

#[test]
fn an_entry_read_from_a_link_writes_the_link_back_with_both_halves() {
    let read = ecotope(every_kind(linked));
    let data = to_value(&read);
    for (kind, key) in ASSETS {
        let written = &data["layers"][layer_of(kind)]["entries"][kind][kind];
        assert_eq!(written, &linked(kind, json!(key)), "{kind}");
    }
    let again: Ecotope = from_value(data, "ecotope").unwrap();
    assert_eq!(again, read);

    // An entry given in full stays as it was given.
    let plain = to_value(&ecotope(every_kind(inline)));
    assert_eq!(
        plain["layers"]["things"]["entries"]["stone"]["stone"],
        inline("stone", json!("boulder"))
    );
}

#[test]
fn an_entrys_own_changes_survive_a_link() {
    let source = json!({ "base": "river_stone", "scale": 0.7 });
    let read = ecotope(json!({
        "tuned": { "stone": linked("stone", source.clone()), "density": 0.05 }
    }));
    let entry = &read
        .layers
        .values()
        .next()
        .unwrap()
        .entries
        .values()
        .next()
        .unwrap();
    assert_eq!(entry.asset.source(), &source);
    assert_eq!(entry.asset.settings()["scale"], json!(0.7));

    let again: Ecotope = from_value(to_value(&read), "ecotope").unwrap();
    assert_eq!(again, read);
}

#[test]
fn links_change_no_specimen_or_placement() {
    let plain = ecotope(every_kind(inline));
    let from_links = ecotope(every_kind(linked));
    let input = PlacementInput::new(
        &FlatGround,
        PlacementArea::new(DVec2::new(30., -12.), Vec2::splat(24.)),
        plain.default_seed,
    );
    let (plain, from_links) = (
        plain.place(&input).unwrap(),
        from_links.place(&input).unwrap(),
    );
    assert_eq!(plain.layers().len(), from_links.layers().len());
    for (a, b) in plain.layers().iter().zip(from_links.layers()) {
        assert!(!a.copies().is_empty());
        assert_eq!(a.copies(), b.copies());
        for key in a.settings.entries.keys() {
            for slot in 0..3 {
                assert_eq!(
                    a.variant_seed(key, slot),
                    b.variant_seed(key, slot),
                    "{key}"
                );
            }
        }
    }
}

#[test]
fn a_saved_file_holds_the_reference_not_the_link() {
    let source = json!({ "base": "river_stone", "scale": 0.7 });
    let mut recipe = EcotopeRecipe::named("boulder_field").unwrap().clone();
    recipe.ecotope = ecotope(json!({
        "boulders": { "stone": linked("stone", json!("boulder")), "density": 0.01 },
        "tuned": { "stone": linked("stone", source), "density": 0.05 },
    }));
    let text = recipe.to_file(None);
    assert!(
        !text.contains("$reference") && !text.contains("$resolved"),
        "{text}"
    );
    assert!(text.contains("stone: boulder"), "{text}");
    assert!(text.contains("base: river_stone"), "{text}");

    // Read through a library, it gives the same Ecotope.
    let read = library()
        .read::<EcotopeRecipe>("test", &text)
        .unwrap()
        .ecotope;
    assert_eq!(read, recipe.ecotope);
}

#[test]
fn a_malformed_link_gives_a_clear_error() {
    let read = |stone: Value| {
        from_value::<Ecotope>(
            json!({ "layers": { "rocks": { "priority": 1, "algorithm": "points",
                "entries": { "rock": { "stone": stone, "density": 0.1 } } } } }),
            "ecotope",
        )
        .unwrap_err()
        .to_string()
    };

    // Half a link.
    let error = read(json!({ "$reference": "boulder" }));
    assert!(
        error.contains("ecotope.layers.rocks.entries.rock"),
        "{error}"
    );
    assert!(
        error.contains("a link holds `$reference` and `$resolved`"),
        "{error}"
    );

    // A link whose reference names nothing.
    let error = read(link(json!(3), json!({})));
    assert!(
        error.contains("Expected a stone recipe reference in a link"),
        "{error}"
    );

    // Bad settings name the author's path, not `$resolved`.
    let error = read(link(json!("boulder"), json!({ "scale": "big" })));
    assert!(
        error.contains("ecotope.layers.rocks.entries.rock"),
        "{error}"
    );
    assert!(error.contains("stone.scale"), "{error}");
    assert!(!error.contains("$resolved"), "{error}");
}

/// `ecotope`'s settings with every entry's asset turned into a link.
fn with_linked_entries(ecotope: &Ecotope) -> Value {
    let mut value = to_value(ecotope);
    for layer in value["layers"].as_object_mut().unwrap().values_mut() {
        for entry in layer["entries"].as_object_mut().unwrap().values_mut() {
            let kind = ASSETS
                .iter()
                .map(|(kind, _)| *kind)
                .find(|kind| entry.get(*kind).is_some())
                .unwrap();
            entry[kind] = linked(kind, entry[kind].clone());
        }
    }
    value
}

/// The Biome settings of a rock garden, with references as a file names
/// them or with links: its Terrain, its rules' Ecotopes and their entries.
fn rock_garden(links: bool) -> Value {
    let terrain = TerrainRecipe::named("dunes").unwrap().terrain.clone();
    let ecotope = |key: &str| {
        if links {
            let ecotope = &EcotopeRecipe::named(key).unwrap().ecotope;
            link(json!(key), with_linked_entries(ecotope))
        } else {
            json!(key)
        }
    };
    json!({
        "default_seed": 7,
        "terrain": if links { link(json!("dunes"), to_value(&terrain)) } else { json!("dunes") },
        "ecotopes": {
            "stones": {
                "ecotope": ecotope("boulder_field"),
                "landforms": ["ridge", "peak", "slope"],
            },
            "lavender": { "ecotope": ecotope("lavender"), "landforms": ["plain"] },
        },
    })
}

/// The rock garden's file, with references, read through a library.
fn rock_garden_file() -> BiomeOptions {
    library()
        .read::<BiomeFile>("garden", &file_text("biome", rock_garden(false)))
        .unwrap()
        .options
}

#[test]
fn a_biome_reads_linked_terrain_and_ecotopes_as_their_settings() {
    let plain = rock_garden_file();
    let linked: BiomeOptions = from_value(rock_garden(true), "biome").unwrap();
    assert_eq!(linked.terrain.reference, Some(json!("dunes")));
    assert_eq!(linked.terrain, plain.terrain);
    let (_, stones) = linked
        .ecotopes
        .iter()
        .find(|(key, _)| key.as_str() == "stones")
        .unwrap();
    let stones = &stones.ecotope;
    assert!(
        matches!(stones, EcotopeSource::Linked { reference, .. } if reference == "boulder_field")
    );

    let (plain, linked) = (plain.resolve().unwrap(), linked.resolve().unwrap());
    assert_eq!(linked.terrain_options(31), plain.terrain_options(31));
    let input = PlacementInput::new(
        &FlatGround,
        PlacementArea::new(DVec2::new(-5., 40.), Vec2::splat(24.)),
        3,
    );
    for (a, b) in plain.ecotope_rules.iter().zip(&linked.ecotope_rules) {
        let (a, b) = (
            a.ecotope.place(&input).unwrap(),
            b.ecotope.place(&input).unwrap(),
        );
        assert_eq!(a.layers().len(), b.layers().len());
        for (a, b) in a.layers().iter().zip(b.layers()) {
            assert_eq!(a.copies(), b.copies());
        }
    }
}

#[test]
fn a_biome_read_from_links_writes_them_back() {
    let read: BiomeOptions = from_value(rock_garden(true), "biome").unwrap();
    let data = to_value(&read);
    let authored = rock_garden(true);
    assert_eq!(data["terrain"], authored["terrain"]);
    assert_eq!(
        data["ecotopes"]["stones"]["ecotope"],
        authored["ecotopes"]["stones"]["ecotope"]
    );
    assert_eq!(
        data["ecotopes"]["lavender"]["ecotope"],
        authored["ecotopes"]["lavender"]["ecotope"]
    );
    let again: BiomeOptions = from_value(data, "biome").unwrap();
    assert_eq!(again, read);
}

#[test]
fn a_saved_biome_holds_references_not_links() {
    let file = BiomeFile {
        meta: RecipeMeta {
            key: "garden".into(),
            name: "Garden".into(),
            ..RecipeMeta::default()
        },
        options: from_value(rock_garden(true), "biome").unwrap(),
    };
    let text = recipe::write(&file, None);
    assert!(
        !text.contains("$reference") && !text.contains("$resolved"),
        "{text}"
    );
    assert!(text.contains("terrain: dunes"), "{text}");
    assert!(text.contains("ecotope: boulder_field"), "{text}");
    let read = library().read::<BiomeFile>("garden", &text).unwrap();
    assert_eq!(read.options, rock_garden_file());
}

#[test]
fn a_malformed_biome_link_gives_a_clear_error() {
    let read = |change: fn(&mut Value)| {
        let mut value = rock_garden(true);
        change(&mut value);
        from_value::<BiomeOptions>(value, "biome")
            .unwrap_err()
            .to_string()
    };

    // A Terrain link without its settings.
    let error = read(|v| v["terrain"] = json!({ "$reference": "dunes" }));
    assert!(error.starts_with("biome.terrain"), "{error}");
    assert!(
        error.contains("a link holds `$reference` and `$resolved`"),
        "{error}"
    );

    // Bad settings inside a linked Ecotope name the author's path.
    let error = read(|v| {
        v["ecotopes"]["stones"]["ecotope"]["$resolved"]["layers"]["boulders"]["priority"] =
            json!("high");
    });
    assert!(
        error.starts_with("biome.ecotopes.stones.ecotope"),
        "{error}"
    );
    assert!(error.contains("layers.boulders.priority"), "{error}");
    assert!(!error.contains("$resolved"), "{error}");

    // A link whose reference names nothing.
    let error = read(|v| v["terrain"] = link(json!(["dunes"]), json!({})));
    assert!(
        error.contains("Expected a terrain recipe reference in a link"),
        "{error}"
    );
}
