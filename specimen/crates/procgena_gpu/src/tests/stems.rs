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
    for key in TREES {
        for stems in [1, 2, 3, 5] {
            let mut recipe = full(key);
            recipe.flora.recipe.stems = stems;
            recipe.flora.validate().unwrap();
            let (joints, leafy) = leafy_joints(&generator, &d, &q, &recipe);

            // The tree has as many full trunks as the recipe asks for.
            let is = |j: &Joint, class| j.rest_length > 0. && class_name(j.kind) == class;
            let trunks = joints.iter().filter(|j| is(j, "Trunk")).count();
            if trunks != stems as usize {
                wrong.push(format!("{key}, {stems} stems: {trunks} trunks"));
            }

            // Each trunk, stem and bough has leaves, or carries something that does. The young
            // fronds of a tree fern have none, and stand curled up at the very tip of a stem.
            let curled = |j: &Joint| key == "tg_wheki" && j.along_parent > 0.995;
            let wood = |j: &Joint| is(j, "Trunk") || is(j, "Branch") && !curled(j);
            let bare = (0..joints.len()).filter(|&i| wood(&joints[i]) && !leafy[i]);
            let bare: Vec<_> = bare.collect();
            if !bare.is_empty() {
                wrong.push(format!("{key}, {stems} stems: joints {bare:?} are bare"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
