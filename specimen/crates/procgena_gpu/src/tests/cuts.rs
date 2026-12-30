//! Cut, regrown and pruned trees and shrubs.
use super::*;
use crate::PlacedSprig;
use crate::flora::{SHOOT_KINDS, forecast};
use glam::Vec3;
use procgena_flora::{FloraRecipe, GameLevel, Recipe};
use std::collections::{BTreeMap, HashMap, HashSet};

/// The material of cut ends.
const CUT_WOOD: u32 = 3;

/// Trees and shrubs that differ in how their stems, roots and leaves grow.
const PLANTS: [&str; 10] = [
    "tg_english_oak_full",
    "tg_scots_pine",
    "tg_silver_birch",
    "tg_white_willow",
    "tg_common_hazel",
    "tg_common_box",
    "tg_red_mangrove",
    "tg_bigleaf_maple_card",
    "tg_coconut_palm",
    "tg_red_huckleberry",
];

/// Changes a recipe's settings.
type Change = fn(&mut Recipe);

/// Trees that fill most of their buffers even when they are whole.
const FULLEST: [&str; 6] = [
    "tg_silky_oak",
    "tg_mountain_beech",
    "tg_black_beech",
    "tg_carob",
    "tg_tamarind",
    "tg_monkey_thorn",
];

struct Nursery {
    d: wgpu::Device,
    q: wgpu::Queue,
    generator: Generator,
}

impl Nursery {
    fn new() -> Self {
        let (d, q) = device();
        let generator = Generator::new(&d);
        Self { d, q, generator }
    }

    /// The vertices of a built-in plant with some settings changed, its sprigs among them.
    fn grow(&self, key: &str, lower: bool, change: impl Fn(&mut Recipe)) -> Vec<Vertex> {
        self.try_grow(key, lower, change)
            .unwrap_or_else(|error| panic!("{key}, lower {lower}: {error}"))
    }

    /// The same, or the reason why the generator refuses to grow the plant.
    fn try_grow(
        &self,
        key: &str,
        lower: bool,
        change: impl Fn(&mut Recipe),
    ) -> Result<Vec<Vertex>, String> {
        let (mut vertices, sprigs) = self.parts(&changed(key, change), lower)?;
        crate::sprigs::flatten(&sprigs, &mut vertices);
        Ok(vertices)
    }

    /// The vertices of a plant without its sprigs, and the sprigs with their places.
    fn parts(
        &self,
        recipe: &FloraRecipe,
        lower: bool,
    ) -> Result<(Vec<Vertex>, Vec<PlacedSprig>), String> {
        let bark = &recipe.flora.bark_texture;
        let bark = (!bark.is_empty())
            .then(|| procgena_texture::TextureOptions::find(&asset_library(), bark).unwrap());

        let spec = Specimen::of(recipe);
        let mut encoder = self.d.create_command_encoder(&Default::default());
        let bark = bark.as_ref();
        let mesh = self
            .generator
            .encode_flora(&self.d, &mut encoder, &spec, bark, lower)?;
        self.q.submit([encoder.finish()]);
        let species = &recipe.flora.recipe.species;
        let (vertices, sprigs) = mesh
            .read_parts(&self.d, &self.q)
            .unwrap_or_else(|error| panic!("{species}, lower {lower}: {error}"));

        // Every number that the shaders wrote is finite.
        let finite = |v: &Vertex| {
            let vectors = [v.position, v.normal, v.colour];
            let mut numbers = vectors.as_flattened().iter().chain(&v.uv);
            numbers.all(|x| x.is_finite())
        };
        let mut models = sprigs.iter().flat_map(|sprig| &sprig.vertices);
        assert!(
            vertices.iter().all(finite) && models.all(finite),
            "{species}, lower {lower}"
        );
        let placed = |place: &crate::Placement| {
            let turn = glam::Quat::from_array(place.rotation);
            let light = Vec3::from(place.tint) * place.shade;
            Vec3::from(place.position).is_finite()
                && place.scale.is_finite()
                && turn.is_finite()
                && light.is_finite()
        };
        let mut places = sprigs.iter().flat_map(|sprig| &sprig.placements);
        assert!(places.all(placed), "{species}, lower {lower}");
        Ok((vertices, sprigs))
    }
}

