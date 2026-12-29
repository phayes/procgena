// Fills the grids of a fruit or vegetable with vertices: skin and cut faces, then stalks and
// hairs, then leaves with shapes of their own. After ProcThreeTree 2.31.0, nature/produce.js.
// See fruit/LICENSE-TreeGen.
import package::produce_figure::{f, core, curve, kernel_place, rand, read, skin_point, PI, TAU, WEDGE,
    SLICE, BANANA_HAND, CABBAGE, BROCCOLI, GRAPES};
import package::produce_cut_shape::{bed, dish, has_bed, has_hole, hole, pierced, relief, wall_ends};
import package::produce_parts::{parts, verts, fates, rings, part_of, beyond, turned, rotation, direction,
    Part, Vert, BODY, FLANK, DISC, SOLID, CALYX, SCALE, LEEK_LEAF, CABBAGE_LEAF, KERNEL, WRAPS, LIMP, CARRIES,
    YIELDS};

// Dry brown, #8a6f4b in linear light.
const DRY=vec3f(0.2541521, 0.1589608, 0.0703601);

// A vertex of a grid: its row and column, and its place across and along.
struct Spot {
    row: u32,
    col: u32,
    // From 0 to 1. The last column of a closed grid repeats the first.
    u: f32,
    t: f32,
    uv: vec2f,
}
fn spot(p: Part, id: u32) -> Spot {
    let k = id - p.start;
    let row = k / (p.cols + 1u);
    let col = k % (p.cols + 1u);
    let u = f32(col) / f32(p.cols);
    let t = f32(row) / f32(p.rows);
    let last = (p.flags & WRAPS) != 0u && col == p.cols;
    return Spot(row, col, select(u, 0.0, last), t, p.cell.xy + p.cell.zw * vec2f(u, t));
}

// Moves a point of a single outline to its place in a heap. `w` is the height of the bud under
// it on a head of broccoli.
fn placed(p: Part, at: vec3f) -> vec4f {
    switch f.form {
        case BANANA_HAND: {
            // Y counts back from the crown. The neck is straight and the finger bends evenly.
            let along = vec3f(cos(p.c.x), 0.0, sin(p.c.x));
            let across = turned(rotation(along, p.c.y), vec3f(-sin(p.c.x), 0.0, cos(p.c.x)));
            let raise = cross(across, along);
            let s = (f.top - at.y) * p.b.w;
            let k = p.c.z;
            let dip = p.c.w;
            let a = dip + k * max(0.0, s - 2.4);
            let neck = min(s, 2.4);
            let out = neck * cos(dip) + (sin(a) - sin(dip)) / k;
            let fall = neck * sin(dip) + (cos(dip) - cos(a)) / k;
            return vec4f(p.b.xyz + along * (out + at.x * sin(a)) + raise * (at.x * cos(a) - fall)
                + across * at.z, 0.0);
        }
        case GRAPES: {
            let middle = vec3f(at.x, at.y - f.top / 2.0, at.z);
            return vec4f(turned(p.c, middle * p.b.w) + p.b.xyz, 0.0);
        }
        case CABBAGE: { return vec4f(at * p.b.x + vec3f(0.0, p.b.y, 0.0), 0.0); }
        case BROCCOLI: {
            let q = vec3f(at.x / 3.0, (at.y - 1.7) / 1.7, at.z / 3.0);
            let way = direction(q);
            // Buds stand on a spiral, each with a width and a height of its own.
            var lift = 0.0;
            for (var i = 0u; i < 34u; i++) {
                let y = 1.0 - (f32(i) + 0.5) / 26.0;
                let r = sqrt(max(0.0, 1.0 - y * y));
                let a = f32(i) * 2.39996323 + p.d.x;
                let wide = 0.33 + 0.12 * rand(f.seed + 402u, p.draw + 2u * i);
                let d = distance(way, vec3f(cos(a) * r, y, sin(a) * r)) / wide;
                if d < 1.0 {
                    let tall = 0.9 + 0.2 * rand(f.seed + 402u, p.draw + 2u * i + 1u);
                    lift = max(lift, tall * sqrt(1.0 - d * d));
                }
            }
            let below = q.y < 0.0;
            let grow = p.b.w * (0.8 + 0.24 * lift * select(1.0, 0.5, below));
            let size = vec3f(2.35, select(1.75, 0.9, below), 2.35);
            return vec4f(turned(p.c, way * size * grow) + p.b.xyz, lift);
        }
        default: { return vec4f(at, 0.0); }
    }
}

