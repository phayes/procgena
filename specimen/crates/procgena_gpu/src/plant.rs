//! One native plant crown, with full near-detail strips and no field wind.
//! Branch attachment and all strip vertices are evaluated by the shader.
use super::{Specimen, plan::*};
use procgena_plant::{PlantArrangement, PlantPreset, Srgb};
fn linear(s: Srgb) -> [f32; 3] {
    s.0.map(|f| {
        if f <= 0.04045 {
            f / 12.92
        } else {
            ((f + 0.055) / 1.055).powf(2.4)
        }
    })
}
pub fn plan(s: &Specimen, out: &mut Plan) -> Result<(), String> {
    let o = s.options::<PlantPreset>()?;
    out.materials.roughness = Some(1. - o.specular.clamp(0., 1.));
    out.materials.translucency = o.translucency;
    let (lo, hi) = o.height_range();
    out.data.extend([
        [lo, hi, o.width, o.lean],
        [
            f32::from_bits(o.default_seed),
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
    for l in o.levels {
        out.data.extend([
            [
                l.count as f32,
                f32::from(l.arrangement == PlantArrangement::Alternate),
                l.attachment_start,
                l.length_envelope,
            ],
            [l.length, l.width, l.angle, l.spread],
        ]);
    }
    let [first, second] = o.levels.map(|l| l.count);
    for stem in 0..o.stems_per_plant {
        let mut strip = |part: u32, index, rows| {
            out.patch(BLADE, [part, stem * 1024 + index], [1, rows], END);
        };
        strip(1, 0, 8);
        for i in 0..first {
            strip(2, i, if second > 0 { 2 } else { 4 });
            for j in 0..second {
                strip(3, i * 32 + j, 3);
            }
        }
    }
    Ok(())
}
