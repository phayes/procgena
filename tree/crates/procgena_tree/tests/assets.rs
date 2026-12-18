//! The built-in tree files in the assets folder read cleanly.

mod common;

use procgena_core::library::Layer;
use procgena_tree::TreeRecipe;

#[test]
fn every_built_in_tree_reads_without_a_problem() {
    let library = common::library();
    assert_eq!(library.problems(), &[], "the assets folder reads cleanly");
    let entries = library.entries("tree");
    assert!(!entries.is_empty());
    for entry in entries {
        assert_eq!(entry.layer, Layer::BuiltIn);
        if let Err(error) = library.resolve::<TreeRecipe>(&entry.key) {
            panic!("tree/{}: {error}", entry.key);
        }
    }
}