/// A built-in plant at its game level with the most detail, with some settings changed.
fn changed(key: &str, change: impl Fn(&mut Recipe)) -> FloraRecipe {
    let mut recipe = (*crate::test_library::flora(key)).clone();
    recipe.flora.game_level = GameLevel::Full;
    change(&mut recipe.flora.recipe);
    recipe
}

fn place(v: &Vertex) -> Vec3 {
    v.position.into()
}

/// The triangles of all cut ends, by the limb that they close.
fn ends(vertices: &[Vertex]) -> BTreeMap<u32, Vec<[Vertex; 3]>> {
    let mut ends = BTreeMap::<_, Vec<_>>::new();
    for corners in vertices.as_chunks::<3>().0 {
        if corners[0].material == CUT_WOOD {
            let limb = flora_rig::binding(&corners[0]);
            assert_eq!(flora_rig::class_name(limb.kind), "Cut end");
            ends.entry(limb.source).or_default().push(*corners);
        }
    }
    ends
}

/// Whether a triangle is part of the bark of a limb.
fn is_bark(v: &Vertex, limb: u32) -> bool {
    let bound = flora_rig::binding(v);
    let kind = flora_rig::class_name(bound.kind);
    let wood = ["Root", "Trunk", "Stem", "Branch", "Twig", "Shoot", "Flare"];
    v.part == 1 && v.material == 1 && bound.source == limb && wood.contains(&kind)
}

/// Every cut end is a flat face that joins the bark all the way around, and no bark of a cut
/// stem is left above it.
#[test]
#[ignore = "requires a GPU"]
fn cut_ends_are_closed_and_nothing_of_the_stem_stands_above_them() {
    let nursery = Nursery::new();
    let changes: [(&str, Change); 4] = [
        ("low", |r| r.cut_height = 0.3),
        ("slanted", |r| (r.cut_height, r.cut_angle) = (1.2, 35.)),
        ("clear", |r| {
            // Low enough for the main stems of the smallest shrub.
            r.cut_height = 0.6;
            r.cut_branches = "clear".into();
        }),
        ("fallen", |r| {
            (r.cut_height, r.habit) = (1.2, "uprooted".into());
            r.detail = "balanced".into();
        }),
    ];
    for key in PLANTS {
        for lower in [false, true] {
            for (label, change) in changes {
                let name = format!("{key}, lower {lower}, {label}");
                let vertices = nursery.grow(key, lower, |r| {
                    change(r);
                    r.regrowth_years = 0.;
                });
                let ends = ends(&vertices);
                // Fallen trees are never cut.
                assert_eq!(ends.is_empty(), label == "fallen", "{name}");

                for (limb, faces) in ends {
                    let bark = vertices.as_chunks::<3>().0;
                    let bark = bark.iter().filter(|corners| is_bark(&corners[0], limb));
                    let bark: Vec<_> = bark.collect();

                    // Two triangles meet at each side of the face, one of them bark at its rim.
                    // The first and last columns of a limb meet within a hundredth of a
                    // millimetre.
                    let mut spots = Vec::<Vec3>::new();
                    for v in faces.iter().flatten() {
                        if spots.iter().all(|spot| spot.distance(place(v)) > 1e-5) {
                            spots.push(place(v));
                        }
                    }
                    let spot = |v: &Vertex| {
                        let near = |spot: &Vec3| spot.distance(place(v)) <= 1e-5;
                        spots.iter().position(near)
                    };
                    let sides = |corners: &[Vertex; 3]| {
                        let [a, b, c] = corners.each_ref().map(spot);
                        let sides = [(a, b), (b, c), (c, a)].map(|(a, b)| (a.min(b), a.max(b)));
                        // Where a limb grows right at the cut, some triangles have no area.
                        let flat = sides.iter().any(|(a, b)| a.is_some() && a == b);
                        sides.into_iter().filter(move |_| !flat)
                    };
                    let mut shared = HashMap::<_, u32>::new();
                    for side in faces.iter().flat_map(sides) {
                        *shared.entry(side).or_default() += 1;
                    }
                    for side in bark.iter().flat_map(|corners| sides(corners)) {
                        shared.entry(side).and_modify(|count| *count += 1);
                    }
                    let open = shared.values().filter(|&&count| count != 2).count();
                    assert_eq!(open, 0, "{name}, limb {limb}: open sides");

                    // The face shows one whole picture of the wood: the first corner of every
                    // triangle is its middle, and the rim runs around that.
                    let heart = glam::Vec2::from(faces[0][0].uv);
                    for corners in &faces {
                        let [a, b, c] = corners.map(|v| glam::Vec2::from(v.uv));
                        assert_eq!(a, heart, "{name}, limb {limb}");
                        for rim in [b, c] {
                            let far = rim.distance(heart);
                            assert!((0.05..0.4).contains(&far), "{name}, limb {limb}: {far}");
                        }
                    }

                    // The face is flat, and the bark lies below it.
                    let [middle, normal] =
                        [faces[0][0].position, faces[0][0].normal].map(Vec3::from);
                    let above = |v: &Vertex| (place(v) - middle).dot(normal);
                    let flat = faces.iter().flatten().all(|v| above(v).abs() < 2e-4);
                    assert!(flat, "{name}, limb {limb}");
                    let highest = bark.iter().copied().flatten().map(above);
                    let highest = highest.fold(-1., f32::max);
                    assert!(
                        highest < 2e-4,
                        "{name}, limb {limb}: {highest} m above the cut"
                    );
                }

                // Without side branches, nothing at all rises above the cut.
                if label == "clear" {
                    let top = vertices.iter().map(|v| v.position[1]).fold(0., f32::max);
                    assert!(top < 0.63, "{name}: {top} m high");
                }
            }
        }
    }
}

