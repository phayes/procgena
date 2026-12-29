//! Independent TreeGen geometry oracle. See flora/LICENSE-TreeGen.
mod bark;
mod fern;
mod geometry;
mod grow;
mod lod;
mod noise;
mod tests;
mod wind;

use crate::mulberry as rng;
pub(super) use geometry::{Plan, Surface};
use procgena_flora::{FloraOptions, GameLevel, Recipe};

pub(super) trait Reference {
    fn plan(&self, lower: bool) -> Result<Plan, String>;
    fn reference_specimen(&self) -> Result<procgena_specimen::Specimen, String>;
}

impl Reference for FloraOptions {
    /// Independent CPU reference for checking the compute pipeline.
    fn plan(&self, lower: bool) -> Result<Plan, String> {
        let mut p = self.validated_recipe()?;
        let level = self.level(lower);
        if level != GameLevel::Full {
            p.detail = "balanced".into();
        }
        let is_fern = !p.planes.is_empty();
        let mut plan = if is_fern {
            fern::grow(&p, self.recipe.detail == "closeup")
        } else {
            grow::grow(&p)
        };
        plan.identify();
        if !is_fern || p.detail != "closeup" {
            wind::leaf_wind(&mut plan, &p);
        }
        if is_fern {
            if level == GameLevel::Mobile {
                plan.leaves = plan.leaves.min(2);
                let surface = &mut plan.foliage;
                surface.idx.truncate(12);
                surface.pos.truncate(8);
                surface.nor.truncate(8);
                surface.tint.truncate(8);
                surface.uv.truncate(8);
                surface.instance.truncate(8);
                surface.wind.truncate(8);
            }
            return Ok(plan);
        }
        Ok(match level {
            GameLevel::Full => plan,
            GameLevel::Game => lod::reduce(&p, &plan, 0.12),
            GameLevel::Mobile => lod::reduce(&p, &plan, 0.028),
        })
    }

    fn reference_specimen(&self) -> Result<procgena_specimen::Specimen, String> {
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
