//! Fills a Batch's mesh records and culling inputs on the GPU, from copies
//! that were placed there.

use std::sync::Arc;

use bevy::ecs::prelude::*;
use bevy::math::{Affine3A, Vec4};
use bevy::pbr::{MeshFlags, MeshUniform};
use bevy::render::render_resource::binding_types::{
    storage_buffer_read_only_sized, storage_buffer_sized, uniform_buffer,
};
use bevy::render::render_resource::{
    BindGroup, BindGroupEntries, BindGroupLayoutDescriptor, BindGroupLayoutEntries, Buffer,
    BufferDescriptor, BufferInitDescriptor, BufferUsages, PipelineCache, ShaderSize, ShaderStages,
    ShaderType, UniformBuffer,
};
use bevy::render::renderer::{RenderDevice, RenderQueue};
use bevy::render::settings::WgpuLimits;
use procgena_specimen::gpu::Compute;

use super::{GpuCopy, GpuSlot, WORKGROUP_SIZE, copy_record};
use crate::instanced::{InstancedSlot, PlacedBuffer, PlacedCopies, PlacedGroup};

/// One group's settings. Mirrors `Group` in `instanced_place.wesl`.
#[derive(ShaderType)]
struct PlaceUniform {
    record: MeshUniform,
    world_from_batch: [Vec4; 3],
    bounds: Vec4,
    copy_from_slot: [Vec4; 3],
    size: f32,
    slot: u32,
    first: u32,
    count: u32,
    start: u32,
    hidden: u32,
    upright_flag: u32,
}

/// The rows of a transform's matrix.
fn rows(transform: &Affine3A) -> [Vec4; 3] {
    let (m, t) = (transform.matrix3, transform.translation);
    [0, 1, 2].map(|i| Vec4::new(m.x_axis[i], m.y_axis[i], m.z_axis[i], t[i]))
}

/// Bind group layout of the placing pass.
#[derive(Resource, Clone)]
pub(super) struct PlaceLayout(pub BindGroupLayoutDescriptor);

impl PlaceLayout {
    pub fn new() -> Self {
        // Binding numbers match `instanced_place.wesl`.
        Self(BindGroupLayoutDescriptor::new(
            "procgena_instanced_place",
            &BindGroupLayoutEntries::sequential(
                ShaderStages::COMPUTE,
                (
                    uniform_buffer::<PlaceUniform>(false),
                    storage_buffer_read_only_sized(false, None),
                    storage_buffer_read_only_sized(false, None),
                    storage_buffer_sized(false, None),
                    storage_buffer_sized(false, None),
                ),
            ),
        ))
    }
}

/// The groups of `placed` to draw with `slots`, by slot, or why none can be.
/// Leaves out groups of slots that don't exist or that `skip` names.
/// Use the current GPU context (`compute`) and its device limits (`limits`).
pub(super) fn drawn_groups(
    placed: &PlacedCopies,
    skip: &[bool],
    compute: Option<&Compute>,
    limits: &WgpuLimits,
) -> Result<Vec<PlacedGroup>, String> {
    if !compute.is_some_and(|compute| compute.is_same(&placed.source.compute)) {
        return Err("its copies weren't placed with the renderer's RenderCompute".into());
    }
    let mut groups: Vec<_> = placed
        .groups
        .iter()
        .filter(|g| !g.copies.is_empty() && skip.get(g.slot as usize) == Some(&false))
        .cloned()
        .collect();
    groups.sort_by_key(|g| g.slot);

    // What the shader reads and writes has to exist.
    let copies: u64 = groups.iter().map(|g| g.copies.len() as u64).sum();
    let end = groups.iter().map(|g| u64::from(g.copies.end)).max();
    if end.unwrap_or(0) * PlacedBuffer::COPY_SIZE > placed.source.buffer.size() {
        return Err("its groups reach past the end of its copies".into());
    }
    let fit = limits.max_storage_buffer_binding_size / MeshUniform::SHADER_SIZE.get();
    let dispatched = u64::from(limits.max_compute_workgroups_per_dimension * WORKGROUP_SIZE);
    let most = fit.min(dispatched);
    if copies > most {
        return Err(format!(
            "it has {copies} copies, and this GPU can draw {most} at once"
        ));
    }
    Ok(groups)
}

/// The buffers of a Batch whose copies were placed on the GPU, and the work
/// that fills them.
pub(super) struct Placing {
    pub records: Buffer,
    pub copies: Buffer,
    placed: Arc<PlacedCopies>,
    hidden: Buffer,
    /// Each group's settings, and how many copies it has.
    groups: Vec<(UniformBuffer<PlaceUniform>, u32)>,
    bind_groups: Vec<BindGroup>,
    /// Whether the buffers have yet to be filled.
    pub pending: bool,
}