/// Regrowth adds shoots to a cut plant and leaves the rest of it in place.
#[test]
#[ignore = "requires a GPU"]
fn new_shoots_rise_from_the_cut_and_grow_with_the_years() {
    let nursery = Nursery::new();
    for key in ["tg_english_oak_full", "tg_white_willow", "tg_common_hazel"] {
        for lower in [false, true] {
            let years = [0., 1., 3., 10.].map(|years| {
                let vertices = nursery.grow(key, lower, |r| {
                    (r.cut_height, r.regrowth_years) = (0.4, years);
                    r.cut_branches = "clear".into();
                });
                let top = vertices.iter().map(|v| v.position[1]).fold(0., f32::max);
                let leaves = vertices.iter().filter(|v| v.material == 2).count();
                (vertices, top, leaves)
            });
            let name = format!("{key}, lower {lower}");
            let tops = years.each_ref().map(|year| year.1);
            assert!(tops.is_sorted_by(|a, b| a < b), "{name}: {tops:?}");
            assert_eq!(years[0].2, 0, "{name}: leaves on a bare stump");
            assert!(years[1..].iter().all(|year| year.2 > 0), "{name}");

            // Every triangle of the bare stump is still there.
            let key_of = |corners: &[Vertex; 3]| corners.map(|v| v.position.map(f32::to_bits));
            let grown = years[2].0.as_chunks::<3>().0;
            let grown: HashSet<_> = grown.iter().map(key_of).collect();
            let stump = years[0].0.as_chunks::<3>().0;
            assert!(
                stump.iter().map(key_of).all(|t| grown.contains(&t)),
                "{name}"
            );
        }
    }
}

