//! Vines with unusual settings, hosts and starts.
use super::*;

/// An input with neither roots nor an area.
fn alone(host: &VineHost, ground: f32) -> VineInput<'_> {
    VineInput {
        host,
        roots: &[],
        area: &[],
        ground,
    }
}

/// The ten recipes.
fn recipes() -> impl Iterator<Item = (&'static str, VineOptions)> {
    VinePlant::ALL
        .into_iter()
        .map(|p| (p.key(), recipe(p.key())))
}

/// A closed trunk 3 m high, 0.4 m thick at its foot and 0.3 m at its top.
fn trunk() -> VineHost {
    const SIDES: u32 = 24;
    const ROWS: u32 = 12;
    let mut positions = vec![[0.0, 0.0, 0.0], [0.0, 3.0, 0.0]];
    let mut indices = vec![];
    for row in 0..=ROWS {
        let up = row as f32 / ROWS as f32;
        for side in 0..SIDES {
            let a = side as f32 / SIDES as f32 * std::f32::consts::TAU;
            let radius = 0.2 - 0.05 * up;
            positions.push([radius * a.cos(), 3.0 * up, radius * a.sin()]);

            let at = |row: u32, side: u32| 2 + row * SIDES + side % SIDES;
            if row < ROWS {
                let [a, b] = [at(row, side), at(row, side + 1)];
                let [c, d] = [at(row + 1, side), at(row + 1, side + 1)];
                indices.extend([a, c, b, b, c, d]);
            }
        }
    }
    for side in 0..SIDES {
        let [a, b] = [side, (side + 1) % SIDES];
        let top = 2 + ROWS * SIDES;
        indices.extend([0, 2 + a, 2 + b, 1, top + b, top + a]);
    }
    VineHost::new(&positions, &indices).unwrap()
}

