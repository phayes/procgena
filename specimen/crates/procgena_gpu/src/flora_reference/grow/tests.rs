//! Reference samples from TreeGen 2.17.2 at balanced detail.
//! The tolerance allows for the decimal rounding of the stored samples.
use super::*;

fn recipe(name: &str) -> Recipe {
    let profiles: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../../../flora/crates/procgena_flora/data/profiles.json"
    ))
    .unwrap();
    serde_json::from_value(profiles["profiles"][name]["settings"].clone()).unwrap()
}
fn near(actual: [f32; 3], expected: [f32; 3]) {
    assert!(
        Vec3::from(actual).distance(Vec3::from(expected)) < 3e-6,
        "{actual:?}, expected {expected:?}"
    );
}

#[test]
fn oak_scaffold_and_shoots() {
    let mut oak = recipe("English Oak");
    let tree = grow(&oak);
    assert_eq!(
        (
            tree.wood.idx.len() / 3,
            tree.foliage.idx.len() / 3,
            tree.leaves
        ),
        (63088, 153108, 38277)
    );
    near(tree.wood.pos[700], [0.2228988, 1.1020396, 0.4348129]);
    near(tree.wood.tint[700], [0.6885659, 0.7790104, 0.7007734]);
    near(tree.links[10], [0., 0.2643135, 5.]);
    near(tree.links[20], [11., 0.9771944, 0.]);
    near(tree.wood.pos[5710], [-0.3066099, 2.5828252, 0.6222261]);
    near(tree.foliage.pos[5], [-0.791046, 2.9130402, 2.0456488]);
    near(tree.foliage.tint[5], [0.7187131, 0.6881383, 0.6844405]);
    oak.density = 0.;
    let bare = grow(&oak);
    assert_eq!(bare.wood.pos, tree.wood.pos);
    assert_eq!(bare.links, tree.links);
    assert!(bare.foliage.idx.is_empty() && bare.blades.is_empty());
    oak = recipe("English Oak");
    oak.seed = 335;
    let next = grow(&oak);
    assert_eq!(
        (
            next.wood.idx.len() / 3,
            next.foliage.idx.len() / 3,
            next.leaves
        ),
        (63088, 152284, 38071)
    );
    near(next.links[10], [0., 0.2571777, 5.]);
    near(next.wood.pos[6120], [2.6037943, 4.2343473, 1.2051331]);
    near(
        *next.foliage.pos.last().unwrap(),
        [1.965317, 9.318409, -0.3834026],
    );
}

#[test]
fn natural_height_adds_independent_buds() {
    let mut oak = recipe("English Oak");
    oak.height = 13.;
    let tree = grow(&oak);
    assert_eq!(
        (tree.grids.len(), tree.wood.idx.len() / 3, tree.leaves),
        (1975, 67840, 54950)
    );
    near(
        *tree.wood.pos.last().unwrap(),
        [1.7466059, 12.054779, -1.3222216],
    );
    near(
        *tree.foliage.pos.last().unwrap(),
        [1.8332382, 12.188776, -1.43248],
    );
}

#[test]
fn fir_tiers_and_salal_bells() {
    let fir = grow(&recipe("Douglas Fir"));
    assert_eq!((fir.wood.idx.len() / 3, fir.leaves), (87388, 13254));
    near(fir.links[10], [0., 0.2269035, 5.]);
    near(fir.foliage.pos[5], [0.0331301, 5.755774, 1.8843402]);
    near(
        *fir.foliage.pos.last().unwrap(),
        [0.7327198, 29.103811, -1.3280385],
    );
    let bush = grow(&recipe("Salal"));
    assert_eq!((bush.wood.idx.len() / 3, bush.leaves), (22666, 20063));
    near(bush.wood.pos[6120], [-0.1209466, 0.2078019, 0.2029472]);
    near(
        *bush.foliage.pos.last().unwrap(),
        [0.398513, 0.6309589, -0.4211383],
    );
}

#[test]
fn root_forks_and_capped_tips_at_noninteger_resolution() {
    let mut oak = recipe("English Oak");
    oak.seed = 0;
    oak.surface_roots = 0.9;
    oak.curve_res = 0.8;
    oak.ring_res = 0.72;
    oak.tip_radius = 0.1;
    let mut tree = grow(&oak);
    tree.identify();
    assert_eq!(tree.wood.instance.last(), Some(&1715));
    assert_eq!(
        (tree.grids.len(), tree.wood.idx.len() / 3, tree.leaves),
        (1716, 45522, 38309)
    );
    near(tree.wood.pos[3000], [1.0977923, 0., 0.0564894]);
    near(
        *tree.wood.pos.last().unwrap(),
        [0.4657754, 9.333815, -0.960892],
    );
    assert_eq!(tree.links[10], [-1., 0., 0.]);
    assert!((tree.wood.uv[700][0] - 1.3694834).abs() < 2e-6);
    assert!((tree.wood.uv[700][1] - 0.3472413).abs() < 2e-6);
}

#[test]
fn donor_sprays_on_an_oak() {
    let imported = procgena_flora::import_treegen(
        r#"{"species":"English Oak","seed":334,"leafSource":"Douglas Fir"}"#,
    )
    .unwrap();
    let tree = grow(&imported.options.validated_recipe().unwrap());
    assert_eq!(tree.leaves, 38277);
    near(tree.links[20], [11., 0.9771944, 0.]);
    near(tree.foliage.pos[5], [-0.8674349, 2.8311534, 2.7752764]);
    near(
        *tree.foliage.pos.last().unwrap(),
        [1.3765842, 10.246437, 0.0092379],
    );
    assert_eq!(tree.foliage.uv[5], [0.4975, 0.9975]);
}

#[test]
fn autumn_uses_petiole_exposure() {
    let mut oak = recipe("English Oak");
    oak.autumn = 0.7;
    let tree = grow(&oak);
    near(tree.foliage.tint[5], [0.38237873, 0.34301472, 0.052582037]);
    near(
        *tree.foliage.tint.last().unwrap(),
        [0.6038802, 0.09619984, 0.019880544],
    );
    near(tree.foliage.pos[5], [-0.791046, 2.9130402, 2.0456488]);
}
