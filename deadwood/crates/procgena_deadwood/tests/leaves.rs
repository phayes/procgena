//! Checks on the shoots, ferns and shelf fungi that grow on dead wood: shape, placement,
//! thinning by detail, and validation.

mod common;

use common::{recipe, recipes};

use glam::Vec3;
use procgena_deadwood::{
    DeadwoodDetail, DeadwoodOptions, LEAF_KINDS, LeafOptions, MeshBuffers, OptionsError, Piece,
};

/// The seedling log recipe with leaves changed by `edit`.
fn seedling_log(edit: impl FnOnce(&mut LeafOptions)) -> DeadwoodOptions {
    let mut o = recipe("seedling_log").deadwood.clone();
    edit(&mut o.leaves);
    o
}

/// Returns the leaf buffers of `piece` at `detail`, which must have some.
fn leaves(piece: &Piece, detail: &DeadwoodDetail) -> MeshBuffers {
    piece
        .mesh_with_detail(detail)
        .leaves
        .expect("leaves at this detail")
}

/// Vertices and triangles of a maple shoot.
const SHOOT: [usize; 2] = [580, 490];

/// Vertices of a shoot's main stem, which come first: rings of four from its foot to its
/// tip, the last of each on top of the first.
const STEM: usize = 16;

/// Returns the middle of each ring of three points that a shoot's vertices have at `at`, for
/// a log with `shoots` shoots.
fn ring_middles(b: &MeshBuffers, shoots: usize, at: usize) -> Vec<Vec3> {
    let middle = |c: &[[f32; 3]]| {
        let ring = c[at..at + 3].iter().map(|&p| Vec3::from(p));
        ring.sum::<Vec3>() / 3.0
    };
    let each = b.vertex_count() / shoots;
    b.positions.chunks(each).map(middle).collect()
}

/// Returns where each maple shoot meets the wood.
fn shoot_bases(b: &MeshBuffers) -> Vec<Vec3> {
    ring_middles(b, b.vertex_count() / SHOOT[0], 0)
}

#[test]
fn leaves_are_off_by_default() {
    let piece = Piece::new(DeadwoodOptions::default()).unwrap();
    assert!(piece.mesh().leaves.is_none());
    for recipe in recipes() {
        let has = recipe.deadwood.leaves.per_metre > 0.0;
        let expected = matches!(recipe.key.as_ref(), "sprouting_stump" | "seedling_log");
        assert_eq!(has, expected, "{}", recipe.name);
    }
}

#[test]
fn leaves_are_well_formed() {
    // Maple shoots, on both recipes that have them.
    let stump = recipe("sprouting_stump").deadwood.clone();
    for options in [stump, seedling_log(|_| {})] {
        let b = leaves(&Piece::new(options).unwrap(), &DeadwoodDetail::FULL);
        let [vertices, triangles] = SHOOT;
        assert_eq!(b.vertex_count() % vertices, 0);
        assert_eq!(b.triangle_count(), b.vertex_count() / vertices * triangles);
    }

    // Every kind.
    for kind in LEAF_KINDS {
        let piece = Piece::new(seedling_log(|l| l.texture = kind.into())).unwrap();
        let b = leaves(&piece, &DeadwoodDetail::FULL);
        let n = b.vertex_count();
        for len in [
            b.normals.len(),
            b.uvs.len(),
            b.tangents.len(),
            b.colors.len(),
        ] {
            assert_eq!(len, n, "{kind}");
        }
        assert_eq!(b.wood.len(), n, "{kind}");
        assert!(b.indices.iter().all(|&i| (i as usize) < n), "{kind}");
        for (p, nrm) in b.positions.iter().zip(&b.normals) {
            assert!(p.iter().all(|c| c.is_finite()), "{kind}");
            let long = Vec3::from(*nrm).length();
            assert!((long - 1.0).abs() < 1e-3, "{kind}: normal {nrm:?} at {p:?}");
        }
    }
}

#[test]
fn every_kind_is_modelled_in_its_own_colours() {
    let mut looks = Vec::new();
    for kind in LEAF_KINDS {
        let piece = Piece::new(seedling_log(|l| l.texture = kind.into())).unwrap();
        let b = leaves(&piece, &DeadwoodDetail::FULL);

        // A flat picture has two triangles for its four vertices. Modelled leaves share more
        // of theirs, and each one has a shade of its own. Bare twigs are all bark.
        assert!(b.triangle_count() * 2 > b.vertex_count(), "{kind}");
        let mut shades: Vec<[u32; 4]> = b.colors.iter().map(|c| c.map(f32::to_bits)).collect();
        shades.sort_unstable();
        shades.dedup();
        let bare = kind.starts_with("bare_twig");
        assert_eq!(
            shades.len() > 1,
            !bare,
            "{kind} has {} shades",
            shades.len()
        );

        // No two kinds look the same.
        let look = (b.vertex_count(), shades);
        assert!(!looks.contains(&look), "{kind} looks like another kind");
        looks.push(look);
    }
}

#[test]
fn leaves_grow_above_the_ground() {
    for recipe in [recipe("sprouting_stump"), recipe("seedling_log")] {
        let piece = Piece::from_recipe(&recipe).unwrap();
        for base in shoot_bases(&leaves(&piece, &DeadwoodDetail::FULL)) {
            assert!(base.y > 0.0, "{}: shoot base at {base}", recipe.name);
        }
    }
}

