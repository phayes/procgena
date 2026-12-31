//! GPU terrain generation and adaptive mesh construction.
//! All stages use your device and queue. Submit the commands yourself
//! except when calling [`Generator::read_blended_heights`], which submits them for you.

mod capture;
mod classification;
mod field;
mod gpu;
mod lookup;
mod mesh;
mod readback;

pub use capture::{Capture, Captured, Rim, Shore};
pub use classification::{
    CLASSIFICATION_PROFILE, Classification, ClassificationInput, ContextGrid, HeightMargin,
    TagMeasures, TerrainTags,
};
pub use field::{
    Area, AreaSample, Border, ClaimRecords, CoverLookups, Field, Grid, Ground, PROBES, PointBlocks,
    SAMPLE_BLOCK, Source, SurveyDetail, SurveyMemory,
};
pub use gpu::SHADERS;
pub use lookup::{GroundLookup, Hit, ResidentChunks};
pub use mesh::{BuildProgress, Chunk, Info, PROFILE, Refinement, Report, Vertex};

/// Reusable pipelines and single-tile scratch. [Generator::begin_build]
/// allocates independent slots for a batch that spans submissions.
pub struct Generator {
    device: wgpu::Device,
    k: gpu::Kernels,
    scratch: mesh::Scratch,
    lookup: GroundLookup,
}

impl Generator {
    pub fn new(device: &wgpu::Device) -> Result<Self, String> {
        let limits = device.limits();
        if limits.max_storage_buffers_per_shader_stage < 8
            || limits.max_compute_invocations_per_workgroup < 64
            || limits.max_compute_workgroup_size_x < 64
            || limits
                .max_storage_buffer_binding_size
                .min(limits.max_buffer_size)
                < 16 * 1024 * 1024
        {
            return Err(
                "GPU terrain requires eight storage bindings, 64 lanes and 16 MiB storage buffers"
                    .into(),
            );
        }
        let k = gpu::Kernels::new(device);
        Ok(Self {
            device: device.clone(),
            lookup: GroundLookup::from_kernels(device, &k),
            k,
            scratch: mesh::Scratch::new(device, 1),
        })
    }
}