/// The new shoots of a cut tree are longer after more years, whether its side branches stay or
/// go, and a tree keeps the same branches whatever its shoots do.
#[test]
#[ignore = "requires a GPU"]
fn new_shoots_are_longer_after_more_years() {
    let nursery = Nursery::new();
    // The lowest branch of each tree starts below the second height.
    for (key, heights) in [
        ("tg_english_oak_full", [2., 5.]),
        ("tg_scots_pine", [2., 9.]),
        ("tg_silver_birch", [2., 6.]),
        ("tg_white_willow", [2., 7.]),
    ] {
        for (height, branches) in [
            (heights[0], "keep"),
            (heights[0], "clear"),
            (heights[1], "keep"),
        ] {
            let grown = [0., 1., 3., 10.].map(|years| {
                let recipe = changed(key, |r| {
                    r.detail = "sprigs".into();
                    (r.cut_height, r.regrowth_years) = (height, years);
                    r.cut_branches = branches.into();
                });
                let [first, stride] = forecast(&recipe.flora, false).unwrap().regrown;
                let (vertices, _) = nursery.parts(&recipe, false).unwrap();

                // The box around the bark of every limb. Each new shoot comes before its twigs.
                let mut boxes = BTreeMap::<u32, [Vec3; 2]>::new();
                for v in &vertices {
                    let limb = flora_rig::binding(v).source;
                    if is_bark(v, limb) {
                        let [low, high] = boxes.entry(limb).or_insert([place(v); 2]);
                        (*low, *high) = (low.min(place(v)), high.max(place(v)));
                    }
                }
                let old = boxes.range(..first).count();
                let shoots = boxes
                    .range(first..)
                    .filter(|(id, _)| (*id - first) % stride == 0);
                let lengths: Vec<_> = shoots.map(|(_, [low, high])| low.distance(*high)).collect();
                (old, lengths)
            });

            let name = format!("{key}, {branches} at {height} m");
            assert!(grown[0].1.is_empty(), "{name}: shoots after 0 years");
            let old = grown[0].0;
            assert!(grown.iter().all(|year| year.0 == old), "{name}");
            assert_eq!(old > 20, height == heights[1], "{name}: {old} old limbs");

            let mean = |lengths: &Vec<f32>| lengths.iter().sum::<f32>() / lengths.len() as f32;
            let means = [1, 2, 3].map(|year| mean(&grown[year].1));
            assert!(means[1] > 1.3 * means[0], "{name}: {means:?}");
            assert!(means[2] > 1.3 * means[1], "{name}: {means:?}");
        }
    }
}

/// Pruned plants stay inside their box, whatever they grow.
#[test]
#[ignore = "requires a GPU"]
fn pruned_plants_fit_their_box() {
    let nursery = Nursery::new();
    let changes: [(Change, [f32; 3]); 3] = [
        (
            |r| (r.height_cap, r.width_cap, r.depth_cap) = (2.4, 2., 1.4),
            [1., 2.4, 0.7],
        ),
        (|r| r.height_cap = 1.5, [f32::MAX, 1.5, f32::MAX]),
        (|r| r.depth_cap = 1.2, [f32::MAX, f32::MAX, 0.6]),
    ];
    // Palms can't be pruned to a box.
    for key in PLANTS.into_iter().filter(|key| !key.contains("palm")) {
        for lower in [false, true] {
            for (change, size) in changes {
                let vertices = nursery.grow(key, lower, change);
                for v in &vertices {
                    let [x, y, z] = v.position;
                    let out = [x.abs(), y, z.abs()];
                    let fits = out.iter().zip(size).all(|(at, cap)| *at < cap + 1e-3);
                    let kind = flora_rig::class_name(flora_rig::binding(v).kind);
                    assert!(fits, "{key}, lower {lower}: {kind} at {out:?} of {size:?}");
                }
            }
        }
    }
}

