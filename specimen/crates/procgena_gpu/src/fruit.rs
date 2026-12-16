//! The cluster kernel is shared with native part queries and indexed meshes.
use super::{
    Specimen,
    plan::{Growth, Kernel, Plan},
};
use procgena_core::chain::LowerDetail;
use procgena_fruit::{FlowerRecipe, FruitRecipe, gpu::Request};

pub fn plan(spec: &Specimen, out: &mut Plan, lower: bool) -> Result<(), String> {
    let o = if spec.kind == "flower" {
        spec.options::<FlowerRecipe>()?
    } else {
        spec.options::<FruitRecipe>()?
    };
    let seed = o.specimen_id(o.default_seed, 0).seed();
    let detail = if lower {
        o.game_level.lower()
    } else {
        o.game_level
    };
    let req = Request::new(&o, seed, detail)?;
    out.data = req.controls;
    out.count = req.triangles;
    out.growth = Some(Growth {
        kernel: Kernel::Fruit,
        groups: 1,
        patches: req.patches,
        words: req.words,
    });
    Ok(())
}
