//! Trees with several full trunks in place of the stems or forks that their species has of its own.
use super::*;
use flora_rig::{Joint, binding, class_name, read_joints};

/// Trees whose species grows several stems, or a trunk that forks, when the recipe asks for
/// one stem.
const TREES: [&str; 20] = [
    // Palms and a tree fern that grow in clumps, and a palm with a forked trunk.
    "tg_golden_cane_palm",
    "tg_madagascar_cane_palm",
    "tg_barons_palm",
    "tg_bactris_major",
    "tg_cape_date_palm",
    "tg_acai_palm",
    "tg_wheki",
    "tg_doum_palm",
    // Trees with two more stems from the foot of the first.
    "tg_paper_birch",
    "tg_river_birch",
    "tg_himalayan_birch",
    "tg_mountain_birch",
    "tg_black_alder",
    "tg_andean_polylepis",
    // Trees that fork low down.
    "tg_grey_mangrove",
    "tg_black_mangrove",
    "tg_polylepis",
    "tg_polylepis_incana",
    "tg_polylepis_pauta",
    "tg_polylepis_reticulata",
];

/// The joints of a tree, and for each one whether it or anything that it carries has leaves.
fn leafy_joints(
    g: &Generator,
    d: &wgpu::Device,
    q: &wgpu::Queue,
    recipe: &procgena_flora::FloraRecipe,
) -> (Vec<Joint>, Vec<bool>) {
    let mut encoder = d.create_command_encoder(&Default::default());
    let mesh = encode_any(g, d, &mut encoder, &Specimen::of(recipe), false);
    q.submit([encoder.finish()]);
    let joints = read_joints(d, q, mesh.indirect.as_ref().unwrap()).unwrap();
    let (vertices, sprigs) = mesh.read_parts(d, q).unwrap();

    // The joints that hold leaves themselves.
    let leaves = vertices.iter().filter(|v| v.material == 2);
    let placed = sprigs.iter().flat_map(|s| &s.placements);
    let holders = leaves
        .map(|v| usize::from(binding(v).joint))
        .chain(placed.map(|place| place.joint as usize));

    // Everything below them, down to the ground.
    let mut leafy = vec![false; joints.len()];
    for mut at in holders {
        while !leafy[at] {
            leafy[at] = true;
            at = joints[at].parent as usize;
        }
    }
    (joints, leafy)
}

#[test]
#[ignore = "requires a GPU"]
fn full_trunks_leave_no_stem_bare() {
    let (d, q) = device();
    let generator = Generator::new(&d);
    let mut wrong = vec![];
    // Gums and others whose scaffold arms take some of the branches, and a candelabrum.
    let armed = [
        "tg_black_box",
        "tg_mugga_ironbark",
        "tg_silver_wattle",
        "tg_australian_boab",
        "tg_mountain_neinei",
    ];
    for key in TREES.into_iter().chain(armed) {
        for stems in [1, 2, 3, 5, 16] {
            let mut recipe = full(key);
            let settings = &mut recipe.flora.recipe;
            settings.stems = stems;
            let choices = &procgena_flora::profile(&settings.species).unwrap()["choices"];
            if choices["stemForm"].is_array() {
                settings.stem_form = "trunks".into();
            }
            recipe.flora.validate().unwrap();
            let (joints, leafy) = leafy_joints(&generator, &d, &q, &recipe);

            // The tree has as many full trunks as the recipe asks for, or as it has branches
            // for. Every tree here can carry five.
            let is = |j: &Joint, class| j.rest_length > 0. && class_name(j.kind) == class;
            let trunks = joints.iter().filter(|j| is(j, "Trunk")).count();
            let grown = procgena_flora::grown_stems(&recipe.flora.recipe);
            assert!(grown >= stems.min(5), "{key} grows only {grown} of {stems}");
            if trunks != grown as usize {
                wrong.push(format!("{key}, {stems} stems: {trunks} trunks"));
            }

            let bare = bare_wood(key, &joints, &leafy);
            if !bare.is_empty() {
                wrong.push(format!("{key}, {stems} stems: joints {bare:?} are bare"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The trunks, stems and boughs that have no leaves and carry nothing that does.
fn bare_wood(key: &str, joints: &[Joint], leafy: &[bool]) -> Vec<usize> {
    let is = |j: &Joint, class| j.rest_length > 0. && class_name(j.kind) == class;
    // The young fronds of a tree fern have no leaves, and stand curled up at the very tip of a
    // stem.
    let curled = |j: &Joint| key == "tg_wheki" && j.along_parent > 0.995;
    let wood = |j: &Joint| is(j, "Trunk") || is(j, "Branch") && !curled(j);
    let bare = (0..joints.len()).filter(|&i| wood(&joints[i]) && !leafy[i]);
    bare.collect()
}

#[test]
#[ignore = "requires a GPU"]
fn slender_stems_stand_apart_and_all_have_leaves() {
    let (d, q) = device();
    let generator = Generator::new(&d);
    let ordinary = [
        "tg_karo",
        "tg_karoo_kuni_bush",
        "tg_basket_willow",
        "tg_mapou",
        "tg_english_oak",
        "tg_scots_pine",
    ];
    // A doum palm only grows full trunks.
    let own = TREES.iter().copied().filter(|&key| key != "tg_doum_palm");
    let mut wrong = vec![];
    for key in own.chain(ordinary) {
        for stems in [1, 2, 3, 5] {
            // How far the feet of the outer stems are from that of the first, on average.
            let mut reach = |spacing: f64| {
                let mut recipe = full(key);
                recipe.flora.recipe.stems = stems;
                recipe.flora.recipe.stem_form = "slender".into();
                recipe.flora.recipe.stem_spacing = spacing;
                recipe.flora.validate().unwrap();
                let (joints, leafy) = leafy_joints(&generator, &d, &q, &recipe);

                // One trunk, and the other stems next to its foot.
                let is = |j: &Joint, class| j.rest_length > 0. && class_name(j.kind) == class;
                let trunks: Vec<_> = joints.iter().filter(|j| is(j, "Trunk")).collect();
                let foot = |j: &&Joint| is(j, "Branch") && j.parent == 1 && j.along_parent < 0.005;
                let others: Vec<_> = joints.iter().filter(foot).collect();
                if trunks.len() != 1 || others.len() + 1 != stems as usize {
                    let count = trunks.len() + others.len();
                    wrong.push(format!("{key}, {stems} stems: grew {count}"));
                }
                let bare = bare_wood(key, &joints, &leafy);
                if !bare.is_empty() {
                    wrong.push(format!("{key}, {stems} stems: joints {bare:?} are bare"));
                }

                let first = glam::Vec3::from(trunks[0].origin);
                let away = |j: &&Joint| {
                    let step = glam::Vec3::from(j.origin) - first;
                    step.x.hypot(step.z)
                };
                others.iter().map(away).sum::<f32>() / others.len().max(1) as f32
            };
            let (near, far) = (reach(0.3), reach(0.6));
            if stems > 1 && !(near > 0.15 && far > 1.8 * near && far < 2.2 * near) {
                wrong.push(format!(
                    "{key}, {stems} stems: {near} m, then {far} m apart"
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
