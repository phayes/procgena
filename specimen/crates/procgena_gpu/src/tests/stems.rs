//! Trees with several stems: how many they have, how far apart those stand, and that none is bare.
use super::*;
use flora_rig::{Joint, binding, class_name, read_joints};
use procgena_flora::{most_stems, profile};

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

/// What grows right on a joint.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Leaves {
    None,
    /// Only dry fronds of a palm or a tree fern.
    Dry,
    Living,
}
use Leaves::{Dry, Living};

/// The joints of a tree, and the leaves on each.
fn leafy_joints(
    g: &Generator,
    d: &wgpu::Device,
    q: &wgpu::Queue,
    recipe: &procgena_flora::FloraRecipe,
) -> Result<(Vec<Joint>, Vec<Leaves>), String> {
    let mut encoder = d.create_command_encoder(&Default::default());
    let mesh = encode_any(g, d, &mut encoder, &Specimen::of(recipe), false);
    q.submit([encoder.finish()]);
    let joints = read_joints(d, q, mesh.indirect.as_ref().unwrap())?;
    let (vertices, sprigs) = mesh.read_parts(d, q)?;

    let leaves = vertices.iter().filter(|v| v.material == 2);
    let placed = sprigs.iter().flat_map(|s| &s.placements);
    let mut leafy = vec![Leaves::None; joints.len()];
    for v in leaves {
        leafy[usize::from(binding(v).joint)] = Living;
    }
    // Dry fronds are far redder than living ones on a fan palm, and thinner on a tree fern.
    let host = profile(&recipe.flora.recipe.species).unwrap();
    let fan = host["settings"]["shape"] == "pleated";
    let tree_fern = host["frond"]["size"].is_number();
    for place in placed {
        let at = place.joint as usize;
        let dry = fan && place.tint[0] > 2. * place.tint[1]
            || tree_fern && class_name(joints[at].kind) != "Branch";
        leafy[at] = leafy[at].max(if dry { Dry } else { Living });
    }
    Ok((joints, leafy))
}