/// The same recipe gives the same plant every time, and settings that only shape a cut do
/// nothing to a whole one.
#[test]
#[ignore = "requires a GPU"]
fn cuts_are_repeatable_and_change_no_whole_plant() {
    let nursery = Nursery::new();
    // Workgroups reserve space for their triangles in any order.
    let sorted = |vertices: Vec<Vertex>| {
        let triangles = vertices.as_chunks::<3>().0.iter();
        let mut bytes: Vec<_> = triangles.map(|t| bytemuck::bytes_of(t).to_vec()).collect();
        bytes.sort_unstable();
        bytes
    };
    let cut: Change = |r| {
        (r.cut_height, r.cut_angle, r.regrowth_years) = (1., 20., 4.);
        (r.height_cap, r.width_cap) = (3., 2.5);
    };
    let idle: Change = |r| {
        (r.cut_angle, r.cut_weathering, r.regrowth_years) = (40., 1., 12.);
        (r.cut_branches, r.cut_colour) = ("clear".into(), "#ff0000".into());
    };
    for key in PLANTS {
        for lower in [false, true] {
            let grow = |change: Change| sorted(nursery.grow(key, lower, change));
            assert!(grow(cut) == grow(cut), "{key}, lower {lower}");
            assert!(grow(idle) == grow(|_| ()), "{key}, lower {lower}");
        }
    }
}

/// The day of the year changes the leaves of a cut or pruned plant, but not its trunks, stems and
/// branches or their cut ends.
#[test]
#[ignore = "requires a GPU"]
fn cut_plants_keep_their_wood_through_the_year() {
    const WINTER: u32 = 20;
    const SUMMER: u32 = 200;

    let nursery = Nursery::new();
    for key in [
        "tg_american_beech",
        "tg_northern_spicebush",
        "tg_pagoda_dogwood",
    ] {
        let cut: Change = |r| (r.cut_height, r.regrowth_years) = (0.45 * r.height, 4.);
        let pruned: Change = |r| r.height_cap = 0.6 * r.height;
        for (name, change) in [
            ("whole", (|_| ()) as Change),
            ("cut", cut),
            ("pruned", pruned),
        ] {
            // The places of all corners of the larger wood and the cut ends, in order, and the
            // number of leaf triangles.
            let grow = |day: Option<u32>| {
                let vertices = nursery.grow(key, false, |r| {
                    change(r);
                    r.day = day;
                });
                let limb = |v: &Vertex| {
                    let bound = flora_rig::binding(v);
                    (flora_rig::class_name(bound.kind), bound.source)
                };
                let larger = |kind| ["Trunk", "Stem", "Branch"].contains(&kind);
                let limbs: HashSet<u32> = vertices
                    .iter()
                    .map(limb)
                    .filter_map(|(kind, id)| larger(kind).then_some(id))
                    .collect();

                // Leafy shoots have finer wood than bare ones, so their cut ends differ too.
                let wood = vertices.iter().filter(|v| {
                    let (kind, id) = limb(v);
                    larger(kind) || kind == "Cut end" && limbs.contains(&id)
                });
                let mut wood: Vec<_> = wood.map(|v| v.position.map(f32::to_bits)).collect();
                wood.sort_unstable();
                let leaves = vertices.iter().filter(|v| v.material == 2).count() / 3;
                (wood, leaves)
            };
            let (wood, _) = grow(None);
            let (winter, bare) = grow(Some(WINTER));
            let (summer, leafy) = grow(Some(SUMMER));

            assert!(!wood.is_empty(), "{key}, {name}");
            assert!(winter == wood, "{key}, {name}: other wood in winter");
            assert!(summer == wood, "{key}, {name}: other wood in summer");
            assert_eq!(bare, 0, "{key}, {name}: leaves in winter");
            assert!(leafy > 0, "{key}, {name}: no leaves in summer");
        }
    }
}

