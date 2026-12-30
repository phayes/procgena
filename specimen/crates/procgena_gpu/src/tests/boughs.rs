//! Trees whose recipes make their stems and branches crooked.
use super::*;
use procgena_flora::FloraRecipe;

/// Trees whose limbs grow in different ways: single and several stems, upright, spired and
/// hanging crowns.
const TREES: [&str; 6] = [
    "tg_english_oak",
    "tg_paper_birch",
    "tg_quaking_aspen",
    "tg_scots_pine",
    "tg_douglas_fir",
    "tg_weeping_willow",
];

fn crooked(key: &str, crook: f64) -> FloraRecipe {
    let mut recipe = full(key);
    recipe.flora.recipe.crook = crook;
    recipe.flora.validate().unwrap();
    recipe
}

/// The wood of a tree and the places of its sprigs, as numbers.
fn parts(g: &Generator, d: &wgpu::Device, q: &wgpu::Queue, recipe: &FloraRecipe) -> Vec<f32> {
    let mut encoder = d.create_command_encoder(&Default::default());
    let mesh = encode_any(g, d, &mut encoder, &Specimen::of(recipe), false);
    q.submit([encoder.finish()]);
    let (vertices, sprigs) = mesh.read_parts(d, q).unwrap();
    assert!(!vertices.is_empty());
    let places = sprigs.iter().flat_map(|s| &s.placements);
    let places: Vec<_> = places.flat_map(|place| place.position).collect();
    assert!(!places.is_empty());
    let mut all: Vec<_> = vertices.iter().flat_map(|v| v.position).collect();
    all.extend(places);
    all
}

#[test]
#[ignore = "requires a GPU"]
fn crook_changes_every_kind_of_tree() {
    let (d, q) = device();
    let generator = Generator::new(&d);
    for key in TREES {
        let height = full(key).flora.recipe.height as f32;
        let smooth = parts(&generator, &d, &q, &full(key));
        for crook in [0.4, 1.] {
            let bent = parts(&generator, &d, &q, &crooked(key, crook));
            assert!(bent != smooth, "{key}: {crook} changes nothing");
            assert!(
                bent.iter().all(|x| x.is_finite() && x.abs() < 3. * height),
                "{key}: {crook}"
            );
        }
    }
}
