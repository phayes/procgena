//! Ground heights read from a specimen's top surface.

use crate::gpu::Compute;
#[cfg(test)]
use glam::{Vec2, Vec3};
use procgena_core::HeightGrid;
use wgpu::{Buffer, BufferUsages as U, CommandEncoder, ComputePipeline, Device, util::DeviceExt};

use crate::{Specimen, TagFilter};

impl Specimen {
    /// Samples the specimen's top surface every `cell` metres, as ground for
    /// scattering things on, such as terrain from another procgena
    /// generator. Plant fields use ground meshes the same way.
    ///
    /// Only the parts of level `level` that `filter` matches are used.
    /// Where several surfaces overlap, the highest one is the ground. Points
    /// that no surface covers, seen from above, have no ground. Returns
    /// `None` when the filter matches nothing. The grid's positions are the
    /// specimen's own coordinates.
    ///
    /// # Panics
    ///
    /// Panics on invalid arguments or a compute failure. Use
    /// [`Self::height_grid_with_compute`] for a fallible operation.
    pub fn height_grid(&self, level: usize, filter: &TagFilter, cell: f32) -> Option<HeightGrid> {
        let gpu = Compute::headless().expect("height-grid compute adapter");
        self.height_grid_with_compute(&gpu, level, filter, cell)
            .expect("height-grid generation")
    }

    /// Rasterise the top of all selected triangles on an existing device.
    /// Each covered grid point keeps its highest interpolated height.
    ///
    /// # Errors
    /// Reports invalid spacing, device capacity and readback failures.
    pub fn height_grid_with_compute(
        &self,
        gpu: &Compute,
        level: usize,
        filter: &TagFilter,
        cell: f32,
    ) -> Result<Option<HeightGrid>, String> {
        if !cell.is_finite() || cell <= 0. {
            return Err("height grid needs finite, positive spacing".into());
        }
        let Some(part) = self.merged(level, filter) else {
            return Ok(None);
        };
        let mesh = part.mesh;
        if mesh.positions.is_empty() {
            return Ok(None);
        }
        let d = gpu.device();
        let pipes = gpu.pipeline(Grid::new);
        let max_groups = d.limits().max_compute_workgroups_per_dimension;
        let limit = d
            .limits()
            .max_storage_buffer_binding_size
            .min(d.limits().max_buffer_size);
        let input = |data: &[u8], usage| {
            d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Ground mesh"),
                contents: data,
                usage,
            })
        };
        let storage = |size| {
            d.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Host height grid"),
                size,
                usage: U::STORAGE | U::COPY_SRC,
                mapped_at_creation: false,
            })
        };
        if mesh.positions.len() as u64 * 12 > limit || mesh.indices.len() as u64 * 4 > limit {
            return Err("Ground mesh exceeds GPU storage capacity".into());
        }
        let positions = input(bytemuck::cast_slice(&mesh.positions), U::STORAGE);
        let spacing = input(bytemuck::bytes_of(&cell), U::UNIFORM);
        let grid = storage(32);
        let mut e = d.create_command_encoder(&Default::default());
        dispatch(
            d,
            &mut e,
            &pipes.measure,
            &[(0, &grid), (1, &positions)],
            (mesh.positions.len() as u32).div_ceil(64).min(max_groups),
        );
        dispatch(d, &mut e, &pipes.layout, &[(0, &grid), (4, &spacing)], 1);
        let bytes = gpu.read_slices(e, &[(&grid, 16, 16)])?;
        let [columns, rows, x, z] = bytemuck::pod_read_unaligned::<[u32; 4]>(&bytes[0]);
        let count = u64::from(columns) * u64::from(rows);
        if count == 0 || count > limit / 4 || count > u64::from(u32::MAX) {
            return Err("Ground height grid exceeds GPU storage capacity".into());
        }
        let heights = storage(count * 4);
        let mut e = d.create_command_encoder(&Default::default());
        if mesh.indices.len() >= 3 {
            let indices = input(bytemuck::cast_slice(&mesh.indices), U::STORAGE);
            dispatch(
                d,
                &mut e,
                &pipes.raster,
                &[
                    (0, &grid),
                    (1, &positions),
                    (2, &indices),
                    (3, &heights),
                    (4, &spacing),
                ],
                (mesh.indices.len() as u32 / 3).min(max_groups),
            );
        }
        dispatch(
            d,
            &mut e,
            &pipes.resolve,
            &[(3, &heights)],
            (count as u32).div_ceil(64).min(max_groups),
        );
        let bytes = gpu.read(e, &[&heights])?;
        let origin = glam::Vec2::new(f32::from_bits(x), f32::from_bits(z));
        Ok(Some(HeightGrid::from_samples(
            origin.as_dvec2(),
            f64::from(cell),
            columns,
            rows,
            bytemuck::cast_slice(&bytes[0]).to_vec(),
        )))
    }
}

