//! Upload authored controls. Capacity estimates reserve storage only. Exact
//! limb, spray, grid and draw counts are written by compute.
use super::{Buffer, DeadwoodDetail, DeadwoodOptions, Device, DeviceExt, PieceKind, U, limit};
use crate::{
    EndKind,
    colour::{Palette, linear_from_hex},
    seed_keys::*,
};

/// Vertices and triangles of a modelled shoot: `SPROUT_POINTS` and `SPROUT_TRIANGLES`
/// in `shaders/sprout.wesl`.
const SPROUT: [u64; 2] = [560, 460];
/// Pieces that could have more shoots than this draw them as cards, to fit in memory.
const MAX_SPROUTS: u32 = 512;

#[derive(Clone, Copy)]
pub(super) struct Reservation {
    pub limbs: u32,
    pub cards: u32,
    /// Whether modelled maple shoots take the place of the cards.
    pub sprouts: bool,
    pub patches: u32,
    pub retained: u64,
    pub bytes: u64,
    pub stump: bool,
}

fn end(shape: EndKind) -> [f32; 4] {
    match shape {
        EndKind::Saw { tilt } => [0., tilt, 0., 0.],
        EndKind::Chainsaw { tilt, step } => [1., tilt, step, 0.],
        EndKind::Axe { angle } => [2., angle, 0., 0.],
        EndKind::Snapped {
            jaggedness,
            splinters,
            one_sided,
        } => [3., jaggedness, splinters as f32, one_sided],
        EndKind::Taper {} => [4., 0., 0., 0.],
    }
}

impl Reservation {
    pub fn new(d: &Device, o: &DeadwoodOptions) -> Result<Self, String> {
        let stump = o.kind == PieceKind::Stump;
        let span = 2.5
            * (o.length
                + if stump {
                    o.diameter * o.roots.depth
                } else {
                    0.0
                });
        let mut limbs = 1u32.saturating_add((span * o.stubs.per_metre).ceil() as u32);
        if stump {
            limbs = limbs.saturating_add(o.roots.count);
        }
        if o.kind == PieceKind::Branch {
            let b = &o.branching;
            let mut parents = 1;
            for _ in 0..b.levels {
                parents *= b.children.max(1);
                limbs = limbs.saturating_add(parents);
            }
            limbs = limbs.saturating_add(parents * b.twigs);
        }
        let cards = ((span * o.leaves.per_metre).ceil() as u32).saturating_mul(o.leaves.cards);
        let patches = limbs
            .saturating_mul(3)
            .saturating_add(3)
            .saturating_add(cards);
        // Word offsets mirror axis.wesl. Only the main stem may have a
        // hollow. The sample arena is recycled for sag and final contact.
        let retained = 16 * (4120 + 1536 + 576 * u64::from(limbs) + 3 * u64::from(cards));
        let budget = limit(d) / 16 * 16;
        let bytes = if stump {
            retained
        } else {
            (retained + 16 * 5280 * u64::from(limbs)).min(budget)
        };
        if retained > budget
            || (!stump && bytes - retained < 16 * 512 * u64::from(limbs))
            || patches > d.limits().max_compute_workgroups_per_dimension
        {
            return Err("deadwood controls exceed the device storage or dispatch limits".into());
        }
        Ok(Self {
            limbs,
            cards,
            sprouts: o.leaves.texture == "maple" && cards <= MAX_SPROUTS,
            patches,
            retained,
            bytes,
            stump,
        })
    }

    pub fn preview_capacity(
        self,
        d: &Device,
        detail: &DeadwoodDetail,
    ) -> Result<(u32, u32), String> {
        let sides = u64::from(detail.sides);
        let rows = (16. * detail.segments_per_diameter).ceil() as u64;
        let caps = u64::from(detail.cap_rings);
        // Each card or shoot can have a second one at right angles.
        let [leaf_vertices, leaf_triangles] = if self.sprouts { SPROUT } else { [4, 2] };
        // One extra solid covers both the hollow and its blind cap.
        let solids = u64::from(self.limbs) + 1;
        let vertices = solids * ((sides + 1) * (rows + 1) + 2 * sides * (caps + 3))
            + 2 * leaf_vertices * u64::from(self.cards);
        let indices = solids * 6 * sides * (rows + 2 * (caps + 1))
            + 2 * 3 * leaf_triangles * u64::from(self.cards);
        let budget = limit(d);
        let max_indices =
            (budget / 64).min(64 * u64::from(d.limits().max_compute_workgroups_per_dimension));
        // Sparse children can use less than the upper bound. The shader
        // publishes only a complete draw when the actual result fits.
        let drawable = indices.min(max_indices) / 3 * 3;
        let native = vertices.min(budget / super::STRIDE);
        if drawable == 0 || native == 0 {
            return Err("deadwood mesh exceeds device limits".into());
        }
        Ok((native as u32, drawable as u32))
    }

