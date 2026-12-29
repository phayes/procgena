// Bark texture recipes, whose cracks, contrast and colours are all adjustable, and the relief
// that bark gives to a trunk.
//
// The patterns 19 to 27 start from ProcThreeTree's bark-patterns.js. Recipes for furrowed and
// scaly bark use the shapes in `flora_bark_forms.wesl`, as species do.
import package::flora_bark::finish_bark;
import package::flora_bark_fields::{
    bark_fields, fracture, BarkSample, Fractures, structure_period, field_noise, cut, ridge,
};
import package::flora_bark_forms::sample_bark;
import package::flora_paint_common::{p, Texel, noise, cells};

// Whether a texture recipe picks one of the patterns below.
fn has_treatment() -> bool {
    return p.pattern >= 19u && p.pattern <= 27u;
}

// Long splits that cross into a net, or that short cracks divide into blocks.
fn fractured(base: BarkSample) -> BarkSample {
    var s = base;
    let block = p.pattern == 26u;
    var f = Fractures(
        16.0, 6.0, 23.0, 0.245, 0.28, 0.93, 2.0, 0.41, 0.8, 0.97, 32.0, 0.105, 0.64, 0.2, 0.18,
    );
    if block {
        f = Fractures(
            10.0, 7.0, 23.0, 0.235, 0.91, 1.22, 0.0, 0.41, 0.54, 0.63, 19.0, 0.15, 0.82, 0.2, 0.18,
        );
    }
    let c = fracture(s, f);
    s.groove = saturate(2.0 * p.cracks * c.channel);
    s.relief = s.scar + c.lift + 0.18 * (s.face - 0.5) - 0.64 * s.groove;
    s.stain = 0.17 * s.grain + 0.12 * s.drift + 0.12 * c.splinter
        + select(0.0, 0.23 * (c.crossing - 0.5), block);
    s.fleck = c.check * f.checks;
    return s;
}

fn bark_structure(uv: vec2f) -> BarkSample {
    var s = bark_fields(uv);
    let pos = s.position;
    var channel = 0.0;
    var lift = 0.0;
    switch p.pattern {
        case 19u: { // Fibrous
            let seam = cells(pos, structure_period(31.0), structure_period(3.0));
            let fibres = field_noise(pos + vec2f(0.002 * s.grit, 0.0), 64.0, 9.0);
            let loose = cut(fibres - 0.53, 0.24);
            channel = saturate(0.35 * cut(seam, 0.2) + 0.37 * loose);
            lift = 0.29 * (fibres - 0.5) + 0.09 * s.face;
            s.stain = 0.14 * s.face;
        }
        case 20u: { // Fine grain
            let crack = cells(pos, structure_period(28.0), structure_period(9.0));
            let slit = field_noise(uv + vec2f(0.0, 0.01 * s.grain), 28.0, 118.0);
            let dash = saturate((slit - 0.78) * 8.0);
            channel = 0.39 * cut(crack, 0.16) * saturate(0.58 + 0.93 * s.drift) + 0.19 * dash;
            lift = 0.09 * s.grain + 0.051 * s.chip;
            s.stain = -0.2 * dash + 0.12 * s.grain + 0.19 * (s.face - 0.5);
        }
        case 21u: { // Banded
            let q = uv + vec2f(0.0, 0.016 * s.drift + 0.006 * s.grain + 0.002 * s.grit);
            let mark = field_noise(q, 21.0, 109.0);
            let dash = saturate((mark + 0.039 * s.grit - 0.703) * 9.0);
            let lip = cut(mark - 0.694, 0.091);
            let stripe = field_noise(q, 3.0, 31.0) - 0.5;
            channel = 0.38 * dash;
            let strength = 2.0 * p.cracks;
            lift = strength * 0.13 * lip + 0.12 * stripe + 0.06 * s.grain;
            s.stain = mix(0.55, 0.136, saturate(strength)) * stripe
                + strength * (0.17 * lip - 0.26 * dash);
            s.fleck = strength * lip;
        }
        case 22u: { // Four stages of peeling bark
            let flake = field_noise(pos, 26.0, 19.0) - 0.5;
            let age = field_noise(pos, 9.0, 6.0) + 0.21 * s.chip + 0.12 * s.grit + 0.34 * flake;
            let stage = saturate(age) * 3.99;
            let lip = cut(ridge(stage), 0.22);
            s.fleck = floor(stage) / 3.0;
            channel = 0.133 * lip;
            lift = 0.129 * s.fleck + 0.065 * lip;
            s.stain = 0.24 * (s.fleck - 0.5) + 0.12 * s.drift;
        }
        case 23u, 24u: { // Smooth and lenticel
            let q = pos + vec2f(0.0, -0.048 * s.grain - 0.012 * s.chip + 0.01 * s.drift);
            let lines = field_noise(q, 24.0, 90.0);
            let pore = saturate((lines + 0.08 * s.grit - 0.7) * 8.0);
            let rim = cut(lines - 0.7, 0.092);
            let strength = select(1.0, 0.17, p.pattern == 23u);
            lift = strength * (0.1 * rim + 0.071 * noise(q, 6u, structure_period(148.0)))
                + 0.065 * s.grain;
            channel = 0.46 * pore * strength;
            s.stain = 0.12 * s.drift - 0.22 * pore * strength;
        }
        case 25u, 26u: { return fractured(s); }
        default: { // Horizontal
            let line = field_noise(pos + vec2f(0.0, 0.012 * s.drift), 9.0, 57.0) + 0.09 * s.grit;
            channel = 0.74 * cut(line - 0.52, 0.16) * saturate(0.52 + 1.68 * s.grain + s.chip);
            lift = 0.085 * s.grain + 0.14 * s.chip;
            s.stain = 0.21 * s.drift - 0.13 * channel;
        }
    }
    s.groove = saturate(2.0 * p.cracks * channel);
    s.relief = s.scar + lift - 0.56 * s.groove + 0.1 * (s.face - 0.5);
    return s;
}

fn paint_bark_finish(uv: vec2f) -> Texel {
    let pixel = vec2u(fract(uv) * f32(p.size));
    return finish_bark(pixel, uv, bark_structure(uv));
}

// How far the bark lifts the surface of the trunk at `uv`. The same relief supplies the
// normal map.
fn relief(uv: vec2f) -> f32 {
    if has_treatment() { return bark_structure(uv).relief; }
    // Smooth bark is too shallow to show in the outline of a trunk.
    if p.bark_form.displaces == 0u { return 0.0; }
    return sample_bark(uv, 0.0).relief;
}
