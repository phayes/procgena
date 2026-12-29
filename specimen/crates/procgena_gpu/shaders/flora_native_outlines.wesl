// Leaf outlines that belong to one species or a few close relatives, such as the southern
// beeches and tree daisies of New Zealand. They work from the top of the stalk (`f = 0`) to
// the tip (`f = 1`).
//
// Most have a few coarse teeth. `src/flora_maps/outlines.rs` lists how many each species has
// and where they start, so that the leaves cut from triangles can follow them.
import package::flora_paint_common::{p, PI};

// The first of these outlines in `p.form`, in the order of `OUTLINES` in
// `src/flora_maps/outlines.rs`.
const NATIVE_FORM: u32 = 26u;
const RED_BEECH: u32 = NATIVE_FORM;
const HARD_BEECH: u32 = 27u;
const MOUNTAIN_BEECH: u32 = 28u;
const BLACK_BEECH: u32 = 29u;
const CELERY: u32 = 30u;
const TOATOA: u32 = 31u;
const REWAREWA: u32 = 32u;
const SLIM: u32 = 33u;
const RANGIORA: u32 = 34u;
const FEROX: u32 = 35u;
const AKIRAHO: u32 = 36u;
const HOLLY: u32 = 37u;
const KAIKOMAKO: u32 = 38u;
const NEINEI: u32 = 39u;

// Whether the leaf has one of the outlines in this file.
fn native_form() -> bool {
    return p.form >= NATIVE_FORM;
}

// Position in the row of teeth on the edge at `side` (-1 or 1), for a spot at fraction `f` of
// the leaf and distance `x` from its central vein. A tooth starts at every whole number.
fn native_phase(f: f32, x: f32, side: f32, variant: f32) -> f32 {
    let start = p.native_side * side + p.native_variant * variant + p.native_start;
    return p.native_teeth * f - p.native_lean * x + start;
}

// Fraction `f` of the leaf at which `native_phase` reaches `phase`.
fn native_fraction(phase: f32, x: f32, side: f32, variant: f32) -> f32 {
    return (phase - native_phase(0.0, x, side, variant)) / p.native_teeth;
}

// Lowest point of the blade at distance `x` from the central vein.
fn native_foot(x: f32) -> f32 {
    return select(0.0, 0.02 + 0.06 * exp(-5.0 * x), p.form == RANGIORA);
}

// Distance from the central vein to the edge. The arguments are those of `native_phase`.
fn native_width(f: f32, x: f32, side: f32, variant: f32) -> f32 {
    let phase = native_phase(f, x, side, variant);
    let tooth = fract(phase);
    switch p.form {
        case RED_BEECH {
            // Broad, with a few deep, sharp teeth that point forward.
            let body = 0.93 * arch(f, 0.5) * (1.12 - 0.26 * f);
            let depth = (0.24 + 0.05 * sin(5.0 * f + variant)) * saturate(6.0 * f) * (1.05 - 0.3 * f);
            return body * (1.0 - depth * tooth);
        }
        case HARD_BEECH {
            // A blunt tip and shallow, rounded teeth.
            let body = 0.92 * arch(0.02 + 0.93 * f, 0.44) * (0.95 + 0.12 * f);
            return body * (1.0 - 0.105 * (1.0 - arch(tooth, 0.7)) * saturate(5.0 * f));
        }
        case MOUNTAIN_BEECH {
            // A small heart-based triangle drawn out to a point.
            let fall = raised((f - 0.12) / 0.88, 1.45);
            return 0.94 * raised(f / 0.16, 0.5) * raised(1.0 - fall, 0.92);
        }
        case BLACK_BEECH {
            return 0.93 * arch(f, 0.37);
        }
        case CELERY {
            // A wedge with a narrow foot and a lobed outer edge.
            let wedge = 0.97 * raised(f / (0.66 + 0.04 * side), 1.12);
            let top = 0.97 * raised((1.0 - f) / 0.3, 0.55);
            return min(wedge, top) * (1.0 - 0.46 * raised(tooth, 1.3) * saturate((f - 0.24) * 4.0));
        }
        case TOATOA {
            // A thick wedge with blunt, shallow lobes.
            let body = 0.95 * raised(f / 0.64, 0.95) * raised((1.0 - f) / 0.36, 0.42);
            let gap = 0.5 - 0.5 * cos(2.0 * PI * phase);
            return body * (1.0 - 0.24 * gap * gap * saturate((f - 0.34) * 5.0));
        }
        case REWAREWA {
            // A stiff strap with coarse, blunt saw teeth.
            let body = 0.94 * raised(f / 0.2, 0.75) * raised((1.0 - f) / 0.17, 0.52);
            return body * (1.0 - 0.25 * tooth * saturate((f - 0.08) * 7.0));
        }
        case SLIM {
            return max(0.03, 0.5 * arch(0.04 + 0.96 * f, 0.62) * (0.8 + 0.36 * f));
        }
        case RANGIORA {
            // Shallow, angular lobes make a wavy polygon of a big, soft leaf.
            let lobe = select((1.0 - tooth) / 0.38, tooth / 0.62, tooth < 0.62);
            let body = 0.95 * arch(0.05 + 0.95 * f, 0.52) * (1.2 - 0.46 * f);
            return body * (0.84 + 0.16 * sin(1.57 * lobe));
        }
        case FEROX {
            // A stiff ruler with a few coarse hooks that point back to the stem, and a club
            // near its tip.
            let hooked = f > 0.07 && f < 0.95;
            let hook = select(0.0, max(0.0, 1.0 - 2.5 * tooth) * (0.55 + 0.45 * f), hooked);
            return ferox_body(f) + min(0.36, 0.52 * hook);
        }
        case AKIRAHO {
            let wave = sin(22.0 * f + 1.6 * variant + select(1.9, 0.0, side > 0.0));
            return 0.95 * arch(0.03 + 0.97 * f, 0.42) * (1.0 + 0.02 * wave);
        }
        case HOLLY {
            // Sharp spines stand between shallow scoops.
            let cusp = abs(2.0 * tooth - 1.0);
            let body = arch(0.05 + 0.95 * f, 0.55) * (1.1 - 0.42 * f);
            return 0.9 * body * (0.72 + 0.34 * raised(cusp, 2.6));
        }
        case KAIKOMAKO {
            // Broadest above the middle, with a few blunt teeth near the tip.
            let notched = f > 0.52 && f < 0.95;
            let notch = select(0.0, raised(abs(cos(PI * phase)), 7.0), notched);
            return 0.95 * arch(0.03 + 0.95 * raised(f, 1.35), 0.62) * (1.0 - 0.2 * notch);
        }
        case NEINEI {
            // A broad base that clasps the stem, then one long taper to a thread.
            return max(0.035, 0.94 * raised(1.0 - f, 0.86) * (0.86 + 0.42 * f));
        }
        case default {
            return 0.0;
        }
    }
}

// The same for a toothed lancewood's leaf without its hooks.
fn ferox_body(f: f32) -> f32 {
    let off = (f - 0.9) / 0.09;
    let club = 0.2 * exp(-off * off);
    return (0.32 + 0.1 * f + club) * raised(14.0 * f, 0.5) * raised(16.0 * (1.0 - f), 0.6);
}

// `t` limited to 0 to 1 and raised to `power`.
fn raised(t: f32, power: f32) -> f32 {
    return pow(clamp(t, 1e-12, 1.0), power);
}

// An arch that is 0 at `t = 0` and 1, and 1 halfway. Small powers make it squarer.
fn arch(t: f32, power: f32) -> f32 {
    return raised(sin(PI * saturate(t)), power);
}
