//! Ground and masks that the GPU reads itself give the copies that the host
//! would.
use glam::{DVec2, Vec2};
use procgena_biome::{
    BiomeRecipe, Ecotope, EcotopePlacement, Instance, Mask, PlacementArea, PlacementInput,
    place_layers,
};
use procgena_core::placement::{Disc, FOOTPRINT_TEXEL_SHIFT, MaskLayer};
use procgena_core::{CopyAddress, FlatGround, Ground, GroundSample, HeightGrid};
use procgena_terrain::{Boundary, Region, RegionId};
use std::collections::BTreeMap;

mod support;

/// Ground or a mask that has to be asked spot by spot.
struct Asked<'a, T: ?Sized>(&'a T);

impl<T: Ground + ?Sized> Ground for Asked<'_, T> {
    fn height(&self, p: DVec2) -> f32 {
        self.0.height(p)
    }
    fn gradient(&self, p: DVec2) -> Vec2 {
        self.0.gradient(p)
    }
    fn sample(&self, p: DVec2) -> GroundSample {
        self.0.sample(p)
    }
}

impl<T: Mask + ?Sized> Mask for Asked<'_, T> {
    fn density(&self, p: DVec2) -> f32 {
        self.0.density(p)
    }
}

/// Rolling ground over the middle of `area`, with two holes, on a grid that
/// lines up with nothing.
fn hills(area: PlacementArea, cell: f64) -> HeightGrid {
    let middle = area.centre;
    let half = area.size.as_dvec2() * 0.45;
    HeightGrid::from_fn(middle - half, middle + half, cell, |p| {
        let q = p - middle;
        if q.distance(DVec2::new(4., -3.)) < 1.5 || q.distance(DVec2::new(-9., 7.)) < 0.9 {
            return f32::NAN;
        }
        (40. + 1.5 * (q.x * 0.31).sin() + (q.y * 0.23 + q.x * 0.1).cos()) as f32
    })
}

fn clearings(area: PlacementArea) -> MaskLayer {
    let mut mask = MaskLayer::full(area.bounds(), FOOTPRINT_TEXEL_SHIFT);
    let discs = [(-6., -6., 3.), (8., 2., 2.2)];
    let discs = discs.map(|(x, z, r)| Disc::new(area.centre + DVec2::new(x, z), r));
    mask.stamp(&discs);
    mask
}

fn by_address(placed: &EcotopePlacement) -> BTreeMap<CopyAddress, &Instance> {
    let copies = placed.layers().iter().flat_map(|l| l.copies());
    copies.map(|c| (c.address, c)).collect()
}

/// Checks that two placements have the same copies in the same spots, with
/// heights and turns that differ by no more than rounding.
fn assert_same(gpu: &EcotopePlacement, host: &EcotopePlacement, what: &str) {
    let [a, b] = [gpu, host].map(by_address);
    assert!(b.len() > 50, "{what}: {} copies", b.len());
    assert!(a.keys().eq(b.keys()), "{what}: {} and {}", a.len(), b.len());
    for (a, b) in a.values().zip(b.values()) {
        assert_eq!(a.entry, b.entry, "{what}");
        assert_eq!(a.variant, b.variant, "{what}");
        assert_eq!(a.footprint, b.footprint, "{what}");
        assert!(a.transform.abs_diff_eq(b.transform, 2e-4), "{what}");
        assert!(
            a.ground_gradient.abs_diff_eq(b.ground_gradient, 2e-4),
            "{what}"
        );
    }
}

fn ecotopes() -> [Ecotope; 2] {
    ["pine_forest_floor", "boulder_field"].map(|n| support::builtin_ecotope(n).ecotope.clone())
}

#[test]
fn a_height_grid_gives_the_copies_the_host_would() {
    for centre in [DVec2::new(-3.3, 5.1), DVec2::new(1.0e6 + 0.123, -2.0e6)] {
        let area = PlacementArea::new(centre, Vec2::splat(44.));
        let mask = clearings(area);
        for cell in [0.37, 1.7] {
            let ground = hills(area, cell);
            for ecotope in ecotopes() {
                let what = format!("cell {cell} at {centre}");
                let input = PlacementInput::new(&ground, area, 7);
                let asked = Asked(&ground);
                let host = PlacementInput::new(&asked, area, 7);
                let place = |input: PlacementInput<'_>| ecotope.place(&input).unwrap();
                assert_same(&place(input), &place(host), &what);

                // Thinned by a mask the GPU reads, and by one it can't.
                let expected = place(host.with_mask(&Asked(&mask)));
                assert_same(&place(input.with_mask(&mask)), &expected, &what);
                assert_same(&place(input.with_mask(&Asked(&mask))), &expected, &what);
                assert_same(&place(host.with_mask(&mask)), &expected, &what);
                assert!(by_address(&expected).len() < by_address(&place(host)).len());
            }
        }
    }
}

