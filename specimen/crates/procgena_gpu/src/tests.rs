use super::*;
#[test]
fn linked_shader_validates() {
    let module = naga::front::wgsl::parse_str(SHADER)
        .unwrap_or_else(|e| panic!("{}", e.emit_to_string(SHADER)));
    naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::empty(),
    )
    .validate(&module)
    .unwrap_or_else(|e| panic!("{}", e.emit_to_string(SHADER)));
}

fn device() -> (wgpu::Device, wgpu::Queue) {
    use futures_lite::future::block_on;
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = block_on(instance.request_adapter(&Default::default())).unwrap();
    block_on(adapter.request_device(&Default::default())).unwrap()
}

/// Records the commands that grow `spec`, at its lower level when `lower`
/// is set. A tree is grown with [`Generator::encode_flora`] and the
/// built-in bark texture it names.
fn encode_any(
    g: &Generator,
    d: &wgpu::Device,
    e: &mut wgpu::CommandEncoder,
    spec: &Specimen,
    lower: bool,
) -> GpuMesh {
    if spec.kind == "flora" {
        let bark = spec.value["bark_texture"]
            .as_str()
            .filter(|name| !name.is_empty())
            .map(|name| procgena_texture::TextureOptions::find(&asset_library(), name).unwrap());
        return g.encode_flora(d, e, spec, bark.as_ref(), lower).unwrap();
    }
    if lower {
        g.encode_lower(d, e, spec).unwrap().unwrap()
    } else {
        g.encode(d, e, spec).unwrap()
    }
}

#[test]
fn a_tree_that_names_a_bark_texture_needs_encode_flora() {
    let library = asset_library();
    let tree =
        |key: &str| Specimen::of(&*library.resolve::<procgena_flora::FloraRecipe>(key).unwrap());
    let error = without_bark_texture(&tree("tg_bigleaf_maple")).unwrap_err();
    assert!(error.contains("bigleaf_maple_bark") && error.contains("encode_flora"));
    without_bark_texture(&tree("tg_english_oak")).unwrap();
}

fn grow(g: &Generator, d: &wgpu::Device, q: &wgpu::Queue, s: &Specimen) -> Vec<Vertex> {
    let mut encoder = d.create_command_encoder(&Default::default());
    let mesh = encode_any(g, d, &mut encoder, s, false);
    let (tx, rx) = std::sync::mpsc::channel();
    mesh.measure(d, &mut encoder, move |r| tx.send(r).unwrap());
    q.submit([encoder.finish()]);
    let verts = mesh.read_vertices(d, q).unwrap();
    let measured = rx.try_recv().unwrap().unwrap();
    assert_eq!(measured.triangles as usize * 3, verts.len());
    for i in 0..3 {
        let axis = verts.iter().map(|v| v.position[i]);
        let low = axis.clone().fold(f32::INFINITY, f32::min);
        let high = axis.fold(f32::NEG_INFINITY, f32::max);
        assert_eq!((measured.min[i], measured.max[i]), (low, high));
        assert_eq!(measured.size()[i], high - low);
    }
    assert!(verts.iter().all(|v| {
        v.position
            .iter()
            .chain(&v.normal)
            .chain(&v.colour)
            .all(|x| x.is_finite())
    }));
    verts
}

fn compare(name: &str, vertices: &[Vertex], positions: &[[f32; 3]], indices: &[u32]) {
    assert_eq!(vertices.len(), indices.len(), "{name} triangle count");
    for (j, (v, &i)) in vertices.iter().zip(indices).enumerate() {
        let delta = glam::Vec3::from(v.position).distance(positions[i as usize].into());
        assert!(
            delta < 0.00005,
            "{name} vertex {j} in part {} instance {} differs by {delta} m, {:?} versus {:?}",
            v.part,
            v.instance,
            v.position,
            positions[i as usize]
        );
    }
}

