//! Turns specimens into LODlets models: which materials and meshes they have,
//! and which parts become voxels at a distance.
use crate::preview::maps::Maps;
use ::lodlets::{
    Image, Lod, Material, Mesh, ModelConfig, ModelFile, ModelLayout, ModelPlan, PartPolicy,
    Placement, SharedVoxels, SourceModel, Surface, Use, Vertex, VoxletSettings, cpu::CpuBaker,
    lighting::LightCopy,
};
use glam::{Mat4, Quat, Vec2, Vec3, Vec4};
use lodlets_wgpu::readback::{Readback, wait_for};
use procgena_gpu::{GpuMesh, Materials, PlacedSprig, flora_rig};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use wgpu::*;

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

    /// Fetch just the base levels of the painted maps, in one submission.
    /// The CPU baker filters colours, cutouts and normals for the smaller levels.
    fn read(&self, device: &Device, queue: &Queue) -> Result<Vec<Image>, String> {
        if self.views.is_empty() {
            return Ok(vec![]);
        }
        let mut encoder = device.create_command_encoder(&Default::default());
        let mut copies = vec![];
        for view in &self.views {
            let texture = view.texture();
            let srgb = match texture.format() {
                TextureFormat::Rgba8UnormSrgb => true,
                TextureFormat::Rgba8Unorm => false,
                other => return Err(format!("Unexpected material map format {other:?}")),
            };
            let (width, height) = (texture.width(), texture.height());
            let stride = (width * 4).next_multiple_of(COPY_BYTES_PER_ROW_ALIGNMENT);
            let bytes = u64::from(stride) * u64::from(height);
            let copy = Readback::record_with(device, &mut encoder, bytes, |encoder, buffer| {
                encoder.copy_texture_to_buffer(
                    texture.as_image_copy(),
                    TexelCopyBufferInfo {
                        buffer,
                        layout: TexelCopyBufferLayout {
                            bytes_per_row: Some(stride),
                            ..Default::default()
                        },
                    },
                    texture.size(),
                );
            });
            copies.push((copy, width, height, stride, srgb));
        }
        let submission = queue
            .submit([encoder.finish()])
            .ok_or("Could not read material maps")?;
        wait_for(device, &submission).map_err(|e| e.to_string())?;
        copies
            .into_iter()
            .map(|(copy, width, height, stride, srgb)| {
                let mut rgba = copy.wait::<u8>().map_err(|e| e.to_string())?;
                let row = width as usize * 4;
                if row != stride as usize {
                    for y in 1..height as usize {
                        let start = y * stride as usize;
                        rgba.copy_within(start..start + row, y * row);
                    }
                    rgba.truncate(row * height as usize);
                }
                Ok(Image {
                    width,
                    height,
                    rgba,
                    srgb,
                })
            })
            .collect()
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
    let solid = ("Solid".to_owned(), PartPolicy::default());
    if size == Vec3::ZERO {
        return ModelConfig {
            parts: [solid].into(),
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
    let levels = sizes.take_while(|edge| *edge < longest / 3.5).count();

    // Leaves and twigs become voxels first. Further away, one set of voxels
    // replaces the whole plant. Keep partial coverage in the coarser shared
    // set so sky still shows through gaps between leaves and thin branches.
    let plant = SharedVoxels {
        opaque: false,
        // Bark looks pale and speckled as voxels until it's only a few pixels
        // wide, so wait until these are one pixel wide.
        ..SharedVoxels::new(4. * finest)
    };
    let policy = |own, grow| PartPolicy {
        lod: Some(Lod {
            own,
            shared: Some(PLANT.to_owned()),
        }),
        // How many pixels wide the smallest voxels are when they take over.
        // Small triangles take far longer to draw than voxels two pixels wide.
        switch_scale: Some(2.),
        opaque: Some(true),
        keep_area: Some(0.8),
        grow_to: grow,
        // Let the far side of a large crown turn into voxels before the near
        // side. A divided crown also gets one set of voxels for all its parts,
        // so its voxels take about twice the space. Smaller parts save a few
        // more triangles but take longer to list.
        split: Some(1024),
        ..Default::default()
    };
    ModelConfig {
        voxlets: VoxletSettings {
            finest: Some(finest),
            levels: Some(levels),
            samples_per_axis: 4,
            ..Default::default()
        },
        shared_voxlets: [(PLANT.to_owned(), plant)].into(),
        parts: [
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
fn roughness(own: &Materials, leaves: bool) -> f32 {
    let leaf = own.leaf_roughness.filter(|_| leaves);
    leaf.or(own.roughness).unwrap_or(0.7)
}

/// The complete model and the densities for Studio's optional lighting.
pub struct Baked {
    pub file: ModelFile,
    pub light: Option<LightCopy>,
}

/// Submit the commands that grow the specimen first. Read its geometry and
/// maps once on the background thread, then work directly with the triangles.
pub fn bake(
    (device, queue): (&Device, &Queue),
    (family, mesh): (&str, &GpuMesh),
    textures: &Textures,
    key: [u8; 16],
) -> Result<Baked, String> {
    let maps = &mesh.materials;
    let (main, sprigs) = mesh.read_parts(device, queue)?;
    let pieces = divide(family, main, sprigs);
    let size = extent(&pieces);
    let config = config(size);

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
            part_name: Some(tag.into()),
            keep_uvs: class.material == GILLS,
            color_texture,
            normal_texture,
            roughness: roughness(maps, class.material == LEAF),
            metallic: maps.metallic,
            // Woody plants only transmit light through their leaves.
            diffuse_transmission: if maps.projection[0] < 0. && class.material != LEAF {
                0.
            } else {
                // Flora uses a strength from 0 to 3. LODlets stores a fraction.
                (maps.translucency / 3.).clamp(0., 1.)
            },
            cutoff: (class.material == LEAF && maps.cutoff > 0.).then_some(maps.cutoff),
            double_sided: family != "stone",
            ..Default::default()
        }
    });
    let mut source = SourceModel {
        images: textures.read(device, queue)?,
        ..Default::default()
    };
    source.scene.materials = materials.collect();

    for piece in pieces {
        let material = classes.iter().position(|&own| own == piece.class).unwrap();
        let triangles = piece.triangles.len() as u32;
        let mesh = Mesh {
            material,
            vertices: vertices(&piece.triangles, maps.projection[0] >= 0.),
            colors: piece
                .triangles
                .as_flattened()
                .iter()
                .map(|v| Vec3::from(v.colour).max(Vec3::ZERO))
                .collect(),
            faces: (0..triangles)
                .map(|i| [3 * i, 3 * i + 1, 3 * i + 2])
                .collect(),
        };
        let surface = source.meshes.len();
        source.scene.surfaces.push(Surface {
            name: None,
            part_name: None,
            mesh_part: None,
            material,
            triangles,
            bounds: ::lodlets::model::bounds(&mesh),
            vertex_colors: true,
        });
        source.meshes.push(mesh);
        for (transform, tint) in piece.places {
            source.scene.placements.push(Placement {
                surface,
                transform,
                color: (tint != Vec3::ONE).then_some(tint.max(Vec3::ZERO)),
                node: source.scene.placements.len(),
                node_name: None,
                node_part: None,
            });
        }
    }
    let plan = ModelPlan::new(&source.scene, &config).map_err(|e| format!("{e:#}"))?;
    let file = CpuBaker::default()
        .bake(&source, &plan, &config, key)
        .map_err(|e| format!("{e:#}"))?;
    // Include opaque wood and stones as well as leaves, regardless of which
    // parts switch to voxels for display. A lighting failure mustn't hide a model.
    let light = LightCopy::bake(&source, &config, 0.25, 3)
        .inspect_err(|error| bevy::log::warn!("Can't bake lighting for {family}: {error:#}"))
        .ok();
    Ok(Baked { file, light })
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
