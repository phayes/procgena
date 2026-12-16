//! Indexed reference surfaces for tests and offline specimen queries.
use glam::DVec3;

#[derive(Default, Clone, Debug)]
pub struct Plan {
    pub fork_focus: Option<[f64; 7]>,
    pub wood: Surface,
    pub foliage: Surface,
    /// The length, circumference and branch level of each wood grid.
    pub grids: Vec<[usize; 3]>,
    /// Parent grid id, attachment fraction and collar length in rings.
    pub links: Vec<[f32; 3]>,
    pub joints: Vec<[f32; 4]>,
    pub blades: Vec<[f32; 2]>,
    pub leaves: usize,
    pub skin: Vec<f32>,
    pub tip_caps: Vec<bool>,
    pub frames: Vec<Blade>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Blade {
    pub base: [f32; 3],
    pub dir: [f32; 3],
    pub side: [f32; 3],
    pub normal: [f32; 3],
    pub size: f32,
    pub width: f32,
    pub curl: f32,
    pub variant: u32,
    pub twig: bool,
    pub blossom: bool,
}

#[derive(Default, Clone, Debug)]
pub struct Surface {
    pub pos: Vec<[f32; 3]>,
    pub nor: Vec<[f32; 3]>,
    pub tint: Vec<[f32; 3]>,
    pub uv: Vec<[f32; 2]>,
    pub idx: Vec<u32>,
    pub wind: Vec<[u8; 4]>,
    pub instance: Vec<u32>,
}

impl Surface {
    pub fn count(&self) -> usize {
        self.pos.len()
    }
    pub(crate) fn vertex(&mut self, pos: DVec3, n: DVec3, u: f64, v: f64, c: DVec3) {
        self.pos.push(pos.as_vec3().to_array());
        self.nor.push(n.as_vec3().to_array());
        self.tint.push(c.as_vec3().to_array());
        self.uv.push([u as f32, v as f32]);
    }
    pub(crate) fn tri(&mut self, a: usize, b: usize, c: usize) {
        self.idx.extend([a as u32, b as u32, c as u32]);
    }
    pub(crate) fn quad(&mut self, a: usize, b: usize, c: usize, d: usize) {
        self.tri(a, b, c);
        self.tri(a, c, d);
    }
}

impl Plan {
    pub(crate) fn identify(&mut self) {
        let mut start = 0;
        self.wood.instance.resize(self.wood.pos.len(), 0);
        for (i, &[rows, cols, _]) in self.grids.iter().enumerate() {
            let end = start + (rows + 1) * (cols + 1);
            self.wood.instance[start..end].fill(i as u32);
            start = end;
        }
        // The reference duplicates the terminal rings after all of the
        // side strips. A hit on the heartwood belongs to the same branch.
        for (i, &cap) in self.tip_caps.iter().enumerate() {
            if cap {
                let end = start + self.grids[i][1] + 1;
                self.wood.instance[start..end].fill(i as u32);
                start = end;
            }
        }
        let stride = self
            .foliage
            .count()
            .checked_div(self.leaves)
            .unwrap_or(0)
            .max(1);
        self.foliage.instance = (0..self.foliage.count())
            .map(|i| (i / stride) as u32)
            .collect();
    }
}

impl crate::FloraOptions {
    /// Tagged reference levels for offline surface queries. Renderers obtain
    /// their geometry from the compute pipeline without this conversion.
    pub fn reference_specimen(&self) -> Result<procgena_specimen::Specimen, String> {
        use procgena_specimen::{Level, Part, Specimen, SurfaceMesh, tags};
        let mut levels = Vec::with_capacity(2);
        for lower in [false, true] {
            let plan = self.plan(lower)?;
            let mut parts = Vec::new();
            for (surface, tag) in [(plan.wood, tags::BARK), (plan.foliage, tags::LEAF)] {
                if !surface.idx.is_empty() {
                    parts.push(Part::new(
                        [tag],
                        SurfaceMesh {
                            positions: surface.pos,
                            normals: surface.nor,
                            indices: surface.idx,
                        },
                    ));
                }
            }
            levels.push(Level { parts });
        }
        let specimen = Specimen { levels };
        specimen.validate().map_err(|e| e.to_string())?;
        Ok(specimen)
    }
}