#[test]
#[ignore = "requires a GPU"]
fn native_models() {
    let (d, q) = device();
    let g = Generator::new(&d);
    let r = asset_library();
    let built_in = |kind| {
        r.entries(kind)
            .into_iter()
            .map(|e| Specimen::resolve(&r, kind, &e.key, e.layer).unwrap())
            .collect::<Vec<_>>()
    };
    for s in built_in("fruit").into_iter().chain(built_in("flower")) {
        let o: procgena_fruit::FruitOptions = serde_json::from_value((*s.value).clone()).unwrap();
        let model = procgena_fruit::Fruit::new(o.clone(), o.default_seed, 0)
            .unwrap()
            .mesh(&o.game_level);
        compare(
            s.kind,
            &grow(&g, &d, &q, &s),
            &model.positions,
            &model.indices,
        );
    }
}
#[test]
#[ignore = "requires a GPU"]
fn native_mushrooms() {
    let (d, q) = device();
    let g = Generator::new(&d);
    let r = asset_library();
    for e in r.entries("mushroom") {
        let p = r
            .resolve::<procgena_mushroom::MushroomRecipe>(&e.key)
            .unwrap();
        let model = procgena_mushroom::Mushroom::from_recipe(&p)
            .unwrap()
            .mesh()
            .surfaces;
        compare(
            &p.key,
            &grow(&g, &d, &q, &Specimen::of(&*p)),
            &model.positions,
            &model.indices,
        );
    }
}
#[test]
#[ignore = "requires a GPU"]
fn native_deadwood() {
    let (d, q) = device();
    let g = Generator::new(&d);
    let r = asset_library();
    for e in r.entries("deadwood") {
        let p = r
            .resolve::<procgena_deadwood::DeadwoodRecipe>(&e.key)
            .unwrap();
        let model = procgena_deadwood::Piece::from_recipe(&p).unwrap().mesh();
        let vertices = grow(&g, &d, &q, &Specimen::of(&*p));
        let mut left = vertices.as_slice();
        for b in std::iter::once(&model.surfaces)
            .chain(model.leaves.as_ref())
            .chain(model.ribbons.as_ref().map(|r| &r.strip))
        {
            let (v, rest) = left.split_at(b.indices.len());
            compare(&p.key, v, &b.positions, &b.indices);
            left = rest;
        }
        assert!(left.is_empty());
    }
}
#[test]
#[ignore = "requires a GPU"]
fn stone_vertices_are_in_metres_before_burial() {
    let (d, q) = device();
    let mut recipe = (*asset_library()
        .resolve::<procgena_stone::StoneRecipe>("boulder")
        .unwrap())
    .clone();
    let o = &mut recipe.stone;
    o.scale = 2.;
    o.carve.steps = 0;
    o.carve.base_radius = 0.775; // The field adds a 0.025 surface offset.
    o.surface.displacement_scale = 0.;
    o.placement.settle = false;
    o.placement.min_embed_fraction = 0.25;
    o.placement.max_embed_fraction = 0.25;
    let vertices = grow(&Generator::new(&d), &d, &q, &Specimen::of(&recipe));
    // An uncut, smooth sphere spans 80% of the two-metre cube. Export
    // keeps the whole sphere resting at zero, even with 40 cm of burial.
    let ys = vertices.iter().map(|v| v.position[1]);
    let low = ys.clone().fold(f32::INFINITY, f32::min);
    let high = ys.fold(f32::NEG_INFINITY, f32::max);
    assert!(
        low.abs() < 0.01 && (high - 1.6).abs() < 0.01,
        "{low}..{high}"
    );
}