    pub fn controls(self, d: &Device, o: &DeadwoodOptions, detail: &DeadwoodDetail) -> Buffer {
        let s = &o.shape;
        let b = &o.bark;
        let a = &o.branching;
        let t = &o.stubs;
        let r = &o.roots;
        let h = &o.hollow;
        let l = &o.leaves;
        let p = Palette::new(&o.material);
        let colour = |[x, y, z]: [f32; 3], w: bool| [x, y, z, f32::from(w)];
        let salt = |key| f32::from_bits(procgena_core::hash::salt(key));
        let controls = [
            [
                f32::from_bits(o.default_seed),
                o.kind as u32 as f32,
                o.length,
                o.diameter,
            ],
            [o.taper, o.decay, f32::from(o.settle.settle), 0.],
            [s.lean, s.bend, s.wobble, s.lumps],
            [
                s.lump_scale,
                s.ovality.unwrap_or(-1.),
                o.settle.sag.unwrap_or(-1.),
                o.settle.burial.unwrap_or(-1.),
            ],
            [
                b.thickness,
                b.stripped.unwrap_or(-1.),
                b.patch_size,
                b.cracks,
            ],
            [
                b.plate_size,
                t.keep.unwrap_or(-1.),
                a.keep.unwrap_or(-1.),
                a.twig_keep.unwrap_or(-1.),
            ],
            [t.per_metre, t.angle, t.radius, t.length],
            [a.levels as f32, a.children as f32, a.angle, a.radius],
            [a.length, a.twigs as f32, a.twig_length, 0.],
            [r.depth, r.flare_height, r.flare, r.lobes as f32],
            [r.lobe_depth, r.count as f32, r.pitch, r.length],
            [
                r.radius,
                f32::from(h.enabled),
                f32::from(h.open_base),
                f32::from(h.open_tip),
            ],
            [h.radius, h.depth, h.roughness, 0.],
            end(o.ends.base),
            end(o.ends.tip),
            [
                salt(STEM_SHAPE),
                salt(STEM_SURFACE),
                salt(END_BASE),
                salt(END_TIP),
            ],
            [
                salt(STUB_SHAPE),
                salt(STUB_SURFACE),
                salt(BRANCH_SHAPE),
                salt(BRANCH_SURFACE),
            ],
            [
                salt(ROOT_SHAPE),
                salt(ROOT_SURFACE),
                salt(BARK_PATCHES),
                salt(BARK_CRACKS),
            ],
            [salt(HOLLOW_WALL), salt(LEAF_SPRAYS), salt(LEAF_KEEP), 0.],
            [l.per_metre, l.cards as f32, l.ends, l.top],
            [l.lean, l.up, l.spread, l.flatten],
            [
                l.size,
                l.size_variance,
                f32::from(l.crossed),
                f32::from(self.sprouts),
            ],
            [
                detail.sides as f32,
                detail.segments_per_diameter,
                detail.cap_rings as f32,
                detail.min_radius,
            ],
            [
                detail.ribbon_radius,
                detail.leaf_share,
                self.limbs as f32,
                self.cards as f32,
            ],
            colour(p.bark, o.material.bark_texture.is_some()),
            colour(p.bark_weathered, o.material.end_texture.is_some()),
            colour(p.sapwood, false),
            colour(p.heartwood, false),
            colour(p.rot, false),
            colour(linear_from_hex(&l.tint).unwrap_or([1.; 3]), false),
        ];
        d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Deadwood controls"),
            contents: bytemuck::cast_slice(&controls),
            usage: U::STORAGE,
        })
    }
}
