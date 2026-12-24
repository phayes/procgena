//! GPU buffers and commands for building sprigs and placing them on a tree.
use super::Request;
use crate::{Placement, Sprigs, Vertex};
use std::sync::OnceLock;
use wgpu::*;

// Limit on lobes (rounded projections) per side and the number of edge points
// at the leaf base and per lobe. Keep these in step with `MAX_LOBES`, `BASE_ROWS`
// and `LOBE_ROWS` in `flora_sprigs.wesl`.
const LOBES: u32 = 12;
const BASE_ROWS: u32 = 5;
const LOBE_ROWS: u32 = 5;
// Each twig has four sections with three sides and two triangles per side.
const TWIG: u32 = 4 * 3 * 2;

// Buffer binding numbers used by the sprig shader.
const BINDINGS: [u32; 8] = [0, 1, 3, 5, 6, 8, 9, 10];
const ENTRIES: [&str; 3] = ["model_sprigs", "arrange_sprigs", "settle_sprigs"];

#[derive(Clone, Copy)]
pub(super) enum Pass {
    /// Builds the shared twig and leaf meshes.
    Model,
    /// Assigns a sprig to each shoot after the leaf count is known and before
    /// calculating how much light passes through the crown.
    Arrange,
    /// Applies the resulting shade and expands the tree's bounds to include the sprigs.
    Settle,
}

pub(super) struct Kernels {
    layout: BindGroupLayout,
    pipeline_layout: PipelineLayout,
    kernels: [OnceLock<ComputePipeline>; ENTRIES.len()],
}

/// Tree data shared with the sprig shader.
pub(super) struct Tree<'a> {
    pub params: &'a Buffer,
    pub axes: &'a Buffer,
    pub bounds: &'a Buffer,
    pub density: &'a Buffer,
    /// Settings that define the outline of each painted leaf.
    pub paint: &'a Buffer,
}

impl Kernels {
    pub fn new(d: &Device) -> Self {
        let label = Some("Flora sprigs");
        let entries = BINDINGS.map(|binding| BindGroupLayoutEntry {
            binding,
            visibility: ShaderStages::COMPUTE,
            ty: BindingType::Buffer {
                ty: BufferBindingType::Storage {
                    read_only: matches!(binding, 0 | 6),
                },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        });
        let layout = d.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label,
            entries: &entries,
        });
        let pipeline_layout = d.create_pipeline_layout(&PipelineLayoutDescriptor {
            label,
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        Self {
            layout,
            pipeline_layout,
            kernels: Default::default(),
        }
    }

    pub fn group(&self, d: &Device, tree: &Tree<'_>, sprigs: &Sprigs) -> BindGroup {
        let buffers = [
            tree.params,
            tree.axes,
            tree.bounds,
            tree.density,
            tree.paint,
            &sprigs.vertices,
            &sprigs.placements,
            &sprigs.draws,
        ];
        let entries: [_; BINDINGS.len()] = std::array::from_fn(|i| BindGroupEntry {
            binding: BINDINGS[i],
            resource: buffers[i].as_entire_binding(),
        });
        d.create_bind_group(&BindGroupDescriptor {
            label: Some("Flora sprigs"),
            layout: &self.layout,
            entries: &entries,
        })
    }

    /// Records `step` for a tree with `axes` growth axes. Pass the compiled
    /// `flora.wesl` shader as `module`.
    pub fn run(
        &self,
        d: &Device,
        module: &ShaderModule,
        pass: &mut ComputePass<'_>,
        group: &BindGroup,
        step: Pass,
        axes: u32,
    ) {
        let kernel = self.kernels[step as usize].get_or_init(|| {
            d.create_compute_pipeline(&ComputePipelineDescriptor {
                label: Some(ENTRIES[step as usize]),
                module,
                entry_point: Some(ENTRIES[step as usize]),
                layout: Some(&self.pipeline_layout),
                compilation_options: Default::default(),
                cache: None,
            })
        });
        pass.set_pipeline(kernel);
        pass.set_bind_group(0, group, &[]);
        let groups = match step {
            Pass::Model => Sprigs::KINDS,
            Pass::Arrange => 1,
            Pass::Settle => axes.div_ceil(32),
        };
        pass.dispatch_workgroups(groups, 1, 1);
    }
}

// Upper bound on the triangle count for one twig and all its leaves.
fn triangles(r: &Request) -> u32 {
    // Allow for the fuller sprig, which has 12.5% more leaves before rounding.
    let leaves = (1.125 * r.density() * super::woody::spray(&r.p)).ceil() as u32 + 1;
    let lobes = 1 + (r.p.leaf_lobes.unwrap_or(4.).ceil() as u32).min(LOBES);
    // Count two triangles for the stalk. On each side of the central vein, allow
    // one per pair of adjacent edge points, one per lobe and one for the tip.
    let rows = BASE_ROWS + LOBE_ROWS * lobes;
    TWIG + leaves * (2 + 2 * ((rows - 1) + lobes + 1))
}

/// Allocates space for the sprig models and all their placements on the requested tree.
///
/// # Errors
///
/// Returns an error if either buffer would exceed the device's size limits, or if
/// the whole tree could be too large to export as one 4 GB file.
pub(super) fn buffers(d: &Device, r: &Request) -> Result<Sprigs, String> {
    let shoots = r.p.branches as u64 * r.p.forks as u64 * (r.p.shoots as u64 + u64::from(r.extra));
    let kinds = u64::from(Sprigs::KINDS);
    let sprig = u64::from(triangles(r)) * 3 * size_of::<Vertex>() as u64;
    let vertices = kinds * sprig;
    let placements = kinds * shoots.max(1) * size_of::<Placement>() as u64;
    let limits = d.limits();
    if vertices.max(placements)
        > limits
            .max_storage_buffer_binding_size
            .min(limits.max_buffer_size)
        || shoots * sprig > u64::from(u32::MAX)
    {
        return Err("The sprigs need too much memory. Reduce the branches or density.".into());
    }

    use BufferUsages as U;
    let buffer = |label, size, usage| {
        d.create_buffer(&BufferDescriptor {
            label: Some(label),
            size,
            usage: usage | U::STORAGE | U::COPY_SRC,
            mapped_at_creation: false,
        })
    };
    Ok(Sprigs {
        vertices: buffer("Sprigs", vertices, U::VERTEX),
        placements: buffer("Sprig placements", placements, U::VERTEX),
        draws: buffer("Sprig draws", kinds * Sprigs::DRAW_BYTES, U::INDIRECT),
    })
}
