import package::flora_common::{p, axes, rng, signed, UP, PI, radial, unit};
import package::flora_trim::WHOLE;

// Mulberry32's state increment per draw.
const DRAW: u32 = 0x6D2B79F5u;
// Segments in the trunk's growth polygon. Axis 0 stores its resampled path.
const TRUNK_SEGMENTS: u32 = 36u;
const ROOTS: u32 = 9u;
// Axis 0 is the trunk and axes 1 to 9 are the roots.
const FIRST_MAIN: u32 = 10u;
struct Limb {
    parent: u32,
    t: f32,
    origin: vec3f,
    delta: vec3f,
    radius: f32,
    segments: u32,
    sides: u32,
    level: u32,
    arch: f32,
    end: f32,
}

// Asks the foliage pass for a spray along an axis. The leaves face away from
// the position `cluster`, and `scale` multiplies their number.
fn mark_spray(id: u32, cluster: vec3f, light: f32, scale: f32) {
    axes[id].cluster = cluster;
    axes[id].light = light;
    axes[id].spray = scale;
    size_spray(id, 1.0, 0.0);
}

// Changes the size of the leaves in a spray, and how far along the axis they start. Call it
// after `mark_spray`.
fn size_spray(id: u32, scale: f32, start: f32) {
    axes[id].leaf_scale = scale;
    axes[id].leaf_start = start;
}

// Removes any spray left on an axis by an earlier recipe.
fn clear_spray(id: u32) {
    mark_spray(id, vec3f(0.0), 0.0, 0.0);
    axes[id].flower_angle = 0.0;
    axes[id].bells = 0u;
    axes[id].bud_seed = 0u;
    axes[id].leaf_seed = 0u;
    axes[id].leaf_base = 0u;
    axes[id].leaf_count = 0u;
}

// Grows a limb's path and stores it as axis `id`, without a spray. This takes
// `1 + 3 * segments` draws.
fn limb(id: u32, state: ptr<function, u32>, l: Limb) {
    let is_trunk = l.level == 0u;
    let rough = p.twist * select(0.075, 0.017, is_trunk);
    let span = length(l.delta);
    let phase = signed(state) * PI;
    let lateral = unit(cross(l.delta, UP));
    var noise = 0.0;
    if l.level == 0u {
        noise = p.trunk_noise;
    } else if l.level == 1u {
        noise = p.trunk_noise * 0.35;
    }

    var points: array<vec3f, 37>;
    points[0] = l.origin;
    for (var i = 1u; i <= l.segments; i++) {
        let t = f32(i) / f32(l.segments);
        var pt = l.origin + l.delta * t;
        pt.y += span * l.arch * sin(t * PI);
        pt += lateral * (span * rough * (sin(5.0 * t + phase) - sin(phase)) * 0.65);
        if !is_trunk && i<l.segments && p.s.zigzag!=0u {
            pt+=lateral*span*rough*select(-1.0,1.0,i%2u==1u)*select(1.2,0.68,l.level==3u);
        }
        if p.s.wand != 0u && (l.level == 1u || l.level == 2u) && i < l.segments {
            // Wands bend a little at every joint, towards the branch that grows there.
            pt += lateral * (span * rough * 0.3 * select(-1.0, 1.0, i % 2u == 1u));
        }
        if is_trunk {
            pt += radial(phase + 6.0 * t) * (span * p.bend * 0.098 * t);
        }
        let jitter = select(1.0, p.bend, is_trunk) * span * rough * 0.32;
        let jitter_x = signed(state);
        let jitter_y = signed(state) * 0.6;
        let jitter_z = signed(state);
        pt += vec3f(jitter_x, jitter_y, jitter_z) * jitter;
        if is_trunk {
            pt.x += span * (sin(8.0 * t + phase) - sin(phase)) * 0.022 * p.bend;
        }
        if noise != 0.0 {
            let crook = span * noise * 0.085;
            let u = t * p.trunk_noise_scale;
            pt += radial(phase + 11.0 * u) * (crook * sin(7.0 * u + phase));
            pt += lateral
                * (crook * 0.72 * (sin(13.0 * u + phase * 1.7) - sin(phase * 1.7)));
            pt.y += crook * 0.28 * sin(9.0 * u + phase * 0.6);
        }
        if p.s.arms>0u && (id==0u || id>=FIRST_MAIN) && l.level<3u {
            let sway=span*p.s.bend*select(p.twist,p.bend,is_trunk)*sin(PI*t);
            if is_trunk {pt+=radial(phase+3.4*t)*sway*0.057;}
            else {
                pt+=lateral*(sway*(0.067*sin(8.0*t+phase)+0.055));
                pt.y+=sway*0.059*cos(phase+9.0*t);
            }
        }
        if p.s.quadrijuga!=0u && l.level<=1u {
            let bend=span*sin(PI*t)*select(p.twist,p.bend,is_trunk);
            pt+=radial(phase+8.0*t)*bend*select(0.102,0.084,is_trunk);
            pt.y+=bend*sin(phase+10.0*t)*0.058;
        }
        if p.s.coast!=0u && l.level<=2u {
            let arc=span*p.s.exposure*sin(PI*t);
            pt-=radial(p.s.wind)*arc*select(0.072,0.113,is_trunk);
            if !is_trunk {
                pt.y+=arc*(0.074*sin(t*7.0+phase)+0.047*cos(phase));
                pt+=lateral*arc*0.066*sin(t*8.0+phase);
            }
        }
        if p.s.willow != 0u && l.level == 3u {
            pt.x += sin(10.0 * t + phase) * span * 0.015;
        }
        points[i] = pt;
    }

    // A tree's roots keep their rough path. They are traced over the ground
    // rather than drawn as limbs.
    let traced_root = id > 0u && id < FIRST_MAIN && p.grounded != 0u;
    let jointed = p.s.wand != 0u && l.level > 0u;
    if l.level < 3u && p.trunk_smooth > 0.0 && !traced_root && !jointed {
        let amount = min(p.trunk_smooth, 1.0);
        var before = points[0];
        for (var i = 1u; i < l.segments; i++) {
            let here = points[i];
            let smoothed = here * 0.48 + before * 0.26 + points[i + 1u] * 0.26;
            points[i] = mix(here, smoothed, amount);
            before = here;
        }
    }

    if id==0u {
        store_trunk(&points);
    } else {
        for (var i = 0u; i <= l.segments; i++) {
            axes[id].points[i] = vec4f(points[i], 0.0);
        }
        axes[id].segments = l.segments;
    }
    store_limb(id, l, phase);
}

