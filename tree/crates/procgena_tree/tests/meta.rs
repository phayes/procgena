//! Check the tree inspector metadata.

mod common;

use procgena_core::library::fill_in_references;
use procgena_core::meta::{KindMeta, assert_in_step};
use procgena_core::recipe::to_value;
use procgena_tree::{TREE_META, TreeOptions, meta_choices};

#[test]
fn the_tree_metadata_is_in_step_with_the_options() {
    let meta = KindMeta::parse(TREE_META).unwrap();
    let mut samples = vec![("default".to_owned(), to_value(&TreeOptions::default()))];
    samples.extend(common::tree_recipes().iter().map(|recipe| {
        let mut settings = to_value(&recipe.tree);
        fill_in_references(&mut settings);
        (recipe.key.to_string(), settings)
    }));
    assert_in_step(&meta, &samples, &meta_choices(), &["fruit", "flower"]);
}
