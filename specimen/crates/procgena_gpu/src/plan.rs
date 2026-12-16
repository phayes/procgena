//! Compact sweeps and surface profiles. No vertices or indices are built here.
use super::Materials;
use bytemuck::{Pod, Zeroable};
pub type Word = [f32; 4];

pub const CARD: u32 = 2;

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

pub enum Kernel {
    Plant,
    Fruit,
    Mushroom,
}

/// Reservations only. The shader produces all counts and patch addresses.
pub struct Growth {
    pub kernel: Kernel,
    pub groups: u32,
    pub patches: u32,
    pub words: u32,
}

#[derive(Default)]
pub struct Plan {
    pub growth: Option<Growth>,
    pub patches: Vec<Patch>,
    pub data: Vec<Word>,
    pub materials: Materials,
    pub count: u32,
}
pub fn rgb(c: [f32; 3], w: f32) -> Word {
    [c[0], c[1], c[2], w]
}

impl Plan {
    /// A header points at the following data words. The shader maps a
    /// triangle number to a grid cell by searching cumulative counts.
    pub fn patch(&mut self, mode: u32, tag: [u32; 2], grid: [u32; 2], flags: u32) {
        let [sides, rows] = grid;
        let triangles = sides.saturating_mul(rows * 2 - (flags & 3).count_ones());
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
}