/// Flowers and fruit go with the wood that a cut takes away, and new shoots bear none.
#[test]
#[ignore = "requires a GPU"]
fn cuts_take_the_flowers_and_fruit_of_the_removed_wood() {
    /// The farthest that any part of a flower or fruit is from the nearest wood, in metres: the
    /// tip of a lilac's panicle.
    const REACH: f32 = 0.55;

    let nursery = Nursery::new();
    // Whole heads on shrubs and on trees, flowers of trees, and large fruit.
    for key in [
        "tg_bigleaf_hydrangea",
        "tg_common_lilac",
        "tg_new_jersey_tea",
        "tg_european_rowan",
        "tg_southern_magnolia",
        "tg_apple_tree",
    ] {
        let organs = |change: Change| {
            let vertices = nursery.grow(key, false, |r| {
                r.regrowth_years = 4.;
                change(r);
            });
            let is_organ = |v: &&Vertex| {
                let kind = flora_rig::class_name(flora_rig::binding(v).kind);
                ["Flower", "Flower stalk", "Fruit", "Cone"].contains(&kind)
            };
            let (organs, others): (Vec<&Vertex>, Vec<&Vertex>) =
                vertices.iter().partition(is_organ);
            let leaves = others.iter().filter(|v| v.material == 2).count();

            // Cells of space with wood in them or beside them. All flowers and fruit are in one.
            let cell = |v: &Vertex| (place(v) / REACH).floor().as_ivec3();
            let wooded: HashSet<_> = others
                .iter()
                .filter(|v| v.material == 1)
                .map(|v| cell(v))
                .collect();
            let near: HashSet<_> = wooded
                .into_iter()
                .flat_map(|at| {
                    (0..27)
                        .map(move |i| at + glam::ivec3(i % 3, i / 3 % 3, i / 9) - glam::IVec3::ONE)
                })
                .collect();
            let adrift = organs.iter().filter(|v| !near.contains(&cell(v))).count();
            assert_eq!(adrift, 0, "{key}: flowers or fruit without a branch");
            (organs.len(), leaves)
        };
        let (whole, _) = organs(|_| ());
        assert!(whole > 0, "{key}: nothing to cut");

        // Leaves grow back on the bare stump, but no flowers.
        let (stump, leaves) = organs(|r| {
            r.cut_height = 0.4;
            r.cut_branches = "clear".into();
        });
        assert_eq!(stump, 0, "{key}: flowers or fruit on a stump");
        assert!(leaves > 0, "{key}");

        // A higher cut takes a share of them. A rowan has a set number of clusters of fruit, which
        // spread over the crown that is left.
        let (some, _) = organs(|r| r.cut_height = 0.6 * r.height);
        if key == "tg_european_rowan" {
            assert_eq!(some, whole, "{key}");
        } else {
            assert!(some < whole, "{key}: {some} of {whole} left");
        }
    }
}

/// Leaves grow only between the two limits of their band.
#[test]
#[ignore = "requires a GPU"]
fn leaves_keep_to_their_band() {
    let nursery = Nursery::new();
    for key in ["tg_english_oak_full", "tg_scots_pine", "tg_common_hazel"] {
        for lower in [false, true] {
            let heights = |change: Change| {
                let vertices = nursery.grow(key, lower, change);
                let leaves = vertices.iter().filter(|v| v.material == 2);
                let heights: Vec<_> = leaves.map(|v| v.position[1]).collect();
                (heights.len(), heights.into_iter().fold(f32::MAX, f32::min))
            };
            let (all, lowest) = heights(|_| ());
            let (some, raised) = heights(|r| r.leaf_low = 0.6);
            assert!(0 < some && some < all, "{key}: {some} of {all}");
            assert!(raised > lowest, "{key}: {raised} above {lowest}");
        }
    }
}

