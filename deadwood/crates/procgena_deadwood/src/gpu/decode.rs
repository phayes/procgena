//! Decode committed records for native query APIs and mesh assets. Index
//! order, part boundaries, card retention and all vertices come from compute.
use super::Settled;
use crate::curve::{Curve, Frame};
use crate::decay::Decay;
use crate::leaves::Card;
use crate::limb::{Bark, End, Flare, Hollow, Limb, Role};
use crate::{
    BillboardVertex, DeadwoodMesh, DeadwoodOptions, EndKind, MeshBuffers, PartRange, Piece,
    PieceKind, RestingPose, SizeClass,
};
use glam::{Mat3, Quat, Vec3};

type Word = [f32; 4];

fn end(data: &[Word]) -> End {
    let [tag, x, y, z] = data[0];
    let kind = match tag as u32 {
        0 => EndKind::Saw { tilt: x },
        1 => EndKind::Chainsaw { tilt: x, step: y },
        2 => EndKind::Axe { angle: x },
        3 => EndKind::Snapped {
            jaggedness: x,
            splinters: y as u32,
            one_sided: z,
        },
        _ => EndKind::Taper {},
    };
    let [reach, radius, phase, key] = data[1];
    End {
        kind,
        reach,
        radius,
        phase,
        seed: key.to_bits(),
        soften: data[2][0],
        spikes: data[3..3 + crate::MAX_SPLINTERS as usize]
            .try_into()
            .unwrap(),
        spike_count: if tag == 3. { y as usize } else { 0 },
    }
}

fn xyz(v: Word) -> Vec3 {
    Vec3::new(v[0], v[1], v[2])
}
fn limb_at(i: usize) -> usize {
    4120 + 576 * i + if i == 0 { 0 } else { 1536 }
}
fn class(part: u32) -> SizeClass {
    match part {
        0 => SizeClass::Trunk,
        1 => SizeClass::Limb,
        _ => SizeClass::Branch,
    }
}

pub(super) fn piece(
    options: DeadwoodOptions,
    settled: Settled,
    data: &[Word],
) -> Result<Piece, String> {
    let o = &options;
    if data[7][3] != 0. || data[0][0] < 1. {
        return Err(format!(
            "deadwood growth exceeded capacity at stage {}",
            data[7][3]
        ));
    }
    let pose = RestingPose {
        rotation: Mat3::from_cols(xyz(data[4]), xyz(data[5]), xyz(data[6])),
        translation: xyz(data[3]),
        burial: data[0][2],
    };
    let [stripped, stub_keep, child_keep, twig_keep] = data[1];
    let [ovality, sag, soften, rot] = data[2];
    let decay = Decay {
        stripped,
        stub_keep,
        child_keep,
        twig_keep,
        ovality,
        sag,
        soften,
        rot,
        burial: pose.burial / o.diameter,
        weathering: data[3][3],
    };
    let limbs = (0..data[0][0] as usize)
        .map(|i| {
            let k = limb_at(i);
            let [tag, parent, u, key] = data[k];
            let [r0, r1, length, taper_from] = data[k + 1];
            let [count, phase, squash, lumps] = data[k + 2];
            let [base, tip, hollow, _] = data[k + 3];
            let frames = (0..count as usize)
                .map(|j| {
                    let start = k + 64 + j * 4;
                    Frame {
                        position: xyz(data[start]),
                        tangent: xyz(data[start + 1]),
                        normal: xyz(data[start + 2]),
                        binormal: xyz(data[start + 3]),
                    }
                })
                .collect();
            Limb {
                role: [Role::Main, Role::Stub, Role::Child, Role::Twig, Role::Root][tag as usize],
                size: class(if i == 0 {
                    u32::from(o.kind == PieceKind::Branch)
                } else {
                    2
                }),
                parent: (parent > 0.).then(|| (parent as usize - 1, u)),
                curve: Curve { frames, length },
                radius: [r0, r1],
                taper_from,
                seed: key.to_bits(),
                ends: [end(&data[k + 8..]), end(&data[k + 36..])],
                bark: Bark {
                    thickness: o.bark.thickness,
                    stripped,
                    patch_size: o.bark.patch_size,
                    cracks: o.bark.cracks,
                    plate_size: o.bark.plate_size,
                },
                lumps,
                lump_scale: o.shape.lump_scale,
                squash,
                up: Vec3::Y,
                flare: (i == 0 && o.kind == PieceKind::Stump).then_some(Flare {
                    ground: taper_from,
                    height: o.roots.flare_height * o.diameter,
                    width: o.roots.flare,
                    lobes: o.roots.lobes,
                    lobe_depth: o.roots.lobe_depth,
                    phase,
                }),
                hollow: (hollow > 0.).then_some(Hollow {
                    ratio: o.hollow.radius,
                    open: [base > 0., tip > 0.],
                    depth: o.hollow.depth,
                    roughness: o.hollow.roughness,
                }),
            }
        })
        .collect();
    let start = limb_at(settled.reservation.limbs as usize);
    let cards = (0..data[0][1] as usize)
        .map(|i| {
            let k = start + 3 * i;
            Card {
                origin: xyz(data[k]),
                size: data[k][3],
                orientation: Quat::from_array(data[k + 1]),
                keep: data[k + 2][1],
            }
        })
        .collect();
    Ok(Piece {
        options,
        settled,
        limbs,
        decay,
        pose,
        cards,
    })
}

