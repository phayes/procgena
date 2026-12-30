//! Upload authored controls. Capacity estimates reserve storage only. Exact
//! limb, spray, grid and draw counts are written by compute.
use super::{Buffer, DeadwoodDetail, DeadwoodOptions, Device, DeviceExt, PieceKind, U, limit};
use crate::{
    EndKind,
    colour::{Palette, linear_from_hex},
    seed_keys::*,
    shoots::{Form, SHELF_FUNGUS},
};

/// The share of the device's largest buffer that leaves may fill.
const LEAF_ROOM: f64 = 0.6;
/// Shoots keep at least about this share of their triangles. A piece with room for less than
/// that has fewer shoots instead.
const PLAINEST: f32 = 0.2;

#[derive(Clone, Copy)]
pub(super) struct Reservation {
    pub limbs: u32,
    pub cards: u32,
    /// The shape of each shoot, plain enough for all of them to fit in memory.
    form: Form,
    /// The share of the shoots that fit.
    room: f32,
    /// Shoots in the place of each card: 1, or 2 if they are crossed.
    panes: u32,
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

/// The most triangles that a preview can have on the device.
fn triangle_limit(d: &Device) -> u64 {
    let groups = u64::from(d.limits().max_compute_workgroups_per_dimension);
    (limit(d) / 64).min(64 * groups) / 3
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

        // Make each shoot plainer until all of them fit, then leave some out.
        let panes = 1 + u32::from(o.leaves.crossed && o.leaves.texture != SHELF_FUNGUS);
        let most = [limit(d) / super::STRIDE, triangle_limit(d)].map(|n| LEAF_ROOM * n as f64);
        let share = |form: &Form| {
            let size = form.size().map(f64::from);
            let shoots = f64::from(cards.max(1)) * f64::from(panes);
            (most[0] / (shoots * size[0])).min(most[1] / (shoots * size[1])) as f32
        };
        let form = Form::of(&o.leaves.texture);
        let form = form.plainer(share(&form).max(PLAINEST));
        Ok(Self {
            limbs,
            cards,
            form,
            room: share(&form).min(1.),
            panes,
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
        let shoots = u64::from(self.cards) * u64::from(self.panes);
        let [leaf_vertices, leaf_triangles] = self.form.size().map(u64::from);
        // One extra solid covers both the hollow and its blind cap.
        let solids = u64::from(self.limbs) + 1;
        let vertices =
            solids * ((sides + 1) * (rows + 1) + 2 * sides * (caps + 3)) + leaf_vertices * shoots;
        let indices = solids * 6 * sides * (rows + 2 * (caps + 1)) + 3 * leaf_triangles * shoots;
        let budget = limit(d);
        // Sparse children can use less than the upper bound. The shader
        // publishes only a complete draw when the actual result fits.
        let drawable = indices.min(3 * triangle_limit(d));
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
        // Shelf fungi stick out level from the sides of the wood.
        let shelf = l.texture == SHELF_FUNGUS;
        let [top, up, flatten] = if shelf {
            [-1., 0., 1.]
        } else {
            [l.top, l.up, l.flatten]
        };
        let tint = linear_from_hex(&l.tint).unwrap_or([1.; 3]);
        let mut controls = vec![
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
            [l.per_metre, l.cards as f32, l.ends, top],
            [l.lean, up, l.spread, flatten],
            [l.size, l.size_variance, (self.panes - 1) as f32, 0.],
            [
                detail.sides as f32,
                detail.segments_per_diameter,
                detail.cap_rings as f32,
                detail.min_radius,
            ],
            [
                detail.ribbon_radius,
                detail.leaf_share.min(self.room),
                self.limbs as f32,
                self.cards as f32,
            ],
            colour(p.bark, o.material.bark_texture.is_some()),
            colour(p.bark_weathered, o.material.end_texture.is_some()),
            colour(p.sapwood, false),
            colour(p.heartwood, false),
            colour(p.rot, false),
        ];
        // `FORM` in `shaders/sprout.wesl` is the first of these rows.
        controls.extend(self.form.words(tint));
        d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Deadwood controls"),
            contents: bytemuck::cast_slice(&controls),
            usage: U::STORAGE,
        })
    }
}