#[test]
#[ignore = "requires a GPU"]
fn stones() {
    let (d, q) = device();
    let g = Generator::new(&d);
    let r = asset_library();
    for e in r.entries("stone") {
        let p = r.resolve::<procgena_stone::StoneRecipe>(&e.key).unwrap();
        let vertices = grow(&g, &d, &q, &Specimen::of(&*p));
        assert!(
            vertices.len() > 100
                && vertices
                    .iter()
                    .all(|v| v.part == 1 && glam::Vec3::from(v.normal).is_normalized()),
            "{}",
            p.key
        );
    }
}
#[test]
#[ignore = "requires a GPU"]
fn plants() {
    let (d, q) = device();
    let g = Generator::new(&d);
    let r = asset_library();
    let plant = |key: &str| r.resolve::<procgena_plant::PlantRecipe>(key).unwrap();
    for e in r.entries("plant") {
        let p = &*plant(&e.key);
        let vertices = grow(&g, &d, &q, &Specimen::of(p));
        let spec = Specimen::of(p);
        let mut encoder = d.create_command_encoder(&Default::default());
        let lower = g.encode_lower(&d, &mut encoder, &spec).unwrap().unwrap();
        q.submit([encoder.finish()]);
        let reduced = lower.read_vertices(&d, &q).unwrap();
        assert!(reduced.len() < vertices.len());
        let roots = |mesh: &[Vertex]| {
            let mut stems = std::collections::BTreeMap::new();
            for v in mesh.iter().filter(|v| v.part == 1 && v.uv[1] == 0.) {
                let sides = stems.entry(v.instance).or_insert([glam::Vec3::ZERO; 2]);
                sides[v.uv[0] as usize] = v.position.into();
            }
            stems
                .into_values()
                .map(|[l, r]| (l + r) * 0.5)
                .collect::<Vec<_>>()
        };
        let bases = roots(&vertices);
        assert_eq!(
            bases.len() as u32,
            p.plant.crowns_per_clump * p.plant.stems_per_plant
        );
        assert_eq!(bases, roots(&reduced));
        assert!(vertices.iter().any(|v| v.position[1] > 0.0));
        if p.key == "pampas" {
            assert_eq!(bases.len(), 227);
            assert!(bases.iter().all(|root| root.length() < 0.14));
            // In the default clump, 19 of the independently seeded stems
            // carry a cream plume. A leaf never reaches this red intensity.
            for mesh in [&vertices, &reduced] {
                let plumes = mesh
                    .iter()
                    .filter(|v| v.colour[0] > 0.8)
                    .map(|v| v.instance)
                    .collect::<std::collections::BTreeSet<_>>();
                assert_eq!(plumes.len(), 19);
                assert!(
                    mesh.iter()
                        .any(|v| v.position[1] > 2.6 && v.colour[0] > 0.8)
                );
            }
        }
        if p.key == "seed_heads" {
            // A 22 mm head, including the narrowest possible 0.75 width factor.
            let mut head = vertices
                .iter()
                .filter(|v| v.instance == 0 && (v.uv[1] - 0.9).abs() < 0.0001);
            let a = glam::Vec3::from(head.next().unwrap().position);
            assert!(head.any(|v| a.distance(v.position.into()) >= 0.0164));
        }
        if p.key == "mature_bracken" {
            assert_eq!(vertices.len(), 5805 * 3);
            assert_eq!(reduced.len(), 441 * 3);
            assert!(bases[0].distance(bases[3]) > 0.01);
            for tri in vertices
                .as_chunks::<3>()
                .0
                .iter()
                .chain(reduced.as_chunks::<3>().0)
            {
                let [a, b, c] = [0, 1, 2].map(|i| glam::Vec3::from(tri[i].position));
                let normal: glam::Vec3 = tri.iter().map(|v| glam::Vec3::from(v.normal)).sum();
                assert!((b - a).cross(c - a).dot(normal) > 0., "{tri:?}");
            }
        }
    }
    let mut custom = (*plant("mature_bracken")).clone();
    custom.plant.crowns_per_clump = 1;
    custom.plant.levels[0].count = 9;
    let odd = grow(&g, &d, &q, &Specimen::of(&custom));
    assert_eq!(odd.len(), 1935 * 3, "opposite branches must stay paired");
    custom.plant.accent = procgena_plant::PlantParams::MEADOW_GRASS.accent;
    custom.plant.accent.share = 1.;
    custom.plant.accent.height = glam::Vec2::splat(0.25);
    custom.plant.accent.width = 0.02;
    let accent = grow(&g, &d, &q, &Specimen::of(&custom));
    assert_eq!(accent.len(), 3 * 15 * 3);
    assert!(accent.iter().all(|v| v.part == 1 && v.position[1] <= 0.25));
}
#[test]
fn the_inspector_knows_the_native_catalogues() {
    let r = asset_library();
    for kind in KINDS {
        let (meta, lists) = metadata(kind);
        let samples: Vec<_> = r
            .entries(kind)
            .into_iter()
            .map(|e| {
                let spec = Specimen::resolve(&r, kind, &e.key, e.layer).unwrap();
                let other = spec.seeded(0xf123_4567);
                other
                    .validate()
                    .unwrap_or_else(|error| panic!("{kind}/{} {error}", e.key));
                (e.key, (*spec.value).clone())
            })
            .collect();
        assert!(!samples.is_empty());
        for tag in 1..=8 {
            if let Some(key) = part(kind, tag) {
                assert!(meta.part(key).is_some(), "{kind} part {key} missing");
            }
        }
        if kind == "plant" {
            let issues = procgena_core::meta::problems(meta, &samples, lists, &KINDS);
            assert!(issues.is_empty(), "{}", issues.join("\n"));
        }
    }
}

#[test]
fn flora_shader_validates() {
    for source in [
        include_str!(concat!(env!("OUT_DIR"), "/flora.wgsl")),
        include_str!(concat!(env!("OUT_DIR"), "/flora_plants.wgsl")),
    ] {
        let module = naga::front::wgsl::parse_str(source)
            .unwrap_or_else(|e| panic!("{}", e.emit_to_string(source)));
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::empty(),
        )
        .validate(&module)
        .unwrap_or_else(|e| panic!("{}", e.emit_to_string(source)));
    }
}

