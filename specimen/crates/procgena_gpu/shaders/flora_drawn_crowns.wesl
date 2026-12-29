// Crowns that are neither a set of boughs nor a plain rosette: a young toothed lancewood, a
// kanuka and a mountain neinei. `src/flora/woody.rs` says which plant has which.
import package::flora_basal::leader;
import package::flora_common::{axes, p, radial, rng, signed, unit, PI, UP};
import package::flora_limb::{axis_at, limb, mark_spray, Limb, DRAW};
import package::flora_spray::{blade, picture};

// Values of `p.s.drawn`.
const FEROX: u32 = 1u;
const KANUKA: u32 = 2u;
const NEINEI: u32 = 3u;

// Whether every leaf grows in a head at the end of a stem, or along the trunk.
fn headed() -> bool {
    return p.s.drawn == FEROX || p.s.drawn == NEINEI;
}

// Grows main limb `i` and all that it carries as the axes from `first`, and returns the first
// free axis. `start` is the state of the random stream after the trunk.
fn drawn_limb(first: u32, i: u32, start: u32) -> u32 {
    switch p.s.drawn {
        case KANUKA { return kanuka_bough(first, i, start); }
        case NEINEI { return neinei_bough(first, i, start); }
        // A bare pole. Its leaves grow on the trunk.
        default { return first; }
    }
}

// A steep bough from one of several stems. It ends in separate, upswept plumes with sky
// between them.
fn kanuka_bough(first: u32, i: u32, start: u32) -> u32 {
    let h = p.height;
    let forks = p.forks;
    // Every bough takes the same number of draws from both streams.
    var state = start + DRAW * i * (28u + (forks + 1u) * 41u);
    var bones = p.seed + 2073u + DRAW * i * (2u + 9u * (forks + 1u) + forks);

    let u = (f32(i) + 0.5) / f32(p.branches);
    let stem = leader(i);
    let heading = f32(i) * 2.39996 + 0.5 * rng(&bones);
    // The boughs end on a tall dome, which is widest just below its middle.
    let top = h * (0.4 + 0.52 * u);
    let off = (u - 0.36) / 0.68;
    let wide = h * p.spread * 1.12 * sqrt(max(0.02, 1.0 - off * off)) * (0.5 + 0.5 * sqrt(rng(&bones)));
    let foot = (top - wide * (0.7 + 0.5 * p.lift) - 0.03 * h) / axis_at(stem, 1.0).y;
    let t = clamp(foot, 0.2, 0.97);
    let base = axis_at(stem, t);
    let goal = radial(heading) * wide + UP * top;
    limb(first, &state, Limb(stem, t, base, goal - base, p.radius * (0.34 - 0.16 * u), 9u, 8u, 1u, -0.1, 0.1));

    var next = first + 1u;
    for (var f = 0u; f <= forks; f++) {
        let v = f32(f) / f32(forks);
        var way = heading;
        if f < forks {
            way += select(-1.0, 1.0, f % 2u == 1u) * (0.55 + 0.6 * rng(&bones));
        }
        let reach = h * (0.05 + 0.034 * rng(&bones)) * (1.1 - 0.3 * v);
        let climb = reach * (0.7 + 0.5 * rng(&bones));
        let step = radial(way) * (reach * (0.95 - 0.35 * v)) + UP * climb;
        let fork_t = 0.34 + 0.66 * v;
        let root = axis_at(first, fork_t);
        let fork = next;
        limb(fork, &state, Limb(first, fork_t, root, step, p.radius * 0.05, 4u, 4u, 2u, -0.12, 0.2));
        next++;

        // Twigs gather towards the end of the fork, in one plume.
        for (var m = 0u; m < 4u; m++) {
            var turn = way;
            if m < 3u {
                turn += 2.1 * f32(m) + rng(&bones);
            }
            let grow = h * 0.026 * (0.8 + 0.5 * rng(&bones));
            let lean = select(0.8, 0.35, m == 3u);
            let twig = radial(turn) * (grow * lean) + UP * grow;
            let node = 0.4 + 0.2 * f32(m);
            limb(next, &state, Limb(fork, node, axis_at(fork, node), twig, p.radius * 0.016, 2u, 3u, 3u, -0.05, 0.3));
            mark_spray(next, root, 0.8 + 0.2 * v + 0.22 * u, p.s.spray);
            next++;
        }
    }
    return next;
}

// One bare arm of a candelabrum. It bows down, and then up to its end.
struct Arm {
    base: vec3f,
    heading: f32,
    reach: f32,
    top: f32,
    radius: f32,
}
fn neinei_arm(id: u32, parent: u32, t: f32, arm: Arm, level: u32, state: ptr<function, u32>) {
    var delta = radial(arm.heading) * arm.reach;
    delta.y = max(0.05 * p.height, arm.top - arm.base.y);
    limb(id, state, Limb(parent, t, arm.base, delta, arm.radius, 10u, 14u, level, -0.17, 0.74));
    axes[id].flower_angle = arm.heading;
}

// The arm that forks off to one side at the end of arm `id`.
fn neinei_fork(id: u32, arm: Arm, heading: f32, scale: f32, own: ptr<function, u32>) -> Arm {
    let tip = axis_at(id, 1.0);
    let reach = p.height * (0.075 + 0.055 * rng(own)) * scale;
    let top = tip.y + p.height * (0.085 + 0.075 * rng(own));
    return Arm(tip, heading, reach, top, 0.72 * arm.radius);
}

