//! Shared cluster controls and GPU planner for native meshes and Studio.
//!
//! Only reservations and authored values cross into the growth pass. Native
//! hosts can request the skeleton prefix independently of indexed geometry.
use glam::{Quat, Vec3};
use procgena_core::hash::salt;
pub use procgena_specimen::gpu::Compute;
use procgena_specimen::gpu::patches;

use crate::{
    ClusterDetail, ClusterItem, ClusterKind, ClusterStalk, FruitMesh, FruitOptions, FruitSkeleton,
    ItemDetail, ItemShape, ItemVariation, OptionsError,
};

/// WGSL entry point `plan_fruit`, using the same patch bindings as Studio.
pub const GROWTH: &str = include_str!(concat!(env!("OUT_DIR"), "/growth.wgsl"));
const MESH: &str = include_str!(concat!(env!("OUT_DIR"), "/mesh.wgsl"));

/// Allocation bounds and packed settings for a growth dispatch.
pub struct Request {
    /// The exact specimen seed, authored settings and detail.
    pub controls: Vec<[f32; 4]>,
    /// Upper bound on the number of active patches.
    pub patches: u32,
    /// Capacity of the combined skeleton and surface profile buffer.
    pub words: u32,
    /// Upper bound on the number of triangles.
    pub triangles: u32,
    skeleton_words: u32,
}

impl Request {
    /// Pack a validated recipe and a specimen seed. Bounds use the largest
    /// possible item count, including variation. No random draw occurs here.
    pub fn new(o: &FruitOptions, seed: u32, detail: ClusterDetail) -> Result<Self, String> {
        o.validate().map_err(|e| e.to_string())?;
        let c = &o.cluster;
        let v = &o.variation;
        let capacity = if c.kind == ClusterKind::Single {
            1
        } else {
            ((c.items as f32 * (1.0 + c.items_variance)).ceil() as u32).max(1)
        };
        let limit = "Cluster exceeds GPU address capacity";
        if capacity > 1 << 20 {
            return Err(limit.into());
        }
        let max_stalks = capacity * 2 + 1;
        let skeleton_words = 1 + 5 * capacity + 10 * max_stalks;
        let color = |rgb: u32| (rgb & 0x00ff_ffff) as f32;
        let flag = |x: bool| f32::from(x);
        let mut controls = vec![
            [
                f32::from_bits(seed),
                f32::from_bits(salt("fruit.skeleton.variation")),
                c.kind as u32 as f32,
                o.facing as u32 as f32,
            ],
            [c.items as f32, c.items_variance, 0., capacity as f32],
            [c.spread, c.axis_length, c.droop, c.taper],
            [
                c.side_stalks as f32,
                c.side_length,
                c.stalk_length,
                c.stalk_radius,
            ],
            [o.size, o.size_variance, o.maturity, v.stem_curve_jitter],
            [
                v.maturity_spread,
                v.hue_spread,
                v.blush_spread,
                v.shape_jitter,
            ],
            [
                detail.item_detail as u32 as f32,
                detail.item_stride.clamp(1, capacity) as f32,
                detail.item_scale,
                flag(detail.stalks),
            ],
            [
                detail.flat_item_size,
                color(c.stalk_color),
                flag(matches!(o.item, ItemShape::Flower(_))),
                0.,
            ],
        ];
        let (body_patches, body_triangles) = match &o.item {
            ItemShape::Fruit(s) => {
                controls.extend([
                    [s.elongation, s.top_dimple, s.bottom_taper, s.lobes as f32],
                    [s.lobe_depth, s.segments as f32, s.rings as f32, 0.],
                    [s.stem_length, s.stem_radius, s.stem_curve, flag(s.calyx)],
                    [
                        color(s.color),
                        color(s.unripe_color),
                        color(s.blush_color),
                        s.blush_amount,
                    ],
                ]);
                let triangles = s.segments.saturating_mul(s.rings).saturating_mul(2);
                (3, triangles.saturating_add(53))
            }
            ItemShape::Flower(s) => {
                controls.extend([
                    [
                        s.petal_count as f32,
                        s.rings as f32,
                        s.petal_length,
                        s.petal_width,
                    ],
                    [s.cup, s.curl, s.notch, s.petal_segments as f32],
                    [s.center_size, color(s.center_color), 0., 0.],
                    [
                        color(s.petal_color),
                        color(s.base_color),
                        color(s.bud_color),
                        color(s.fade_color),
                    ],
                ]);
                let (rings, segments) = if detail.item_detail == ItemDetail::Full {
                    (s.rings, s.petal_segments)
                } else {
                    (1, 2)
                };
                let petals = s.petal_count.saturating_mul(rings);
                let triangles = petals.saturating_mul(segments).saturating_mul(4);
                (
                    petals.saturating_add(1),
                    triangles.saturating_add(24).max(36),
                )
            }
        };
        let patches = max_stalks.saturating_add(capacity.saturating_mul(body_patches));
        let triangles = max_stalks
            .saturating_mul(96)
            .saturating_add(capacity.saturating_mul(body_triangles));
        let words = skeleton_words.saturating_add(patches.saturating_mul(20));
        if triangles > (1 << 23) || words > (1 << 24) {
            return Err(limit.into());
        }
        Ok(Self {
            controls,
            patches,
            words,
            triangles,
            skeleton_words,
        })
    }