#[test]
#[ignore = "requires a GPU"]
fn flora_growth() {
    use crate::flora_reference::Reference;
    let (d, q) = device();
    let generator = Generator::new(&d);
    // These are the species covered by the independent TreeGen reference.
    for recipe in [
        crate::test_library::flora_with_cards("tg_english_oak"),
        crate::test_library::flora_with_cards("tg_english_oak_full"),
        crate::test_library::flora_with_cards("tg_douglas_fir"),
        crate::test_library::flora_with_cards("tg_salal"),
        crate::test_library::flora("tg_western_sword_fern"),
    ] {
        let spec = Specimen::of(&*recipe);
        for lower in [false, true] {
            let mut encoder = d.create_command_encoder(&Default::default());
            let mesh = encode_any(&generator, &d, &mut encoder, &spec, lower);
            q.submit([encoder.finish()]);
            let vertices = mesh.read_vertices(&d, &q).unwrap();
            let reference = recipe.flora.plan(lower).unwrap();
            let leaves = vertices.iter().filter(|v| v.part == 2).count();
            assert_eq!(
                vertices.len() - leaves,
                reference.wood.idx.len(),
                "{} lower={lower} wood",
                recipe.key
            );
            assert_eq!(
                leaves,
                reference.foliage.idx.len(),
                "{} lower={lower} foliage",
                recipe.key
            );
            assert!(vertices.iter().all(|v| {
                v.material == v.part
                    && v.position
                        .iter()
                        .chain(&v.normal)
                        .chain(&v.uv)
                        .chain(&v.colour)
                        .all(|x| x.is_finite())
            }));
            assert!(leaves > 0);
            if recipe.key == "tg_western_sword_fern" {
                let mut ordered = vertices;
                ordered.sort_by_key(|v| v.instance);
                if lower {
                    for (v, &i) in ordered.iter().zip(&reference.foliage.idx) {
                        let [u, w] = reference.foliage.uv[i as usize];
                        assert!((v.uv[0] - u).abs().max((v.uv[1] - w).abs()) < 1e-6);
                        assert!(
                            v.uv[0] < 0.5 || v.uv[1] < 0.5,
                            "card samples the pigment swatch"
                        );
                    }
                }
                compare(
                    &recipe.key,
                    &ordered,
                    &reference.foliage.pos,
                    &reference.foliage.idx,
                );
            } else {
                assert!(vertices.len() > leaves);
                if recipe.key == "tg_english_oak_full" && !lower {
                    assert_eq!(vertices.len() - leaves, 63_088 * 3);
                    assert_eq!(leaves, 153_108 * 3);
                }
            }
        }
    }
}

#[test]
#[ignore = "requires a GPU"]
fn oak_sprigs_follow_the_painted_leaves_and_fill_the_same_crown() {
    let (d, q) = device();
    let generator = Generator::new(&d);
    let recipe = crate::test_library::flora("tg_english_oak_full");
    let cards = Specimen::of(&*crate::test_library::flora_with_cards(&recipe.key));
    let oak = Specimen::of(&*recipe);
    let grow = |spec: &Specimen, lower: bool| {
        let mut encoder = d.create_command_encoder(&Default::default());
        let mesh = encode_any(&generator, &d, &mut encoder, spec, lower);
        let (tx, rx) = std::sync::mpsc::channel();
        mesh.measure(&d, &mut encoder, move |r| tx.send(r).unwrap());
        q.submit([encoder.finish()]);
        let vertices = mesh.read_vertices(&d, &q).unwrap();
        (mesh, vertices, rx.try_recv().unwrap().unwrap())
    };
    let (mesh, vertices, measured) = grow(&oak, false);
    let (_, card_vertices, card_size) = grow(&cards, false);

    // Compare the reported bounds and triangle count with the complete tree mesh.
    assert_eq!(measured.triangles as usize * 3, vertices.len());
    for i in 0..3 {
        let axis = vertices.iter().map(|v| v.position[i]);
        let low = axis.clone().fold(f32::INFINITY, f32::min);
        let high = axis.fold(f32::NEG_INFINITY, f32::max);
        assert!((measured.min[i] - low).abs() < 1e-3);
        assert!((measured.max[i] - high).abs() < 1e-3);
        // Allow each dimension to differ from the tree with leaf cards by less than 40 cm.
        assert!((measured.size()[i] - card_size.size()[i]).abs() < 0.4);
    }
    assert!(vertices.iter().all(|v| {
        let values = [v.position, v.normal, v.colour];
        values.as_flattened().iter().all(|x| x.is_finite())
            && (glam::Vec3::from(v.normal).length() - 1.).abs() < 1e-3
    }));

    // Compare the leaf count with the card count. Only the two triangles of each
    // leaf stalk touch the bottom of its painted image.
    let cards = card_vertices.iter().filter(|v| v.part == 2).count() / 12;
    let petioles = vertices.as_chunks::<3>().0.iter().filter(|t| {
        let foot = |v: &Vertex| (v.uv[1] * 2.).fract() < 0.0211;
        t[0].part == 2 && t.iter().any(foot)
    });
    let leaves = petioles.count() / 2;
    let ratio = leaves as f64 / cards as f64;
    assert!(
        (0.9..1.1).contains(&ratio),
        "{leaves} leaves, {cards} cards"
    );

    // No two leaves share a number, so a click tells them apart.
    let numbers = vertices.iter().filter(|v| v.part == 2).map(|v| v.instance);
    let numbers = numbers.collect::<std::collections::HashSet<_>>();
    assert_eq!(numbers.len(), leaves);

    // At reduced detail, the oak should still use leaf cards with transparent edges.
    let (lower, ..) = grow(&oak, true);
    assert!(lower.sprigs.is_none());
    assert_eq!(lower.materials.cutoff, 0.43);

    // Sprigs use no transparency mask. Check that most of the leaf surface falls
    // inside the painted outline.
    assert_eq!(mesh.materials.cutoff, 0.);
    let maps = crate::flora_maps::Painter::default()
        .readback(&d, &q, &recipe.flora, None, true)
        .unwrap();
    let size = maps.size as usize;
    let alpha = |uv: glam::Vec2| {
        let [x, y] = uv.to_array().map(|x| (x * size as f32) as usize);
        maps.albedo[(y * size + x) * 4 + 3]
    };
    let (mut inside, mut total) = (0., 0.);
    for t in vertices
        .as_chunks::<3>()
        .0
        .iter()
        .filter(|t| t[0].part == 2)
    {
        let [a, b, c] = t.map(|v| glam::Vec2::from(v.uv));
        let area = (b - a).perp_dot(c - a).abs();
        for [x, y] in [[0.33, 0.33], [0.1, 0.1], [0.8, 0.1], [0.1, 0.8]] {
            total += area;
            if alpha(a + (b - a) * x + (c - a) * y) > 127 {
                inside += area;
            }
        }
    }
    let share = inside / total;
    assert!(
        share > 0.95,
        "{share} of the leaves lies inside their outline"
    );

    // Compare the average area covered per leaf with the four painted leaves on the map.
    // Divide `inside` by eight because each of four samples counts twice the triangle area.
    let texels = maps.albedo.as_chunks::<4>().0;
    let painted = texels.iter().filter(|texel| texel[3] > 127).count();
    let painted = painted as f32 / (size * size) as f32 / 4.;
    let filled = inside / 8. / leaves as f32 / painted;
    assert!(filled > 0.93, "leaves fill {filled} of their outline");
}

