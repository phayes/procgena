// Woody growth: the trunk, its roots and the crown of main limbs.
//
// `trunk` must finish before any `crown` invocation starts. Each `crown`
// invocation then builds one main limb with everything that grows from it.
//
// The reference grows the whole tree from one random stream. Mulberry32 adds a
// constant to its state on every draw, so an invocation jumps straight to its
// place in that stream by counting the draws made before it.
import package::flora_common::{p, axes, rng, signed, UP, PI, radial, unit};

// Mulberry32's state increment per draw.
const DRAW: u32 = 0x6D2B79F5u;
// Segments in the trunk's growth polygon. Axis 0 stores its resampled path.
const TRUNK_SEGMENTS: u32 = 36u;
const ROOTS: u32 = 9u;
// Axis 0 is the trunk and axes 1 to 9 are the roots.
const FIRST_MAIN: u32 = 10u;
// The trunk path takes 109 draws, and each root takes 3 plus 25 for its path.
const TRUNK_DRAWS: u32 = 109u + ROOTS * 28u;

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

// Builds the trunk in axis 0 and the roots in axes 1 to 9.
fn trunk() {
    var state = p.seed;
    var stem = 0.82;
    var lean = p.height * p.lean;
    if p.bush != 0u {
        stem = 0.028;
        lean *= 0.14;
    } else if p.fir != 0u {
        stem = 0.97;
    }
    limb(0u, &state, Limb(
        0u, 0.0, vec3f(0.0), vec3f(lean, p.height * stem, 0.0),
        p.radius, TRUNK_SEGMENTS, 32u, 0u, 0.0, 0.0,
    ));
    for (var i = 0u; i < ROOTS; i++) {
        let angle = (f32(i) + 0.16 * signed(&state)) * PI * 2.0 / f32(ROOTS);
        let t = 0.015 + 0.026 * rng(&state);
        let delta = radial(angle) * (p.radius * (1.72 + p.flare + signed(&state) * 0.48))
            - UP * (p.radius * (p.height / 10.0) * 0.63);
        limb(i + 1u, &state, Limb(
            0u, t, axis_at(0u, t), delta,
            p.radius * (0.24 + p.flare * 0.21), 8u, 10u, 1u, -0.06, 0.0,
        ));
    }
}

// Builds main limb `i` with its forks and shoots. Axes are packed from the
// start of the limb's block in growth order, and the unused rest is cleared.
// `p.stride` must be at least `1 + forks * (1 + shoots + ceil(shoots * buds))`
// for trees and `2 + 6 * forks` for Salal.
fn crown(i: u32) {
    // A dispatch rounded up to whole workgroups has invocations to spare.
    if i >= p.branches {
        return;
    }
    var state = stream_at(TRUNK_DRAWS);
    let offset = signed(&state) * PI;
    state += DRAW * draws_before(i);

    let u = (f32(i) + 0.5 + signed(&state) * 0.32) / f32(p.branches);
    var level = u;
    var angle = offset;
    if p.native_fir != 0u {
        let tier = fir_tier(i);
        level = u + (tier.x - u) * 0.2;
        angle += tier.y + signed(&state) * 0.22;
    } else {
        angle += f32(i) * 2.39996 + signed(&state) * 0.44;
    }

    let first = FIRST_MAIN + i * p.stride;
    var next = first;
    if p.bush != 0u {
        next = shrub_main(first, i, angle, &state);
    } else {
        next = tree_main(first, i, u, level, angle, &state);
    }
    for (var id = next; id < first + p.stride; id++) {
        // The foliage pass also reads the parent and level of unused axes.
        axes[id].parent = 0u;
        axes[id].level = 0u;
        axes[id].segments = 0u;
        clear_spray(id);
    }
}

// State of the main stream after `draws` draws. The product wraps. Taking
// `draws` as a parameter keeps compilers from folding it as a constant and
// reporting an overflow.
fn stream_at(draws: u32) -> u32 {
    return p.seed + DRAW * draws;
}

// Draws taken from the main stream by the main limbs before limb `i`. Added
// buds use streams of their own, so they do not count.
fn draws_before(i: u32) -> u32 {
    if p.bush != 0u {
        // 5 for the cane's shape and 31 for its path. Each fork takes 4 + 19,
        // and each of its five shoots takes 3 + 10.
        var draws = i * (36u + 88u * p.forks);
        for (var k = 0u; k < i; k++) {
            if shrub_u(k) > 0.24 {
                draws += 13u; // the path of the stem joining the cane to the trunk
            }
        }
        return draws;
    }
    // 4 or 6 for the main limb's shape and 37 for its path. Each fork takes
    // 6 or 7 + 19, and each of its original shoots takes 4 + 10.
    let main_draws = select(43u, 41u, p.fir != 0u);
    let fork_draws = select(26u, 25u, p.fir != 0u);
    return i * (main_draws + p.forks * (fork_draws + 14u * p.shoots));
}