impl Compute {
    /// Sample the highest triangle at each texel centre of a rectangular
    /// field centred on the origin, starting with the row at negative Z.
    /// Accepts an indexed or non-indexed triangle list or strip. Uncovered
    /// texels get `hole`, the lower bound on heights in the output image.
    ///
    /// # Errors
    /// Reports invalid image dimensions, device limits or readback failures.
    pub fn mesh_heights(
        &self,
        positions: &[[f32; 3]],
        indices: Option<&[u32]>,
        strip: bool,
        size: [f32; 2],
        texels: [u32; 2],
        hole: f32,
    ) -> Result<Vec<f32>, String> {
        let d = self.device();
        let limits = d.limits();
        let limit = limits
            .max_storage_buffer_binding_size
            .min(limits.max_buffer_size);
        let groups = limits.max_compute_workgroups_per_dimension;
        let [columns, rows] = texels;
        let count = u64::from(columns) * u64::from(rows);
        if count == 0 || count > limit / 4 || count > u64::from(u32::MAX) {
            return Err("Ground field exceeds GPU storage capacity".into());
        }
        let elements = indices.map_or(positions.len(), <[u32]>::len);
        if positions.len() as u64 * 12 > limit || elements as u64 * 4 > limit {
            return Err("Ground mesh exceeds GPU storage capacity".into());
        }
        let triangles = if strip {
            elements.saturating_sub(2)
        } else {
            elements / 3
        };
        let input = |data: &[u8], usage| {
            d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Field mesh"),
                contents: data,
                usage,
            })
        };
        let params = input(
            bytemuck::cast_slice(&[
                size[0].to_bits(),
                size[1].to_bits(),
                columns,
                rows,
                if strip { 1 } else { 3 },
                u32::from(indices.is_some()),
                hole.to_bits(),
                triangles as u32,
            ]),
            U::UNIFORM,
        );
        let heights = d.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Field heights"),
            size: count * 4,
            usage: U::STORAGE | U::COPY_SRC,
            mapped_at_creation: false,
        });
        let pipes = self.pipeline(Grid::new);
        let mut e = d.create_command_encoder(&Default::default());
        if triangles != 0 && !positions.is_empty() {
            let vertices = input(bytemuck::cast_slice(positions), U::STORAGE);
            // Non-indexed draws address vertices directly in the shader.
            let order = input(bytemuck::cast_slice(indices.unwrap_or(&[0])), U::STORAGE);
            dispatch(
                d,
                &mut e,
                &pipes.raster_field,
                &[(1, &vertices), (2, &order), (3, &heights), (5, &params)],
                (triangles as u32).min(groups),
            );
        }
        dispatch(
            d,
            &mut e,
            &pipes.resolve_field,
            &[(3, &heights), (5, &params)],
            (count as u32).div_ceil(64).min(groups),
        );
        let bytes = self.read(e, &[&heights])?;
        Ok(bytemuck::cast_slice(&bytes[0]).to_vec())
    }
}

struct Grid {
    measure: ComputePipeline,
    layout: ComputePipeline,
    raster: ComputePipeline,
    resolve: ComputePipeline,
    raster_field: ComputePipeline,
    resolve_field: ComputePipeline,
}

