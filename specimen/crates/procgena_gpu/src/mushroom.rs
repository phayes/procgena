//! Authored appearance and cluster controls. The same shader resolves body
//! profiles, wart rejection, collisions and LOD grids for native meshes.
use super::{Specimen, plan::*};
use procgena_mushroom::*;

pub fn plan(spec: &Specimen, out: &mut Plan, lower: bool) -> Result<(), String> {
    let options = spec.options::<MushroomRecipe>()?;
    let lod = options.game_level.lod();
    let detail = if lower { &lod.lower } else { &lod.game };
    let request = gpu::Request::new(&options, detail).map_err(|e| e.to_string())?;
    let mat = &options.material;
    out.materials.roughness = Some(mat.roughness);
    out.materials.projection = [mat.cap_texture_size, mat.stem_texture_size];
    out.materials.stem_average = mat
        .stem_texture
        .as_deref()
        .and_then(stem_texture_average)
        .unwrap_or([1.; 3]);
    out.materials.pattern_colour = rgb(
        linear_from_hex(&mat.pattern_colour).unwrap_or([1.; 3]),
        mat.pattern_strength,
    );
    let pattern = match mat.pattern {
        Pattern::None => 0.,
        Pattern::Speckle => 1.,
        Pattern::Cracks => 2.,
        Pattern::Spots => 3.,
    };
    out.materials.pattern = [
        pattern,
        mat.pattern_scale / options.size,
        if mat.gills { mat.gill_lines as f32 } else { 0. },
        mat.gill_strength,
    ];
    out.materials.surface = mat
        .cap_texture
        .as_deref()
        .map(super::recipe::surface)
        .transpose()?;
    out.materials.secondary = mat
        .stem_texture
        .as_deref()
        .map(super::recipe::surface)
        .transpose()?;
    out.count = request.triangles;
    out.data = request.controls;
    out.growth = Some(Growth {
        kernel: Kernel::Mushroom,
        groups: 1,
        patches: request.patches,
        words: request.words,
    });
    Ok(())
}
