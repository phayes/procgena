//! Export the generated triangles in metres with their linear vertex colours.
use super::maps::PlantSurface;
use procgena_core::library::Library;
use procgena_gpu::{Materials, Vertex, flora_rig, produce_map_options, vine_map_options};
use procgena_texture::TextureOptions;
use serde_json::json;
use std::{
    io::{self, Write},
    path::Path,
};

/// The name of the material (in GLB) or group (in OBJ) that shows the wood
/// where a plant's stems are cut.
const CUT_END: &str = "cut_end";

/// Whether triangles of `material` are the cut ends of a plant.
fn is_cut_end(maps: &Materials, material: u32) -> bool {
    let cut = |path: &String| path.starts_with("flora/cut/");
    material == 3 && maps.secondary.as_ref().is_some_and(cut)
}

/// Writes `vertices` to `path` as OBJ or GLB, by its extension. A GLB
/// embeds the maps that `maps` names; their textures are looked up in
/// `library`.
pub fn write(
    path: &Path,
    vertices: &[Vertex],
    maps: &Materials,
    library: &Library,
    gpu: Option<(&wgpu::Device, &wgpu::Queue)>,
    draw: Option<&wgpu::Buffer>,
) -> io::Result<()> {
    crate::files::write_with(path, |out| {
        if path
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("obj"))
        {
            for v in vertices {
                let [x, y, z] = v.position;
                let [r, g, b] = v.colour;
                writeln!(out, "v {x} {y} {z} {r} {g} {b}")?;
                let [u, v_coord] = v.uv;
                writeln!(out, "vt {u} {v_coord}")?;
                let [x, y, z] = v.normal;
                writeln!(out, "vn {x} {y} {z}")?;
            }
            let mut last = None;
            for (i, tri) in vertices.as_chunks::<3>().0.iter().enumerate() {
                let group = if is_cut_end(maps, tri[0].material) {
                    CUT_END.into()
                } else {
                    format!("part_{}", tri[0].part)
                };
                if last.as_ref() != Some(&group) {
                    writeln!(out, "g {group}")?;
                    last = Some(group);
                }
                let [a, b, c] = [i * 3 + 1, i * 3 + 2, i * 3 + 3];
                writeln!(out, "f {a}/{a}/{a} {b}/{b}/{b} {c}/{c}/{c}")?;
            }
        } else {
            glb(out, vertices, maps, library, gpu, draw)?;
        }
        Ok(())
    })
}

