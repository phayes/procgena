//! Turns specimens into LODlets models: which materials and meshes they have,
//! and which parts become voxels at a distance.
use crate::preview::maps::Maps;
use ::lodlets::{
    Lod, Material, ModelConfig, ModelLayout, ModelPlan, SharedVoxels, TagPolicy, Use, Vertex,
    VoxletSettings,
};
use glam::{Mat4, Quat, Vec2, Vec3, Vec4};
use lodlets_wgpu::{
    GeneratedMesh, GeneratedModel, GeneratedPlacement, GpuModel, ModelBaker, TriangleCount,
    TriangleMaterial,
};
use procgena_gpu::{GpuMesh, Materials, PlacedSprig, flora_rig};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use wgpu::{util::DeviceExt, *};

/// The widest a branch may be at its base, as a share of the plant's height,
/// for voxels to replace it at the same distance as leaves. Thicker ones stay
/// triangles until they are much further away.
const THIN: f32 = 0.01;

/// The most voxels in the finest grid around a specimen. LODlets allows 2^26,
/// and rounds the size of the grid up.
const MOST_VOXELS: f32 = 6e7;

/// The name of the voxels that replace a whole plant from afar.
const PLANT: &str = "Plant";

type Corner = procgena_gpu::Vertex;

// Values of `Corner::material`, as `shaders/material.wesl` reads them.
const BARK: u32 = 1;
pub const LEAF: u32 = 2;
const CUT: u32 = 3;
const GILLS: u32 = 5;

/// The textures of a specimen's materials.
#[derive(Default)]
pub struct Textures {
    views: Vec<TextureView>,
    /// Indices into `views` of the colour and normal maps of the surface, the
    /// leaves and the cut ends.
    slots: [[Option<usize>; 2]; 3],
}

impl Textures {
    /// Looks up the textures of `materials`, painting those not yet painted.
    /// Call [`Maps::check_paint`] afterwards.
    pub fn new(maps: &mut Maps, device: &Device, queue: &Queue, materials: &Materials) -> Self {
        let mut out = Self::default();
        let keys = [&materials.surface, &materials.leaf, &materials.secondary];
        for (slot, key) in out.slots.iter_mut().zip(keys) {
            let Some(key) = key else { continue };
            let colour = maps.get(device, queue, Some(key));
            for (index, view) in slot.iter_mut().zip([Some(colour), maps.normal(key)]) {
                *index = view.map(|view| {
                    out.views.push(view);
                    out.views.len() - 1
                });
            }
        }
        out
    }
}

/// When voxels replace triangles.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Voxels {
    /// At a moderate distance, for leaves and thin branches.
    Early,
    /// Only far away, for trunks and thick branches.
    Late,
    Never,
}

/// Triangles that look and behave alike.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Class {
    material: u32,
    /// The botanical class of leaves, flowers and fruit, which a sprig tints
    /// differently.
    kind: u32,
    voxels: Voxels,
}

/// One mesh of a plant and everywhere it stands on it.
struct Piece {
    class: Class,
    triangles: Vec<[Corner; 3]>,
    /// The transform of every copy, and a multiplier for its colours.
    places: Vec<(Mat4, Vec3)>,
}

/// Which branches have a thin base, by the number of the branch. `height` is
/// the plant's height in metres. Trunks and roots are never thin.
fn thin_branches(vertices: &[Corner], height: f32) -> HashSet<u32> {
    const TRUNKS: [&str; 4] = ["Origin", "Root", "Trunk", "Flare"];
    let mut branches = HashMap::<u32, Vec<&Corner>>::new();
    for v in vertices.iter().filter(|v| v.material == BARK) {
        let own = flora_rig::binding(v);
        if !TRUNKS.contains(&flora_rig::class_name(own.kind)) {
            branches.entry(own.source).or_default().push(v);
        }
    }

    let width = |vertices: &[&Corner]| {
        // The bark texture runs along the branch, so its lowest rows are the base.
        let along = vertices.iter().map(|v| v.uv[1]);
        let low = along.clone().fold(f32::MAX, f32::min);
        let high = along.fold(f32::MIN, f32::max);
        let base = vertices
            .iter()
            .filter(|v| v.uv[1] <= low + 0.05 * (high - low));
        let base: Vec<_> = base
            .map(|v| (Vec3::from(v.position), Vec3::from(v.normal)))
            .collect();
        // Normals point away from the branch's axis, so this ignores distances along it.
        let count = base.len() as f32;
        let centre = base.iter().map(|(p, _)| *p).sum::<Vec3>() / count;
        2. * base.iter().map(|(p, n)| (p - centre).dot(*n)).sum::<f32>() / count
    };
    let thin = |(branch, vertices): (u32, Vec<&Corner>)| {
        (width(&vertices) < THIN * height).then_some(branch)
    };
    branches.into_iter().filter_map(thin).collect()
}

