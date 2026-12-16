//! Compact sweeps and surface profiles. No vertices or indices are built here.
use super::Materials;
use bytemuck::{Pod, Zeroable};
use glam::{Quat, Vec3};
pub type Word = [f32; 4];

pub const RING: u32 = 0;
pub const CAP: u32 = 1;
pub const CARD: u32 = 2;
pub const PETAL: u32 = 3;
pub const BERRY: u32 = 4;
pub const DISC: u32 = 5;
pub const SEPALS: u32 = 6;
pub const STEM: u32 = 7;
pub const MUSHROOM: u32 = 8;
pub const WOOD: u32 = 9;
pub const BLADE: u32 = 10;

pub const START: u32 = 1;
pub const END: u32 = 2;
pub const FLIP: u32 = 4;
pub const FLAT: u32 = 8;
pub const SECOND_DIAGONAL: u32 = 16;

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
pub struct Patch {
    pub end: u32,
    pub data: u32,
    pub mode: u32,
    pub flags: u32,
    pub sides: u32,
    pub rows: u32,
    pub part: u32,
    pub instance: u32,
}

#[derive(Default)]
pub struct Plan {
    pub patches: Vec<Patch>,
    pub data: Vec<Word>,
    pub materials: Materials,
    /// Metres below the specimen's resting plane, if the generator supplies one.
    pub embed_depth: Option<f32>,
    pub count: u32,
}
pub fn v(p: Vec3, w: f32) -> Word {
    p.extend(w).to_array()
}
pub fn rgb(c: [f32; 3], w: f32) -> Word {
    [c[0], c[1], c[2], w]
}

impl Plan {
    /// A header points at the following data words. The shader maps a
    /// triangle number to a grid cell by searching cumulative counts.
    pub fn patch(&mut self, mode: u32, tag: [u32; 2], grid: [u32; 2], flags: u32) {
        let [sides, rows] = grid;
        let triangles = match mode {
            CAP => sides - 2,
            SEPALS => sides,
            _ => sides.saturating_mul(rows * 2 - (flags & 3).count_ones()),
        };
        self.count = self.count.saturating_add(triangles);
        self.patches.push(Patch {
            end: self.count,
            data: self.data.len() as u32,
            mode,
            flags,
            sides,
            rows,
            part: tag[0],
            instance: tag[1],
        });
    }

    pub fn tube(
        &mut self,
        tag: [u32; 2],
        points: &[Vec3],
        radius: f32,
        sides: u32,
        colour: [f32; 3],
        facing: Vec3,
    ) {
        if radius <= 0. || points.len() < 2 || points.iter().all(|p| *p == points[0]) {
            return;
        }
        self.patch(STEM, tag, [sides, points.len() as u32 - 1], 0);
        self.data.push(rgb(colour, 0.));
        let mut previous = Vec3::Y;
        let mut q = Quat::IDENTITY;
        let mut last: Option<Vec3> = None;
        for (i, p) in points.iter().enumerate() {
            let t = (points[(i + 1).min(points.len() - 1)] - points[i.saturating_sub(1)])
                .normalize_or(Vec3::Y);
            q = Quat::from_rotation_arc(previous, t) * q;
            previous = t;
            let mut axis = t.cross(facing);
            axis = if axis.length() > 0.1 {
                axis.normalize()
            } else {
                last.map(|a| (a - t * t.dot(a)).normalize_or(t.any_orthonormal_vector()))
                    .unwrap_or(t.any_orthonormal_vector())
            };
            if last.is_some_and(|a| axis.dot(a) < 0.) {
                axis = -axis;
            }
            last = Some(axis);
            self.data.extend([
                v(*p, radius),
                if sides == 1 {
                    v(axis, 0.)
                } else {
                    q.to_array()
                },
            ]);
        }
    }
}
pub const RIBBON: u32 = 11;
