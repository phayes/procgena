//! Checks that growing a field plant again gives the same bytes.
use super::*;
use crate::flora_maps::Painter;
use procgena_flora::{FloraRecipe, GameLevel};

/// How often each plant is grown.
const TIMES: usize = 6;

/// Field plants for each way that they are drawn.
const PLANTS: [&str; 17] = [
    // From plans: grasses, flowers with parts left out at random, flower heads, toothed and lobed
    // leaves, and a plant that is measured first.
    "tg_stinkgrass",
    "tg_wood_club_rush",
    "tg_astrantia_buckland",
    "tg_teasel",
    "tg_red_raspberry",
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
    // A fern with a shader of its own.
    "tg_western_sword_fern",
];

/// Up close, as cards, and at a reduced level, where leaves have no teeth.
const VIEWS: [(&str, GameLevel); 3] = [
    ("closeup", GameLevel::Full),
    ("balanced", GameLevel::Full),
    ("closeup", GameLevel::Game),
];

/// Whether the triangles are in the order of the pieces, stems, leaves or cards that they belong
/// to.
fn in_order(recipe: &FloraRecipe, vertices: &[Vertex]) -> bool {
    // A plan has a number for each piece, of which vertices keep the lower half. Other plants
    // are drawn one stem or leaf at a time, which is the instance.
    let planned = recipe.flora.recipe.on_its_day().plan().is_some();
    vertices.is_sorted_by_key(|v| {
        if planned {
            v.padding[0] & 0xffff
        } else {
            v.instance
        }
    })
}

/// Grows and paints a plant several times. Returns what is out of order or differs from the
/// first time.
fn faults(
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
            maps.mips.concat(),
        ];
        let first = first.get_or_insert_with(|| bytes.clone());
        let names = ["mesh", "albedo", "normal", "orm", "smaller albedo"];
        let changed = (names.into_iter().enumerate())
            .filter(|&(i, _)| bytes[i] != first[i])
            .map(|(_, name)| name);
        let order = (!in_order(recipe, &vertices)).then_some("order");
        for name in changed.chain(order) {
            if !wrong.contains(&name) {
                wrong.push(name);
            }
        }
    }
    wrong
}

/// Grows field plants of every kind several times and checks that their vertices are in the order
/// of the pieces, and that the mesh and the painted maps are the same every time.
///
/// `PROCGENA_FLORA_SPECIES` picks plants: parts of the names of recipes, separated by commas.
/// Without it, all are checked.
#[test]
#[ignore = "requires a GPU"]
fn field_plants_grow_the_same_every_time() {
    let gpu = device();
    let generator = Generator::new(&gpu.0);
    let painter = Painter::default();
    let words = std::env::var("PROCGENA_FLORA_SPECIES").unwrap_or_default();
    let words: Vec<_> = words.split(',').collect();

    let mut wrong = vec![];
    for key in PLANTS {
        if !words.iter().any(|word| key.contains(word)) {
            continue;
        }
        for (detail, level) in VIEWS {
            let mut recipe = (*crate::test_library::flora(key)).clone();
            recipe.flora.game_level = level;
            recipe.flora.recipe.detail = detail.into();
            recipe.flora.recipe.resolution = 256;
            let found = faults(&gpu, &generator, &painter, &recipe);
            if !found.is_empty() {
                wrong.push(format!("{key} {detail} {level:?}: {found:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
