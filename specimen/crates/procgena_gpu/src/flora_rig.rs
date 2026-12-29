//! Flora rig ABI. Joint indices are specimen-local and independent of
//! material batching. Slot zero pins the plant. Unused slots stay zero.
use crate::Vertex;
use wgpu::{Buffer, BufferDescriptor, BufferUsages, Device, MapMode, PollType, Queue};

#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Joint {
    pub origin: [f32; 3],
    pub parent: u32,
    pub tangent: [f32; 3],
    pub kind: u32,
    /// Parent-relative translation in metres. Rest rotations are identity.
    pub local: [f32; 3],
    pub rest_length: f32,
    pub inverse_translation: [f32; 3],
    pub along_parent: f32,
}

pub fn class_name(kind: u32) -> &'static str {
    [
        "Origin",
        "Root",
        "Trunk",
        "Stem",
        "Branch",
        "Twig",
        "Shoot",
        "Blade",
        "Needle spray",
        "Flower",
        "Flower stalk",
        "Frond",
        "Crozier",
        "Leaflet",
        "Crown card",
        "Flare",
        "Fruit",
        "Cone",
        "Cut end",
    ]
    .get(kind as usize)
    .copied()
    .unwrap_or("Unknown")
}

#[derive(Debug, Clone, Copy)]
pub struct Binding {
    pub kind: u32,
    pub source: u32,
    pub joint: u16,
    /// The remaining weight is applied to the joint's parent.
    pub weight: f32,
}

pub fn binding(v: &Vertex) -> Binding {
    let [source, tag] = v.padding;
    Binding {
        kind: tag >> 24,
        source,
        joint: tag as u16,
        weight: ((tag >> 16) & 255) as f32 / 255.,
    }
}

/// Read back a flora indirect buffer for export and diagnostics only.
pub fn read_joints(d: &Device, q: &Queue, draw: &Buffer) -> Result<Vec<Joint>, String> {
    let size = draw.size().saturating_sub(16);
    if size == 0 || !size.is_multiple_of(size_of::<Joint>() as u64) {
        return Err("Invalid flora draw buffer".into());
    }
    let staging = d.create_buffer(&BufferDescriptor {
        label: Some("Flora rig export"),
        size,
        usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut e = d.create_command_encoder(&Default::default());
    e.copy_buffer_to_buffer(draw, 16, &staging, 0, size);
    q.submit([e.finish()]);
    let (tx, rx) = std::sync::mpsc::channel();
    staging.map_async(MapMode::Read, .., move |result| {
        let _ = tx.send(result);
    });
    d.poll(PollType::wait_indefinitely())
        .map_err(|e| e.to_string())?;
    rx.recv()
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;
    let data = staging.get_mapped_range(..).map_err(|e| e.to_string())?;
    Ok(bytemuck::cast_slice(&data).to_vec())
}

/// Reusable local bending pass. Draw the returned buffer with the original
/// indirect command. Callers must allow for displacement in culling bounds.
pub struct Bend(wgpu::ComputePipeline);

impl Bend {
    pub fn new(device: &Device) -> Self {
        let label = Some("Pose flora");
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label,
            source: wgpu::ShaderSource::Wgsl(
                include_str!(concat!(env!("OUT_DIR"), "/flora_bend.wgsl")).into(),
            ),
        });
        Self(
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label,
                module: &module,
                layout: None,
                entry_point: Some("bend"),
                compilation_options: Default::default(),
                cache: None,
            }),
        )
    }

    /// Rotate a joint and its descendants. Direction gives the rotation
    /// axis in specimen space and magnitude gives the angle in radians.
    pub fn encode(
        &self,
        d: &Device,
        e: &mut wgpu::CommandEncoder,
        mesh: &crate::GpuMesh,
        joint: u16,
        rotation: [f32; 3],
    ) -> Result<Buffer, String> {
        use wgpu::util::DeviceExt;
        let draw = mesh
            .indirect
            .as_ref()
            .filter(|b| {
                mesh.materials.projection[0] < 0. && b.size() >= 16 + (u64::from(joint) + 1) * 64
            })
            .ok_or("Missing flora joint")?;
        let label = Some("Pose flora");
        let [x, y, z] = rotation.map(f32::to_bits);
        let params = d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label,
            usage: BufferUsages::UNIFORM,
            contents: bytemuck::cast_slice(&[x, y, z, u32::from(joint)]),
        });
        let posed = d.create_buffer(&BufferDescriptor {
            label,
            size: mesh.vertices.size(),
            usage: BufferUsages::STORAGE | BufferUsages::VERTEX | BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let resources = [&params, draw, &mesh.vertices, &posed];
        let entries: [_; 4] = std::array::from_fn(|i| wgpu::BindGroupEntry {
            binding: i as u32,
            resource: resources[i].as_entire_binding(),
        });
        let group = d.create_bind_group(&wgpu::BindGroupDescriptor {
            label,
            layout: &self.0.get_bind_group_layout(0),
            entries: &entries,
        });
        let mut pass = e.begin_compute_pass(&Default::default());
        pass.set_pipeline(&self.0);
        pass.set_bind_group(0, &group, &[]);
        pass.dispatch_workgroups(mesh.vertex_count.div_ceil(64), 1, 1);
        Ok(posed)
    }
}