// Height fraction and angle of main limb `i` within the fir's whorls.
fn fir_tier(i: u32) -> vec2f {
    var state = p.seed + 2639u;
    var start = 0u;
    while start < p.branches {
        let count = min(p.branches - start, 4u + u32(3.0 * rng(&state)));
        let phase = 2.0 * PI * rng(&state);
        if i < start + count {
            let k = i - start;
            state += DRAW * k;
            let f = (f32(k) + 0.5) / f32(count);
            let t = (f32(start) + f32(count) * (0.38 + 0.19 * f + 0.09 * rng(&state)))
                / f32(p.branches);
            return vec2f(t, phase + f32(k) * 2.0 * PI / f32(count));
        }
        state += DRAW * count;
        start += count;
    }
    return vec2f(0.0);
}

// Widest radius a child may have at `t` along a parent of the given radius.
fn cap(radius: f32, t: f32, tip: f32) -> f32 {
    return radius * (1.0 + 0.28 * exp(-15.0 * t))
        * (tip + (1.0 - tip) * pow(1.0 - t, 0.86)) * 0.9 / 1.28;
}

// Alternates children between the two sides of their parent.
fn flip(i: u32) -> f32 {
    return select(-1.0, 1.0, i % 2u == 0u);
}

// Grows a tree's main limb and returns the first free axis after it.
fn tree_main(
    main_id: u32,
    i: u32,
    u: f32,
    level: f32,
    a: f32,
    state: ptr<function, u32>,
) -> u32 {
    let fir = p.fir != 0u;
    let native_fir = p.native_fir != 0u;
    let swept = p.swept != 0u;
    let h = p.height;
    let lateral = h * p.lateral;

    let main_t = p.start + (0.986 - p.start) * level;
    let main_origin = axis_at(0u, main_t);
    var profile = 0.0;
    if fir {
        profile = pow(1.0 - u, 0.82);
    } else {
        profile = pow(1.0 - u, 0.43) * (0.99 + 0.195 * sin(PI * u))
            * (1.21 + (1.05 - 1.21) * u);
    }
    let reach = h * p.spread * profile
        * (0.87 + (0.11 + 0.28 * p.irregularity) * signed(state));
    var rise = 0.0;
    if fir {
        rise = h * (0.025 + (p.lift - 0.14) * 0.16 + 0.022 * signed(state));
    } else {
        *state += DRAW; // generic rise, replaced for oak
        rise = (h - main_origin.y) * (p.lift * (0.26 + 0.92 * u) + 0.1 * signed(state));
    }
    let span = length(vec2f(reach, rise * p.lateral));
    var main_delta = radial(a) * (reach * 0.77) + UP * (rise * 0.83);
    if swept {
        main_delta.x += reach * 0.56;
    }
    let radius = p.radius * (0.48 - 0.405 * u) * select(1.04, 0.44, fir);
    var main_arch = -0.09;
    if !fir {
        main_arch = 0.094 - 0.123 * u - 0.012 + 0.087 * signed(state);
    }
    limb(main_id, state, Limb(
        0u, main_t, main_origin, main_delta,
        radius, 12u, select(16u, 24u, p.close != 0u), 1u, main_arch, 0.0,
    ));

    var next = main_id + 1u;
    for (var f = 0u; f < p.forks; f++) {
        let v = (f32(f) + 0.6 + signed(state) * 0.31) / f32(p.forks);
        let fork_start = select(0.35, 0.17, fir);
        let fork_t = fork_start + (1.0 - fork_start) * v;
        var angle = 0.0;
        if !native_fir {
            angle = 0.32 + (1.0 - v) * 1.19 + signed(state) * 0.35;
        } else if f + 1u == p.forks {
            angle = signed(state) * 0.12;
        } else {
            angle = 0.48 + (1.0 - v) * 0.82 + signed(state) * 0.21;
        }
        let phi = a - flip(f) * angle;
        var extension = 0.0;
        if fir {
            extension = lateral * (0.012 + 0.096 * (1.0 - u));
        } else {
            extension = max(lateral * 0.046, span * (0.21 + 0.17 * (1.0 - v)));
        }
        extension *= 0.98 + 0.28 * signed(state);
        let fork_width = select(select(0.87, 0.42, p.narrow != 0u), 1.0, fir);
        var fork_delta = radial(phi) * (extension * fork_width);
        if fir {
            fork_delta.y = extension * (0.1 + signed(state) * 0.18);
        } else {
            *state += DRAW; // generic fork lift
            fork_delta.y = extension
                * (0.15 + 0.68 * u + 0.54 * signed(state) * 0.95 + 0.17 * sin(v * PI));
        }
        if native_fir {
            fork_delta.y += extension
                * (0.26 * v - 0.26 + 0.24 * sin(8.0 * f32(f) + a * 1.43));
        }
        if swept {
            fork_delta.x += extension * 0.64;
        }
        let fork_radius = min(radius * (0.46 - 0.26 * v), cap(radius, fork_t, p.tip_radius));
        let fork_arch = -0.047 + signed(state) * 0.13;
        let fork_id = next;
        next++;
        limb(fork_id, state, Limb(
            main_id, fork_t, axis_at(main_id, fork_t), fork_delta,
            fork_radius, 6u, 7u, 2u, fork_arch, 0.0,
        ));

        let cluster = axis_at(fork_id, 0.59);
        let light = 0.68 + 0.39 * rng(state) + 0.27 * u;
        let seed = p.seed + 104729u * (i + 1u) + 4441u * (f + 1u);
        // Round the bud count up or down at random. Adding the draw to the
        // fraction alone keeps f32 rounding from exceeding the axis block.
        var extra_state = seed ^ 0x52ca2bu;
        let buds = f32(p.shoots) * p.buds;
        let round_up = fract(buds) + rng(&extra_state) >= 1.0;
        // Never let a rounded f32 bud fraction spill into the next main limb.
        let extra = min(p.extra, u32(buds) + select(0u, 1u, round_up));
        for (var m = 0u; m < p.shoots + extra; m++) {
            // Additional buds never advance the two original streams.
            let added = m >= p.shoots;
            let saved = *state;
            var slot = m;
            var bud = 0u;
            if added {
                slot = ((m - p.shoots) * 5u + seed % p.shoots) % p.shoots;
                bud = seed + 199u * (m + 1u);
                *state = bud;
            }
            let t = (f32(slot) + select(0.88, 0.39, added) + signed(state) * 0.115)
                / f32(p.shoots);
            var turn = 0.0;
            if !native_fir {
                turn = 1.2 + signed(state) * 0.95;
            } else if m + 1u == p.shoots {
                turn = signed(state) * 0.12;
            } else {
                turn = 0.62 + 0.46 * (1.0 - t) + signed(state) * 0.25;
            }
            let heading = phi + flip(m) * turn;
            let len = (0.029 * lateral + 0.28 * extension)
                * (1.0 + 0.42 * signed(state))
                * select(1.0, 0.18 + 0.69 * (1.0 - u), fir);
            var delta = radial(heading) * (len * select(1.0, 0.56, p.narrow != 0u));
            delta.y = len * (0.48 + 0.8 * signed(state) - p.droop * 1.8);
            if native_fir {
                delta.y = delta.y * 0.73 + len * (0.21 * t - 0.19);
            }
            if !fir {
                delta.y += len * -0.08 * (0.38 + 0.62 * v) * (1.0 - 0.63 * u);
                delta.y += len * (u * 0.39 - 0.175);
            }
            if swept {
                delta.x += len * 0.64;
            }
            let conifer = p.conifer != 0u;
            let want = select(0.0011 * (h / 10.0), 0.009 * min(h / 13.0, 1.0), conifer);
            let shoot_radius = min(
                max(want, radius * 0.061),
                cap(fork_radius, t, p.tip_radius),
            );
            limb(next, state, Limb(
                fork_id, t, axis_at(fork_id, t), delta,
                shoot_radius, 3u, 3u, 3u,
                select(0.16, -0.055, native_fir), select(0.0, 0.49, conifer),
            ));
            mark_spray(next, cluster, light, 1.0);
            axes[next].bud_seed = bud;
            next++;
            if added {
                *state = saved;
            }
        }
    }
    return next;
}