// The skin, and the faces that the knife left.
@compute @workgroup_size(64)
fn fill_skin(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= arrayLength(&verts) { return; }
    let p = parts[part_of(id.x)];
    if p.kind > DISC { return; }
    let g = spot(p, id.x);

    // Where to read the outline: this point's own first, then what a cut face needs beside it.
    let flank = p.kind == FLANK;
    let far = p.a.x > 0.0;
    let ring = p.kind == DISC && pierced();
    let walled = flank && f.cut == WEDGE && has_bed();
    var look = vec2f(g.u * p.a.x + p.a.y, p.a.z + p.a.w * g.t);
    var s = 1.0;
    if flank {
        look = vec2f(select(0.0, f.around, far), g.t);
        s = select(g.u, 1.0 - g.u, far);
    } else if p.kind == DISC {
        look = vec2f(g.u, p.a.y);
        s = select(g.t, 1.0 - g.t, far);
    }

    // A flank runs from the axis to the skin, and so does a disc.
    var axis = vec3f(0.0, read(p.a.y).y, 0.0);
    if walled {
        let ends = wall_ends();
        axis.y = mix(ends.x, ends.y, 0.5 - 0.5 * cos(PI * g.t));
    } else if flank {
        axis.y = core(g.t);
    }
    let middle = (read(f.start).y + read(f.end).y) / 2.0;

    var at = vec3f(0.0);
    var wall = 0.0;
    var reach = 0.0;
    for (var step = 0u; step < 3u; step++) {
        let skin = skin_point(look.x, look.y);
        if step == 0u {
            at = mix(axis, skin, s);
            if p.kind == BODY { break; }
            wall = length(skin.xz);
            let x = length(at.xz);
            if walled {
                // Both faces measure the same wall, so that they meet.
                look.x = select(f.around, 0.0, far);
                continue;
            }
            if ring {
                // Both faces turn into the hole and meet half way through.
                reach = min(0.94 * wall, hole(axis.y, wall, 0.0));
                if s * wall >= reach { break; }
                at = vec3f(skin.x, 0.0, skin.z) * reach / wall + axis;
                look.y = (f.start + f.end) / 2.0;
                continue;
            }
            let edge = min(1.0, (1.0 - s) * 9.0);
            if flank {
                let a = look.x * TAU;
                let out = vec3f(-sin(a), 0.0, -cos(a)) * select(-1.0, 1.0, far);
                at += out * relief(s, x, at.y) * edge;
            } else {
                var deep = dish(s, x, p.a.y) * edge;
                if f.cut == SLICE { deep = max(-0.4 * (read(f.end).y - read(f.start).y), deep); }
                at.y += select(-deep, deep, far);
            }
            break;
        }
        if ring {
            let half = length(skin.xz);
            let inner = min(0.94, hole(middle, half, 0.0) / half);
            let meet = vec3f(skin.x * inner, middle, skin.z * inner);
            at = mix(at, meet, 1.0 - s * wall / reach);
            break;
        }
        let x = length(at.xz);
        if step == 1u {
            // In a wedge the faces bend round the inner wall and meet in its middle.
            wall = min(wall, length(skin.xz));
            reach = min(0.94 * wall, max(0.0, bed(at.y, wall, 0.6)));
            if x >= reach { break; }
            let own = select(0.0, f.around, far);
            look.x = mix(own, f.around / 2.0, 1.0 - x / reach);
            continue;
        }
        let way = direction(vec3f(skin.x, 0.0, skin.z)) * reach;
        at = vec3f(way.x, at.y, way.z);
    }

    // Broccoli is darker between its buds and under its clusters.
    let stood = placed(p, curve(at));
    var tone = p.shade.x;
    if f.form == BROCCOLI {
        tone *= (0.46 + 0.56 * min(1.0, g.t * 1.7)) * (0.62 + 0.42 * stood.w);
    }
    verts[id.x] = Vert(stood.xyz, CARRIES, p.colours[0].xyz * tone, g.uv);
    if g.row == 0u && g.col == 0u { atomicStore(&fates[p.instance].live, 1u); }
}

