//! `deadwood.meta.yml` is in step with the dead wood options.

mod common;

use common::recipes;

use procgena_core::meta::{KindMeta, assert_in_step};
use procgena_core::recipe::{Recipe, to_value};
use procgena_deadwood::{DEADWOOD_META, DeadwoodOptions, meta_choices};

#[test]
fn the_metadata_is_in_step_with_the_options() {
    let meta = KindMeta::parse(DEADWOOD_META).unwrap();
    let mut samples = vec![("default".to_owned(), to_value(&DeadwoodOptions::default()))];
    samples.extend(
        recipes()
            .into_iter()
            .map(|p| (p.key().to_owned(), to_value(p.options()))),
    );
    assert_in_step(&meta, &samples, &meta_choices(), &[]);
}