// Relative distance of shrub cane `i` from the centre, squared.
fn shrub_u(i: u32) -> f32 {
    return (f32(i) + 0.45) / f32(p.branches);
}

// Grows a shrub's cane and returns the first free axis after it. Outer canes
// first get a short stem that joins them to the trunk.
fn shrub_main(first: u32, i: u32, a: f32, state: ptr<function, u32>) -> u32 {
    let h = p.height;
    let u = shrub_u(i);
    let reach = sqrt(u) * h * p.spread;
    var origin = radial(a) * (reach * 0.28);
    origin.y = -0.008 * h;
    origin.x += p.lean * h * 0.12;
    var delta = radial(a) * (reach * (0.58 + p.irregularity * signed(state) * 0.17));
    delta.y = h * (0.72 - (1.0 - p.lift) * u * 0.94 + 0.064 * signed(state)) - origin.y;
    let radius = p.radius * (0.3 + 0.18 * signed(state));

    var next = first;
    if u > 0.24 {
        let joint = axis_at(0u, 0.16);
        limb(next, state, Limb(
            0u, 0.16, joint, origin - joint,
            radius * 1.3, 4u, 5u, 1u, 0.03, 0.6,
        ));
        next++;
    }
    let cane_id = next;
    next++;
    limb(cane_id, state, Limb(
        0u, 0.0, origin, delta,
        radius, 10u, 7u, 1u, -0.046, 0.0,
    ));

    for (var k = 0u; k < p.forks; k++) {
        let v = (f32(k) + 0.72 + 0.2 * signed(state)) / f32(p.forks);
        let fork_t = p.start + (1.0 - p.start) * v;
        let angle = a - flip(k) * (1.38 - 0.83 * v + 0.43 * signed(state));
        var fork_delta = radial(angle)
            * (h * p.spread * (0.67 - 0.5 * v + 0.15 * signed(state)));
        fork_delta.y = h
            * (0.012 + 0.23 * p.lift + 0.074 * signed(state) - 0.115 * u + 0.08 * v);
        let fork_origin = axis_at(cane_id, fork_t);
        // The foliage pass expects the first shoot right after its fork. It
        // swaps the two to spray the shoot first.
        let fork_id = next;
        next++;
        limb(fork_id, state, Limb(
            cane_id, fork_t, fork_origin, fork_delta,
            radius * (0.56 - 0.35 * v), 6u, 5u, 2u, 0.11, 0.0,
        ));

        for (var m = 0u; m < 5u; m++) {
            let t = 0.18 + 0.18 * f32(m);
            let shoot_origin = axis_at(fork_id, t);
            var shoot_delta = radial(angle + f32(m) * 2.4)
                * (h * (0.092 + 0.048 * signed(state)));
            shoot_delta.y = h * (0.066 + 0.082 * p.lift + 0.076 * signed(state) - 0.063 * u);
            limb(next, state, Limb(
                fork_id, t, shoot_origin, shoot_delta,
                max(radius * 0.14, 0.0004), 3u, 3u, 3u, 0.04, 0.0,
            ));
            let light = 0.68 + 0.3 * v + 0.15 * signed(state);
            mark_spray(next, shoot_origin, light, select(1.26, 0.43 * 1.26, p.sparse != 0u));
            // The outer shoots may flower. The foliage pass decides, because
            // the chance comes from the leaf stream.
            axes[next].bells = select(0u, 1u, m >= 3u);
            axes[next].flower_angle = angle;
            next++;
            if m == 0u {
                // The fork carries leaves too, lit like its first shoot.
                mark_spray(fork_id, fork_origin, light, 0.97);
            }
        }
    }
    return next;
}