/// The wood of twigs goes with their leaves: no twig or frond has its middle outside the heights
/// that the leaves keep to, and none is lost inside them.
#[test]
#[ignore = "requires a GPU"]
fn twigs_go_with_their_leaves() {
    // More than the limits wander from twig to twig, with room for the bends of a twig.
    const SLACK: f32 = 0.1;
    let nursery = Nursery::new();
    for key in [
        "tg_scots_pine",
        "tg_norway_spruce",
        "tg_weeping_willow",
        "tg_bigleaf_maple_card",
        "tg_coconut_palm",
    ] {
        // The middle of the wood of each twig, as a share of the plant's height.
        let palm = key == "tg_coconut_palm";
        let twigs = |change: Change| {
            let recipe = changed(key, change);
            let tall = recipe.flora.recipe.height as f32;
            let (vertices, _) = nursery.parts(&recipe, false).unwrap();
            let mut spans = BTreeMap::new();
            for v in vertices.iter().filter(|v| v.material == 1) {
                let bound = flora_rig::binding(v);
                let kind = flora_rig::class_name(bound.kind);
                if kind == "Shoot" || palm && kind == "Branch" {
                    let y = v.position[1] / tall;
                    let span = spans.entry(bound.source).or_insert([y, y]);
                    *span = [span[0].min(y), span[1].max(y)];
                }
            }
            let middles = spans.into_iter().map(|(id, [a, b])| (id, 0.5 * (a + b)));
            middles.collect::<BTreeMap<_, _>>()
        };
        let all = twigs(|_| ());
        assert!(!all.is_empty(), "{key} has no twigs");
        let raised = twigs(|r| r.leaf_low = 0.6);
        let lowered = twigs(|r| r.leaf_high = 0.6);
        for (id, y) in all {
            let kept = [raised.contains_key(&id), lowered.contains_key(&id)];
            if y > 0.6 + SLACK {
                assert_eq!(kept, [true, false], "{key}: twig {id} at {y}");
            } else if y < 0.6 - SLACK {
                assert_eq!(kept, [false, true], "{key}: twig {id} at {y}");
            }
        }
    }
}

/// Trees with so many leaves that they fill their buffers when whole can still be cut and pruned.
/// They lose some leaves along each shoot then, but no shoot loses all of them. Whole trees keep
/// every leaf.
#[test]
#[ignore = "requires a GPU"]
fn trees_with_very_many_leaves_can_be_cut_and_pruned() {
    let nursery = Nursery::new();
    let changes: [(&str, Change); 4] = [
        ("whole", |_| ()),
        ("cut, 4 years", |r| {
            (r.cut_height, r.regrowth_years) = (2., 4.);
        }),
        ("cut, 20 years", |r| {
            (r.cut_height, r.regrowth_years) = (2., 20.);
        }),
        ("pruned", |r| {
            r.height_cap = 0.6 * r.height;
            (r.width_cap, r.depth_cap) = (0.4 * r.height, 0.4 * r.height);
        }),
    ];
    for key in FULLEST {
        for (label, change) in changes {
            let recipe = changed(key, |r| {
                r.detail = "sprigs".into();
                change(r);
            });
            let expected = forecast(&recipe.flora, false).unwrap();
            let (_, sprigs) = nursery
                .parts(&recipe, false)
                .unwrap_or_else(|error| panic!("{key}, {label}: {error}"));

            // The whole plant is no larger than the generator made room for.
            let triangles: usize = sprigs
                .iter()
                .map(|s| s.vertices.len() / 3 * s.placements.len())
                .sum();
            println!(
                "{key}, {label}: {:.1} of at most {:.1} million triangles, {:.0}% of the leaves",
                triangles as f64 / 1e6,
                expected.triangles as f64 / 1e6,
                100. * expected.leaves
            );
            assert!(triangles as u64 <= expected.triangles, "{key}, {label}");
            if label == "whole" {
                assert_eq!(expected.leaves, 1., "{key}");
            }

            // Every model of a shoot has leaves, and every new shoot has such models.
            let shoots = &sprigs[..SHOOT_KINDS as usize];
            let [first, stride] = expected.regrown;
            let mut sprouts = HashSet::new();
            for sprig in shoots.iter().filter(|s| !s.placements.is_empty()) {
                assert!(
                    sprig.vertices.iter().any(|v| v.material == 2),
                    "{key}, {label}: a bare shoot"
                );
                let new = sprig.placements.iter().filter(|place| place.shoot >= first);
                sprouts.extend(new.map(|place| (place.shoot - first) / stride));
            }
            assert_eq!(
                !sprouts.is_empty(),
                label.starts_with("cut"),
                "{key}, {label}"
            );
            let last = sprouts.iter().max().map_or(0, |last| last + 1);
            assert_eq!(
                sprouts.len(),
                last as usize,
                "{key}, {label}: a bare new shoot"
            );
        }
    }
}