// The colour of a solid. The numbers of `tint_kind` are those of `Tone` in src/produce/parts.rs.
fn tinted(p: Part, t: f32, u: f32, k: u32) -> vec3f {
    let first = p.colours[0];
    let to = p.colours[1];
    let end = p.colours[2];
    switch p.tint_kind {
        case 1u: {
            if t > end.w { return end.xyz; }
            return mix(first.xyz, to.xyz, pow(t, 1.2));
        }
        case 2u: {
            let green = mix(first.xyz, to.xyz, min(1.0, t * 5.0 + 0.25));
            return mix(green, end.xyz, 5.25 * max(0.0, t - 0.86)) * (0.72 + 0.4 * t);
        }
        case 3u: {
            if t > end.w { return end.xyz; }
            let green = mix(first.xyz, to.xyz, min(1.0, 1.6 * t));
            return mix(green, DRY, 0.5 * max(0.0, t - 0.55)) * (0.92 + 0.14 * cos(5.0 * u * TAU + p.shade.y * t));
        }
        case 4u: {
            if t < 0.02 { return end.xyz; }
        }
        default: {
            if t > end.w { return end.xyz; }
        }
    }
    let wave = sin(9.0 * t);
    var tone = p.shade.x + p.shade.y * t + p.shade.z * wave * wave;
    if p.shade.w > 0.0 { tone += p.shade.w * rand(f.seed + 402u, p.draw + k); }
    return mix(first.xyz, to.xyz, saturate(first.w + to.w * t)) * tone;
}

@compute @workgroup_size(64)
fn fill_solids(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= arrayLength(&verts) { return; }
    let p = parts[part_of(id.x)];
    if p.kind != SOLID { return; }
    let g = spot(p, id.x);
    let r = rings[p.ring + g.row];
    let t = r.t;

    // Two waves around the cross section.
    let a = g.u * TAU;
    let turn = p.flute_turn;
    let more = p.flute_more;
    let first = p.flute.x + p.flute.y * t + p.flute.z * exp(-p.flute.w * t);
    let second = more.x + more.y * t + more.z * exp(-5.0 * t);
    let k = 1.0 + first * cos(turn.x * a + turn.y + turn.z * t) + second * cos(turn.w * a + more.w);

    // The edges of a leaf rise and ripple.
    let x = cos(a);
    let lift = p.section_shape.w * x * x + p.facing.w * abs(x) * sin(13.0 * t + 4.0 * x);
    let at = r.centre + r.side * x * r.wide * k + r.other * (sin(a) * r.high * k + r.wide * lift);
    let role = select(CARRIES, YIELDS, (p.flags & LIMP) != 0u);
    verts[id.x] = Vert(at, role, tinted(p, t, g.u, id.x - p.start), g.uv);
}

fn squared(x: f32) -> f32 { return x * x; }

// Which face of a folded sheet a column lies on, and how far across it: there on the outer face
// and back on the inner one. The first and the last ring close to a point.
fn folded(g: Spot) -> vec2f {
    if g.t < 1e-6 || g.t > 1.0 - 1e-6 { return vec2f(0.0); }
    if g.u < 0.5 { return vec2f(1.0, 1.0 - 4.0 * g.u); }
    return vec2f(-1.0, 4.0 * g.u - 3.0);
}

