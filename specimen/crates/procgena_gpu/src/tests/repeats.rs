//! Checks that growing a field plant again gives the same bytes.
use super::*;
use crate::flora_maps::Painter;
use procgena_flora::{FloraRecipe, GameLevel};

/// How often each plant is grown.
const TIMES: usize = 6;

/// One field plant for each way that they are drawn.
const PLANTS: [&str; 14] = [
    // From plans: grasses, flower heads, toothed leaves and a plant that is measured first.
    "tg_stinkgrass",
    "tg_wood_club_rush",
    "tg_teasel",
    "tg_rhubarb",
    "tg_moso_bamboo",
    // Without a plan: one of each family, in the order of `plants::entry`.
    "tg_oxeye_daisy",
    "tg_bracken",
    "tg_burros_tail",
    "tg_fern_moss",
    "tg_golden_grass",
    "tg_papyrus_sedge",
    "tg_koromiko",
    "tg_kiekie",
    "tg_marlborough_rock_daisy",
];

/// Grows and paints a plant several times. Returns what differs from the first time.
fn differences(
    (d, q): &(wgpu::Device, wgpu::Queue),
    generator: &Generator,
    painter: &Painter,
    recipe: &FloraRecipe,
) -> Vec<&'static str> {
    let mut first = None;
    let mut wrong = vec![];
    for _ in 0..TIMES {
        let mut encoder = d.create_command_encoder(&Default::default());
        let mesh = generator
            .encode_flora(d, &mut encoder, &Specimen::of(recipe), None, false)
            .unwrap();
        q.submit([encoder.finish()]);
        let vertices = mesh.read_vertices(d, q).unwrap();
        assert!(!vertices.is_empty());
        let maps = painter.readback(d, q, &recipe.flora, None, true).unwrap();

        let bytes = [
            bytemuck::cast_slice(&vertices).to_vec(),
            maps.albedo,
            maps.normal,
            maps.orm,
        ];
        let first = first.get_or_insert_with(|| bytes.clone());
        for (i, name) in ["mesh", "albedo", "normal", "orm"].into_iter().enumerate() {
            if bytes[i] != first[i] && !wrong.contains(&name) {
                wrong.push(name);
            }
        }
    }
    wrong
}

/// Grows field plants of every kind several times, up close and as cards, and checks that the
/// vertices, their order and the painted maps are the same every time.
#[test]
#[ignore = "requires a GPU"]
fn field_plants_grow_the_same_every_time() {
    let gpu = device();
    let generator = Generator::new(&gpu.0);
    let painter = Painter::default();

    let mut wrong = vec![];
    for key in PLANTS.into_iter().chain(["tg_western_sword_fern"]) {
        for detail in ["closeup", "balanced"] {
            let mut recipe = (*crate::test_library::flora(key)).clone();
            recipe.flora.game_level = GameLevel::Full;
            recipe.flora.recipe.detail = detail.into();
            recipe.flora.recipe.resolution = 256;
            let found = differences(&gpu, &generator, &painter, &recipe);
            if !found.is_empty() {
                wrong.push(format!("{key} {detail}: {found:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