/// For each joint, whether it or anything that it carries has living leaves. What one of the
/// `stems` carries counts for that stem, and not for the joints that the stem itself grows from.
fn carries_leaves(joints: &[Joint], leafy: &[Leaves], stems: &[usize]) -> Vec<bool> {
    let mut carries = vec![false; joints.len()];
    for mut at in (0..joints.len()).filter(|&i| leafy[i] == Living) {
        while !carries[at] {
            carries[at] = true;
            if stems.contains(&at) {
                break;
            }
            at = joints[at].parent as usize;
        }
    }
    carries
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
            let (joints, leafy) = leafy_joints(&generator, &d, &q, &recipe).unwrap();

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

/// The full trunks of a tree, and the slender stems next to the foot of the first. Prop roots
/// that stand on the ground look like slender stems, but come after them.
fn stem_joints(joints: &[Joint]) -> Vec<usize> {
    let is = |j: &Joint, class| j.rest_length > 0. && class_name(j.kind) == class;
    let foot = |j: &Joint| is(j, "Branch") && j.parent == 1 && j.along_parent < 0.005;
    (0..joints.len())
        .filter(|&i| is(&joints[i], "Trunk") || foot(&joints[i]))
        .collect()
}

/// The trunks, stems and boughs that have no leaves and carry nothing that does.
fn bare_wood(key: &str, joints: &[Joint], leafy: &[Leaves]) -> Vec<usize> {
    let is = |j: &Joint, class| j.rest_length > 0. && class_name(j.kind) == class;
    // The young fronds of a tree fern have no leaves, and stand curled up at the very tip of a
    // stem.
    let curled = |j: &Joint| key == "tg_wheki" && j.along_parent > 0.995;
    let wood = |j: &Joint| is(j, "Trunk") || is(j, "Branch") && !curled(j);
    let carries = carries_leaves(joints, leafy, &stem_joints(joints));
    let bare = (0..joints.len()).filter(|&i| {
        // The stalk of a dry frond is no bough.
        wood(&joints[i]) && leafy[i] != Dry && !carries[i]
    });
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
                let (joints, leafy) = leafy_joints(&generator, &d, &q, &recipe).unwrap();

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

/// Whether the mesh of `joints` has this many stems, all with leaves. If not, says what is wrong.
fn check_leafy(
    species: &str,
    joints: &[Joint],
    leafy: &[Leaves],
    stems: u32,
) -> Result<(), String> {
    let mut found = stem_joints(joints);
    if species == "Indian Banyan" {
        // Leave out its prop roots.
        found.truncate(stems as usize);
    }
    let carries = carries_leaves(joints, leafy, &found);
    let bare = found.iter().filter(|&&i| !carries[i]).count();
    if found.len() != stems as usize {
        Err(format!("{} stems in place of {stems}", found.len()))
    } else if bare > 0 {
        Err(format!("{bare} of {stems} stems are bare"))
    } else {
        Ok(())
    }
}

#[test]
fn leaves_count_only_for_the_stem_that_carries_them() {
    let joint = |class: &str, parent, along_parent| Joint {
        origin: [0.; 3],
        parent,
        tangent: [0., 1., 0.],
        kind: (0..16).find(|&kind| class_name(kind) == class).unwrap(),
        local: [0.; 3],
        rest_length: 1.,
        inverse_translation: [0.; 3],
        along_parent,
    };
    // A trunk with a bough, and a slender stem from its foot with a bough of its own.
    let joints = [
        joint("Origin", 0, 0.),
        joint("Trunk", 0, 0.),
        joint("Branch", 1, 0.7),
        joint("Branch", 1, 0.004),
        joint("Branch", 3, 0.7),
    ];
    // What the bough of the trunk holds, and that of the slender stem.
    let check = |first, second| {
        let leafy = [Leaves::None, Leaves::None, first, Leaves::None, second];
        check_leafy("Karo", &joints, &leafy, 2)
    };
    assert_eq!(check(Living, Living), Ok(()));
    let one_bare = Err("1 of 2 stems are bare".into());
    assert_eq!(check(Leaves::None, Living), one_bare);
    assert_eq!(check(Living, Leaves::None), one_bare);
    assert_eq!(check(Living, Dry), one_bare);
}

/// Grows one of `parts` equal shares of the tree species whose recipes set the number of stems,
/// and checks that no stem is bare. Each has its natural number of stems, two, a number in the
/// middle and as many as it can have, in every form that it offers. It is also pollarded, and
/// pruned if it is a palm.
fn check_stems(part: usize, parts: usize) {
    let (d, q) = device();
    let generator = Generator::new(&d);
    let mut wrong = vec![];
    let trees = effects::species_of(&["tree"]);
    for plain in trees.iter().skip(part).step_by(parts) {
        let species = plain.flora.recipe.species.as_str();
        let forms = &profile(species).unwrap()["choices"]["stemForm"];
        let forms = forms.as_array().map_or(vec![""], |forms| {
            forms.iter().map(|form| form.as_str().unwrap()).collect()
        });
        let palm = procgena_flora::growth_settings(&plain.flora.recipe).palm;
        let fan = profile(species).unwrap()["settings"]["shape"] == "pleated";
        // These lose some of their limbs or leaves by a pattern that a number of stems can match.
        let patterned =
            palm || matches!(species, "Great Basin Bristlecone Pine" | "Monterey Cypress");
        let habits: &[&str] = if matches!(species, "Kānuka" | "Mountain Neinei") {
            // These can't be pollarded yet: the first may hang the graphics card, and the second
            // has no mesh. See https://github.com/phayes/procgena/issues/63.
            &["natural"]
        } else if palm {
            &["natural", "pollarded", "pruned"]
        } else {
            &["natural", "pollarded"]
        };

        let cases = habits
            .iter()
            .flat_map(|habit| forms.iter().map(move |form| (habit, form)));
        for (habit, form) in cases {
            let mut recipe = (**plain).clone();
            recipe.flora.game_level = procgena_flora::GameLevel::Full;
            let settings = &mut recipe.flora.recipe;
            settings.habit = (*habit).into();
            settings.stem_form = (*form).into();
            if *form == "slender" {
                // Every stem rises from the ground, and not from low on the first.
                settings.stem_spacing = 0.3;
            }
            if most_stems(settings) < 3 {
                settings.branches = settings.branches.max(8);
            }

            let most = most_stems(settings);
            let mut counts = vec![settings.stems, 2, (2 + most) / 2, most];
            if fan {
                counts.extend(2..=most);
            } else if patterned {
                counts.extend([3, 4, 6, 8]);
            }
            counts.retain(|&stems| stems > 1 && stems <= most);
            counts.sort();
            counts.dedup();
            for stems in counts {
                recipe.flora.recipe.stems = stems;
                recipe.flora.validate().unwrap();
                let grown = leafy_joints(&generator, &d, &q, &recipe);
                let checked =
                    grown.and_then(|(joints, leafy)| check_leafy(species, &joints, &leafy, stems));
                if let Err(error) = checked {
                    wrong.push(format!("{species}\t{habit}\t{form}\t{stems}\t{error}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
#[ignore = "requires a GPU"]
fn every_stem_of_every_species_has_leaves_1() {
    check_stems(0, 4);
}

#[test]
#[ignore = "requires a GPU"]
fn every_stem_of_every_species_has_leaves_2() {
    check_stems(1, 4);
}

#[test]
#[ignore = "requires a GPU"]
fn every_stem_of_every_species_has_leaves_3() {
    check_stems(2, 4);
}

#[test]
#[ignore = "requires a GPU"]
fn every_stem_of_every_species_has_leaves_4() {
    check_stems(3, 4);
}