// Asks the foliage pass for a spray along an axis. The leaves face away from
// the position `cluster`, and `scale` multiplies their number.
fn mark_spray(id: u32, cluster: vec3f, light: f32, scale: f32) {
    axes[id].cluster = cluster;
    axes[id].light = light;
    axes[id].spray = scale;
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
        points[i] = pt;
    }

    // A tree's roots keep their rough path. They are traced over the ground
    // rather than drawn as limbs.
    let traced_root = id > 0u && id < FIRST_MAIN && p.bush == 0u;
    if l.level < 3u && p.trunk_smooth > 0.0 && !traced_root {
        let amount = min(p.trunk_smooth, 1.0);
        var before = points[0];
        for (var i = 1u; i < l.segments; i++) {
            let here = points[i];
            let smoothed = here * 0.48 + before * 0.26 + points[i + 1u] * 0.26;
            points[i] = mix(here, smoothed, amount);
            before = here;
        }
    }

    if is_trunk {
        store_trunk(&points);
    } else {
        for (var i = 0u; i <= l.segments; i++) {
            axes[id].points[i] = vec4f(points[i], 0.0);
        }
        axes[id].segments = l.segments;
    }
    axes[id].parent = l.parent;
    axes[id].t = l.t;
    axes[id].radius = l.radius;
    axes[id].sides = l.sides;
    axes[id].level = l.level;
    axes[id].phase = phase;
    axes[id].end = l.end;
    axes[id].ordinal = 0u;
    clear_spray(id);
}

// Position at fraction `t` along a stored axis.
fn axis_at(id: u32, t: f32) -> vec3f {
    let x = t * f32(axes[id].segments);
    let i = min(u32(x), axes[id].segments - 1u);
    return mix(axes[id].points[i].xyz, axes[id].points[i + 1u].xyz, x - f32(i));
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