#[test]
#[ignore = "requires a GPU"]
fn trees_of_one_recipe_share_their_sprigs() {
    let (d, q) = device();
    let generator = Generator::new(&d);
    let mut recipe = (*crate::test_library::flora("tg_english_oak_full")).clone();
    recipe.flora.recipe.detail = "sprigs".into();
    let read = |spec: &Specimen| {
        let mut encoder = d.create_command_encoder(&Default::default());
        let mesh = encode_any(&generator, &d, &mut encoder, spec, false);
        q.submit([encoder.finish()]);
        mesh.read_parts(&d, &q).unwrap().1
    };
    let bytes = |sprigs: &[PlacedSprig]| -> Vec<Vec<u8>> {
        let sprigs = sprigs.iter();
        sprigs
            .map(|s| bytemuck::cast_slice(&s.vertices).to_vec())
            .collect()
    };

    // The seed changes where the sprigs stand, but not a byte of the sprigs.
    let oak = Specimen::of(&recipe);
    let first = read(&oak.seeded(1));
    assert_eq!(first.len(), 24);
    for seed in [2, 334, 999_999] {
        let other = read(&oak.seeded(seed));
        assert!(bytes(&first) == bytes(&other), "seed {seed}");
        let places = |sprigs: &[PlacedSprig]| -> Vec<Placement> {
            sprigs.iter().flat_map(|s| s.placements.clone()).collect()
        };
        assert_ne!(places(&first), places(&other));
    }

    // Different leaf settings give different sprigs.
    recipe.flora.recipe.leaf_lobes = Some(6.);
    assert!(bytes(&first) != bytes(&read(&Specimen::of(&recipe))));

    // The same holds for every other plant.
    for key in SPRIG_PLANTS {
        let plant = Specimen::of(&full(key));
        let [first, other] = [1, 334].map(|seed| read(&plant.seeded(seed)));
        assert!(bytes(&first) == bytes(&other), "{key}");
    }
}

/// Every built-in recipe with sprigs, apart from the oak's.
const SPRIG_PLANTS: [&str; 14] = [
    "tg_apple_tree",
    "tg_quaking_aspen",
    "tg_white_ash",
    "tg_flowering_dogwood",
    "tg_bigleaf_maple",
    "tg_bigleaf_maple_medium",
    "tg_common_hazel",
    "tg_salal",
    "tg_red_huckleberry",
    "tg_pussy_willow",
    "tg_scots_pine",
    "tg_eastern_white_pine",
    "tg_douglas_fir",
    "tg_western_redcedar",
];

