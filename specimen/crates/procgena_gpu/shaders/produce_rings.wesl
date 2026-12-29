// Lays out the knife, the first pose, and the cross sections of every stalk, leaf and hair.
// After ProcThreeTree 2.31.0, nature/produce.js. See fruit/LICENSE-TreeGen.
import package::produce_figure::{f, core, curve, read, skin_point, HALF, WEDGE, SLICE, WHOLE, PI, TAU};
import package::produce_parts::{parts, state, fates, rings, Ring, beyond, joined, rotation, direction, Part, SOLID, CURVED};

@compute @workgroup_size(1)
fn prepare() {
    // A knife from end to end passes through the axis. One across is square to it.
    var count = 0u;
    if f.around > 0.0 {
        let a = f.around * TAU;
        state.knives = array<vec4f, 2>(vec4f(0.0, 0.0, 1.0, 0.0), vec4f(-sin(a), 0.0, -cos(a), 0.0));
        count = 2u;
    } else {
        for (var i = 0u; i < 2u; i++) {
            let t = select(f.end, f.start, i == 0u);
            if t <= 0.0 || t >= 1.0 { continue; }
            let y = read(t).y;
            let at = curve(vec3f(0.0, y, 0.0));
            let next = curve(vec3f(0.0, y + 0.01, 0.0));
            let n = normalize(next - at) * select(1.0, -1.0, i == 0u);
            state.knives[count] = vec4f(n, dot(n, at));
            count++;
        }
    }
    state.knife_count = count;

    // Laid down, the side at U = 0.5 faces the ground.
    let half = sqrt(0.5);
    let back = vec4f(-half, 0.0, 0.0, half);
    var pose = vec4f(0.0, 0.0, 0.0, 1.0);
    if f.cut == HALF {
        pose = back;
    } else if f.cut == WEDGE {
        pose = joined(back, rotation(vec3f(0.0, 1.0, 0.0), PI / 2.0 - f.around * PI));
    } else if f.cut == SLICE {
        // It lies on its face.
    } else if f.lie == 2.0 {
        pose = vec4f(-0.5, -0.5, -0.5, 0.5);
    } else if f.lie == 1.0 {
        pose = vec4f(half, half, 0.0, 0.0);
    } else if f.tip > 0.0 && f.cut == WHOLE {
        let axis = normalize(vec3f(1.0, 0.0, 0.7 * sin(f.phase)));
        pose = rotation(axis, f.tip * (0.35 + 0.65 * abs(sin(7.0 * f.phase))));
    }
    state.pose = pose;
}

// Points on the skin that a path starts from. A fibre of a coconut has five along it, and a
// root one, with its way out of the skin.
var<private> marks: array<vec3f, 5>;
fn place_marks(p: Part) {
    let count = select(select(0u, 5u, p.anchor == 2u), 1u, p.anchor == 1u);
    for (var i = 0u; i < count; i++) {
        let x = f32(i) / 4.0;
        var at = p.d.xy;
        if p.anchor == 2u {
            at = vec2f(p.a.x + p.a.y * x * x + p.a.z * sin(5.0 * x + p.c.x),
                clamp(p.b.x + p.b.y * x, 0.015, 0.985));
        }
        let skin = curve(skin_point(at.x, at.y));
        if p.anchor == 2u {
            let out = direction(skin - vec3f(0.0, core(at.y), 0.0));
            marks[i] = skin + out * (0.02 + p.b.z * x * x);
        } else {
            let out = direction(skin - curve(vec3f(0.0, skin.y, 0.0)));
            marks[0] = skin;
            marks[1] = direction(out + p.a.xyz);
        }
    }
}

