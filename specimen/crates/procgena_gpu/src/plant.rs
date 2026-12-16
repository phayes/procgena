//! One seed and two appearance records. Compute chooses the accent, grows
//! each crown and retains original branch identifiers at both levels.
use super::{Specimen, plan::*};
use procgena_plant::{PlantArrangement, PlantParams, PlantRecipe, Srgb, detail::drawn_children};

fn linear(s: Srgb) -> [f32; 3] {
    s.0.map(|f| {
        if f <= 0.04045 {
            f / 12.92
        } else {
            ((f + 0.055) / 1.055).powf(2.4)
        }
    })
}

fn appearance(o: &PlantParams, out: &mut Plan) {
    let (lo, hi) = o.height_range();
    out.data.extend([
        [lo, hi, o.width, o.lean],
        [0., o.stems_per_plant as f32, o.head_length, o.head_width],
        rgb(linear(o.head_color), o.root_occlusion),
    ]);
    for segment in [o.segment, o.levels[0].segment, o.levels[1].segment] {
        out.data.extend([
            [segment.profile, segment.droop, segment.twist, segment.fold],
            rgb(linear(segment.root_color), 0.),
            rgb(linear(segment.tip_color), 0.),
        ]);
    }
    for l in o.levels {
        let opposite = l.arrangement == PlantArrangement::Opposite;
        out.data.extend([
            [
                drawn_children(l.count, opposite) as f32,
                f32::from(!opposite),
                l.attachment_start,
                l.length_envelope,
            ],
            [l.length, l.width, l.angle, l.spread],
        ]);
    }
}

pub fn plan(s: &Specimen, out: &mut Plan, reduced: bool) -> Result<(), String> {
    let p = s.options::<PlantRecipe>()?;
    out.materials.roughness = Some(1. - p.specular.clamp(0., 1.));
    out.materials.translucency = p.translucency;
    out.data.extend([
        [
            p.crowns_per_clump as f32,
            p.clump_radius,
            p.tufts,
            p.tuft_size,
        ],
        [
            f32::from_bits(p.default_seed),
            p.accent.share,
            f32::from(reduced),
            0.,
        ],
    ]);
    appearance(&p, out);
    appearance(&p.accent_plant(), out);
    // Reserve the all-branched case. The GPU publishes the smaller count
    // after selection, retaining the same slots for repeated seeds.
    let [a, b] = p
        .levels
        .map(|l| drawn_children(l.count, l.arrangement == PlantArrangement::Opposite));
    let stems = p.stems_per_plant * p.crowns_per_clump;
    out.count = stems
        * if reduced {
            7 + a.min(8) * (1 + b.min(8))
        } else {
            15 + a * (if b == 0 { 7 } else { 3 } + b * 5)
        };
    out.growth = Some(Growth {
        kernel: Kernel::Plant,
        groups: p.crowns_per_clump.div_ceil(64),
        patches: stems * (1 + a * (1 + b)),
        words: p.crowns_per_clump * 17,
    });
    Ok(())
}