// Stores everything about a limb but its path and its number of segments, without a spray.
fn store_limb(id: u32, l: Limb, phase: f32) {
    axes[id].parent = l.parent;
    axes[id].t = l.t;
    axes[id].radius = l.radius;
    axes[id].sides = max(l.sides, least_sides(l.level, l.radius));
    axes[id].level = l.level;
    axes[id].phase = phase;
    axes[id].end = l.end;
    axes[id].ordinal = 0u;
    axes[id].landing = 0u;
    axes[id].reach = 1.0;
    axes[id].saw.state = WHOLE;
    axes[id].tint_foot = vec3f(1.0);
    axes[id].tint_tip = vec3f(1.0);
    clear_spray(id);
}

// The least number of sides a limb is drawn with. Thick limbs need more to look round.
fn least_sides(level: u32, radius: f32) -> u32 {
    if level == 1u && radius > 0.006 * p.height {
        return select(16u, 32u, p.close != 0u);
    }
    return select(0u, 16u, level == 2u && p.close != 0u && radius > 0.002 * p.height);
}

// Position at fraction `t` along a stored axis.
fn axis_at(id: u32, t: f32) -> vec3f {
    let x = t * f32(axes[id].segments);
    let i = min(u32(x), axes[id].segments - 1u);
    return mix(axes[id].points[i].xyz, axes[id].points[i + 1u].xyz, x - f32(i));
}

// The nearest axis with wood, from `id` down to the trunk. Leafy shoots may have none, and
// then hang from the joint of the axis that this returns.
fn wooded(id: u32) -> u32 {
    var at = id;
    while at != 0u && axes[at].level == 3u {
        at = axes[at].parent;
    }
    return at;
}

// Number of segments in the trunk's resampled path, at most 144.
fn trunk_segments() -> u32 {
    if p.bush != 0u {
        return select(8u, 16u, p.close != 0u);
    }
    return TRUNK_SEGMENTS * select(2u, 4u, p.close != 0u);
}

// Resamples the trunk's growth polygon into axis 0. The path blends from even
// steps along the polygon to a smooth curve as `p.trunk_smooth` rises to 1.
fn store_trunk(points: ptr<function, array<vec3f, 37>>) {
    var total = 0.0;
    for (var k = 0u; k < TRUNK_SEGMENTS; k++) {
        total += distance((*points)[k], (*points)[k + 1u]);
    }
    let segments = trunk_segments();
    axes[0].segments = segments;

    // The polygon segment being walked, its length and the distance to it.
    var i = 0u;
    var walked = 0.0;
    var step_length = distance((*points)[0], (*points)[1]);
    for (var j = 0u; j <= segments; j++) {
        let t = f32(j) / f32(segments);
        var pt = trunk_curve(points, t);
        if p.trunk_smooth < 1.0 {
            let goal = t * total;
            while i + 1u < TRUNK_SEGMENTS && walked + step_length < goal {
                walked += step_length;
                i++;
                step_length = distance((*points)[i], (*points)[i + 1u]);
            }
            let along = clamp((goal - walked) / max(step_length, 1e-12), 0.0, 1.0);
            let straight = mix((*points)[i], (*points)[i + 1u], along);
            pt = mix(straight, pt, p.trunk_smooth);
        }
        axes[0].points[j] = vec4f(pt, 0.0);
    }
}

// Three.js uses centripetal knots and extrapolates the two missing endpoints.
fn trunk_curve(points: ptr<function, array<vec3f, 37>>, t: f32) -> vec3f {
    let x = t * f32(TRUNK_SEGMENTS);
    let i = min(u32(x), TRUNK_SEGMENTS - 1u);
    let u = x - f32(i);
    let b = (*points)[i];
    let c = (*points)[i + 1u];
    var a = 2.0 * b - c;
    if i > 0u {
        a = (*points)[i - 1u];
    }
    var d = 2.0 * c - b;
    if i + 2u <= TRUNK_SEGMENTS {
        d = (*points)[i + 2u];
    }
    let h = knot(b, c, 1.0);
    let left = knot(a, b, h);
    let right = knot(c, d, h);
    let m = ((b - a) / left - (c - a) / (left + h) + (c - b) / h) * h;
    let n = ((c - b) / h - (d - b) / (h + right) + (d - c) / right) * h;
    return b + m * u
        + (-3.0 * b + 3.0 * c - 2.0 * m - n) * (u * u)
        + (2.0 * b - 2.0 * c + m + n) * (u * u * u);
}

// Centripetal knot interval, or `fallback` where the two points coincide.
fn knot(a: vec3f, b: vec3f, fallback: f32) -> f32 {
    let interval = sqrt(distance(a, b));
    return select(interval, fallback, interval < 1e-4);
}
