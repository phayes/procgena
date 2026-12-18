//! The built-in clump files in the assets folder read cleanly.

mod common;

use procgena_clump::ClumpRecipe;
use procgena_core::library::Layer;

#[test]
fn every_built_in_clump_reads_without_a_problem() {
    let library = common::library();
    assert_eq!(library.problems(), &[], "the assets folder reads cleanly");
    let entries = library.entries("clump");
    assert!(!entries.is_empty());
    for entry in entries {
        assert_eq!(entry.layer, Layer::BuiltIn);
        if let Err(error) = library.resolve::<ClumpRecipe>(&entry.key) {
            panic!("clump/{}: {error}", entry.key);
        }
    }
}
