// Marks that set the leaves of some species apart: blotches, pale ribs, spots, and the holes
// that caterpillars eat. `src/flora_maps/outlines.rs` says which species have which.
import package::flora_native_outlines::{ferox_body, native_phase};
import package::flora_paint_common::{p, rand, PI};

// Values of `p.marks`, in the order of `MARKS` in `src/flora_maps/outlines.rs`.
const HOROPITO: u32 = 1u;
const KAWAKAWA: u32 = 2u;
const SLIM: u32 = 3u;
const RANGIORA: u32 = 4u;
const FEROX: u32 = 5u;
const AKIRAHO: u32 = 6u;
const HOLLY: u32 = 7u;
const KAIKOMAKO: u32 = 8u;
const NEINEI: u32 = 9u;

// How the marks change the colour of one spot on a leaf.
struct Mark {
    // Colour of the mark, and how much of it covers the leaf's own (0 to 1).
    tint: vec3f,
    amount: f32,
    // Multiplies the brightness.
    light: f32,
}

// The mark at distance `x` from the central vein and fraction `f` of the leaf. `side` is -1
// or 1, `outline` the distance from the vein to the edge and `variant` the picture's number.
fn leaf_mark(x: f32, side: f32, f: f32, outline: f32, variant: f32) -> Mark {
    switch p.marks {
        case HOROPITO {
            // Crimson blotches spread inwards from the edge.
            let at = vec2f(x * side, f);
            let coarse = blotches(at * vec2f(3.1, 5.2) + vec2f(7.0, 3.0 * variant), 1u);
            let fine = blotches(at * vec2f(8.0, 13.0) + vec2f(9.0, 0.0), 5u + u32(variant));
            let rim = saturate((x / max(0.05, outline) - 0.62) * 2.4);
            let share = select(-0.12, 0.11, fract(0.5 * variant) > 0.0);
            let cover = 0.62 * coarse + 0.38 * fine + 0.36 * rim + share;
            return Mark(vec3f(0.72, 0.13, 0.17), 0.92 * saturate((cover - 0.68) * 7.0), 1.0);
        }
        case KAWAKAWA {
            // Pale ribs that spread from the stalk.
            let angle = atan2(x, f - 0.14);
            let reach = length(vec2f(x, f - 0.14));
            let middle = min(abs(angle), abs(angle - 0.42 - 0.12 * reach));
            let outer = min(abs(angle - 0.92 - 0.2 * reach), abs(angle - 1.55));
            let rib = exp(-min(middle, outer) * reach * 46.0);
            return Mark(vec3f(0.76, 0.82, 0.44), 0.55 * rib * saturate(1.3 - reach), 1.0);
        }
        case SLIM {
            // The tips of young leaves flush red.
            let flush = select(0.0, 0.4 * saturate(1.6 * f - 0.7), variant == 3.0);
            return Mark(vec3f(0.78, 0.68, 0.34), max(0.5 * exp(-60.0 * x), flush), 1.0);
        }
        case RANGIORA {
            return Mark(vec3f(0.78, 0.82, 0.62), 0.5 * exp(-34.0 * x), 1.0);
        }
        case FEROX {
            // An orange rib, and pale spots beside each hook.
            let rib = saturate((0.135 - x) * 14.0);
            if rib > 0.0 {
                return Mark(vec3f(0.72, 0.42, 0.13), 0.9 * rib, 1.0);
            }
            let step = fract(native_phase(f, x, side, variant));
            let along = saturate((0.36 - 6.0 * abs(step - 0.72)) * 4.0);
            let spot = along * saturate((x - 0.45 * ferox_body(f)) * 9.0);
            return Mark(vec3f(0.63, 0.6, 0.42), 0.75 * spot, 1.0);
        }
        case AKIRAHO {
            // Light and shade on a crisp wave.
            let wave = sin(22.0 * f + 1.6 * variant + select(1.9, 0.0, side > 0.0));
            return Mark(vec3f(0.8, 0.82, 0.5), 0.5 * exp(-26.0 * x), 1.0 + 0.2 * wave * pow(x, 1.6));
        }
        case HOLLY {
            let phase = native_phase(f, x, side, variant);
            let cusp = abs(2.0 * fract(phase) - 1.0);
            let rib = phase - 1.4 * x;
            let vein = max(0.6 * exp(-30.0 * x), 0.2 * exp(-16.0 * abs(rib - round(rib))));
            return Mark(vec3f(0.82, 0.86, 0.68), vein, 1.0 + 0.26 * (cusp - 0.45) * x);
        }
        case KAIKOMAKO {
            return Mark(vec3f(0.78, 0.84, 0.42), 0.6 * exp(-30.0 * x), 1.0);
        }
        case NEINEI {
            // Red-brown towards the tip, and fine lengthwise grooves.
            let old = select(0.0, 0.24, variant == 1.0);
            let light = 1.12 - 0.2 * abs(sin(17.0 * x)) * (1.0 - f);
            return Mark(vec3f(0.52, 0.2, 0.13), 0.6 * saturate((f - 0.62) * 2.2) + old, light);
        }
        case default {
            return Mark(vec3f(0.0), 0.0, 1.0);
        }
    }
}