/// The built-in recipe `key` at full detail, which is the one that grows sprigs.
fn full(key: &str) -> procgena_flora::FloraRecipe {
    let mut recipe = (*crate::test_library::flora(key)).clone();
    assert!(recipe.flora.recipe.uses_sprigs(), "{key} has no sprigs");
    recipe.flora.game_level = procgena_flora::GameLevel::Full;
    recipe
}

#[test]
#[ignore = "requires a GPU"]
fn sprigs_of_every_plant_follow_their_painted_pictures() {
    let (d, q) = device();
    let generator = Generator::new(&d);
    let mut faults = vec![];
    for key in SPRIG_PLANTS {
        let recipe = full(key);
        let mut cards = recipe.clone();
        cards.flora = cards.flora.without_sprigs();
        let grow = |recipe: &procgena_flora::FloraRecipe| {
            let mut encoder = d.create_command_encoder(&Default::default());
            let mesh = encode_any(&generator, &d, &mut encoder, &Specimen::of(recipe), false);
            let (tx, rx) = std::sync::mpsc::channel();
            mesh.measure(&d, &mut encoder, move |r| tx.send(r).unwrap());
            q.submit([encoder.finish()]);
            d.poll(wgpu::PollType::wait_indefinitely()).unwrap();
            (mesh, rx.try_recv().unwrap().unwrap())
        };
        let (mesh, size) = grow(&recipe);
        let (card_mesh, card_size) = grow(&cards);
        let (wood, sprigs) = mesh.read_parts(&d, &q).unwrap();

        // Every model has triangles with sound corners, and together with the wood they
        // add up to the reported count.
        let count = |s: &PlacedSprig| s.vertices.len() * s.placements.len();
        let total = wood.len() + sprigs.iter().map(count).sum::<usize>();
        assert_eq!(size.triangles as usize * 3, total, "{key}");
        for v in sprigs.iter().flat_map(|s| &s.vertices) {
            let values = [v.position, v.normal, v.colour];
            assert!(values.as_flattened().iter().all(|x| x.is_finite()), "{key}");
            let length = glam::Vec3::from(v.normal).length();
            assert!((length - 1.).abs() < 1e-3, "{key}: {length}");
        }
        assert!(sprigs.iter().all(|s| !s.vertices.is_empty()), "{key}");

        // The plant is about as large as with cards.
        let height = card_size.size()[1];
        for i in 0..3 {
            let change = (size.size()[i] - card_size.size()[i]).abs() / height;
            if change > 0.08 {
                faults.push(format!("{key}: axis {i} changed by {change:.3}"));
            }
        }

        // It has flowers, stalks and fruit if the cards show them.
        let has = |vertices: &[Vertex], class: u32| {
            vertices
                .iter()
                .any(|v| v.part == 2 && v.padding[1] >> 24 == class)
        };
        let card_vertices = card_mesh.read_vertices(&d, &q).unwrap();
        for class in [9, 16] {
            let grown = sprigs
                .iter()
                .any(|s| !s.placements.is_empty() && has(&s.vertices, class));
            assert_eq!(grown, has(&card_vertices, class), "{key} class {class}");
        }

        // No transparency mask hides the parts of a leaf outside its painted outline, so
        // they must be small.
        assert_eq!(mesh.materials.cutoff, 0.);
        let maps = crate::flora_maps::Painter::default()
            .readback(&d, &q, &recipe.flora, None, true)
            .unwrap();
        let size = maps.size as usize;
        let opaque = |uv: glam::Vec2| {
            let [x, y] = uv.to_array().map(|x| (x * size as f32) as usize);
            maps.albedo[(y * size + x) * 4 + 3] > 127
        };
        let mut covered = std::collections::BTreeMap::<u32, [f32; 2]>::new();
        for t in sprigs.iter().flat_map(|s| s.vertices.as_chunks::<3>().0) {
            if t[0].part != 2 {
                continue;
            }
            let [a, b, c] = t.map(|v| glam::Vec2::from(v.uv));
            let area = (b - a).perp_dot(c - a).abs().max(1e-9);
            let class = covered.entry(t[0].padding[1] >> 24).or_default();
            for [x, y] in [[0.33, 0.33], [0.1, 0.1], [0.8, 0.1], [0.1, 0.8]] {
                class[1] += area;
                class[0] += area * f32::from(opaque(a + (b - a) * x + (c - a) * y));
            }
        }
        for (class, [inside, total]) in covered {
            let share = inside / total;
            eprintln!("{key}: class {class} has {share:.3} inside its outline");
            if share < 0.95 {
                faults.push(format!("{key}: class {class} {share:.3} inside"));
            }
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

#[test]
#[ignore = "requires a GPU"]
fn sprigs_fit_their_buffers_at_the_ends_of_their_settings() {
    /// Changes a recipe's settings.
    type Change = fn(&mut procgena_flora::Recipe);

    let (d, q) = device();
    let generator = Generator::new(&d);
    let default = crate::test_library::flora("tg_english_oak_full");
    let grow = |change: Change| {
        let mut recipe = (*default).clone();
        recipe.flora.recipe.detail = "sprigs".into();
        change(&mut recipe.flora.recipe);
        let mut encoder = d.create_command_encoder(&Default::default());
        let mesh = generator.encode_flora(&d, &mut encoder, &Specimen::of(&recipe), None, false)?;
        q.submit([encoder.finish()]);
        mesh.read_parts(&d, &q)
    };

    // No kind is left out for want of room, and every shoot has a sprig.
    let changes: [Change; 4] = [
        |r| (r.density, r.leaf_spacing, r.leaf_lobes) = (1.8, 0.55, Some(11.)),
        |r| (r.branches, r.forks, r.shoots) = (56, 10, 12),
        |r| r.leaf_lobes = Some(3.),
        |r| r.density = 0.05,
    ];
    for (i, change) in changes.into_iter().enumerate() {
        let (_, sprigs) = grow(change).unwrap();
        assert!(sprigs.iter().all(|s| !s.vertices.is_empty()), "recipe {i}");
        let places = sprigs.iter().flat_map(|s| &s.placements);
        let mut shoots: Vec<_> = places.map(|place| place.shoot).collect();
        let count = shoots.len();
        shoots.sort_unstable();
        shoots.dedup();
        assert_eq!(shoots.len(), count, "recipe {i}");
        assert!(count > 1000, "recipe {i}: {count}");
    }

    // A tree too large to export is refused.
    let huge = |r: &mut procgena_flora::Recipe| {
        (r.density, r.leaf_spacing, r.leaf_lobes) = (1.8, 0.55, Some(11.));
        (r.branches, r.forks, r.shoots) = (56, 10, 12);
    };
    assert!(grow(huge).unwrap_err().contains("too much memory"));

    // Other plants keep every model too, with settings that add most to it or least, and
    // show as many flowers and fruit as with cards.
    let changes: [(&str, Change); 17] = [
        ("tg_apple_tree", |r| {
            (r.density, r.leaf_teeth) = (1.8, Some(42.));
        }),
        ("tg_pussy_willow", |r| r.density = 1.8),
        ("tg_red_huckleberry", |r| (r.density, r.forks) = (1.8, 10)),
        ("tg_red_huckleberry", |r| r.organ = "none".into()),
        ("tg_white_ash", |r| r.leaf_pairs = Some(24.)),
        ("tg_quaking_aspen", |r| r.habit = "sapling".into()),
        ("tg_scots_pine", |r| r.habit = "old".into()),
        // A maple without a card grows leafy shoots.
        ("tg_bigleaf_maple_treegen", |r| r.density = 1.8),
        ("tg_quaking_aspen", |r| {
            (r.density, r.leaf_teeth) = (1.8, Some(40.));
        }),
        ("tg_common_hazel", |r| {
            (r.density, r.leaf_teeth) = (1.8, Some(1.));
        }),
        ("tg_salal", |r| (r.density, r.forks) = (1.8, 10)),
        ("tg_white_ash", |r| {
            (r.density, r.leaf_pairs) = (1.8, Some(12.));
        }),
        ("tg_white_ash", |r| r.leaf_pairs = Some(1.)),
        ("tg_flowering_dogwood", |r| r.density = 1.8),
        ("tg_scots_pine", |r| r.density = 1.8),
        ("tg_douglas_fir", |r| (r.density, r.branches) = (1.8, 56)),
        ("tg_western_redcedar", |r| {
            (r.density, r.branches) = (1.8, 56);
        }),
    ];
    for (key, change) in changes {
        let mut recipe = (*crate::test_library::flora(key)).clone();
        recipe.flora.recipe.detail = "sprigs".into();
        recipe.flora.game_level = procgena_flora::GameLevel::Full;
        change(&mut recipe.flora.recipe);
        let grow = |recipe: &procgena_flora::FloraRecipe| {
            let mut encoder = d.create_command_encoder(&Default::default());
            let mesh = generator
                .encode_flora(&d, &mut encoder, &Specimen::of(recipe), None, false)
                .unwrap_or_else(|error| panic!("{key}: {error}"));
            q.submit([encoder.finish()]);
            mesh.read_parts(&d, &q).unwrap()
        };
        let (_, sprigs) = grow(&recipe);
        assert!(sprigs.iter().all(|s| !s.vertices.is_empty()), "{key}");
        assert!(sprigs.iter().any(|s| !s.placements.is_empty()), "{key}");

        // Models after the 24 shoots are flowers and fruit.
        let organs: usize = sprigs.iter().skip(24).map(|s| s.placements.len()).sum();
        if organs > 0 {
            let mut cards = recipe.clone();
            cards.flora = cards.flora.without_sprigs();
            let (vertices, _) = grow(&cards);
            let bindings = vertices.iter().map(flora_rig::binding);
            let shown: std::collections::BTreeSet<_> = bindings
                .filter(|b| matches!(b.kind, 9 | 10 | 16 | 17))
                .map(|b| b.source)
                .collect();
            // Two crossed cards show each apple, berry and bell. One shows a catkin, or
            // the stalk of a bell.
            let [planes, models] = match key {
                "tg_pussy_willow" => [1, 1],
                "tg_salal" => [3, 2],
                _ => [2, 1],
            };
            assert_eq!(organs * planes, shown.len() * models, "{key}");
        }
    }
}

#[test]
#[ignore = "requires a GPU"]
fn maple_stems_and_authored_branch_cards() {
    let (d, q) = device();
    let generator = Generator::new(&d);
    for (recipe, trunks) in [
        (crate::test_library::flora_with_cards("tg_bigleaf_maple"), 5),
        (
            crate::test_library::flora_with_cards("tg_bigleaf_maple_medium"),
            1,
        ),
    ] {
        let spec = Specimen::of(&*recipe);
        for lower in [false, true] {
            let mut e = d.create_command_encoder(&Default::default());
            let mesh = encode_any(&generator, &d, &mut e, &spec, lower);
            q.submit([e.finish()]);
            assert_eq!(
                mesh.materials.surface.as_deref(),
                Some("texture/bigleaf_maple_bark")
            );
            assert_eq!(
                mesh.materials.leaf.as_deref(),
                Some("tree/leaves/maple-color-bc7.ktx2")
            );
            let joints = flora_rig::read_joints(&d, &q, mesh.indirect.as_ref().unwrap()).unwrap();
            let stems: Vec<_> = joints.iter().filter(|j| j.kind == 2).collect();
            assert_eq!(stems.len(), trunks);
            assert!(stems.iter().all(|j| j.parent == 0 && j.rest_length > 1.));
            if trunks > 1 {
                assert!(
                    stems
                        .iter()
                        .any(|j| j.origin[0].abs() > 0.04 || j.origin[2].abs() > 0.04)
                );
            }
            // A quadrant UV here cuts the old branch spray into pieces.
            let vertices = mesh.read_vertices(&d, &q).unwrap();
            let leaves: Vec<_> = vertices.iter().filter(|v| v.material == 2).collect();
            for corner in [[0., 0.], [1., 0.], [0., 1.], [1., 1.]] {
                assert!(leaves.iter().any(|v| v.uv == corner));
            }
        }
    }
}

#[test]
fn native_card_selectors_are_separate_from_procedural_surfaces() {
    use procgena_texture::TextureOptions;
    let r = asset_library();
    for id in procgena_flora::LEAF_KINDS
        .into_iter()
        .chain(procgena_deadwood::LEAF_TEXTURE_SETS)
    {
        assert!(
            TextureOptions::find(&r, id).is_err(),
            "card {id} aliases a surface"
        );
    }
    for ids in [
        procgena_deadwood::BARK_TEXTURE_SETS.as_slice(),
        procgena_deadwood::END_TEXTURE_SETS.as_slice(),
        procgena_mushroom::CAP_TEXTURE_SETS.as_slice(),
        procgena_mushroom::STEM_TEXTURE_SETS.as_slice(),
        procgena_stone::TEXTURE_SETS.as_slice(),
    ] {
        for &id in ids {
            TextureOptions::find(&r, id).unwrap();
        }
    }
}

#[test]
fn deadwood_uses_the_published_tree_card_catalogue() {
    let r = asset_library();
    let mut spec = Specimen::resolve(
        &r,
        "deadwood",
        "seedling_log",
        procgena_core::library::Layer::BuiltIn,
    )
    .unwrap();
    for kind in procgena_deadwood::LEAF_TEXTURE_SETS {
        std::sync::Arc::make_mut(&mut spec.value)["leaves"]["texture"] = kind.into();
        let mut plan = plan::Plan::default();
        deadwood::plan(&spec, &mut plan).unwrap();
        assert!(procgena_flora::LEAF_KINDS.contains(&kind));
        assert_eq!(
            plan.materials.leaf,
            Some(format!("tree/leaves/{kind}-color-bc7.ktx2"))
        );
    }
}
