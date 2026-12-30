// Crooked wood: stems and branches that turn at random along their way. Trees whose recipe has
// no `crook` keep the smooth arcs of ProcThreeTree.
import package::flora_common::{p, axes, signed, unit, UP};
import package::streams::{axis_angle, qmul};
import package::surface::rotate;
import package::flora_limb::{DRAW, Limb, limb};
import package::flora_wood::stem_radius;

// The random stream of the turns. It is apart from the stream of the plant, so that `crook`
// changes nothing else about it.
const CROOK_SALT = 0x3c6ef372u;

// A branch with this many joints turns by up to `crook` at each. With more joints, it turns
// less at each.
const JOINTS = 5.0;

// The least number of segments along a crooked shoot. `wood_and_cards` in `flora.rs` leaves
// room for as many.
const SHOOT_JOINTS = 6u;

// Grows limb, fork or shoot `l`, as crooked as the recipe asks. It takes as many draws from
// `state` as `limb` does. Call `limb` itself for a tree without `crook`: going through here
// changes the rounding of plants that never use it.
fn limb_crooked(id: u32, state: ptr<function, u32>, l: Limb) {
    var jointed = l;
    if l.level == 3u {
        jointed.segments = max(l.segments, SHOOT_JOINTS);
    }
    var own = *state;
    limb(id, &own, jointed);
    bend_crooked(id);
    *state += DRAW * (1u + 3u * l.segments);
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

// Bends axis `id` at random along its way and keeps its length and the direction of its foot.
// Thin wood turns the most and stems the least. Call it once the axis has its path and
// thickness, and before anything grows from it.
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