#[test]
fn flat_ground_can_be_thinned() {
    let area = PlacementArea::new(DVec2::new(12., -40.), Vec2::splat(44.));
    let mask = clearings(area);
    for ecotope in ecotopes() {
        let place = |ground: &dyn Ground, mask: &dyn Mask| {
            let input = PlacementInput::new(ground, area, 3);
            ecotope.place(&input.with_mask(mask)).unwrap()
        };
        let expected = place(&Asked(&FlatGround), &Asked(&mask));
        assert_same(&place(&FlatGround, &mask), &expected, "texels");
        assert_same(&place(&FlatGround, &Asked(&mask)), &expected, "asked");
    }
}

#[test]
fn each_layer_reads_the_ground_of_its_own_level() {
    let area = PlacementArea::new(DVec2::ZERO, Vec2::splat(44.));
    let mut ecotope = support::builtin_ecotope("boulder_field").ecotope.clone();
    for (level, layer) in ecotope.layers.values_mut().enumerate() {
        layer.placement_level = level as u8 % 2;
    }
    let grids = [hills(area, 0.5), hills(area, 3.)];
    let asked = grids.each_ref().map(Asked);
    let input = PlacementInput::new(&FlatGround, area, 5);
    let place = |ground: [&dyn Ground; 2]| {
        let level = |level: u8| ground.get(usize::from(level)).copied();
        place_layers(&[(&ecotope, input)], level).unwrap()
    };
    let expected = place([&asked[0], &asked[1]]);
    assert_same(&place([&grids[0], &grids[1]]), &expected, "both");
    assert_same(&place([&grids[0], &asked[1]]), &expected, "one");
}

#[test]
fn terrain_can_be_thinned_by_texels() {
    let recipe = BiomeRecipe::find(&support::library(), "pine_glade").unwrap();
    let corners = [(-128., -128.), (128., -128.), (128., 128.), (-128., 128.)];
    let region = Region {
        id: RegionId(1),
        boundary: Boundary::Polygon(corners.map(DVec2::from).to_vec()),
        edges: vec![],
        corners: vec![],
    };
    let terrain = recipe.biome.build(3, region, &[]).unwrap();
    let area = PlacementArea::new(DVec2::ZERO, Vec2::splat(44.));
    let input = PlacementInput::new(&terrain, area, 3);
    let mask = clearings(area);
    let place = |mask: &dyn Mask| recipe.biome.place(&terrain, input.with_mask(mask)).unwrap();
    assert_same(&place(&mask), &place(&Asked(&mask)), "terrain");
}

#[test]
fn pieces_of_a_height_grid_match_the_whole() {
    let area = PlacementArea::new(DVec2::new(-70., 31.), Vec2::splat(48.));
    let ground = hills(area, 0.37);
    let mask = clearings(area);
    for ecotope in ecotopes() {
        // Each copy with its transform's bits, but for its place in the area.
        let place = |area: PlacementArea| {
            let input = PlacementInput::new(&ground, area, 9).with_mask(&mask);
            let placed = ecotope.place(&input).unwrap();
            let bits = |c: &Instance| {
                let m = c.transform.matrix3.to_cols_array().map(f32::to_bits);
                let height = c.transform.translation.y.to_bits();
                (m, height, c.ground_gradient.to_array().map(f32::to_bits))
            };
            by_address(&placed)
                .into_iter()
                .map(|(address, c)| (address, (bits(c), c.footprint)))
                .collect::<BTreeMap<_, _>>()
        };
        let whole = place(area);
        assert!(whole.len() > 50);

        let low = area.centre - 24.;
        let mut pieces = BTreeMap::new();
        for (x, width) in [(0., 7.), (7., 24.5), (31.5, 16.5)] {
            for (z, depth) in [(0., 29.), (29., 19.)] {
                let size = DVec2::new(width, depth);
                let centre = low + DVec2::new(x, z) + size * 0.5;
                for (address, copy) in place(PlacementArea::new(centre, size.as_vec2())) {
                    assert!(pieces.insert(address, copy).is_none(), "{address:?}");
                }
            }
        }
        assert!(whole == pieces, "{} and {}", whole.len(), pieces.len());
    }
}