impl Grid {
    fn new(d: &Device) -> Self {
        let module = d.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Ground height grid"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/height_grid.wesl").into()),
        });
        let compile = |entry| {
            d.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(entry),
                module: &module,
                entry_point: Some(entry),
                layout: None,
                compilation_options: Default::default(),
                cache: None,
            })
        };
        Self {
            measure: compile("measure"),
            layout: compile("layout_grid"),
            raster: compile("raster"),
            resolve: compile("resolve"),
            raster_field: compile("raster_field"),
            resolve_field: compile("resolve_field"),
        }
    }
}

fn dispatch(
    d: &Device,
    e: &mut CommandEncoder,
    p: &ComputePipeline,
    bindings: &[(u32, &Buffer)],
    groups: u32,
) {
    let entries: Vec<_> = bindings
        .iter()
        .map(|&(binding, b)| wgpu::BindGroupEntry {
            binding,
            resource: b.as_entire_binding(),
        })
        .collect();
    let group = d.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Ground height grid"),
        layout: &p.get_bind_group_layout(0),
        entries: &entries,
    });
    let mut pass = e.begin_compute_pass(&Default::default());
    pass.set_pipeline(p);
    pass.set_bind_group(0, &group, &[]);
    pass.dispatch_workgroups(groups, 1, 1);
}

#[cfg(test)]
/// Returns the height of triangle `a`, `b`, `c` above point `p` (in X and
/// Z), or `None` if `p` is outside it.
fn height_in_triangle(p: Vec2, a: Vec3, b: Vec3, c: Vec3) -> Option<f32> {
    let (a2, b2, c2) = (
        Vec2::new(a.x, a.z),
        Vec2::new(b.x, b.z),
        Vec2::new(c.x, c.z),
    );
    let area = (b2 - a2).perp_dot(c2 - a2);
    if area.abs() < 1e-12 {
        return None;
    }
    let w1 = (p - a2).perp_dot(c2 - a2) / area;
    let w2 = (b2 - a2).perp_dot(p - a2) / area;
    let w0 = 1.0 - w1 - w2;
    let inside = -1e-5;
    (w0 >= inside && w1 >= inside && w2 >= inside).then_some(w0 * a.y + w1 * b.y + w2 * c.y)
}

#[cfg(test)]
mod tests {
    use glam::DVec2;
    use procgena_core::Ground;

    use super::*;
    use crate::{Part, SurfaceMesh, tags};

    #[test]
    fn height_grid_from_a_specimen_follows_its_top() {
        // A tilted square, tagged as ground, under a small level square
        // that is not.
        let tilted = SurfaceMesh {
            positions: vec![
                [-2.0, -0.4, -2.0],
                [2.0, 0.4, -2.0],
                [2.0, 0.4, 2.0],
                [-2.0, -0.4, 2.0],
            ],
            normals: vec![[0.0, 1.0, 0.0]; 4],
            indices: vec![0, 2, 1, 0, 3, 2],
        };
        let specimen = Specimen::single(vec![
            Part::new([tags::GROUND], tilted),
            Part::new([tags::ROCK], SurfaceMesh::ground(1.0, 1)),
        ]);
        let grid = specimen
            .height_grid(0, &TagFilter::any_of([tags::GROUND]), 0.1)
            .unwrap();
        assert!((grid.height(DVec2::new(1.0, 0.5)) - 0.2).abs() < 1e-3);
        assert!(grid.height(DVec2::new(3.0, 0.0)).is_nan());
        assert!(
            specimen
                .height_grid(0, &TagFilter::any_of([tags::BARK]), 0.1)
                .is_none()
        );

        // The slope of the tilted square: 0.8 m over 4 m along X.
        let slope = grid.gradient(DVec2::new(0.5, 0.5));
        assert!((slope - glam::Vec2::new(0.2, 0.0)).length() < 1e-3);
    }

    #[test]
    fn triangle_height_is_interpolated() {
        let (a, b, c) = (
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(1.0, 1.0, 0.0),
            Vec3::new(0.0, 2.0, 1.0),
        );
        let h = height_in_triangle(Vec2::new(0.25, 0.25), a, b, c).unwrap();
        assert!((h - 0.75).abs() < 1e-5);
        assert!(height_in_triangle(Vec2::new(2.0, 2.0), a, b, c).is_none());
    }
}
