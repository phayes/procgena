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

fn grow(g: &Generator, d: &wgpu::Device, q: &wgpu::Queue, s: &Specimen) -> Vec<Vertex> {
    let mut encoder = d.create_command_encoder(&Default::default());
    let mesh = g.encode(d, &mut encoder, s).unwrap();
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
    // Exercise controls beyond catalogue defaults, in particular the
    // ordering of retained leaves and the handling of continuation caps.
    let mut edited = procgena_tree::TreePreset::oak_small().clone();
    edited.key = "edited_oak".into();
    edited.tree.branch.stems = 2;
    edited.tree.game_level.section_stride = 2;
    edited.tree.game_level.segment_factor = 0.7;
    edited.tree.game_level.leaf_stride = 3;
    edited.tree.game_level.leaf_scale = 1.3;
    edited.tree.game_level.closed = true;
    let mut cases = procgena_tree::TreePreset::all().collect::<Vec<_>>();
    cases.push(&edited);
    for p in cases {
        let t = procgena_tree::Tree::from_preset(p).unwrap();
        eprintln!("{} {}", p.key, t.triangle_count());
        let mut verts = grow(&g, &d, &q, &Specimen::of(p));
        verts.retain(|v| v.part != 8);
        let m = t.mesh();
        let mut left = verts.as_slice();
        for b in [&m.branches, &m.leaves, &m.fruit, &m.flowers] {
            let (v, rest) = left.split_at(b.indices.len());
            compare(&p.key, v, &b.positions, &b.indices);
            for (a, &idx) in v.iter().zip(&b.indices) {
                if a.part > 5 {
                    continue;
                }
                let i = idx as usize;
                let [u, mut tex_v] = b.uvs[i];
                if a.part < 5 {
                    tex_v /= p.tree.bark.texture_scale.y;
                }
                assert!(
                    (u - a.uv[0]).abs().max((tex_v - a.uv[1]).abs()) < 0.00002,
                    "{} uv at {i} {:?} vs {u},{tex_v}",
                    p.key,
                    a.uv
                );
                if a.part == 5 || !p.tree.bark.flat_shading {
                    let n = glam::Vec3::from(b.normals[i]);
                    // At a crossed leaf's base, the outward offset can
                    // nearly cancel the reference normal before normalization.
                    // Bound error in the unnormalised vector in metres,
                    // using the reference leaf frame and reference corner.
                    let length = if a.part == 5 && p.tree.leaves.rounded_normals {
                        let leaf = t.skeleton().leaves[a.instance as usize];
                        (leaf.orientation * glam::Vec3::Z * 0.1 + glam::Vec3::from(b.positions[i])
                            - leaf.origin)
                            .length()
                    } else {
                        1.
                    };
                    assert!((glam::Vec3::from(a.normal).length() - 1.).abs() < 0.0001);
                    assert!(
                        n.distance(a.normal.into()) * length < 0.00002,
                        "{} part {} normal at {i} {:?} vs {n:?}",
                        p.key,
                        a.part,
                        a.normal
                    );
                }
            }
            left = rest;
        }
        assert!(left.is_empty());
    }
    for s in procgena_fruit::FruitPreset::all()
        .map(Specimen::of)
        .chain(procgena_fruit::FlowerPreset::all().map(Specimen::of))
    {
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
    for p in procgena_mushroom::MushroomPreset::all() {
        let model = procgena_mushroom::Mushroom::from_preset(p)
            .unwrap()
            .mesh()
            .surfaces;
        compare(
            &p.key,
            &grow(&g, &d, &q, &Specimen::of(p)),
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
    for p in procgena_deadwood::DeadwoodPreset::all() {
        let model = procgena_deadwood::Piece::from_preset(p).unwrap().mesh();
        let vertices = grow(&g, &d, &q, &Specimen::of(p));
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
fn stones() {
    let (d, q) = device();
    let g = Generator::new(&d);
    for p in procgena_stone::StonePreset::all() {
        let vertices = grow(&g, &d, &q, &Specimen::of(p));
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
    for p in procgena_plant::PlantPreset::all() {
        let vertices = grow(&g, &d, &q, &Specimen::of(p));
        let [n, m] = p.plant.levels.map(|l| l.count);
        let triangles = 15 + n * (if m == 0 { 7 } else { 3 } + 5 * m);
        assert_eq!(
            vertices.len() as u32,
            triangles * 3 * p.plant.stems_per_plant
        );
        assert!(vertices.iter().any(|v| v.position[1] > 0.0));
    }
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