    fn decode(&self, rows: &[[f32; 4]], radius: f32) -> Result<FruitSkeleton, String> {
        let [items, stalks, _, _] = rows[0];
        let capacity = self.controls[1][3] as usize;
        if items < 1. || items as usize > capacity || stalks as usize > capacity * 2 + 1 {
            return Err("Invalid GPU fruit counts".into());
        }
        let parent = |p: f32| (p as usize).checked_sub(1);
        let mut skeleton = FruitSkeleton::default();
        for k in 0..stalks as usize {
            let i = 1 + capacity * 5 + 10 * k;
            let [base_distance, support, segments, _] = rows[i];
            if !(1.0..=8.0).contains(&segments) || support as usize > k {
                return Err("Invalid GPU fruit stalk address".into());
            }
            let points = rows[i + 1..=i + 1 + segments as usize]
                .iter()
                .map(|v| Vec3::from_slice(v))
                .collect();
            skeleton.stalks.push(ClusterStalk {
                points,
                radius,
                base_distance,
                parent: parent(support),
            });
        }
        for k in 0..items as usize {
            let i = 1 + k * 5;
            let [distance, support, maturity, hue] = rows[i + 2];
            let [x, y, z, stem_turn] = rows[i + 3];
            if support as usize > skeleton.stalks.len() {
                return Err("Invalid GPU fruit support address".into());
            }
            skeleton.items.push(ClusterItem {
                origin: Vec3::from_slice(&rows[i]),
                orientation: Quat::from_array(rows[i + 1]),
                size: rows[i][3],
                stalk: parent(support),
                distance,
                variation: ItemVariation {
                    maturity,
                    hue,
                    blush: rows[i + 4][0],
                    shape: [x, y, z],
                    stem_turn,
                },
            });
        }
        Ok(skeleton)
    }
}

struct FruitProgram;
impl patches::Program for FruitProgram {
    const GROWTH: &'static str = GROWTH;
    const PLAN: &'static str = "plan_fruit";
    const MESH: &'static str = MESH;
    const EMIT: &'static str = "mesh_fruit";
    const STRIDE: u64 = 64;
    const COMPACT: bool = true;
    fn invocations(patches: u32, _: u32) -> u32 {
        patches
    }
}

pub(crate) fn skeleton(
    gpu: &Compute,
    o: &FruitOptions,
    seed: u32,
) -> Result<FruitSkeleton, OptionsError> {
    generate(gpu, o, seed, o.game_level, false)
        .map(|(s, _)| s)
        .map_err(OptionsError::Gpu)
}

pub(crate) fn mesh(
    gpu: &Compute,
    o: &FruitOptions,
    seed: u32,
    detail: ClusterDetail,
) -> Result<FruitMesh, OptionsError> {
    generate(gpu, o, seed, detail, true)
        .map(|(_, m)| m)
        .map_err(OptionsError::Gpu)
}

fn generate(
    gpu: &Compute,
    o: &FruitOptions,
    seed: u32,
    detail: ClusterDetail,
    geometry: bool,
) -> Result<(FruitSkeleton, FruitMesh), String> {
    let req = Request::new(o, seed, detail)?;
    let result = patches::run::<FruitProgram>(
        gpu,
        patches::Request {
            controls: &req.controls,
            patches: req.patches,
            words: req.words,
            triangles: req.triangles,
            prefix_words: req.skeleton_words,
        },
        geometry,
    )?;
    // The read-back bytes have no float alignment, so copy them into rows.
    let mut mesh = FruitMesh::default();
    if !geometry {
        let rows = bytemuck::pod_collect_to_vec::<u8, [f32; 4]>(&result.prefix);
        return Ok((req.decode(&rows, o.cluster.stalk_radius)?, mesh));
    }
    for row in bytemuck::pod_collect_to_vec::<u8, [f32; 16]>(&result.vertices) {
        mesh.positions.push([row[0], row[1], row[2]]);
        mesh.flutter.push(row[3]);
        mesh.normals.push([row[4], row[5], row[6]]);
        mesh.colors.push([row[8], row[9], row[10], row[11]]);
        mesh.uvs.push([row[12], row[13]]);
    }
    mesh.indices = result.indices;
    Ok((FruitSkeleton::default(), mesh))
}
