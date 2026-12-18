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
            .map(|name| procgena_texture::TextureOptions::find(&registry(), name).unwrap());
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
    let library = registry();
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
    let (dim, count) = rx.try_recv().unwrap().unwrap();
    assert_eq!(count as usize * 3, verts.len());
    for (i, l) in dim.into_iter().enumerate() {
        let axis = verts.iter().map(|v| v.position[i]);
        assert_eq!(
            l,
            axis.clone().fold(f32::NEG_INFINITY, f32::max) - axis.fold(f32::INFINITY, f32::min)
        );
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
    let r = registry();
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
    let r = registry();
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
    let r = registry();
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
    let mut recipe = (*registry()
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
    let r = registry();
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
    for p in procgena_plant::PlantRecipe::all() {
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
    let mut custom = procgena_plant::PlantRecipe::MATURE_BRACKEN;
    custom.plant.crowns_per_clump = 1;
    custom.plant.levels[0].count = 9;
    let odd = grow(&g, &d, &q, &Specimen::of(&custom));
    assert_eq!(odd.len(), 1935 * 3, "opposite branches must stay paired");
    custom.plant.accent = procgena_plant::PlantRecipe::MEADOW_GRASS.plant.accent;
    custom.plant.accent.share = 1.;
    custom.plant.accent.height = glam::Vec2::splat(0.25);
    custom.plant.accent.width = 0.02;
    let accent = grow(&g, &d, &q, &Specimen::of(&custom));
    assert_eq!(accent.len(), 3 * 15 * 3);
    assert!(accent.iter().all(|v| v.part == 1 && v.position[1] <= 0.25));
}
#[test]
fn the_inspector_knows_the_native_catalogues() {
    let r = registry();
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
    use procgena_flora::FloraRecipe;
    let (d, q) = device();
    let generator = Generator::new(&d);
    // These are the species covered by the independent TreeGen reference.
    for recipe in [
        FloraRecipe::tg_english_oak(),
        FloraRecipe::tg_english_oak_full(),
        FloraRecipe::tg_douglas_fir(),
        FloraRecipe::tg_salal(),
        FloraRecipe::tg_western_sword_fern(),
    ] {
        let spec = Specimen::of(recipe);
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
fn maple_stems_and_authored_branch_cards() {
    use procgena_flora::FloraRecipe;
    let (d, q) = device();
    let generator = Generator::new(&d);
    for (recipe, trunks) in [
        (FloraRecipe::tg_bigleaf_maple(), 5),
        (FloraRecipe::tg_bigleaf_maple_medium(), 1),
    ] {
        let spec = Specimen::of(recipe);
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
    for id in procgena_flora::LEAF_KINDS
        .into_iter()
        .chain(procgena_deadwood::LEAF_TEXTURE_SETS)
    {
        assert!(
            TextureOptions::from_reference(id).is_err(),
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
            TextureOptions::from_reference(id).unwrap();
        }
    }
}

#[test]
fn deadwood_uses_the_published_tree_card_catalogue() {
    let r = registry();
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

/// How the built-in recipes of one kind read back through a library.
struct ReadBack {
    kind: &'static str,
    /// How many recipes were compared.
    compared: usize,
    /// How many of them refer to no other recipe.
    without_references: usize,
    /// Each recipe that differs, and how.
    problems: Vec<String>,
}

/// Compares each built-in recipe of `P` read through `library` with its
/// code recipe. They must be equal, except that every bare reference in the
/// code recipe's settings is written as `builtin:key` in the one read.
fn read_back<P: procgena_core::recipe::Recipe + PartialEq + std::fmt::Debug>(
    library: &procgena_core::library::Library,
) -> ReadBack {
    use procgena_core::library::{BUILTIN, Reference, ReferenceSlot, setting_mut};
    use procgena_core::recipe::{RecipeMeta, from_value, to_value};
    use serde_json::Value;

    let slots = P::references().slots;
    let mut result = ReadBack {
        kind: P::KIND,
        compared: 0,
        without_references: 0,
        problems: Vec::new(),
    };
    for recipe in P::all() {
        result.compared += 1;
        let key = recipe.key();
        let read = match library.resolve::<P>(&format!("{BUILTIN}:{key}")) {
            Ok(read) => read,
            Err(error) => {
                result.problems.push(format!("{}/{key}: {error}", P::KIND));
                continue;
            }
        };

        // Each reference the code recipe writes, with the namespace a
        // built-in reference must have.
        let mut expected = to_value(recipe.options());
        let qualified: Vec<ReferenceSlot> = slots(&expected)
            .into_iter()
            .map(|slot| {
                let bare = Reference::parse(&slot.reference).is_ok_and(|r| r.namespace.is_none());
                let reference = if bare {
                    Reference::qualified(BUILTIN, &slot.reference)
                } else {
                    slot.reference.clone()
                };
                ReferenceSlot { reference, ..slot }
            })
            .collect();
        if qualified.is_empty() {
            result.without_references += 1;
        }
        let read_tree = to_value(read.options());
        if slots(&read_tree) != qualified {
            let found = slots(&read_tree);
            result.problems.push(format!(
                "{}/{key}: references {found:?} != {qualified:?}",
                P::KIND
            ));
            continue;
        }

        // Everything else is the same, in the tree and in the typed recipe.
        for slot in &qualified {
            let reference = Value::String(slot.reference.clone());
            match setting_mut(&mut expected, &slot.path) {
                Some(Value::Object(map)) => {
                    map.insert("base".to_owned(), reference);
                }
                Some(text) => *text = reference,
                None => unreachable!("a slot names a setting in its own tree"),
            }
        }
        if read_tree != expected {
            result.problems.push(format!(
                "{}/{key}: settings {read_tree} != {expected}",
                P::KIND
            ));
            continue;
        }
        let options = match from_value(expected, P::KIND) {
            Ok(options) => options,
            Err(error) => {
                result.problems.push(format!("{}/{key}: {error}", P::KIND));
                continue;
            }
        };
        let meta = RecipeMeta {
            key: key.to_owned(),
            name: recipe.name().to_owned(),
            description: recipe.description().to_owned(),
            group: recipe.group().to_owned(),
            ..RecipeMeta::default()
        };
        let rebuilt = P::from_parts(meta, options, Some(recipe));
        if rebuilt != *read {
            result
                .problems
                .push(format!("{}/{key}: {read:?} != {rebuilt:?}", P::KIND));
        }
    }
    result
}

#[test]
fn every_built_in_reads_back_through_its_settings() {
    use procgena_deadwood::DeadwoodRecipe;
    use procgena_flora::FloraRecipe;
    use procgena_mushroom::MushroomRecipe;
    use procgena_plant::PlantRecipe;
    use procgena_stone::StoneRecipe;
    use procgena_texture::TextureRecipe;

    // Fruit and flower recipes are files only, with no code recipes to
    // compare.
    let files_only = ["flower", "fruit"];
    let r = registry();
    let results = [
        read_back::<FloraRecipe>(&r),
        read_back::<MushroomRecipe>(&r),
        read_back::<PlantRecipe>(&r),
        read_back::<DeadwoodRecipe>(&r),
        read_back::<TextureRecipe>(&r),
        read_back::<StoneRecipe>(&r),
    ];
    let kinds: Vec<&str> = results.iter().map(|result| result.kind).collect();
    let in_code: Vec<&str> = r
        .kinds()
        .filter(|kind| !files_only.contains(kind))
        .collect();
    assert_eq!(in_code, kinds);
    let problems: Vec<&String> = results.iter().flat_map(|r| &r.problems).collect();
    assert!(problems.is_empty(), "{problems:#?}");
    let counts: Vec<(&str, usize, usize)> = results
        .iter()
        .map(|r| (r.kind, r.compared, r.without_references))
        .collect();
    assert_eq!(
        counts,
        [
            ("flora", 1463, 1463),
            ("mushroom", 11, 11),
            ("plant", 27, 27),
            ("deadwood", 16, 16),
            ("texture", 73, 73),
            ("stone", 11, 11),
        ]
    );
}