fn path(p: Part, t: f32) -> vec3f {
    if p.anchor == 2u {
        let k = min(3u, u32(t * 4.0));
        return mix(marks[k], marks[k + 1u], t * 4.0 - f32(k));
    }
    let wave = vec3f(p.wave.x * sin(p.pace.x * t + p.pace.y), 0.0, p.wave.z * sin(p.pace.z * t + p.pace.w));
    if p.anchor == 1u {
        return marks[0] + marks[1] * p.b.x * (t - 0.08) + wave - vec3f(0.0, 0.0, 0.12);
    }
    if p.anchor == 3u {
        let a = p.a.x + p.a.y * t;
        let r = p.b.x + p.b.y * t;
        return vec3f(cos(a) * r, p.c.x + p.c.y * t, -sin(a) * r);
    }
    var g = sin(-p.d.w * t);
    if p.d.w > 0.0 { g = pow(t, p.d.w); }
    let at = p.a.xyz + p.b.xyz * t + p.c.xyz * t * t + p.d.xyz * g + wave;
    if (p.flags & CURVED) != 0u { return curve(at); }
    return at;
}

// Half the width of a solid at the place `t`. The numbers of `size_kind` are those of `Size` in
// src/produce/parts.rs.
fn radius(p: Part, t: f32) -> f32 {
    let r = p.radius;
    let plain = r.x + r.y * exp(-r.z * t) + r.w * pow(t, p.section_shape.x);
    switch p.size_kind {
        case 1u: { return r.x * (1.0 - 0.42 * pow(t, 0.8)) * min(1.0, 0.8 + 2.0 * t); }
        case 2u: { return r.x * pow(1.0 - t, 0.62) * (0.8 + 0.6 * t * (1.0 - t)) + 0.015; }
        case 3u: { return r.x - r.y * sin(PI * t) + r.z * t; }
        case 4u: {
            let s = max(0.0, sin(PI * pow(min(1.0, 0.16 + 0.84 * t), r.y)));
            return r.x * max(0.04, pow(s, 0.7)) * select(1.0, 0.2, t == 1.0);
        }
        case 5u: {
            let d = (t - 0.72) / 0.1;
            return plain + 0.08 * exp(-d * d);
        }
        case 6u: { return r.x * sqrt(max(r.y, 1.0 - r.z * t * t)) * min(1.0, r.w + t); }
        case 7u: {
            return (1.35 + 0.5 * sin(PI * pow(t, 0.7))) * pow(max(0.0, 1.0 - t * t * t), 0.8) + 0.02;
        }
        case 8u: { return r.x + r.y * cos(5.0 * t) + r.z * pow(max(0.0, t - 0.4), 1.3); }
        default: { return plain; }
    }
}

@compute @workgroup_size(1)
fn lay(@builtin(global_invocation_id) id: vec3u) {
    let p = parts[id.x];
    if p.kind != SOLID { return; }
    place_marks(p);

    // The knife leaves out a part whose whole path lies behind it.
    var live = false;
    var other = vec3f(0.0);
    let inner = p.rows - 2u;
    for (var j = 0u; j <= p.rows; j++) {
        let t = clamp((f32(j) - 1.0) / f32(inner), 0.0, 1.0);
        let centre = path(p, t);
        live |= !beyond(centre, -0.03);

        // The cross section turns with the path and no more than it.
        let axis = direction(path(p, min(1.0, t + 0.01)) - path(p, max(0.0, t - 0.01)));
        if any(p.facing.xyz != vec3f(0.0)) {
            other = p.facing.xyz;
        } else if j == 0u {
            other = select(vec3f(0.0, 1.0, 0.0), vec3f(1.0, 0.0, 0.0), abs(axis.y) > 0.9);
        }
        other = direction(other - axis * dot(axis, other));

        // Both ends are drawn together.
        var wide = 0.0;
        if j > 0u && j < p.rows { wide = radius(p, t); }
        let thick = p.section_shape.z;
        let high = select(wide * p.section_shape.y, min(thick, wide), thick > 0.0);
        rings[p.ring + j] = Ring(centre, wide, cross(other, axis), high, other, t);
    }
    if live { atomicStore(&fates[id.x].live, 1u); }
}