// One primitive per part and material. Keep the textures in the GLB so
// moving the file preserves leaf cutouts. The OBJ path uses UVs and RGB.
fn glb(
    out: &mut impl Write,
    vertices: &[Vertex],
    maps: &Materials,
    library: &Library,
    gpu: Option<(&wgpu::Device, &wgpu::Queue)>,
    draw: Option<&wgpu::Buffer>,
) -> io::Result<()> {
    let mut joints = vec![];
    // Both materials may be authored overrides. The tangent-space flag
    // also identifies the rig when neither map has a generated flora key.
    // Vines have the flag and the notice of flora, but no rig. Fruit and
    // vegetables have the flag alone.
    let piece = maps.leaf.as_deref().and_then(produce_map_options);
    let flora = maps.projection[0] < 0. && piece.is_none();
    if flora && let (Some((d, q)), Some(draw)) = (gpu, draw) {
        joints = flora_rig::read_joints(d, q, draw).map_err(io::Error::other)?;
    }
    // The skin palette omits empty growth slots. Keep source IDs in the
    // custom attribute so packing never changes part addresses.
    let mut palette = vec![0u16; joints.len()];
    let mut active = vec![];
    for (id, j) in joints.iter().enumerate() {
        if id == 0 || j.kind != 0 {
            palette[id] = active.len() as u16;
            active.push(id);
        }
    }
    let stride = if active.is_empty() { 44 } else { 76 };
    let mut groups = std::collections::BTreeMap::new();
    for triangle in vertices.as_chunks::<3>().0 {
        let v = &triangle[0];
        groups
            .entry((v.part, v.material))
            .or_insert_with(Vec::new)
            .extend_from_slice(triangle);
    }
    let mut data = Vec::new();
    let mut primitives = vec![];
    let mut views = vec![];
    let mut accessors = vec![];
    let mut materials = vec![];
    let mut images = vec![];
    let mut textures = vec![];
    let mut slots = std::collections::BTreeMap::new();
    let painter = procgena_gpu::flora_maps::Painter::default();
    for ((part, mat), verts) in groups {
        let mut low = [f32::MAX; 3];
        let mut high = [f32::MIN; 3];
        let n = verts.len();
        let offset = data.len();
        for v in verts {
            for i in 0..3 {
                low[i] = low[i].min(v.position[i]);
                high[i] = high[i].max(v.position[i]);
            }
            for f in v
                .position
                .into_iter()
                .chain(v.normal)
                .chain(v.colour.map(|c| c.clamp(0., 1.)))
                .chain(if maps.projection[0] < 0. {
                    v.uv
                } else {
                    [v.uv[0], 1. - v.uv[1]]
                })
            {
                data.extend(f.to_le_bytes());
            }
            if !active.is_empty() {
                let b = flora_rig::binding(&v);
                let id = usize::from(b.joint);
                let j = joints
                    .get(id)
                    .filter(|j| id == 0 || j.kind != 0)
                    .ok_or_else(|| io::Error::other("Missing flora joint"))?;
                for x in [palette[id], palette[j.parent as usize], 0, 0] {
                    data.extend(x.to_le_bytes());
                }
                for x in [b.weight, 1. - b.weight, 0., 0.] {
                    data.extend(x.to_le_bytes());
                }
                for x in [
                    b.kind as u16,
                    b.joint,
                    b.source as u16,
                    (b.source >> 16) as u16,
                ] {
                    data.extend(x.to_le_bytes());
                }
            }
        }
        let view = views.len();
        views.push(json!({"buffer":0,"byteOffset":offset,"byteLength":n*stride,"byteStride":stride,"target":34962}));
        let idx = accessors.len();
        for byte in [0, 12, 24, 36] {
            accessors.push(json!({"bufferView":view,"byteOffset":byte,"componentType":5126,"count":n,"type":if byte==36{"VEC2"}else{"VEC3"}}));
        }
        accessors[idx]["min"] = json!(low);
        accessors[idx]["max"] = json!(high);
        let index = if let Some(index) = slots.get(&mat) {
            *index
        } else {
            let mut m = json!({"doubleSided":true,"pbrMetallicRoughness":{"metallicFactor":maps.metallic,"roughnessFactor":maps.roughness.unwrap_or(0.7)}});
            if is_cut_end(maps, mat) {
                m["name"] = json!(CUT_END);
            }
            let path = match mat {
                1 | 6 | 8 => &maps.surface,
                2 => &maps.leaf,
                3 | 7 => &maps.secondary,
                _ => &None,
            };
            if let Some(path) = path {
                let mut embed = |pixels: image::RgbaImage| -> io::Result<usize> {
                    let offset = data.len();
                    let mut cursor = io::Cursor::new(&mut data);
                    cursor.set_position(offset as u64);
                    pixels
                        .write_to(&mut cursor, image::ImageFormat::Png)
                        .map_err(io::Error::other)?;
                    let texture = images.len();
                    images.push(json!({"mimeType":"image/png","bufferView":views.len()}));
                    views.push(
                        json!({"buffer":0,"byteOffset":offset,"byteLength":data.len()-offset}),
                    );
                    data.resize(data.len().next_multiple_of(4), 0);
                    textures.push(json!({"source":texture}));
                    Ok(texture)
                };
                let texture = if super::maps::is_card(path) {
                    embed(super::maps::decode(library, path).map_err(io::Error::other)?)?
                } else {
                    let (d, q) = gpu
                        .ok_or_else(|| io::Error::other("Texture export needs a compute device"))?;
                    let generated = if let Some(piece) = &piece {
                        procgena_gpu::ProducePainter::default().readback(d, q, piece)
                    } else if let Some(vine) = vine_map_options(path) {
                        procgena_gpu::VinePainter::default().readback(d, q, &vine)
                    } else if !path.starts_with("flora/") {
                        let options = TextureOptions::find(
                            library,
                            path.strip_prefix("texture/").unwrap_or(path),
                        )
                        .map_err(io::Error::other)?;
                        painter.readback_texture(d, q, &options)
                    } else {
                        let (options, surface) =
                            super::maps::generated(path).map_err(io::Error::other)?;
                        if surface == PlantSurface::CutWood {
                            painter
                                .readback_cut_ends(d, q, &options)
                                .and_then(|maps| maps.ok_or("The plant is not cut".into()))
                        } else {
                            // The leaf map has all that a swatch has, in the same place.
                            let leaf = surface != PlantSurface::Bark;
                            let bark = super::maps::generated_bark(library, &options, leaf)
                                .map_err(io::Error::other)?;
                            painter.readback(d, q, &options, bark.as_ref(), leaf)
                        }
                    }
                    .map_err(io::Error::other)?;
                    let image = |bytes| {
                        image::RgbaImage::from_raw(generated.size, generated.size, bytes)
                            .ok_or_else(|| io::Error::other("Invalid generated map dimensions"))
                    };
                    let mut normal = image(generated.normal)?;
                    // The painted green channel points down the picture, and glTF's up.
                    for texel in normal.pixels_mut() {
                        texel[1] = 255 - texel[1];
                    }
                    let normal = embed(normal)?;
                    let orm = embed(image(generated.orm)?)?;
                    m["normalTexture"] = json!({"index":normal});
                    m["occlusionTexture"] = json!({"index":orm});
                    m["pbrMetallicRoughness"]["metallicRoughnessTexture"] = json!({"index":orm});
                    m["pbrMetallicRoughness"]["roughnessFactor"] = json!(1.0);
                    embed(image(generated.albedo)?)?
                };
                m["pbrMetallicRoughness"]["baseColorTexture"] = json!({"index":texture});
                if mat == 2 && maps.cutoff > 0. {
                    m["alphaMode"] = json!("MASK");
                    m["alphaCutoff"] = json!(maps.cutoff);
                }
            }
            slots.insert(mat, materials.len());
            materials.push(m);
            materials.len() - 1
        };
        primitives.push(json!({"attributes":{"POSITION":idx,"NORMAL":idx+1,"COLOR_0":idx+2,"TEXCOORD_0":idx+3},"material":index,"extras":{"procgenaPart":part}}));
        if !active.is_empty() {
            for (name, byte, component) in [
                ("JOINTS_0", 44, 5123),
                ("WEIGHTS_0", 52, 5126),
                ("_PROCGENA_PART", 68, 5123),
            ] {
                primitives.last_mut().unwrap()["attributes"][name] = json!(accessors.len());
                accessors.push(json!({"bufferView":view,"byteOffset":byte,"componentType":component,"count":n,"type":"VEC4"}));
            }
        }
    }
    let mut nodes = vec![json!({"mesh":0})];
    let mut roots = vec![0];
    let mut skins = vec![];
    if !active.is_empty() {
        let offset = data.len();
        roots.push(1);
        nodes[0]["skin"] = json!(0);
        let mut children = vec![vec![]; active.len()];
        for &id in &active {
            let j = &joints[id];
            if id != 0 {
                children[palette[j.parent as usize] as usize].push(nodes.len());
            }
            nodes.push(json!({"name":format!("{} {id}",flora_rig::class_name(j.kind)),"translation":j.local,"extras":{"source":id,"tangent":j.tangent,"length":j.rest_length,"along":j.along_parent}}));
            let [x, y, z] = j.inverse_translation;
            for f in [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., x, y, z, 1.] {
                data.extend(f.to_le_bytes());
            }
        }
        for (node, list) in nodes[1..].iter_mut().zip(children) {
            if !list.is_empty() {
                node["children"] = json!(list);
            }
        }
        skins.push(json!({"joints":(1..nodes.len()).collect::<Vec<_>>(),"skeleton":1,"inverseBindMatrices":accessors.len()}));
        accessors.push(json!({"bufferView":views.len(),"componentType":5126,"count":active.len(),"type":"MAT4"}));
        views.push(json!({"buffer":0,"byteOffset":offset,"byteLength":data.len()-offset}));
    }
    let len = data.len();
    let mut doc = json!({
        "asset":{"version":"2.0","generator":"Procgena"},
        "scene":0,"scenes":[{"nodes":roots}],"nodes":nodes,
        "meshes":[{"primitives":primitives}],"materials":materials,
        "buffers":[{"byteLength":len}],"bufferViews":views,"accessors":accessors
    });
    if flora {
        doc["asset"]["copyright"] = json!(procgena_flora::NOTICE);
    } else if piece.is_some() {
        doc["asset"]["copyright"] = json!(procgena_gpu::PRODUCE_NOTICE);
    }
    if !skins.is_empty() {
        doc["skins"] = json!(skins);
    }
    if !images.is_empty() {
        doc["images"] = json!(images);
        doc["textures"] = json!(textures);
    }
    let mut text = serde_json::to_vec(&doc)?;
    text.resize(text.len().next_multiple_of(4), b' ');
    out.write_all(b"glTF")?;
    for word in [2, (28 + text.len() + len) as u32, text.len() as u32] {
        out.write_all(&word.to_le_bytes())?;
    }
    out.write_all(b"JSON")?;
    out.write_all(&text)?;
    out.write_all(&(len as u32).to_le_bytes())?;
    out.write_all(b"BIN\0")?;
    out.write_all(&data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_material_leaves_an_existing_export_intact() {
        let path =
            std::env::temp_dir().join(format!("procgena-previous-{}.glb", std::process::id()));
        std::fs::write(&path, b"previous export").unwrap();
        let tri = [Vertex {
            material: 2,
            ..Default::default()
        }; 3];
        let maps = Materials {
            leaf: Some("texture/missing".into()),
            ..Default::default()
        };
        assert!(
            write(
                &path,
                &tri,
                &maps,
                &crate::recipes::builtin_library(),
                None,
                None
            )
            .is_err()
        );
        assert_eq!(std::fs::read(&path).unwrap(), b"previous export");
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn exported_triangle_keeps_geometry_and_colours() {
        let tri = [[-2., 0., 0.], [1., 0., 0.], [0., 3., 0.]].map(|position| Vertex {
            position,
            normal: [0., 0., 1.],
            colour: [0.1, 0.5, 1.27],
            part: 3,
            instance: 1,
            ..Default::default()
        });
        let mut bytes = Vec::new();
        glb(
            &mut bytes,
            &tri,
            &Materials::default(),
            &crate::recipes::builtin_library(),
            None,
            None,
        )
        .unwrap();
        let file = gltf::Gltf::from_slice(&bytes).unwrap();
        let primitive = file.meshes().next().unwrap().primitives().next().unwrap();
        let bounds = primitive.bounding_box();
        assert_eq!(bounds.min, [-2., 0., 0.]);
        assert_eq!(bounds.max, [1., 3., 0.]);
        let reader = primitive.reader(|_| file.blob.as_deref());
        assert_eq!(reader.read_positions().unwrap().nth(2), Some([0., 3., 0.]));
        assert_eq!(reader.read_normals().unwrap().next(), Some([0., 0., 1.]));
        assert_eq!(
            reader.read_colors(0).unwrap().into_rgb_f32().nth(1),
            Some([0.1, 0.5, 1.])
        );

        let path = std::env::temp_dir().join(format!("procgena-export-{}.obj", std::process::id()));
        write(
            &path,
            &tri,
            &Materials::default(),
            &crate::recipes::builtin_library(),
            None,
            None,
        )
        .unwrap();
        let file = std::fs::read_to_string(&path).unwrap();
        assert!(file.contains("v -2 0 0 "));
        assert!(file.ends_with("g part_3\nf 1/1/1 2/2/2 3/3/3\n"));
        std::fs::remove_file(path).unwrap();
    }
}
