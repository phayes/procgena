//! Studio records the native growth and mesh passes on its own queue.
use super::{GpuMesh, Specimen, plan::Plan};
use procgena_deadwood::{DeadwoodOptions, DeadwoodRecipe, gpu::Planner};

/// Resolve only the authored material references. Dynamic tags, card
/// retention, contact depth and all geometry stay in device buffers.
pub fn plan(spec: &Specimen, out: &mut Plan) -> Result<DeadwoodOptions, String> {
    let o = spec.options::<DeadwoodRecipe>()?;
    let c = &o.material;
    out.materials.roughness = Some(c.roughness);
    out.materials.surface = c
        .bark_texture
        .as_deref()
        .map(super::recipe::surface)
        .transpose()?;
    out.materials.secondary = c
        .end_texture
        .as_deref()
        .map(super::recipe::surface)
        .transpose()?;
    Ok(o)
}

pub fn encode(
    planner: &Planner,
    device: &wgpu::Device,
    encoder: &mut wgpu::CommandEncoder,
    spec: &Specimen,
    lower: bool,
) -> Result<GpuMesh, String> {
    let mut appearance = Plan::default();
    let options = plan(spec, &mut appearance)?;
    let lod = options.game_level.lod();
    let detail = if lower { lod.lower } else { lod.game };
    let preview = planner.encode_preview(device, encoder, &options, &detail.sized_for(&options))?;
    Ok(GpuMesh {
        vertices: preview.vertices,
        vertex_count: preview.capacity,
        indirect: Some(preview.indirect),
        bounds: preview.bounds,
        materials: appearance.materials,
        sprigs: None,
    })
}
