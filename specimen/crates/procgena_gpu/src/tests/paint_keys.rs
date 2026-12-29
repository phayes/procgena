//! Which settings of a plant change its maps.
use super::*;
use crate::flora_maps::{PaintKey, Painter, paint_key};
use procgena_flora::{FloraOptions, Maps};
use serde_json::Value;

/// Plants whose maps are painted by different shaders.
const PLANTS: [&str; 5] = [
    "tg_english_oak",
    "tg_apple_tree",
    "tg_sugar_pine",
    "tg_scribbly_gum",
    "tg_saguaro",
];

/// The plant with each of its settings changed in turn, with the name of the setting. Leaves out
/// changes that aren't valid.
pub(super) fn changes(o: &FloraOptions) -> Vec<(String, FloraOptions)> {
    let recipe = serde_json::to_value(&o.recipe).unwrap();
    let mut changed = vec![];
    for (name, value) in recipe.as_object().unwrap() {
        let others = match value {
            Value::Bool(on) => vec![Value::from(!on)],
            Value::Number(n) if n.is_u64() => vec![Value::from(n.as_u64().unwrap() + 1)],
            Value::Number(n) => {
                let n = n.as_f64().unwrap();
                vec![Value::from(n * 0.8), Value::from(n * 0.8 + 0.1)]
            }
            _ => continue,
        };
        for other in others.into_iter().filter(|other| other != value) {
            let mut recipe = recipe.clone();
            recipe[name] = other;
            let Ok(recipe) = serde_json::from_value(recipe) else {
                continue;
            };
            let mut o = o.clone();
            o.recipe = recipe;
            if o.validate().is_ok() {
                changed.push((name.clone(), o));
            }
        }
    }
    changed
}

/// Small maps, to paint many of them.
pub(super) fn small(key: &str) -> FloraOptions {
    let mut o = crate::test_library::flora(key).flora.clone();
    o.recipe.resolution = 256;
    o.recipe.bark_resolution = 256;
    o
}

#[test]
#[ignore = "requires a GPU"]
fn plants_with_the_same_paint_key_have_the_same_maps() {
    let (d, q) = device();
    let painter = Painter::default();
    let paint = |o: &FloraOptions, foliage| painter.readback(&d, &q, o, None, foliage).unwrap();
    let pixels = |m: Maps| (m.albedo, m.normal, m.orm, m.mips);
    for plant in PLANTS {
        let o = small(plant);
        for foliage in [false, true] {
            let key: Option<PaintKey> = paint_key(&o, foliage);
            if key.is_none() {
                continue;
            }
            let maps = pixels(paint(&o, foliage));
            for (setting, other) in changes(&o) {
                if paint_key(&other, foliage) == key {
                    let same = pixels(paint(&other, foliage)) == maps;
                    assert!(
                        same,
                        "{plant}, foliage {foliage}: {setting} changes the maps"
                    );
                }
            }
        }
    }
}

#[test]
fn growing_more_branches_keeps_the_maps_but_a_new_colour_does_not() {
    let o = small("tg_english_oak");
    let mut branchy = o.clone();
    branchy.recipe.branches += 1;
    let mut red = o.clone();
    red.recipe.bark = "#ff0000".into();
    for foliage in [false, true] {
        let key = paint_key(&o, foliage);
        assert!(key.is_some());
        assert_eq!(paint_key(&branchy, foliage), key);
    }
    assert_ne!(paint_key(&red, false), paint_key(&o, false));
}

#[test]
fn maps_that_picture_the_whole_plant_have_no_key() {
    assert_eq!(paint_key(&small("tg_lady_fern"), true), None);
    let mut textured = small("tg_english_oak");
    textured.recipe.bark = "#ff0000".into();
    textured.bark_texture = "silver_furrowed_bark".into();
    assert_eq!(paint_key(&textured, false), None);
}
