//! Cluster growth shared by body queries, native indexed meshes and Studio.
//! The query prefix carries the generated profiles, warts, body options
//! and transforms. Both mesh paths use the same profile samples.

use crate::colour::Palette;
use crate::rng::{
    CLUSTER_BODY, CLUSTER_LAYOUT, CLUSTER_VARIATION, SHAPE_CAP, SHAPE_NOISE, SHAPE_WARTS,
};
use crate::{
    AnnulusShape, BodyId, BodyShape, ClusterOptions, MushroomBody, MushroomDetail,
    MushroomInstance, MushroomMesh, MushroomOptions, OptionsError, PartKind, PartRange, Profile,
    Shape, Wart, Zone,
};
use glam::{Quat, Vec2, Vec3};
use procgena_core::hash::salt;
pub use procgena_specimen::gpu::Compute;
use procgena_specimen::gpu::patches;

/// WGSL with the `plan_mushroom` entry point.
pub const GROWTH: &str = include_str!(concat!(env!("OUT_DIR"), "/growth.wgsl"));

/// WGSL with the `mesh_mushroom` entry point.
const MESH: &str = include_str!(concat!(env!("OUT_DIR"), "/mesh.wgsl"));

/// The text of every shader that grows and meshes a mushroom on the GPU,
/// for the keys of anything kept from one, such as an impostor.
pub const SHADERS: [&str; 2] = [GROWTH, MESH];

struct MushroomProgram;
impl patches::Program for MushroomProgram {
    const GROWTH: &'static str = GROWTH;
    const PLAN: &'static str = "plan_mushroom";
    const MESH: &'static str = MESH;
    const EMIT: &'static str = "mesh_mushroom";
    const STRIDE: u64 = 64;
    fn invocations(_: u32, vertices: u32) -> u32 {
        vertices
    }
}

/// Space for three profiles, their frame and a variable list of warts.
const BODY_WORDS: u32 = 292;

/// Authored controls and conservative reservations. GPU growth sets all
/// live counts, including members rejected by collision checks.
pub struct Request {
    /// Recipe settings, material constants and seed keys.
    pub controls: Vec<[f32; 4]>,
    /// Maximum live patches.
    pub patches: u32,
    /// Capacity of query and surface records together.
    pub words: u32,
    /// Maximum live triangles.
    pub triangles: u32,
    prefix: u32,
}

fn color([r, g, b]: [f32; 3], value: f32) -> [f32; 4] {
    [r, g, b, value]
}
fn key(s: &str) -> f32 {
    f32::from_bits(salt(s))
}

impl Request {
    /// Pack one recipe without constructing a body or choosing a member.
    ///
    /// # Errors
    /// Reports invalid recipe or mesh settings.
    pub fn new(o: &MushroomOptions, d: &MushroomDetail) -> Result<Self, OptionsError> {
        o.validate()?;
        d.validate()?;
        Ok(Self::pack(o, d, o.cluster.variants.min(o.cluster.stems)))
    }

    fn pack(o: &MushroomOptions, d: &MushroomDetail, variants: u32) -> Self {
        let c = &o.cluster;
        let s = &o.stem;
        let b = &o.bulb;
        let a = &o.annulus;
        let w = &o.warts;
        let cap = &o.cap;
        let u = &o.underside;
        let m = &o.material;
        let p = Palette::new(m);
        let (anchors, _) = cap.family.top_anchors();
        let mut controls = vec![
            [
                f32::from_bits(o.default_seed),
                o.size,
                variants as f32,
                c.stems as f32,
            ],
            [c.layout as u32 as f32, c.size_variation, c.lean, c.sweep],
            [
                c.spacing,
                c.fairy_ring.radius,
                c.fairy_ring.width,
                c.fairy_ring.arc,
            ],
            [cap.height, cap.lobes as f32, cap.lobe_depth, cap.tilt],
            [
                cap.asymmetry,
                cap.roughness,
                cap.roughness_scale,
                anchors.len() as f32,
            ],
            [u.rim_thickness, u.decurrent, u.sag, 0.],
            [s.height, s.radius, s.base, s.collar],
            [s.lean, s.lean_direction, s.curve, s.upturn],
            [s.roughness, b.size, b.height, f32::from(b.closed)],
            [b.depth, f32::from(a.enabled), a.position, a.flare],
            [a.length, a.raggedness, 0., 0.],
            [w.count as f32, w.size, w.size_jitter, w.coverage],
            [
                d.cap_segments as f32,
                d.cap_sides as f32,
                d.stem_segments as f32,
                d.stem_sides as f32,
            ],
            [
                f32::from(d.shape == BodyShape::Solid),
                f32::from(d.annulus),
                f32::from(d.paint_warts),
                0.,
            ],
            [
                key(CLUSTER_BODY),
                key(CLUSTER_VARIATION),
                key(CLUSTER_LAYOUT),
                key(SHAPE_CAP),
            ],
            [key(SHAPE_WARTS), key(SHAPE_NOISE), 0., 0.],
            color(p.cap_rim, 0.),
            color(p.cap_centre, 0.),
            color(p.underside, 0.),
            color(p.stem_base, 0.),
            color(p.stem_top, 0.),
            color(p.annulus, 0.),
            color(p.wart, if m.gills { m.gill_strength } else { 0. }),
            [
                m.gill_lines as f32,
                f32::from(m.cap_texture.is_some()),
                f32::from(m.stem_texture.is_some()),
                0.,
            ],
        ];
        controls.extend(anchors.iter().map(|&[x, y]| [x, y, 0., 0.]));
        controls.resize(30, [0.; 4]);
        let prefix = 1 + variants * (BODY_WORDS + w.count) + 5 * c.stems;
        // Include the two sharp underside breaks, rim, stem caps and two
        // four-segment annulus sheets. The last span always gets one row.
        let cap_rows = d.cap_segments + d.cap_segments / 2 + 5;
        let stem_rows = d.stem_segments + (d.stem_segments / 3).max(2) + 9;
        let triangles = c
            .stems
            .saturating_mul(2 * (cap_rows * d.cap_sides + stem_rows * d.stem_sides));
        let words = prefix.saturating_add(
            c.stems
                .saturating_mul(8 * 10 + w.count + 12 * (cap_rows + stem_rows + 8)),
        );
        Self {
            controls,
            patches: c.stems * 8,
            words,
            triangles,
            prefix,
        }
    }

