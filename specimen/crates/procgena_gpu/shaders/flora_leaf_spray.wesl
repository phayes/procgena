// Leaves that grow in the same arrangement everywhere on a plant: a compound leaf, a tuft or a
// leafy twig. Each picture of the plant's leaves shows a whole one, and so does each model cut
// from triangles. Both take the places of the leaves from `spray_leaf`.
//
// Lengths are fractions of the length of the whole spray, and angles are in radians from its
// long axis, positive to the right.

import package::flora_paint_common::p;

// Values of `p.spray.form`.
const SINGLE_LEAF: u32 = 1u;
const PINNATE: u32 = 2u;
const TUFT: u32 = 3u;
const TWIG: u32 = 4u;
const PALMATE: u32 = 5u;

// One leaf of a spray.
struct SprayLeaf {
    // Where it grows on the twig.
    foot: f32,
    angle: f32,
    length: f32,
    half: f32,
    // How far it turns out of the plane of the picture, in radians around the twig.
    roll: f32,
}

// Leaf `i` of the spray in picture `tile`, in painting order.
fn spray_leaf(i: u32, tile: u32) -> SprayLeaf {
    let odd = tile % 2u;
    let hand = select(-1.0, 1.0, (i + odd) % 2u == 1u);
    let roll = spray_random(i, odd, 1u) - 0.5;
    let vary = spray_random(i, odd, 2u);
    let t = f32(i) / max(1.0, f32(p.spray.count - 1u));
    let along = mix(p.spray.first, p.spray.last, t);
    switch p.spray.form {
        case PINNATE {
            if i + 1u == p.spray.count {
                let end = min(0.965 - p.spray.last, 1.12 * p.spray.length);
                return SprayLeaf(p.spray.last + 0.02, select(-0.05, 0.05, odd == 1u), end, 1.1 * p.spray.half, 0.0);
            }
            let side = select(-1.0, 1.0, i % 2u == 1u);
            let pair = f32(i / 2u) / max(1.0, f32((p.spray.count - 1u) / 2u - 1u));
            let size = (0.86 + 0.14 * sin(3.14159265 * (0.25 + 0.6 * pair))) * (0.95 + 0.1 * vary);
            let foot = mix(p.spray.first, p.spray.last, pair) + 0.012 * side;
            return SprayLeaf(foot, side * (p.spray.angle - 0.2 * pair), p.spray.length * size, p.spray.half * size, 0.16 * roll);
        }
        case TUFT {
            // The lowest leaves spread the furthest.
            let size = (1.0 - 0.3 * t) * (0.92 + 0.16 * vary);
            let angle = hand * p.spray.angle * (1.0 - 0.93 * t) + 0.12 * (spray_random(i, odd, 3u) - 0.5);
            return SprayLeaf(along, angle, p.spray.length * size, p.spray.half * (0.5 + 0.5 * size), 2.2 * roll);
        }
        case TWIG {
            let size = (1.0 - 0.16 * t) * (0.86 + 0.24 * vary);
            var angle = hand * (p.spray.angle - 0.32 * t) * (0.86 + 0.3 * spray_random(i, odd, 3u));
            if i + 1u == p.spray.count {
                angle = 0.12 * hand;
            }
            return SprayLeaf(along, angle, p.spray.length * size, p.spray.half * size, 1.1 * roll);
        }
        case PALMATE {
            let turn = 2.0 * t - 1.0 + select(-0.05, 0.05, odd == 1u);
            let size = (1.0 - 0.36 * turn * turn) * (0.95 + 0.1 * vary);
            return SprayLeaf(p.spray.hub, turn * p.spray.angle, p.spray.length * size, p.spray.half * (0.45 + 0.55 * size), 0.0);
        }
        case default {
            return SprayLeaf(0.0, 0.0, p.spray.length, p.spray.half, 0.0);
        }
    }
}

// Half the width of a leaf at fraction `t` of its length, as a share of its widest place.
fn spray_width(t: f32) -> f32 {
    let blade = (t - p.spray.stalk) / (1.0 - p.spray.stalk);
    if blade <= 0.0 || blade >= 1.0 {
        return 0.0;
    }
    return pow(max(1e-12, sin(3.14159265 * pow(blade, p.spray.belly))), p.spray.round);
}

// How far leaf `i` bows to one side at fraction `t` of its length.
fn spray_bow(leaf: SprayLeaf, i: u32, t: f32) -> f32 {
    return leaf.length * 0.07 * (spray_random(i, 0u, 4u) - 0.5) * sin(3.14159265 * t);
}

// A random number from 0 to 1 for leaf `i` of a picture. `draw` picks one of several.
fn spray_random(i: u32, tile: u32, draw: u32) -> f32 {
    var x = ((i + 1u) * 0x9e3779b1u) ^ ((tile * 8u + draw) * 0x85ebca77u);
    x = (x ^ (x >> 15u)) * 0xc2b2ae3du;
    x = (x ^ (x >> 13u)) * 0x27d4eb2fu;
    return f32((x ^ (x >> 16u)) >> 8u) / 16777216.0;
}
