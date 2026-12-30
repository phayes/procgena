//! Trees whose recipes change how their branches grow: crooked wood, leaders, and forks sized
//! and spread by their parent.
use super::*;
use procgena_flora::{FloraRecipe, Recipe};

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

fn changed(key: &str, change: impl Fn(&mut Recipe)) -> FloraRecipe {
    let mut recipe = full(key);
    change(&mut recipe.flora.recipe);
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
fn every_branch_setting_changes_every_kind_of_tree() {
    type Change = fn(&mut Recipe);
    let changes: [(&str, Change); 9] = [
        ("crook", |r| r.crook = 1.),
        ("stemHeight", |r| r.stem_height = Some(0.3)),
        ("leaderGirth", |r| r.leader_girth = 0.9),
        ("branchGirth", |r| r.branch_girth = Some(1.)),
        ("forkAngle", |r| r.fork_angle = Some(90.)),
        ("forkLength", |r| r.fork_length = Some(1.2)),
        ("barkDrift", |r| r.bark_drift = 0.),
        ("one fork and shoot", |r| {
            (r.leader_girth, r.forks, r.shoots) = (0.5, 1, 1);
        }),
        ("all", |r| {
            (r.crook, r.leader_girth) = (0.6, 0.39);
            (r.stem_height, r.branch_girth) = (Some(0.27), Some(0.6));
            (r.fork_angle, r.fork_length) = (Some(55.), Some(0.72));
            (r.crown_dome, r.bark_drift) = (Some(0.), 0.18);
        }),
    ];

    let (d, q) = device();
    let generator = Generator::new(&d);
    for key in TREES {
        let height = full(key).flora.recipe.height as f32;
        let usual = parts(&generator, &d, &q, &full(key));
        for (name, change) in changes {
            let shaped = parts(&generator, &d, &q, &changed(key, change));
            assert!(shaped != usual, "{key}: {name} changes nothing");
            assert!(
                shaped
                    .iter()
                    .all(|x| x.is_finite() && x.abs() < 3. * height),
                "{key}: {name}"
            );
        }
    }
}

#[test]
#[ignore = "requires a GPU"]
fn each_stem_and_branch_with_a_leader_runs_on_from_its_end() {
    let (d, q) = device();
    let generator = Generator::new(&d);
    let oak = changed("tg_english_oak", |r| r.leader_girth = 0.4);
    for (recipe, stems) in [
        (full("tg_bigleaf_maple"), 5),
        (full("tg_bigleaf_maple_medium"), 1),
        (oak, 1),
    ] {
        let mut encoder = d.create_command_encoder(&Default::default());
        let mesh = encode_any(&generator, &d, &mut encoder, &Specimen::of(&recipe), false);
        q.submit([encoder.finish()]);
        let joints = flora_rig::read_joints(&d, &q, mesh.indirect.as_ref().unwrap()).unwrap();

        // Limbs have kind 4 and forks kind 5.
        let limbs = joints.iter().filter(|j| j.kind == 4).count();
        let leaders = |kind| {
            joints
                .iter()
                .filter(|j| j.kind == kind && j.along_parent == 1.)
                .count()
        };
        assert_eq!(leaders(4), stems);
        assert_eq!(leaders(5), limbs);
    }
}