    fn run(&self, gpu: &Compute, geometry: bool) -> Result<patches::Output, OptionsError> {
        patches::run::<MushroomProgram>(
            gpu,
            patches::Request {
                controls: &self.controls,
                words: self.words,
                patches: self.patches,
                triangles: self.triangles,
                prefix_words: self.prefix,
            },
            geometry,
        )
        .map_err(OptionsError::Gpu)
    }
}

fn profile(rows: &[[f32; 4]], at: usize) -> Profile {
    let [last, spans, a, b] = rows[at];
    let samples = &rows[at + 1..=at + 1 + last as usize];
    let mut breaks = vec![0.];
    if spans > 1. {
        breaks.push(a);
    }
    if spans > 2. {
        breaks.push(b);
    }
    breaks.push(samples.last().unwrap()[2]);
    Profile {
        points: samples.iter().map(|p| Vec2::from_slice(p)).collect(),
        lengths: samples.iter().map(|p| p[2]).collect(),
        breaks,
    }
}

fn body(
    gpu: &Compute,
    o: &MushroomOptions,
    id: BodyId,
    r: &[[f32; 4]],
) -> Result<MushroomBody, OptionsError> {
    let mut options = o.clone();
    options.cluster = ClusterOptions::default();
    options.default_seed = r[0][0].to_bits();
    options.cap.height = r[0][1];
    options.stem.height = r[0][2];
    options.stem.lean = r[0][3];
    options.stem.lean_direction = r[1][0];
    options.validate()?;
    let [_, radius, stem_height, neck_radius] = r[1];
    let [base_radius, bulb, collar, _] = r[9];
    let shape = Shape {
        radius,
        stem_height,
        neck_radius,
        base_radius,
        bulb,
        collar,
        bulb_height: o.bulb.height,
        bottom_depth: (r[2][3] >= 0.).then_some(r[2][3]),
        lean: Vec3::from_slice(&r[2]),
        curve: o.stem.curve,
        upturn: o.stem.upturn,
        stem_roughness: o.stem.roughness,
        top: profile(r, 16),
        underside: profile(r, 140),
        lobes: o.cap.lobes as f32,
        lobe_depth: o.cap.lobe_depth,
        lobe_phase: r[3][3],
        asymmetry: r[5],
        cap_roughness: o.cap.roughness,
        roughness_frequency: o.cap.roughness_scale * 0.5,
        cap_origin: Vec3::from_slice(&r[3]),
        cap_rotation: Quat::from_array(r[4]),
        cap_apex: Vec3::from_slice(&r[8]),
        noise_seed: r[6][0].to_bits(),
        annulus: o.annulus.enabled.then(|| AnnulusShape {
            at: o.annulus.position,
            profile: profile(r, 240),
            inner: r[6][1],
            raggedness: o.annulus.raggedness,
        }),
        warts: r[BODY_WORDS as usize..][..r[6][2] as usize]
            .iter()
            .map(|v| Wart {
                radius: v[3],
                centre: Vec3::from_slice(v),
            })
            .collect(),
    };
    let record = std::sync::Arc::from(&r[..(BODY_WORDS + o.warts.count) as usize]);
    Ok(MushroomBody {
        options,
        id,
        shape,
        gpu: gpu.clone(),
        record,
    })
}

fn members(rows: &[[f32; 4]]) -> Vec<MushroomInstance> {
    let [_, count, first, _] = rows[0];
    rows[first as usize..]
        .as_chunks::<5>()
        .0
        .iter()
        .take(count as usize)
        .map(|r| MushroomInstance {
            variant: r[2][0] as u32,
            translation: Vec3::from_slice(&r[0]),
            rotation: Quat::from_array(r[1]),
            scale: r[0][3],
        })
        .collect()
}