// Smooth random numbers from 0 to 1 that change over a distance of about 1. `layer` picks one
// of several independent patterns, up to 15.
fn blotches(at: vec2f, layer: u32) -> f32 {
    let cell = floor(at);
    let within = at - cell;
    let s = within * within * (3.0 - 2.0 * within);
    // Leaves span fewer than 64 cells on either side of the origin.
    let id = vec2u(vec2i(cell) + 64);
    let low = mix(blotch(id, layer), blotch(id + vec2u(1u, 0u), layer), s.x);
    let high = mix(blotch(id + vec2u(0u, 1u), layer), blotch(id + vec2u(1u, 1u), layer), s.x);
    return mix(low, high, s.y);
}
fn blotch(id: vec2u, layer: u32) -> f32 {
    return rand(p.seed + 71u, (layer << 16u) + (id.y << 8u) + id.x);
}

// Number of holes in each kawakawa leaf.
const BITES: u32 = 9u;

// Hole `i` of the leaf in picture `variant`: its distance from the central vein, its
// fraction of the leaf's length and its rough radius. The holes of a leaf are listed by
// their distance from the top of the stalk.
fn bite(variant: f32, i: u32) -> vec3f {
    if fract(0.5 * variant) > 0.0 {
        return array<vec3f, BITES>(
            vec3f(0.2, 0.28, 0.035), vec3f(-0.2, 0.52, 0.035), vec3f(-0.38, 0.42, 0.075),
            vec3f(0.3, 0.56, 0.08), vec3f(0.52, 0.31, 0.09), vec3f(-0.6, 0.29, 0.055),
            vec3f(-0.21, 0.71, 0.05), vec3f(-0.5, 0.56, 0.085), vec3f(0.6, 0.5, 0.05),
        )[i];
    }
    return array<vec3f, BITES>(
        vec3f(-0.24, 0.24, 0.04), vec3f(0.2, 0.4, 0.04), vec3f(0.42, 0.27, 0.06),
        vec3f(-0.5, 0.34, 0.085), vec3f(-0.3, 0.6, 0.07), vec3f(0.27, 0.68, 0.055),
        vec3f(0.58, 0.47, 0.1), vec3f(0.46, 0.62, 0.045), vec3f(-0.62, 0.5, 0.05),
    )[i];
}

// How far a spot is from the ragged edge of `hole`, which `bite` gives: negative inside it.
// `across` is the spot's distance from the central vein, negative on the left.
fn bite_edge(hole: vec3f, across: f32, f: f32) -> f32 {
    let off = vec2f((across - hole.x) * 0.92, f - hole.y);
    let turn = atan2(off.y, off.x);
    let ragged = 1.0 + 0.3 * sin(2.0 * turn + 9.0 * hole.x) + 0.17 * sin(5.0 * turn + 21.0 * hole.y);
    return length(off) - 0.68 * hole.z * ragged;
}

// Whether a caterpillar has eaten this spot of a kawakawa leaf.
fn eaten(across: f32, f: f32, variant: f32) -> bool {
    if p.marks != KAWAKAWA {
        return false;
    }
    for (var i = 0u; i < BITES; i++) {
        if bite_edge(bite(variant, i), across, f) < 0.0 {
            return true;
        }
    }
    return false;
}
