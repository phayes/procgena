//! `world.meta.yml` is in step with the World options.

use procgena_core::library::{Library, assets_dir};
use procgena_core::meta::{ChoiceLists, KindMeta, assert_in_step};
use procgena_core::recipe::{Recipe, to_value};
use procgena_world::{WORLD_META, WorldOptions, WorldRecipe};

#[test]
fn the_metadata_is_in_step_with_the_options() {
    let meta = KindMeta::parse(WORLD_META).unwrap();
    let mut samples = vec![("default".to_owned(), to_value(&WorldOptions::default()))];

    // Every built-in World.
    let mut library = Library::new();
    library.register::<WorldRecipe>();
    library.load_assets(&assets_dir()).unwrap();
    for entry in library.entries(WorldRecipe::KIND) {
        let recipe = library.resolve::<WorldRecipe>(&entry.key).unwrap();
        samples.push((entry.key, to_value(recipe.options())));
    }
    assert_in_step(&meta, &samples, &ChoiceLists::new(), &["biome"]);
}