pub(crate) fn grow(
    gpu: &Compute,
    o: &MushroomOptions,
    seed: u32,
    variants: Option<u32>,
) -> Result<(Vec<MushroomBody>, Vec<MushroomInstance>), OptionsError> {
    let n = variants.unwrap_or_else(|| o.cluster.stems.min(o.cluster.variants));
    let mut req = Request::pack(o, &o.game_level, n);
    req.controls[0][0] = f32::from_bits(seed);
    req.controls[13][3] = if variants.is_some() { 1. } else { 3. };
    let result = req.run(gpu, false)?;
    // The read-back bytes have no float alignment, so copy them into rows.
    let rows = bytemuck::pod_collect_to_vec::<u8, [f32; 4]>(&result.prefix);
    if rows[0][0] as u32 != n {
        return Err(OptionsError::Gpu("Missing mushroom records".into()));
    }
    let pool = o.pool();
    let bodies = (0..n)
        .map(|index| {
            let k = (1 + index * (BODY_WORDS + o.warts.count)) as usize;
            body(gpu, o, BodyId { pool, seed, index }, &rows[k..])
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok((bodies, members(&rows)))
}

mod scatter;
pub(crate) use scatter::scatter;

pub(crate) fn mesh(
    gpu: &Compute,
    o: &MushroomOptions,
    d: &MushroomDetail,
) -> Result<MushroomMesh, OptionsError> {
    let result = Request::new(o, d)?.run(gpu, true)?;
    Ok(decode(result, o, d))
}

/// Reuse the committed body records, including the actual wart rejection
/// sequence. All members are supplied in order and the optional body filter
/// is applied in compute before the part ranges are published.
pub(crate) fn placed(
    bodies: &[MushroomBody],
    members: &[MushroomInstance],
    detail: &MushroomDetail,
    variant: Option<u32>,
) -> Result<MushroomMesh, OptionsError> {
    detail.validate()?;
    let Some(body) = bodies.first() else {
        return Ok(MushroomMesh::default());
    };
    if members.is_empty() {
        return Ok(MushroomMesh::default());
    }
    let mut options = body.options.clone();
    options.cluster.stems = members.len() as u32;
    let mut request = Request::pack(&options, detail, bodies.len() as u32);
    request.controls[13][3] = 4.;
    request.controls[15][2] = variant.map_or(0., |n| (n + 1) as f32);
    for b in bodies {
        request.controls.extend_from_slice(&b.record);
    }
    for member in members {
        request.controls.extend([
            member.translation.extend(member.scale).to_array(),
            member.rotation.to_array(),
            [member.variant as f32, 0., 0., 0.],
        ]);
    }
    let result = request.run(&body.gpu, true)?;
    Ok(decode(result, &options, detail))
}

fn decode(result: patches::Output, o: &MushroomOptions, d: &MushroomDetail) -> MushroomMesh {
    let solid = d.shape == BodyShape::Solid;
    let mut mesh = MushroomMesh {
        double_sided: !solid,
        ..Default::default()
    };
    let out = &mut mesh.surfaces;
    out.indices = result.indices;
    // The read-back bytes have no float alignment, so copy them into rows.
    for row in bytemuck::pod_collect_to_vec::<u8, [f32; 16]>(&result.vertices) {
        out.positions.push([row[0], row[1], row[2]]);
        out.zones.push(
            [
                Zone::CapTop,
                Zone::CapRim,
                Zone::Underside,
                Zone::Stem,
                Zone::Annulus,
            ][row[3] as usize],
        );
        out.normals.push([row[4], row[5], row[6]]);
        out.uvs.push([row[7], row[15]]);
        out.tangents.push([row[8], row[9], row[10], row[11]]);
        out.colors.push([row[12], row[13], row[14], 1.]);
    }
    // Patches are grouped by part, then by the stable member address.
    // Read their exact GPU offsets and preserve one closed shell per member.
    let mut previous_end = 0;
    let mut previous_member = None;
    for h in result.headers {
        let [end, _, _, flags, sides, rows, part, member] = h;
        let kind = PartKind::ALL[part as usize - 1];
        let start = flags >> 5;
        if mesh.parts.last().is_none_or(|p| p.kind != kind) {
            let closed =
                solid && (kind == PartKind::Cap || (kind == PartKind::Stem && o.bulb.closed));
            mesh.parts.push(PartRange {
                kind,
                vertices: start..start,
                indices: previous_end * 3..previous_end * 3,
                closed,
                shells: vec![],
            });
            previous_member = None;
        }
        let range = mesh.parts.last_mut().unwrap();
        range.vertices.end = start + (sides + 1) * (rows + 1);
        range.indices.end = 3 * end;
        if range.closed {
            let base = range.indices.start / 3;
            if previous_member != Some(member) {
                range.shells.push(previous_end - base..end - base);
            } else {
                range.shells.last_mut().unwrap().end = end - base;
            }
        }
        previous_end = end;
        previous_member = Some(member);
    }
    mesh
}