// A leaf of cabbage: `s` climbs from the stalk over the head, `x` crosses the leaf.
fn cabbage(p: Part, x: f32, s: f32) -> vec3f {
    let k = p.a.x;
    let open = p.a.z;
    let phase = p.b.y;
    let full = sqrt(max(0.0, 1.0 - pow(abs(2.0 * s - 1.0), 2.5)));
    let wide = p.b.x * full * (1.04 - 0.12 * s + 0.05 * sin(7.0 * s + 3.0 * sign(x) + phase));
    let lat = -1.42 + p.a.w * s;
    let lon = x * wide;
    let q = vec3f(cos(lon) * cos(lat), sin(lat), sin(lon));

    // The rim waves and stands off, more so on open leaves.
    let edge = min(1.0, length(vec2f(x * x * abs(x) * sqrt(max(0.0, sin(PI * s))), pow(s, 5.0))));
    let wave = 0.008 * sin(9.0 * s + 7.0 * x + phase) + open * (0.04 * sin(15.0 * s + 3.0 * x + phase)
        + 0.018 * sin(31.0 * s - 9.0 * x + 2.0 * phase));
    let lift = 1.0 + edge * min(1.0, 3.0 * s) * wave
        + pow(open, 1.3) * 0.32 * edge * (0.85 + 0.1 * sin(6.0 * s + 5.0 * x + phase))
        + 0.012 * exp(-squared(x / 0.05)) * (1.0 - s) + 0.05 * k * max(0.0, 1.0 - 2.5 * s);
    let turn = rotation(vec3f(0.0, 1.0, 0.0), p.a.y);
    return turned(turn, normalize(q) * p.b.z * lift);
}

