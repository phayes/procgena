//! Check the tree inspector metadata.

use procgena_core::meta::{KindMeta, assert_in_step};
use procgena_core::preset::{Preset, to_value};
use procgena_tree::{TREE_META, TreeOptions, TreePreset, meta_choices};

#[test]
fn the_tree_metadata_is_in_step_with_the_options() {
    let meta = KindMeta::parse(TREE_META).unwrap();
    let mut samples = vec![("default".to_owned(), to_value(&TreeOptions::default()))];
    samples.extend(TreePreset::all().map(|p| (p.key().to_owned(), to_value(p.options()))));
    assert_in_step(&meta, &samples, &meta_choices(), &["fruit", "flower"]);
}