impl Placing {
    /// Prepares to fill the records of `groups`, whose slots start where
    /// `gpu_slots` says.
    pub fn new(
        placed: &Arc<PlacedCopies>,
        groups: &[PlacedGroup],
        (slots, gpu_slots): (&[InstancedSlot], &[GpuSlot]),
        world_from_batch: &Affine3A,
        metadata_index: Option<u32>,
        (device, queue): (&RenderDevice, &RenderQueue),
    ) -> Self {
        let mut next: Vec<u32> = gpu_slots.iter().map(|slot| slot.start).collect();
        let uniforms = groups.iter().map(|group| {
            let (centre, radius) = slots[group.slot as usize].bounds;
            let count = group.copies.len() as u32;
            let start = &mut next[group.slot as usize];
            let mut uniform = UniformBuffer::from(PlaceUniform {
                record: copy_record(Affine3A::IDENTITY, 0.0, metadata_index),
                world_from_batch: rows(world_from_batch),
                bounds: centre.extend(radius),
                copy_from_slot: rows(&group.copy_from_slot),
                size: group.size,
                slot: group.slot,
                first: group.copies.start,
                count,
                start: *start,
                hidden: placed.hidden.len() as u32,
                upright_flag: MeshFlags::SIGN_DETERMINANT_MODEL_3X3.bits(),
            });
            *start += count;
            uniform.set_label(Some("procgena_instanced_placed_group"));
            uniform.write_buffer(device, queue);
            (uniform, count)
        });
        let groups: Vec<_> = uniforms.collect();

        // Room for what the pass writes.
        let count: u32 = groups.iter().map(|(_, count)| count).sum();
        let output = |label, size: u64| {
            device.create_buffer(&BufferDescriptor {
                label: Some(label),
                size: size * u64::from(count.max(1)),
                usage: BufferUsages::STORAGE | BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            })
        };
        let mut cells: Vec<u8> = Vec::new();
        for n in placed.hidden.iter().flatten() {
            cells.extend(n.to_le_bytes());
        }
        // Bindings can't be empty.
        cells.resize(cells.len().max(8), 0);
        Self {
            records: output("procgena_instanced_records", MeshUniform::SHADER_SIZE.get()),
            copies: output("procgena_instanced_copies", GpuCopy::SHADER_SIZE.get()),
            placed: placed.clone(),
            hidden: device.create_buffer_with_data(&BufferInitDescriptor {
                label: Some("procgena_instanced_hidden_cells"),
                contents: &cells,
                usage: BufferUsages::STORAGE,
            }),
            groups,
            bind_groups: Vec::new(),
            pending: true,
        }
    }

    /// Makes the bind groups of work that is still to do.
    pub fn prepare(&mut self, layout: &PlaceLayout, cache: &PipelineCache, device: &RenderDevice) {
        if !self.pending || !self.bind_groups.is_empty() {
            return;
        }
        let layout = cache.get_bind_group_layout(&layout.0);
        let uniforms = self
            .groups
            .iter()
            .filter_map(|(uniform, _)| uniform.binding());
        self.bind_groups = uniforms
            .map(|uniform| {
                device.create_bind_group(
                    "procgena_instanced_place",
                    &layout,
                    &BindGroupEntries::sequential((
                        uniform,
                        self.placed.source.buffer.as_entire_binding(),
                        self.hidden.as_entire_binding(),
                        self.records.as_entire_binding(),
                        self.copies.as_entire_binding(),
                    )),
                )
            })
            .collect();
    }

    /// Fills the buffers in `pass`, whose pipeline is the placing one, if they
    /// have yet to be.
    pub fn run(&mut self, pass: &mut wgpu::ComputePass<'_>) {
        if !self.pending || self.bind_groups.is_empty() {
            return;
        }
        for (bind_group, (_, count)) in self.bind_groups.drain(..).zip(&self.groups) {
            pass.set_bind_group(0, &*bind_group, &[]);
            pass.dispatch_workgroups(count.div_ceil(WORKGROUP_SIZE), 1, 1);
        }
        self.pending = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compute::tests::open_renderer;

    #[test]
    fn copies_of_an_earlier_renderer_are_not_drawn() {
        // Place one copy with the first renderer.
        let (device, queue) = open_renderer();
        let old = Compute::new(device.wgpu_device(), &queue);
        let buffer = old.device().create_buffer(&BufferDescriptor {
            label: None,
            size: PlacedBuffer::COPY_SIZE,
            usage: BufferUsages::STORAGE,
            mapped_at_creation: false,
        });
        let placed = PlacedCopies {
            source: PlacedBuffer {
                compute: old.clone(),
                buffer,
            },
            groups: vec![PlacedGroup {
                slot: 0,
                copies: 0..1,
                copy_from_slot: Affine3A::IDENTITY,
                size: 1.0,
            }],
            hidden: Vec::new(),
        };
        let limits = device.limits();
        let drawn = drawn_groups(&placed, &[false], Some(&old), &limits);
        assert_eq!(drawn.unwrap(), placed.groups);

        // The devices compare equal in wgpu, but the new context must reject
        // the old buffer.
        let (new_device, new_queue) = open_renderer();
        assert_eq!(new_device.wgpu_device(), device.wgpu_device());
        let new = Compute::new(new_device.wgpu_device(), &new_queue);
        assert!(drawn_groups(&placed, &[false], Some(&new), &limits).is_err());
        assert!(drawn_groups(&placed, &[false], None, &limits).is_err());
    }
}