// Leaves and scales with shapes of their own, and the kernels of maize that stand out.
@compute @workgroup_size(64)
fn fill_sheets(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= arrayLength(&verts) { return; }
    let p = parts[part_of(id.x)];
    if p.kind < CALYX { return; }
    let g = spot(p, id.x);
    let u = g.u;
    let t = g.t;
    let fold = folded(g);
    let face = fold.x;
    let x = fold.y;
    var uv = g.uv;
    var at = vec3f(0.0);
    var colour = p.colours[0].xyz;

    // Points of the skin that the sheet is laid on. A scale of a dragon fruit takes one at its
    // root and one above it.
    var look = p.a.xy;
    var count = 1u;
    let along = min(1.0, t * 1.25);
    if p.kind == SCALE {
        count = 2u;
    } else if p.kind == CALYX {
        // From the stalk out to the points, round the fruit.
        let tooth = 1.0 - abs(2.0 * fract(u * 5.0) - 1.0);
        let reach = 0.085 + 0.2 * pow(tooth, 1.25) * (0.8 + 0.35 * sin(5.3 * floor(u * 5.0) + f.phase));
        look = vec2f(u, 1.0 - reach * along);
    } else if p.kind == KERNEL {
        let c = cos(u * TAU);
        let s = sin(u * TAU);
        let r = 0.93 * pow(max(0.0, sin(PI * t)), 0.55) * pow(pow(abs(c), 3.0) + pow(abs(s), 3.0), -1.0 / 3.0);
        look = kernel_place(u32(p.a.x), i32(p.a.y), r * vec2f(c, s));
        uv = p.cell.xy + p.cell.zw * vec2f(fract(look.x), look.y);
    } else {
        count = 0u;
    }
    var skins: array<vec3f, 2>;
    for (var i = 0u; i < count; i++) {
        let above = select(look.y, min(0.99, look.y + 0.05), i == 1u);
        skins[i] = curve(skin_point(look.x, above));
    }
    let skin = skins[0];

    switch p.kind {
        case CALYX: {
            // Out along the top face, under the rim and closed inside the fruit.
            let under = max(0.0, t * 1.25 - 1.0) * 4.0;
            let low = f.outline[u32(floor(saturate(look.y) * 256.0 + 0.5))].y;
            var out = skin - curve(vec3f(0.0, low, 0.0));
            if dot(out, out) < 1e-6 { out = vec3f(0.0, 1.0, 0.0); }
            let lift = select(0.13 * (1.0 - under * 1.6), 0.2 * (1.0 - 0.35 * along), along < 1.0);
            at = skin + normalize(out) * lift + vec3f(0.0, 0.16 * (1.0 - along), 0.0);
            colour = mix(colour, p.colours[1].xyz, 0.35 * pow(along, 6.0)) * 0.95;
            if g.row == p.rows {
                at = curve(vec3f(0.0, f.top * 0.9, 0.0));
                colour = p.colours[0].xyz;
            }
        }
        case SCALE: {
            let long = p.a.z;
            let out = direction(vec3f(skin.x, 0.0, skin.z));
            let across = cross(out, vec3f(0.0, 1.0, 0.0));
            let rise = direction(skins[1] - skin);
            let wide = p.a.w * f.wide * 2.1 * pow(1.0 - t, 0.75) * (1.0 + 0.25 * t);
            let thick = 0.17 * pow(1.0 - t, 0.6) * (1.0 - pow(abs(x), 4.0)) + 0.012;
            let lift = p.b.x * long * t * t * 0.9 - 0.4 * x * x * (1.0 - t) - 0.04
                - 0.4 * pow(1.0 - t, 4.0) + 0.12 * p.b.y * t + face * thick * 0.5;
            at = skin + across * x * wide + rise * long * (t - 0.12) + out * lift;
            colour = mix(colour, p.colours[1].xyz, saturate(t * 1.5 - 0.3)) * (0.95 + 0.1 * t);
        }
        case LEEK_LEAF: {
            // A folded sheath at the shaft that opens into a flat blade.
            let side = p.a.x;
            let long = p.a.y;
            let open = p.a.w;
            let phase = p.b.x;
            let flat_ = pow(min(1.0, t * 2.1), 1.3);
            let lat = x * 1.35 * (1.0 - 0.72 * flat_);
            let wide = open * (1.0 + 0.5 * flat_);
            let px = side * open * cos(lat) * (1.0 - 0.35 * flat_) + long * p.a.z * t * t + side * 0.3 * flat_;
            let pz = wide * (sin(lat) * (1.0 - flat_) + flat_ * x * 1.25)
                + 0.12 * flat_ * sin(9.0 * t + 3.0 * x + phase);
            let py = p.b.y + long * (t - 0.06 * t * t) + 0.5 * sin(3.0 * x + phase) * flat_ * t;
            at = curve(vec3f(px + face * 0.045 * (1.0 - pow(abs(x), 6.0)), py, pz));
            let shade = select(0.84, 1.0, face * side > 0.0) * (0.92 + 0.12 * sin(phase));
            colour = mix(colour, p.colours[1].xyz, min(1.0, 0.1 + 1.7 * t)) * shade;
        }
        case CABBAGE_LEAF: {
            // Rows gather at both ends, where the outline turns.
            let upper = u < 0.5;
            let own = select(3.0 - u * 4.0, u * 4.0 - 1.0, upper);
            let s = 0.5 - 0.5 * cos(PI * t);
            let ends = g.row == 0u || g.row == p.rows;
            at = cabbage(p, select(own, 0.0, ends), s);
            if !ends {
                let rib = 0.3 * exp(-squared(own / 0.09)) * pow(1.0 - s, 1.5);
                let rim = 0.07 * (1.0 - pow(abs(own), 8.0));
                at += normalize(at) * select(-rim, rim + rib, upper);
            }
            at.y += f.top / 2.0 + 0.2;
            colour = mix(colour, p.colours[1].xyz, 0.45 * exp(-squared(own / 0.12)) * (1.0 - s))
                * (0.8 + 0.24 * min(1.0, s * 2.0)) * select(0.86, 1.0, upper);
        }
        default: {
            // A kernel stands on its own picture in the skin and closes under it.
            let out = direction(vec3f(skin.x, 0.0, skin.z));
            let up = -cos(PI * t);
            var lift = 0.12 * up;
            if up > 0.0 {
                lift = p.a.z * pow(up, 0.6) * (1.0 + p.a.w * sin(u * TAU) * sin(PI * t));
            }
            at = skin + out * lift;
        }
    }
    verts[id.x] = Vert(at, CARRIES, colour, uv);

    // The knife leaves out what lies behind it altogether, and kernels that it touches.
    if p.kind == KERNEL {
        if g.row == 0u && g.col == 0u && !beyond(at, -0.3) { atomicStore(&fates[p.instance].live, 1u); }
    } else if !beyond(at, -0.05) {
        atomicStore(&fates[p.instance].live, 1u);
    }
}
