//! `fruit.meta.yml` and `flower.meta.yml` are in step with the cluster
//! options.

mod common;

use procgena_core::meta::{ChoiceLists, KindMeta, assert_in_step};
use procgena_core::recipe::to_value;
use procgena_fruit::{FLOWER_META, FRUIT_META, FruitOptions};

#[test]
fn the_fruit_metadata_is_in_step_with_the_options() {
    let meta = KindMeta::parse(FRUIT_META).unwrap();
    let mut samples = vec![("default".to_owned(), to_value(&FruitOptions::default()))];
    samples.extend(
        common::fruits()
            .into_iter()
            .map(|(key, options)| (key, to_value(&options))),
    );
    assert_in_step(&meta, &samples, &ChoiceLists::new(), &[]);
}

#[test]
fn the_flower_metadata_is_in_step_with_the_options() {
    let meta = KindMeta::parse(FLOWER_META).unwrap();
    let samples: Vec<_> = common::flowers()
        .into_iter()
        .map(|(key, options)| (key, to_value(&options)))
        .collect();
    assert_in_step(&meta, &samples, &ChoiceLists::new(), &[]);
}
