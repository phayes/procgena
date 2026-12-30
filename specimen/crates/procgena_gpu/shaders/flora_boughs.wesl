// How the branches of a tree follow from the branch that they grow on: crooked paths, leaders
// that carry a stem on into the crown, and forks sized and spread by their parent. Recipes
// switch each of these on by itself. Without them, trees keep the branches of ProcThreeTree.
import package::flora_common::{p, axes, signed, unit, UP, PI};
import package::streams::{axis_angle, qmul};
import package::surface::rotate;
import package::flora_limb::{DRAW, Limb, axis_at, limb};
import package::flora_shell::{crown_shell, trim_to_shell};
import package::flora_wood::stem_radius;

// The random streams of crooked paths and of the headings of forks. They are apart from the
// stream of the plant, so that these settings change nothing else about it.
const CROOK_SALT = 0x3c6ef372u;
const HEADING_SALT = 0x1f83d9abu;

// A branch with this many joints turns by up to `crook` at each. With more joints, it turns
// less at each.
const JOINTS = 5.0;

// The least number of segments along a crooked shoot. `wood_and_cards` in `flora.rs` leaves
// room for as many.
const SHOOT_JOINTS = 6u;

// Whether the recipe changes how the limbs, forks and shoots of a tree grow.
fn shapes_branches() -> bool {
    let w = p.s;
    return w.crook > 0.0 || w.leader_girth > 0.0 || w.branch_girth > 0.0 || w.fork_angle >= 0.0
        || w.fork_length > 0.0;
}

// Grows limb, fork or shoot `l` as the recipe's settings change it. It is child `k` of its
// parent, and `last` if no other child grows after it. This takes as many draws from `state` as
// `limb` does for the unchanged branch.
fn grow_shaped(id: u32, state: ptr<function, u32>, l: Limb, k: u32, last: bool) {
    let shaped = shape(l, k, last);
    var own = *state;
    limb(id, &own, shaped);
    bend_crooked(id);
    *state += DRAW * (1u + 3u * l.segments);
}

fn shape(l: Limb, k: u32, last: bool) -> Limb {
    let w = p.s;
    let twig = l.level > 1u;
    var out = l;
    if l.level == 3u && w.crook > 0.0 {
        out.segments = max(l.segments, SHOOT_JOINTS);
    }

    // The last branch carries its parent on. The others move up, to share the sides evenly.
    let leads = last && w.leader_girth > 0.0;
    if leads {
        out.t = 1.0;
    } else if twig && w.leader_girth > 0.0 {
        let n = f32(select(p.shoots, p.forks, l.level == 2u));
        out.t = min(0.98, l.t * n / max(1.0, n - 1.0));
    }
    out.origin = axis_at(l.parent, out.t);

    // Its length and direction.
    var span = length(l.delta);
    if twig && w.fork_length > 0.0 {
        span = length_along(l.parent) * w.fork_length;
    } else if leads && !twig {
        span = leader_length();
    }
    out.delta = unit(l.delta) * span;
    if leads {
        out.delta = heading_at(l.parent, 1.0) * span;
        out.arch = 0.0;
    } else if twig && w.fork_angle >= 0.0 {
        out.delta = fork_heading(l.parent, out.t, k) * span;
    }
    if twig && !leads && w.dome > 0.0 {
        out.delta = trim_to_shell(crown_shell(), out.origin + out.delta, 1.0) - out.origin;
    }

    // Its thickness at both ends.
    if leads {
        out.radius = girth_at(l.parent, 1.0);
    } else if w.branch_girth > 0.0 {
        out.radius = girth_at(l.parent, out.t) * w.branch_girth;
    }
    if l.level < 3u {
        out.end = max(l.end, w.leader_girth);
    }
    return out;
}

// Whether the branch carries on its parent from its very end.
fn leads(id: u32) -> bool {
    return p.s.leader_girth > 0.0 && axes[id].level > 0u && axes[id].t >= 1.0;
}

// Thickness of the wood at `t` along an axis, without the swelling at its foot.
fn girth_at(id: u32, t: f32) -> f32 {
    let end = axes[id].end;
    if axes[id].level == 0u {
        return axes[id].radius * stem_radius(t, end);
    }
    let tip = clamp(p.tip_radius, 0.01, 0.5);
    return axes[id].radius * mix(tip + (1.0 - tip) * pow(max(1.0 - t, 1e-6), 0.86), 1.0, end);
}

// Direction in which an axis grows at `t`.
fn heading_at(id: u32, t: f32) -> vec3f {
    let n = axes[id].segments;
    let i = min(u32(t * f32(n)), n - 1u);
    return unit(axes[id].points[i + 1u].xyz - axes[id].points[i].xyz);
}

// Length of an axis along its bends.
fn length_along(id: u32) -> f32 {
    var total = 0.0;
    for (var i = 0u; i < axes[id].segments; i++) {
        total += distance(axes[id].points[i].xyz, axes[id].points[i + 1u].xyz);
    }
    return total;
}

// Length of the limb that carries on a stem. Together with the leaders of its last fork and
// shoot, it is as long as the plant is higher than its stem.
fn leader_length() -> f32 {
    let share = select(0.3, p.s.fork_length, p.s.fork_length > 0.0);
    return p.height * (1.0 - p.s.stem) / (1.0 + share + share * share);
}

// Direction of child `k` of an axis at `t`, for a plant with a `fork_angle`. The children
// stand all round their parent, each far from the one before.
fn fork_heading(id: u32, t: f32, k: u32) -> vec3f {
    let along = heading_at(id, t);
    let across = unit(cross(along, select(UP, vec3f(1, 0, 0), abs(along.y) > 0.95)));
    var state = p.seed + HEADING_SALT * (id + 1u);
    let start = signed(&state) * PI;
    state += DRAW * k;
    let around = start + 2.39996 * f32(k) + 0.5 * signed(&state);
    let out = across * cos(around) + cross(along, across) * sin(around);
    return along * cos(p.s.fork_angle) + out * sin(p.s.fork_angle);
}

// Bends axis `id` at random along its way and keeps its length and the direction of its foot.
// Thin wood turns more, and stems turn least all the way up. Call it once the axis has its path and thickness, and before anything
// grows from it.
fn bend_crooked(id: u32) {
    if p.s.crook == 0.0 {
        return;
    }
    let n = axes[id].segments;
    let each = p.s.crook * sqrt(JOINTS / f32(n));
    var state = p.seed + CROOK_SALT * (id + 1u);
    var turned = vec4f(0, 0, 0, 1);
    var before = axes[id].points[0].xyz;
    var at = before;
    for (var i = 1u; i <= n; i++) {
        // Take the next step of the old path in the new direction.
        let here = axes[id].points[i].xyz;
        let step = rotate(turned, here - before);
        before = here;
        at += step;
        axes[id].points[i] = vec4f(at, 0.0);

        // Turn about a random axis across the wood, but never so sharply that it folds.
        let along = unit(step);
        let across = unit(cross(along, select(UP, vec3f(1, 0, 0), abs(along.y) > 0.95)));
        let girth = girth_at(id, f32(i) / f32(n));
        let most = each * select(1.0 - 0.78 * min(1.0, girth / p.radius), 0.22, axes[id].level == 0u);
        let x = signed(&state) * most;
        let y = signed(&state) * most;
        let axis = across * x + cross(along, across) * y;
        let sharpest = 0.8 * asin(min(length(step) / max(girth, 1e-6), 1.0));
        turned = normalize(qmul(axis_angle(unit(axis), min(length(axis), sharpest)), turned));
    }
}