/// Divides a specimen of the kind `family` into meshes of one [`Class`] each.
fn divide(family: &str, main: Vec<Corner>, sprigs: Vec<PlacedSprig>) -> Vec<Piece> {
    let height = main.iter().fold(0., |y: f32, v| y.max(v.position[1]));
    let thin = match family {
        "flora" => thin_branches(&main, height),
        _ => HashSet::new(),
    };
    let class = |v: &Corner, sprig: bool| {
        let own = flora_rig::binding(v);
        let leaf = v.material == LEAF;
        let branch = v.material == BARK && thin.contains(&own.source);
        Class {
            material: v.material,
            kind: if leaf { own.kind } else { 0 },
            voxels: match family {
                _ if leaf || sprig || branch => Voxels::Early,
                "plant" => Voxels::Early,
                "flora" => Voxels::Late,
                _ => Voxels::Never,
            },
        }
    };
    let split = |vertices: &[Corner], sprig: bool| {
        let mut classes = BTreeMap::<Class, Vec<[Corner; 3]>>::new();
        for triangle in vertices.as_chunks::<3>().0 {
            let own = class(&triangle[0], sprig);
            classes.entry(own).or_default().push(*triangle);
        }
        classes
    };

    let mut pieces = vec![];
    for (class, triangles) in split(&main, false) {
        pieces.push(Piece {
            class,
            triangles,
            places: vec![(Mat4::IDENTITY, Vec3::ONE)],
        });
    }
    for PlacedSprig {
        vertices,
        placements,
    } in sprigs.iter().filter(|sprig| !sprig.placements.is_empty())
    {
        let place = |p: &procgena_gpu::Placement| {
            Mat4::from_scale_rotation_translation(
                Vec3::splat(p.scale),
                Quat::from_array(p.rotation).normalize(),
                p.position.into(),
            )
        };
        for (class, triangles) in split(vertices, true) {
            let own = &triangles[0][0];
            let tint = |p: &procgena_gpu::Placement| match class.material {
                LEAF => p.tint_of(own).into(),
                _ => Vec3::splat(p.shade),
            };
            pieces.push(Piece {
                class,
                places: placements.iter().map(|p| (place(p), tint(p))).collect(),
                triangles,
            });
        }
    }
    pieces
}

/// Converts triangles, whose texture rows start at the bottom if `flip` is set.
fn vertices(triangles: &[[Corner; 3]], flip: bool) -> Vec<Vertex> {
    let convert = |v: &Corner| Vertex {
        position: v.position.into(),
        uv: match flip {
            true => Vec2::new(v.uv[0], 1. - v.uv[1]),
            false => v.uv.into(),
        },
        normal: v.normal.into(),
        tangent: Vec4::ZERO,
    };
    let mut out: Vec<Vertex> = triangles.as_flattened().iter().map(convert).collect();

    // Add up the directions in which the texture grows, over all triangles that share a
    // vertex, so that they still share it afterwards.
    let key = |v: &Vertex| {
        let ([x, y, z], [a, b, c]) = (v.position.to_array(), v.normal.to_array());
        [x, y, z, a, b, c, v.uv.x, v.uv.y].map(f32::to_bits)
    };
    let mut sums = HashMap::<[u32; 8], [Vec3; 2]>::new();
    for [a, b, c] in out.as_chunks::<3>().0 {
        let [p, q] = [b.position - a.position, c.position - a.position];
        let [s, t] = [b.uv - a.uv, c.uv - a.uv];
        let area = s.perp_dot(t);
        if area.abs() < 1e-20 {
            continue;
        }
        let across = (p * t.y - q * s.y) / area;
        let down = (q * s.x - p * t.x) / area;
        for corner in [a, b, c] {
            let sum = sums.entry(key(corner)).or_default();
            *sum = [sum[0] + across, sum[1] + down];
        }
    }
    for v in &mut out {
        let n = v.normal;
        let [across, down] = sums.get(&key(v)).copied().unwrap_or_default();
        let along = (across - n * n.dot(across))
            .try_normalize()
            .unwrap_or_else(|| {
                n.try_normalize()
                    .unwrap_or(Vec3::Y)
                    .any_orthonormal_vector()
            });
        let side = if n.cross(along).dot(down) < 0. {
            -1.
        } else {
            1.
        };
        v.tangent = along.extend(side);
    }
    out
}

