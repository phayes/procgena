//! Which settings of a plant change its maps.
use super::*;
use crate::flora_maps::{PaintKey, Painter, paint_key, swatch_key};
use procgena_flora::{FloraOptions, GameLevel, Maps};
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

/// Ferns and field plants with different kinds of leaves, which have swatches.
const SWATCHES: [&str; 5] = [
    "tg_western_sword_fern",
    "tg_lady_fern",
    "tg_new_england_aster",
    "tg_pampas_grass",
    "tg_maize",
];

#[test]
fn only_plants_with_pictures_have_a_swatch_and_only_up_close() {
    for plant in SWATCHES {
        let mut o = small(plant);
        o.game_level = GameLevel::Full;
        assert!(swatch_key(&o).is_some(), "{plant}");
        o.game_level = GameLevel::Game;
        assert_eq!(swatch_key(&o), None, "{plant}");
        o.game_level = GameLevel::Full;
        o.recipe.detail = "balanced".into();
        assert_eq!(swatch_key(&o), None, "{plant}");
    }
    let mut oak = small("tg_english_oak");
    oak.game_level = GameLevel::Full;
    assert_eq!(swatch_key(&oak), None);
}

/// The pixels of a square picture's last quarter, without `edge` pixels around it.
fn last_quarter(pixels: &[u8], edge: usize) -> Vec<&[u8]> {
    let width = (pixels.len() / 4).isqrt();
    pixels
        .chunks_exact(4 * width)
        .take(width - edge)
        .skip(width / 2 + edge)
        .map(|row| &row[4 * (width / 2 + edge)..4 * (width - edge)])
        .collect()
}

#[test]
#[ignore = "requires a GPU"]
fn a_swatch_is_the_last_quarter_of_the_foliage_maps() {
    let (d, q) = device();
    let painter = Painter::default();
    for plant in SWATCHES {
        let mut o = small(plant);
        o.game_level = GameLevel::Full;
        let whole = painter.readback(&d, &q, &o, None, true).unwrap();
        let mut e = d.create_command_encoder(&Default::default());
        let swatch = painter.encode_swatch(&d, &mut e, &o).unwrap();
        let swatch = swatch.download(&d, &q, e).unwrap();

        // The slope of the outermost pixels depends on what lies beside the quarter.
        for (name, a, b) in [
            ("colours", &whole.albedo, &swatch.albedo),
            ("normals", &whole.normal, &swatch.normal),
            ("fields", &whole.orm, &swatch.orm),
        ] {
            assert!(last_quarter(a, 1) == last_quarter(b, 1), "{plant}: {name}");
        }
        for (a, b) in whole.mips.iter().zip(&swatch.mips) {
            if a.len() > 4 {
                assert!(last_quarter(a, 0) == last_quarter(b, 0), "{plant}: mips");
            }
        }
    }
}

#[test]
#[ignore = "requires a GPU"]
fn every_plant_with_a_swatch_takes_its_whole_texture_from_it() {
    let (d, q) = device();
    let generator = Generator::new(&d);
    let mut count = 0;
    for species in procgena_flora::species() {
        let info = procgena_flora::profile(species).unwrap();
        let key = info["key"].as_str().unwrap();
        let mut recipe = (*crate::test_library::flora(key)).clone();
        recipe.flora.game_level = GameLevel::Full;
        if swatch_key(&recipe.flora).is_none() {
            continue;
        }
        let mut e = d.create_command_encoder(&Default::default());
        let mesh = generator
            .encode_flora(&d, &mut e, &Specimen::of(&recipe), None, false)
            .unwrap();
        q.submit([e.finish()]);
        let vertices = mesh.read_vertices(&d, &q).unwrap();
        assert!(!vertices.is_empty(), "{key}");
        for v in vertices {
            let inside = v.uv.iter().all(|c| (0.5..=1.).contains(c));
            assert!(v.material == 2 && inside, "{key}: {:?}", v.uv);
        }
        count += 1;
    }
    assert!(count > 300, "only {count} plants have a swatch");
}
