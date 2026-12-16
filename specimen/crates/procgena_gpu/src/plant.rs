//! A clump of crowns at rest, at full or reduced detail.
//! Branch attachment and all strip vertices are evaluated by the shader.
use super::{Specimen, plan::*};
use procgena_plant::{
    PlantArrangement, PlantRecipe, Srgb,
    detail::{CHILD_ROWS, GRANDCHILD_ROWS, PLANT_ROWS, drawn_children, mid_child, mid_children},
};
fn linear(s: Srgb) -> [f32; 3] {
    s.0.map(|f| {
        if f <= 0.04045 {
            f / 12.92
        } else {
            ((f + 0.055) / 1.055).powf(2.4)
        }
    })
}
pub fn plan(s: &Specimen, out: &mut Plan, reduced: bool) -> Result<(), String> {
    let plant = s.options::<PlantRecipe>()?;
    out.materials.roughness = Some(1. - plant.specular.clamp(0., 1.));
    out.materials.translucency = plant.translucency;
    let lod = usize::from(reduced);
    let tint =
        procgena_core::hash::unit_float(procgena_core::hash::pcg(plant.default_seed ^ 0x5bc0));
    for (root, crown) in plant.crowns(plant.default_seed).enumerate() {
        let o = if crown.is_accent(plant.accent.share) {
            plant.accent_plant()
        } else {
            plant
        };
        let paired = o
            .levels
            .map(|l| l.arrangement == PlantArrangement::Opposite);
        let counts: [u32; 2] =
            std::array::from_fn(|i| drawn_children(o.levels[i].count, paired[i]));
        let rows = if reduced && counts[0] == 0 {
            3
        } else {
            PLANT_ROWS[lod]
        };
        let child_rows = CHILD_ROWS[usize::from(counts[1] > 0)][lod];
        let kept = if reduced {
            counts.map(mid_children)
        } else {
            counts
        };
        let original = |level: usize, k| {
            if reduced {
                mid_child(k, counts[level], paired[level])
            } else {
                k
            }
        };
        // Each patch points to the start of this crown's data. Keep the
        // original branch IDs across detail changes for attachment and picking.
        for stem in 0..o.stems_per_plant {
            let id = root as u32 * o.stems_per_plant + stem;
            let mut strip = |part, index, rows| {
                // The frame normal is across x tangent.
                out.patch(BLADE, [part, id * 1024 + index], [1, rows], END | FLIP);
            };
            strip(1, 0, rows);
            for a in 0..kept[0] {
                let i = original(0, a);
                strip(2, i, child_rows);
                for b in 0..kept[1] {
                    strip(3, i * 32 + original(1, b), GRANDCHILD_ROWS[lod]);
                }
            }
        }
        let (lo, hi) = o.height_range();
        out.data.extend([
            [lo, hi, o.width, o.lean],
            [
                f32::from_bits(crown.seed),
                o.stems_per_plant as f32,
                o.head_length,
                o.head_width,
            ],
            rgb(linear(o.head_color), o.root_occlusion),
        ]);
        for segment in [o.segment, o.levels[0].segment, o.levels[1].segment] {
            out.data.extend([
                [segment.profile, segment.droop, segment.twist, segment.fold],
                rgb(linear(segment.root_color), 0.),
                rgb(linear(segment.tip_color), 0.),
            ]);
        }
        // Match mid_cover in the field shader. Leaflets compensate for
        // both missing twigs and missing leaves.
        let mut ratio = 1.;
        for (i, l) in o.levels.into_iter().enumerate() {
            ratio *= counts[i] as f32 / kept[i].max(1) as f32;
            let cover = if reduced { (0.85 * ratio).min(2.4) } else { 1. };
            out.data.extend([
                [
                    counts[i] as f32,
                    f32::from(l.arrangement == PlantArrangement::Alternate),
                    l.attachment_start,
                    l.length_envelope,
                ],
                [l.length, l.width * cover, l.angle, l.spread],
            ]);
        }
        out.data
            .push([crown.offset.x, crown.offset.y, crown.facing, tint]);
    }
    Ok(())
}