/// The size in metres of a box around every copy of the pieces that turn into
/// voxels first. Zero if none ever do.
fn extent(pieces: &[Piece]) -> Vec3 {
    let first = pieces.iter().map(|piece| piece.class.voxels).min();
    let Some(first) = first.filter(|&first| first != Voxels::Never) else {
        return Vec3::ZERO;
    };

    let (mut low, mut high) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
    for piece in pieces.iter().filter(|piece| piece.class.voxels == first) {
        let corners = piece.triangles.as_flattened().iter();
        let points = corners.map(|v| Vec3::from(v.position));
        let own = points.fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(a, b), p| {
            (a.min(p), b.max(p))
        });
        let (centre, radius) = (0.5 * (own.0 + own.1), 0.5 * (own.1 - own.0).length());
        for (place, _) in &piece.places {
            // The main mesh isn't turned, so its own box is exact.
            let at = place.transform_point3(centre);
            let reach = Vec3::splat(radius * place.x_axis.length());
            let (a, b) = match *place == Mat4::IDENTITY {
                true => own,
                false => (at - reach, at + reach),
            };
            (low, high) = (low.min(a), high.max(b));
        }
    }
    (high - low).max(Vec3::ZERO)
}

/// How to bake a specimen, from the size of its crown in metres. Pass what
/// [`extent`] returns.
fn config(size: Vec3) -> ModelConfig {
    // Stones, dead wood and mushrooms stay triangles.
    let solid = ("Solid".to_owned(), TagPolicy::default());
    if size == Vec3::ZERO {
        return ModelConfig {
            tags: [solid].into(),
            ..Default::default()
        };
    }

    // Start with voxels 2.5 cm wide for a crown of 12 m, or as fine as LODlets
    // allows if the crown is also that wide. Double their size up to about a
    // quarter of the crown.
    let longest = size.max_element();
    let volume = size.max(Vec3::splat(0.01 * longest)).element_product();
    let finest = (longest / 480.).max((volume / MOST_VOXELS).cbrt());
    let sizes = std::iter::successors(Some(finest), |edge| Some(2. * edge));
    let edges = sizes.take_while(|edge| *edge < longest / 3.5).collect();

    // Leaves and twigs become voxels first. Further away, one set of voxels
    // replaces the whole plant. Opaque voxels draw much faster than see-through
    // ones. In return, bare twigs look like separate dots from afar.
    let plant = SharedVoxels {
        solid: true,
        // Bark looks pale and speckled as voxels until it's only a few pixels
        // wide, so wait until these are one pixel wide.
        ..SharedVoxels::new(4. * finest)
    };
    let policy = |own, grow| TagPolicy {
        lod: Some(Lod {
            own,
            shared: Some(PLANT.to_owned()),
        }),
        // How many pixels wide the smallest voxels are when they take over.
        // Small triangles take far longer to draw than voxels two pixels wide.
        switch: Some(2.),
        solid: Some(true),
        keep_area: Some(0.8),
        grow,
        // Let the far side of a large crown turn into voxels before the near
        // side. A divided crown also gets one set of voxels for all its parts,
        // so its voxels take about twice the space. Smaller parts save a few
        // more triangles but take longer to list.
        split: Some(1024),
        ..Default::default()
    };
    ModelConfig {
        voxlets: VoxletSettings {
            edges,
            // A quarter of the usual rays, for faster bakes.
            samples_per_axis: 4,
            ..Default::default()
        },
        shared: [(PLANT.to_owned(), plant)].into(),
        tags: [
            // Separate leaves and needles can only get fewer, not simpler, so
            // enlarge those that remain.
            ("Leaves", policy(Use::Both, Some(0.9))),
            ("Twigs", policy(Use::Both, None)),
            ("Trunks", policy(Use::Meshlets, None)),
        ]
        .map(|(tag, policy)| (tag.to_owned(), policy))
        .into_iter()
        .chain([solid])
        .collect(),
        ..Default::default()
    }
}

/// The roughness of a specimen's leaves, or of everything else, from 0 for a
/// mirror to 1 for matte.
pub fn roughness(own: &Materials, leaves: bool) -> f32 {
    let leaf = own.leaf_roughness.filter(|_| leaves);
    leaf.or(own.roughness).unwrap_or(0.7)
}