/// No tree or shrub grows more leafy shoots than the generator makes room for.
#[test]
#[ignore = "requires a GPU and takes minutes"]
fn leafy_shoots_have_room_on_every_plant() {
    let nursery = Nursery::new();
    let mut crowded = vec![];
    let mut checked = 0;
    for entry in crate::test_library::library().entries("flora") {
        let recipe = changed(&entry.key, |r| r.detail = "sprigs".into());
        let info = procgena_flora::profile(&recipe.flora.recipe.species).unwrap();
        if !matches!(info["plantKind"].as_str(), Some("tree" | "shrub")) {
            continue;
        }
        let Some(room) = forecast(&recipe.flora, false).and_then(|expected| expected.shoots) else {
            continue;
        };

        let (_, sprigs) = nursery
            .parts(&recipe, false)
            .unwrap_or_else(|error| panic!("{}: {error}", entry.key));
        let shoots = &sprigs[..SHOOT_KINDS as usize];
        let count: usize = shoots.iter().map(|s| s.placements.len()).sum();
        if count as u64 > room {
            crowded.push(format!("{}: {count} shoots in room for {room}", entry.key));
        }
        checked += 1;
    }
    assert!(checked > 100, "only {checked} plants checked");
    assert!(crowded.is_empty(), "{}", crowded.join("\n"));
}

/// Cut and pruned plants have room for all they grow at the ends of the settings that add most
/// to them. A plant without it has no triangles at all.
#[test]
#[ignore = "requires a GPU"]
fn cut_and_pruned_plants_fit_their_buffers() {
    let nursery = Nursery::new();
    let changes: [Change; 5] = [
        |r| (r.cut_height, r.regrowth_years, r.density) = (0.4, 20., 1.8),
        |r| (r.cut_height, r.regrowth_years, r.density) = (4., 20., 1.8),
        |r| (r.cut_height, r.cut_angle, r.density) = (0.02, 45., 0.05),
        |r| {
            (r.height_cap, r.width_cap, r.depth_cap, r.density) = (0.3, 0.3, 0.3, 1.8);
        },
        |r| {
            (r.height_cap, r.width_cap, r.depth_cap) = (2., 1., 1.);
            (r.cut_height, r.regrowth_years, r.density) = (1., 20., 1.8);
        },
    ];
    let conifers = [
        "tg_english_yew",
        "tg_northern_white_cedar",
        "tg_parana_pine",
    ];
    for key in PLANTS.into_iter().chain(FULLEST).chain(conifers) {
        for (i, change) in changes.into_iter().enumerate() {
            let mut grown = 0;
            for detail in ["balanced", "sprigs"] {
                for lower in [false, true] {
                    let recipe = changed(key, |r| {
                        if r.uses_sprigs() || detail == "balanced" {
                            r.detail = detail.into();
                        }
                        change(r);
                    });
                    // A plant that could be larger than any buffer is refused beforehand.
                    match nursery.parts(&recipe, lower) {
                        Ok((_, sprigs)) => {
                            let size = |s: &PlacedSprig| s.vertices.len() / 3 * s.placements.len();
                            let triangles: usize = sprigs.iter().map(size).sum();
                            let most = forecast(&recipe.flora, lower).map_or(0, |f| f.triangles);
                            assert!(
                                triangles as u64 <= most,
                                "{key}, {detail}, change {i}: {triangles} in room for {most}"
                            );
                            let missing =
                                |s: &PlacedSprig| s.vertices.is_empty() && !s.placements.is_empty();
                            assert!(!sprigs.iter().any(missing), "{key}, {detail}, change {i}");
                            grown += 1;
                        }
                        Err(error) => assert!(error.contains("Reduce the"), "{key}: {error}"),
                    }
                }
            }
            assert!(grown > 1, "{key}, change {i}: only {grown} of 4 fit");
        }
    }
}