#[test]
fn every_kind_of_shoot_grows_in_the_same_places() {
    let of = |kind: &str| {
        let piece = Piece::new(seedling_log(|l| l.texture = kind.into())).unwrap();
        leaves(&piece, &DeadwoodDetail::FULL)
    };
    let places = shoot_bases(&of("maple"));
    for kind in ["european_aspen", "fir", "bare_twig_1", "fern"] {
        let b = of(kind);
        assert_eq!(b.vertex_count() % places.len(), 0, "{kind}");
        for (base, place) in ring_middles(&b, places.len(), 0).iter().zip(&places) {
            assert!(base.distance(*place) < 0.01, "{kind}: {base}, not {place}");
        }
    }
}

#[test]
fn shelf_fungi_stick_out_level_from_the_sides() {
    // The settings ask for upright shoots on top of the log, which shelf fungi ignore.
    let options = seedling_log(|l| {
        l.texture = "shelf_fungus".into();
        (l.per_metre, l.top, l.up, l.flatten) = (10.0, 1.0, 1.0, 0.0);
    });
    let b = leaves(&Piece::new(options).unwrap(), &DeadwoodDetail::FULL);

    // The largest faces are the upper and lower sides of the caps.
    let steep = |n: &&[f32; 3]| n[1].abs() < 0.5;
    let count = b.normals.iter().filter(steep).count();
    assert!(
        count * 4 < b.vertex_count(),
        "{count} steep of {}",
        b.vertex_count()
    );
}

#[test]
fn a_crowded_piece_still_has_modelled_leaves() {
    let options =
        |per_metre: f32, cards: u32| seedling_log(|l| (l.per_metre, l.cards) = (per_metre, cards));
    let usual = Piece::new(options(2.0, 5)).unwrap();
    let crowded = Piece::new(options(20.0, 16)).unwrap();
    let [usual, crowded] = [&usual, &crowded].map(|p| p.mesh());
    assert_eq!(usual.surfaces, crowded.surfaces);
    let [usual, crowded] = [usual, crowded].map(|m| m.leaves.unwrap());
    assert!(crowded.triangle_count() > usual.triangle_count());
    assert!(crowded.triangle_count() * 2 > crowded.vertex_count());
}

#[test]
fn leaves_never_change_the_wood() {
    let bare = Piece::new(seedling_log(|l| l.per_metre = 0.0)).unwrap();
    let leafy = Piece::new(seedling_log(|l| l.per_metre = 8.0)).unwrap();
    let (a, b) = (bare.mesh(), leafy.mesh());
    assert_eq!(a.surfaces, b.surfaces);
    assert_eq!(a.ribbons, b.ribbons);
    assert_eq!(bare.pose(), leafy.pose());
    assert!(a.leaves.is_none());
    assert!(b.leaves.is_some());
}

#[test]
fn farther_details_keep_fewer_of_the_same_shoots() {
    let piece = Piece::new(seedling_log(|l| l.per_metre = 10.0)).unwrap();
    let full = leaves(&piece, &DeadwoodDetail::FULL);
    let high = leaves(&piece, &DeadwoodDetail::HIGH);
    assert!(high.vertex_count() < full.vertex_count());
    assert!(high.positions.iter().all(|p| full.positions.contains(p)));
    let low = piece.mesh_with_detail(&DeadwoodDetail::LOW).leaves;
    if let Some(low) = low {
        assert!(low.vertex_count() <= high.vertex_count());
        assert!(low.positions.iter().all(|p| high.positions.contains(p)));
    }
    let none = DeadwoodDetail {
        leaf_share: 0.0,
        ..DeadwoodDetail::LOW
    };
    assert!(piece.mesh_with_detail(&none).leaves.is_none());
}

#[test]
fn top_preference_puts_sprays_on_the_upper_side() {
    let o = seedling_log(|l| {
        l.per_metre = 10.0;
        l.top = 1.0;
    });
    let middle = 0.5 * o.tip_radius();
    let piece = Piece::new(o).unwrap();
    let bases = shoot_bases(&leaves(&piece, &DeadwoodDetail::FULL));
    let high = bases.iter().filter(|b| b.y > middle).count();
    assert!(
        high * 10 >= bases.len() * 9,
        "{high} of {} shoots on top",
        bases.len()
    );
}

#[test]
fn flattened_shoots_lie_level() {
    let piece = Piece::new(seedling_log(|l| l.flatten = 1.0)).unwrap();
    let b = leaves(&piece, &DeadwoodDetail::FULL);
    let shoots = b.vertex_count() / SHOOT[0];
    let feet = ring_middles(&b, shoots, 0);
    let tips = ring_middles(&b, shoots, STEM - 4);
    for (foot, tip) in feet.iter().zip(&tips) {
        // A stem leans and bows a little on its own.
        let way = (tip - foot).normalize();
        assert!(way.y.abs() < 0.2, "a stem along {way}");
    }
}

#[test]
fn crossed_shoots_double_the_triangles() {
    let single = Piece::new(seedling_log(|_| {})).unwrap();
    let crossed = Piece::new(seedling_log(|l| l.crossed = true)).unwrap();
    assert_eq!(
        leaves(&crossed, &DeadwoodDetail::FULL).triangle_count(),
        2 * leaves(&single, &DeadwoodDetail::FULL).triangle_count()
    );
}

#[test]
fn leaf_settings_are_checked() {
    let bad_texture = seedling_log(|l| l.texture = "oak_tree".into());
    assert!(matches!(
        bad_texture.validate(),
        Err(OptionsError::LeafTexture { .. })
    ));
    let empty_sprays = seedling_log(|l| l.cards = 0);
    assert!(matches!(
        empty_sprays.validate(),
        Err(OptionsError::IntOutOfRange {
            field: "leaves.cards",
            ..
        })
    ));
    let bad_tint = seedling_log(|l| l.tint = "green".into());
    assert!(matches!(
        bad_tint.validate(),
        Err(OptionsError::Colour {
            field: "leaves.tint",
            ..
        })
    ));
}