/// Bakes a specimen of the kind `family`.
///
/// Submit the commands that grow `mesh` first. This waits for the GPU many
/// times, so call it on a background thread.
///
/// # Errors
///
/// Fails when the mesh is empty, or the GPU can't bake it.
pub fn bake(
    baker: &ModelBaker,
    (device, queue): (&Device, &Queue),
    (family, mesh): (&str, &GpuMesh),
    textures: &Textures,
) -> Result<GpuModel, String> {
    let maps = &mesh.materials;
    let (main, sprigs) = mesh.read_parts(device, queue)?;
    let pieces = divide(family, main, sprigs);
    let config = config(extent(&pieces));

    // Every class of triangles has a material of its own.
    let classes: BTreeSet<Class> = pieces.iter().map(|piece| piece.class).collect();
    let materials = classes.iter().map(|class| {
        let slot = match class.material {
            BARK => Some(0),
            LEAF => Some(1),
            CUT => Some(2),
            _ => None,
        };
        let [color_texture, normal_texture] = slot.map_or([None; 2], |i| textures.slots[i]);
        let tag = match class.voxels {
            _ if class.material == LEAF => "Leaves",
            Voxels::Early => "Twigs",
            Voxels::Late => "Trunks",
            Voxels::Never => "Solid",
        };
        Material {
            name: Some(class.material.to_string()),
            tag: Some(tag.into()),
            keep_uvs: class.material == GILLS,
            color_texture,
            normal_texture,
            roughness: roughness(maps, class.material == LEAF),
            metallic: maps.metallic,
            cutoff: (class.material == LEAF && maps.cutoff > 0.).then_some(maps.cutoff),
            double_sided: family != "stone",
            ..Default::default()
        }
    });
    let materials = materials.collect();
    let number = |class: &Class| classes.iter().position(|own| own == class).unwrap();

    // Upload the meshes and place them.
    let (mut meshes, mut placements) = (vec![], vec![]);
    for piece in &pieces {
        let own = vertices(&piece.triangles, maps.projection[0] >= 0.);
        let corners = piece.triangles.as_flattened().iter();
        let colours: Vec<[f32; 3]> = corners.map(|v| v.colour.map(|c| c.max(0.))).collect();
        let upload = |contents: &[u8]| {
            let buffer = device.create_buffer_init(&util::BufferInitDescriptor {
                label: Some("Specimen to bake"),
                contents,
                usage: BufferUsages::STORAGE,
            });
            buffer.into()
        };
        let places = piece.places.iter();
        placements.extend(places.map(|&(transform, tint)| GeneratedPlacement {
            mesh: meshes.len(),
            transform,
            color: (tint != Vec3::ONE).then_some(tint.max(Vec3::ZERO)),
            name: None,
            tag: None,
        }));
        meshes.push(GeneratedMesh {
            name: None,
            vertices: upload(bytemuck::cast_slice(&own)),
            colors: Some(upload(bytemuck::cast_slice(&colours))),
            vertex_count: own.len() as u32,
            indices: None,
            triangles: TriangleCount::Known(piece.triangles.len() as u32),
            material: TriangleMaterial::One(number(&piece.class)),
        });
    }

    let bake = || {
        let source = baker.importer().start(GeneratedModel {
            materials,
            textures: textures.views.clone(),
            meshes,
            placements,
        })?;
        let source = source.finish()?;
        let plan = ModelPlan::new(&source.scene, &config)?;
        baker.bake(&source, &plan, &config)
    };
    bake().map_err(|error| format!("{error:#}"))
}

/// The number of the material in `shaders/material.wesl` that each mesh of a
/// model from [`bake`] uses. `materials` lists the material of each mesh.
pub fn kinds(layout: &ModelLayout, materials: &[usize]) -> Vec<u32> {
    let kind = |&material: &usize| {
        let name = layout.scene.materials[material].name.as_deref();
        name.and_then(|name| name.parse().ok()).unwrap_or(0)
    };
    materials.iter().map(kind).collect()
}

/// Identifies the baker and its settings. It doesn't cover how this module
/// divides plants, chooses voxel sizes, or bakes specimens that stay triangles:
/// raise `REVISION` in `bakes.rs` when any of that changes.
pub fn fingerprint() -> [u8; 16] {
    let own = config(Vec3::ONE).fingerprint(&[]);
    own.expect("the settings are plain numbers and names")
}
