//! The plant files the examples carry for a browser are exactly the
//! built-in plant files of the assets folder.

use std::collections::BTreeSet;

use procgena_core::library::assets_dir;

#[allow(dead_code, reason = "only the list of keys is checked here")]
#[path = "../../examples/web_library/mod.rs"]
mod examples;

#[test]
fn the_examples_carry_every_built_in_plant_file() {
    let folder = assets_dir().join("recipes/plant");
    let files: BTreeSet<String> = std::fs::read_dir(&folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter_map(|name| name.strip_suffix(".plant.yml").map(str::to_owned))
        .collect();
    let carried: BTreeSet<String> = examples::PLANT_KEYS
        .iter()
        .map(|&key| key.to_owned())
        .collect();
    assert_eq!(
        carried.len(),
        examples::PLANT_KEYS.len(),
        "a key is listed twice"
    );
    assert_eq!(
        carried,
        files,
        "examples/web_library/mod.rs must list every file of {}",
        folder.display()
    );
}
