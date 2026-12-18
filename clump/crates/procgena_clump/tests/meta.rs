//! `clump.meta.yml` is in step with the clump options.

mod common;

use procgena_clump::{CLUMP_META, ClumpOptions};
use procgena_core::meta::{ChoiceLists, KindMeta, assert_in_step};
use procgena_core::recipe::to_value;

#[test]
fn the_metadata_is_in_step_with_the_options() {
    let meta = KindMeta::parse(CLUMP_META).unwrap();
    let mut samples = vec![("default".to_owned(), to_value(&ClumpOptions::default()))];
    samples.extend(
        common::recipes()
            .iter()
            .map(|recipe| (recipe.key.to_string(), to_value(&recipe.clump))),
    );
    assert_in_step(&meta, &samples, &ChoiceLists::new(), &[]);
}
