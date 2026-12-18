//! `stone.meta.yml` is in step with the stone options.

mod common;

use procgena_core::meta::{KindMeta, assert_in_step};
use procgena_core::recipe::to_value;
use procgena_stone::{STONE_META, StoneOptions, meta_choices};

#[test]
fn the_metadata_is_in_step_with_the_options() {
    let meta = KindMeta::parse(STONE_META).unwrap();
    let mut samples = vec![("default".to_owned(), to_value(&StoneOptions::default()))];
    samples.extend(
        common::recipes()
            .iter()
            .map(|recipe| (recipe.key.to_string(), to_value(&recipe.stone))),
    );
    assert_in_step(&meta, &samples, &meta_choices(), &[]);
}