type Vertex = [Word; 8];

fn append(out: &mut MeshBuffers, vertices: &[Vertex], indices: &[u32], start: u32) {
    for v in vertices {
        out.positions.push(xyz(v[0]).to_array());
        out.normals.push(xyz(v[1]).to_array());
        out.colors.push([v[2][0], v[2][1], v[2][2], 1.]);
        out.uvs.push([v[3][0], v[3][1]]);
        out.tangents.push(v[4]);
        out.wood.push(v[5]);
    }
    let base = out.positions.len() as u32 - vertices.len() as u32;
    out.indices
        .extend(indices.iter().map(|&i| i - (start - base)));
}

pub(super) fn mesh(headers: &[[u32; 8]], vertices: &[Vertex], indices: &[u32]) -> DeadwoodMesh {
    let mut mesh = DeadwoodMesh::default();
    for pair in headers.windows(2) {
        let [v0, i0, ..] = pair[0];
        let [v1, i1, mode, _, _, _, part, _] = pair[1];
        let v = &vertices[v0 as usize..v1 as usize];
        let i = &indices[i0 as usize..i1 as usize];
        match mode {
            0..=3 => {
                if mode == 0 {
                    let size = class(part);
                    if mesh.parts.last().is_none_or(|item| item.size != size) {
                        mesh.parts.push(PartRange {
                            size,
                            vertices: v0..v0,
                            indices: i0..i0,
                            shells: Vec::new(),
                            bark: false,
                        });
                    }
                    let item = mesh.parts.last_mut().unwrap();
                    let first = (i0 - item.indices.start) / 3;
                    item.shells.push(first..first);
                }
                let item = mesh.parts.last_mut().unwrap();
                item.vertices.end = v1;
                item.indices.end = i1;
                item.shells.last_mut().unwrap().end = (i1 - item.indices.start) / 3;
                item.bark |= v.iter().any(|v| v[5][2] > 0.5);
                append(&mut mesh.surfaces, v, i, v0);
            }
            4 => {
                let ribbons = mesh.ribbons.get_or_insert_default();
                ribbons.billboards.extend(v.iter().map(|v| BillboardVertex {
                    pivot: xyz(v[6]).to_array(),
                    axis: xyz(v[7]).to_array(),
                    offset: [v[6][3], v[7][3]],
                }));
                append(&mut ribbons.strip, v, i, v0);
            }
            5 | 7 => append(mesh.leaves.get_or_insert_default(), v, i, v0),
            6 => append(&mut mesh.ribbons.get_or_insert_default().cull, v, i, v0),
            _ => unreachable!("invalid deadwood patch kind"),
        }
    }
    mesh
}