/// Every recipe grows something within the budget at the ends of the range of each setting.
#[test]
#[ignore = "requires a GPU"]
fn settings_can_take_their_extremes() {
    let bench = Bench::new();
    let host = wall();
    let discs = ledge();
    let input = VineInput {
        host: &host,
        roots: &[FOOT],
        area: &discs,
        ground: 0.0,
    };
    type Change = (&'static str, fn(&mut VineOptions));
    let changes: [Change; 16] = [
        ("short", |o| o.length = 0.1),
        ("long", |o| o.length = 12.0),
        ("thin", |o| o.thickness = 0.25),
        ("thick", |o| o.thickness = 2.0),
        ("small leaves", |o| o.leaf_size = 0.5),
        ("large leaves", |o| o.leaf_size = 2.0),
        ("no flowers", |o| o.flowers = 0.0),
        ("many flowers", |o| o.flowers = 2.0),
        ("even", |o| o.uneven = 0.0),
        ("uneven", |o| o.uneven = 1.0),
        ("low", |o| o.climb_height = 0.5),
        ("high", |o| o.climb_height = 15.0),
        ("narrow", |o| o.climb_width = 0.3),
        ("wide", |o| o.climb_width = 6.0),
        ("least of all", |o| {
            [o.length, o.thickness, o.leaf_size] = [0.1, 0.25, 0.5];
            [o.climb_height, o.climb_width] = [0.5, 0.3];
        }),
        ("most of all", |o| {
            [o.length, o.thickness, o.leaf_size] = [12.0, 2.0, 0.5];
            [o.flowers, o.climb_height, o.climb_width] = [2.0, 15.0, 6.0];
        }),
    ];
    for (key, options) in recipes() {
        for (name, change) in changes {
            let mut options = options.clone();
            change(&mut options);
            for style in [VineStyle::Automatic, VineStyle::Hang, VineStyle::Climb] {
                options.style = style;
                let label = format!("{name} {key} ({style:?})");
                let grown = bench.grow(&options, &input, false);
                check_vertices(&grown, &label);
                assert!(grown.leaves() > 10, "{label} has {} leaves", grown.leaves());
                let triangles = grown.vertices.len() / 3;
                assert!(triangles <= BUDGET as usize, "{label}: {triangles}");
                if options.flowers == 0.0 {
                    assert_eq!(grown.part(3).count(), 0, "{label}");
                }
            }
        }
    }
}

/// A vine that would need too many triangles still covers its whole area evenly.
#[test]
#[ignore = "requires a GPU"]
fn a_full_vine_covers_its_area() {
    let bench = Bench::new();
    let host = wall();
    // 5 m of the wall to each side, and 5 m high.
    let area: Vec<_> = (0..100u8)
        .map(|i| VineDisc {
            position: [
                f32::from(i % 10) * 0.5 - 2.25,
                f32::from(i / 10) * 0.5 + 0.5,
                0.0,
            ],
            normal: [0.0, 0.0, 1.0],
            radius: 0.4,
        })
        .collect();
    let input = VineInput {
        area: &area,
        ..alone(&host, 0.0)
    };
    for key in ["english_ivy", "creeping_jenny", "ivy_geranium"] {
        let options = VineOptions {
            thickness: 2.0,
            length: 3.0,
            ..recipe(key)
        };
        let grown = bench.grow(&options, &input, false);
        check_vertices(&grown, key);
        eprintln!("{key}: {}", grown.describe());
        let triangles = grown.vertices.len() as u32 / 3;
        assert!(
            (BUDGET / 2..=BUDGET).contains(&triangles),
            "{key} has {triangles} triangles"
        );

        // Leaves on each square metre of the wall. Long strands of a few hundred leaves are farther
        // apart than half of that.
        let mut cells = [0u32; 20];
        for v in grown.part(2) {
            let [x, y] = [v.position[0] + 2.5, v.position[1] - 0.5];
            if (0.0..5.0).contains(&x) && (0.0..4.0).contains(&y) {
                cells[y as usize * 5 + x as usize] += 1;
            }
        }
        let mean = cells.iter().sum::<u32>() / 20;
        let least = *cells.iter().min().unwrap();
        eprintln!("{least} of {mean} in the emptiest part");
        assert!(least * 4 > mean, "{key} leaves parts bare: {cells:?}");
    }
}

/// The plants of a mix share the wall as their shares say.
#[test]
#[ignore = "requires a GPU"]
fn mixed_plants_keep_to_their_shares() {
    let bench = Bench::new();
    let host = wall();
    let discs = ledge();
    let input = VineInput {
        host: &host,
        roots: &[FOOT],
        area: &discs,
        ground: 0.0,
    };
    for (shares, want) in [([1.0, 1.0], 0.5), ([1.0, 0.25], 0.2), ([0.25, 0.75], 0.75)] {
        // The share of the second plant among the shoots.
        let mut counts = [0; 2];
        for default_seed in 1..=6 {
            let options = VineOptions {
                default_seed,
                mix: VineMix {
                    english_ivy: shares[0],
                    star_jasmine: shares[1],
                    ..Default::default()
                },
                ..Default::default()
            };
            let grown = bench.grow(&options, &input, false);
            check_vertices(&grown, "a mix");
            let (side, _) = maps::layout(2);
            let mut seen = HashSet::new();
            for v in grown.part(1).filter(|v| v.instance >= MOST_STEMS) {
                if seen.insert(v.instance) {
                    let [x, y] = v.uv.map(|x| (x * side as f32) as u32);
                    counts[((y * side + x) / 4) as usize] += 1;
                }
            }
        }
        let own = counts[1] as f32 / (counts[0] + counts[1]) as f32;
        eprintln!("{shares:?}: {counts:?}, {own:.2} for {want}");
        assert!((own - want).abs() < 0.12, "{shares:?} grow {counts:?}");
    }

    // Six plants at once.
    let mut options = VineOptions::default();
    let few = &VinePlant::ALL[..procgena_flora::vine::MAX_VINE_PLANTS];
    options.mix = VineMix::from_shares(|p| if few.contains(&p) { 1.0 } else { 0.0 });
    check_vertices(&bench.grow(&options, &input, false), "six plants");
}

/// Strands stop above the ground.
#[test]
#[ignore = "requires a GPU"]
fn strands_stop_above_the_ground() {
    let bench = Bench::new();
    let host = wall();
    let discs = ledge();
    for ground in [0.0, 1.5, 2.4] {
        let input = VineInput {
            area: &discs,
            ..alone(&host, ground)
        };
        for (key, options) in recipes() {
            let options = VineOptions {
                style: VineStyle::Hang,
                length: 4.0,
                ..options
            };
            let grown = bench.grow(&options, &input, false);
            // The strands themselves, then the leaves at their ends.
            let lowest = |part| {
                let points = grown.part(part).map(|v| v.position[1]);
                points.fold(f32::INFINITY, f32::min)
            };
            let [strand, leaf] = [lowest(1), lowest(2)];
            assert!(strand > ground - 0.01, "{key} falls to {strand}, {ground}");
            let reach = 1.3 * options.mix.plants().next().unwrap().0.traits().size;
            assert!(
                leaf > ground - reach,
                "{key}'s leaves fall to {leaf}, {ground}"
            );
            assert!(strand < ground + 0.8, "{key} ends at {strand}, {ground}");
        }
    }
}

/// Vines wind around a trunk, outside its bark and close to it.
#[test]
#[ignore = "requires a GPU"]
fn climbers_keep_to_a_trunk() {
    let bench = Bench::new();
    let host = trunk();
    let root = VineRoot {
        position: [0.21, 0.02, 0.0],
        normal: [1.0, 0.0, 0.0],
    };
    let input = VineInput {
        roots: &[root],
        ..alone(&host, 0.0)
    };
    for key in ["english_ivy", "boston_ivy", "virginia_creeper"] {
        let options = VineOptions {
            style: VineStyle::Climb,
            climb_height: 2.5,
            ..recipe(key)
        };
        let grown = bench.grow(&options, &input, false);
        check_vertices(&grown, key);
        eprintln!("{key} on a trunk: {}", grown.describe());

        // Distances from the bark.
        let mut inside = 0;
        let mut around = [false; 8];
        for v in &grown.vertices {
            let [x, y, z] = v.position;
            let bark = 0.2 - 0.05 * y / 3.0;
            let off = x.hypot(z) - bark;
            inside += u32::from(off < -0.02 && (0.0..3.0).contains(&y));
            assert!(off < 0.35, "{key} reaches {off} m from the bark");
            let side = (z.atan2(x) / std::f32::consts::TAU).rem_euclid(1.0) * 8.0;
            around[(side as usize).min(7)] |= y > 0.8;
        }
        let share = inside as f32 / grown.vertices.len() as f32;
        assert!(share < 0.02, "{share} of {key} is inside the trunk");
        assert_eq!(around, [true; 8], "{key} covers one side");
        let [_, high] = grown.bounds();
        assert!(high.y > 1.8, "{key} climbs to {}", high.y);
    }
}

/// Vines start by themselves from the foot or the upper edges of their host, all around it.
#[test]
#[ignore = "requires a GPU"]
fn vines_find_their_own_starts() {
    let bench = Bench::new();
    let host = boxes(&[[2.0, 1.5, 2.0, 0.0, 0.75, 0.0]]);
    for (key, foot) in [("boston_ivy", true), ("creeping_jenny", false)] {
        let mut options = recipe(key);
        options.start.foot = foot;
        options.start.edges = !foot;
        let grown = bench.grow(&options, &alone(&host, 0.0), false);
        check_vertices(&grown, key);
        eprintln!("{key} by itself: {}", grown.describe());

        // The leaves in front of each side.
        let mut sides = [0; 4];
        for v in grown.part(2) {
            let [x, y, z] = v.position;
            let reach = [x, z, -x, -z];
            for (side, reach) in sides.iter_mut().zip(reach) {
                *side += u32::from(reach > 1.0 && y < 1.4);
            }
        }
        eprintln!("{sides:?}");
        assert!(sides.iter().all(|n| *n > 300), "{key} covers {sides:?}");
        let [low, high] = grown.bounds();
        if foot {
            assert!(low.y < 0.15, "{key} starts at {}", low.y);
        } else {
            assert!(high.y > 1.5 && low.y < 0.9, "{key} hangs {low} {high}");
        }
    }
}

/// Flowers, starts along edges and the lower level come out the same every time.
#[test]
#[ignore = "requires a GPU"]
fn flowers_and_edges_repeat() {
    let bench = Bench::new();
    let host = wall();
    let mut options = recipe("bougainvillea");
    options.mix.star_jasmine = 0.5;
    options.start.edges = true;
    options.start.foot = true;
    for lower in [false, true] {
        let grow = || bench.grow(&options, &alone(&host, 0.0), lower).vertices;
        let first = grow();
        for _ in 0..3 {
            assert!(grow() == first, "the vine changes");
        }
    }
}

/// Mistakes in the input come back as messages.
#[test]
#[ignore = "requires a GPU"]
fn mistakes_are_explained() {
    let bench = Bench::new();
    let host = wall();
    let ivy = recipe("english_ivy");
    let fails = |options: &VineOptions, input: &VineInput| {
        bench
            .generator
            .grow_vine(&bench.device, &bench.queue, options, input, false)
            .err()
            .expect("this can't grow")
    };

    let mut lost = ivy.clone();
    lost.start = Default::default();
    assert!(fails(&lost, &alone(&host, 0.0)).contains("Choose where"));
    assert!(fails(&VineOptions::default(), &alone(&host, 0.0)).contains("vine.mix"));

    let roots = [FOOT; MAX_VINE_ROOTS + 1];
    let many = VineInput {
        roots: &roots,
        ..alone(&host, 0.0)
    };
    assert!(fails(&ivy, &many).contains("roots"));
    let far = [VineDisc {
        position: [50.0, 50.0, 50.0],
        normal: [0.0, 1.0, 0.0],
        radius: 0.2,
    }];
    let nowhere = VineInput {
        area: &far,
        ..alone(&host, 0.0)
    };
    assert!(fails(&ivy, &nowhere).contains("Nothing"));
    let wide = [VineDisc {
        radius: 50.0,
        ..far[0]
    }];
    let huge = VineInput {
        area: &wide,
        ..alone(&host, 0.0)
    };
    assert!(fails(&ivy, &huge).contains("radius"));
}
