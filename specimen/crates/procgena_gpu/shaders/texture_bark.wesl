// Periodic treatments from ProcThreeTree's bark-patterns.js.
import package::flora_bark::{bark_fields, BarkSample, structure_period, cut, ridge, finish_bark};
import package::flora_paint_common::{p, Texel, noise, cells};

fn fractured(base: BarkSample) -> BarkSample {
    var s = base;
    let net = p.pattern == 25u;
    let columns = structure_period(select(10.0, 16.0, net));
    let forks = structure_period(23.0);
    let rows = structure_period(select(7.0, 6.0, net));
    let rough = select(1.22, 0.93, net);
    let checks = select(0.91, 0.28, net);
    let pos = s.position;
    let splinter = noise(pos, 83u, 14u) - 0.5;
    let ragged = rough * (0.15 * s.chip + 0.078 * s.grit + 0.16 * splinter);
    let bend = noise(pos, columns, rows) - 0.5;
    let lean = select(0.0, 2.0 * pos.y, net);
    let axis = pos.x * f32(columns) + 0.94 * bend + ragged + lean + 0.33 * s.grain;
    let gap = abs(axis - round(axis));
    let width = select(0.235, 0.245, net)
        * (1.13 + 0.78 * s.grain + 0.52 * s.chip + 0.6 * splinter);
    let opening = saturate(0.78 + 1.55 * (s.face - 0.5) + 0.75 * s.chip);
    let seam = cut(gap, width) * opening;
    let lip = cut(gap - width, width) * opening;
    let fork = pos.x * f32(forks) - lean + 1.54 * s.grain - 0.83 * bend + ragged;
    let branch = cut(ridge(fork), 0.41)
        * saturate(select(0.54, 0.8, net) - 1.23 * (s.face - 0.5) + 0.62 * s.chip);
    let transverse = noise(pos + vec2f(0.0, 0.016 * bend), columns, select(19u, 32u, net))
        + 0.097 * s.grit + 0.09 * splinter;
    let check = cut(transverse - 0.48, select(0.15, 0.105, net))
        * saturate(select(0.82, 0.64, net) + 1.08 * s.chip - 0.63 * s.grain);
    let split = max(max(seam, select(0.63, 0.97, net) * branch), checks * check);
    let chips = cut(splinter + 0.19 * s.grit, 0.127) * saturate(0.5 + s.grain + s.chip);
    s.groove = saturate(2.0 * p.cracks * saturate(split + 0.2 * chips));
    let lift = 0.18 * lip + 0.23 * splinter + 0.19 * bend + 0.17 * rough * s.chip;
    s.relief = s.scar + lift + 0.18 * (s.face - 0.5) - 0.64 * s.groove;
    s.stain = 0.17 * s.grain + 0.12 * s.drift + 0.12 * splinter
        + select(0.23 * (transverse - 0.5), 0.0, net);
    s.fleck = check * checks;
    return s;
}

fn field_noise(pos: vec2f, w: f32, h: f32) -> f32 {
    return noise(pos, structure_period(w), structure_period(h));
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
            channel = 0.35 * cut(seam, 0.2) + 0.37 * loose;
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
            s.stain = mix(0.55, 0.136, saturate(strength)) * stripe + strength * (0.17 * lip - 0.26 * dash);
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