// A bough that forks once or twice into bare arms. Each arm ends in a rosette.
fn neinei_bough(first: u32, i: u32, start: u32) -> u32 {
    // The shape has a stream of its own. How much earlier boughs took depends on how often
    // they fork.
    var state = start;
    var own = p.seed + 893u;
    for (var k = 0u; k < i; k++) {
        own += DRAW * 4u;
        state += DRAW * 31u;
        for (var s = 0u; s < 2u; s++) {
            own += DRAW * 2u;
            state += DRAW * 31u;
            if rng(&own) >= 0.34 {
                own += DRAW * 5u;
                state += DRAW * 62u;
            }
        }
    }

    let h = p.height;
    let u = (f32(i) + 0.5) / f32(p.branches);
    let t = p.start + (0.99 - p.start) * u;
    let heading = f32(i) * 2.39996 + 0.5 * rng(&own);
    let reach = h * p.spread * (0.78 - 0.5 * u + 0.12 * rng(&own));
    let top = h * (0.5 + 0.17 * u + 0.05 * rng(&own));
    let bough = Arm(axis_at(0u, t), heading, reach, top, p.radius * (0.4 - 0.08 * u));
    neinei_arm(first, 0u, t, bough, 1u, &state);

    var next = first + 1u;
    let turn = 0.55 + 0.3 * rng(&own);
    for (var s = 0u; s < 2u; s++) {
        let side = 2.0 * f32(s) - 1.0;
        let arm = neinei_fork(first, bough, heading + side * turn, 1.15, &own);
        let id = next;
        neinei_arm(id, first, 1.0, arm, 2u, &state);
        next++;
        if rng(&own) < 0.34 {
            mark_spray(id, axis_at(id, 1.0), 1.0, 1.0);
            axes[id].flower_angle = arm.heading;
            continue;
        }
        let spread = 0.55 + 0.3 * rng(&own);
        for (var q = 0u; q < 2u; q++) {
            let hand = 2.0 * f32(q) - 1.0;
            let last = neinei_fork(id, arm, arm.heading + hand * spread, 0.8, &own);
            neinei_arm(next, id, 1.0, last, 2u, &state);
            mark_spray(next, axis_at(next, 1.0), 1.0, 1.0);
            axes[next].flower_angle = last.heading;
            next++;
        }
    }
    return next;
}

// How many flower spikes stand in the rosette at the end of arm `id`.
fn neinei_spikes(id: u32) -> u32 {
    return u32(p.s.drawn == NEINEI && p.s.organ != 0u && (id * 7u) % 5u == 1u);
}

// Adds the leaves of a head, `count` of them, and its flower spike if it has one.
fn drawn_leaves(id: u32, state: ptr<function, u32>, count: u32) {
    if p.s.drawn == FEROX {
        ferox_leaves(id, state, count);
    } else {
        neinei_leaves(id, state, count);
    }
    picture = 0u;
}

// Rulers that hang along a pole, like the ribs of a half-closed umbrella.
fn ferox_leaves(id: u32, state: ptr<function, u32>, count: u32) {
    let base_size = p.height * p.leaf_size;
    for (var i = 0u; i < count; i++) {
        let u = (f32(i) + 0.4 * rng(state)) / f32(count);
        let t = p.start + (0.995 - p.start) * pow(u, 0.86);
        let angle = f32(i) * 2.39996 + 0.35 * rng(state);
        // Old leaves hang nearly closed. The newest stand straight out or up.
        let fresh = saturate((u - 0.84) / 0.16);
        let fall = -1.16 + 0.42 * u + 1.7 * pow(fresh, 1.5) + 0.2 * (rng(state) - 0.5);
        let dir = radial(angle) * cos(fall) + UP * sin(fall);
        let vigour = (1.0 - 0.5 * pow(fresh, 1.4)) * (0.82 + 0.18 * min(1.0, 4.0 * u));
        let size = base_size * (0.86 + 0.3 * rng(state)) * vigour;
        let base = axis_at(id, t);
        let shade = 0.86 + 0.24 * rng(state);
        picture = 1u + i % 2u;
        blade(state, axes[id].leaf_base + i, base, dir, radial(angle + 0.5 * PI), size, p.leaf_width, base, shade, 0u, vec3f(0));
    }
}

// Long leaves that arch out of the end of an arm, like the top of a pineapple.
fn neinei_leaves(id: u32, state: ptr<function, u32>, count: u32) {
    let base_size = p.height * p.leaf_size;
    let heading = axes[id].flower_angle;
    let tip = axis_at(id, 1.0);
    let vigour = 0.86 + 0.28 * rng(state);
    for (var i = 0u; i < count; i++) {
        let age = (f32(i) + 0.5) / f32(count);
        let angle = f32(i) * 2.39996 + heading;
        let polar = 0.14 + 1.75 * pow(age, 0.85) + 0.16 * (rng(state) - 0.5);
        let dir = unit(radial(angle) * sin(polar) + UP * cos(polar) + 0.2 * radial(heading));
        let size = base_size * vigour * (0.62 + 0.5 * min(1.0, 2.6 * age)) * (0.9 + 0.2 * rng(state));
        // The second picture's model curves more, as old leaves do.
        picture = 1u + u32(age + 0.4 * (rng(state) - 0.5) > 0.5);
        blade(
            state, axes[id].leaf_base + i, axis_at(id, 1.0 - 0.13 * age), dir, radial(angle + 0.5 * PI), size,
            p.leaf_width, tip, 1.22 - 0.42 * age, 0u, vec3f(0),
        );
    }
    picture = 0u;
    for (var k = 0u; k < neinei_spikes(id); k++) {
        let dir = unit(UP + 0.25 * radial(heading));
        let size = 1.1 * base_size * p.s.organ_size;
        blade(state, axes[id].leaf_base + count + k, tip, dir, radial(heading + 0.5 * PI), size, 0.3, tip, 1.0, 2u, vec3f(0));
    }
}
