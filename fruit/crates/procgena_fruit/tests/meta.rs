//! `fruit.meta.yml` and `flower.meta.yml` are in step with the cluster
//! options.

use procgena_core::meta::{ChoiceLists, KindMeta, assert_in_step};
use procgena_core::recipe::{Recipe, to_value};
use procgena_fruit::{FLOWER_META, FRUIT_META, FlowerRecipe, FruitOptions, FruitRecipe};

#[test]
fn the_fruit_metadata_is_in_step_with_the_options() {
    let meta = KindMeta::parse(FRUIT_META).unwrap();
    let mut samples = vec![("default".to_owned(), to_value(&FruitOptions::default()))];
    samples.extend(FruitRecipe::all().map(|p| (p.key().to_owned(), to_value(p.options()))));
    assert_in_step(&meta, &samples, &ChoiceLists::new(), &[]);
}

#[test]
fn the_flower_metadata_is_in_step_with_the_options() {
    let meta = KindMeta::parse(FLOWER_META).unwrap();
    let samples: Vec<_> = FlowerRecipe::all()
        .map(|p| (p.key().to_owned(), to_value(p.options())))
        .collect();
    assert_in_step(&meta, &samples, &ChoiceLists::new(), &[]);
}
