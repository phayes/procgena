// What cutting and pruning leave of a plant. `flora_saw.wesl` decides where each limb ends, and
// `flora_regrow.wesl` grows the new shoots. ProcThreeTree 2.31.0 src/pruning.js, and `inside` in
// src/grow.js.
import package::flora_common::{p, axes, unit};

// Values of `Saw::state`: a whole limb, one that ends at a cut, and one that is gone.
const WHOLE = 0u;
const SAWN = 1u;
const GONE = 2u;

// How a plant is cut and pruned, written by `words` in `src/flora/cuts.rs`. Lengths are in
// metres.
struct Cut {
    // Height of the cut, or 0 for none, and its slope.
    height: f32, slope: f32,
    // Whether the side branches below the cut go as well.
    clear: u32,
    // The first of the twigs that break out behind pruned ends, and of the shoots that grow
    // back after a cut. Both come after all other limbs, in this order.
    first_bud: u32, first_shoot: u32,
    // The most shoots, the pieces that each one's leafy part is shared into, and its twigs.
    shoots: u32, pieces: u32, twigs: u32,
    // The most stout stems that take a full share of the shoots.
    most: u32,
    // How far the plant has grown back, from 0 to 1, and the length of the longest shoots.
    age: f32, reach: f32,
    // The leaves grow between these two shares of the plant's height.
    low: f32, high: f32,
    // Half the width of the box that the plant is pruned to, its height and half its depth.
    // 0 leaves a side free.
    width: f32, top: f32, depth: f32,
    // About how many triangles each branch of a pruned conifer had before it was pruned, or 0
    // for other plants.
    unpruned_branch: u32,
}

fn is_cut() -> bool {
    return p.cut.height > 0.0;
}

fn is_pruned() -> bool {
    return p.cut.width + p.cut.top + p.cut.depth > 0.0;
}

// Whether limb `id` broke out after the plant was cut or pruned.
fn is_added(id: u32) -> bool {
    return id >= p.cut.first_bud;
}

// Whether limb `id` is part of the shoots that grew back after a cut.
fn is_regrown(id: u32) -> bool {
    return id >= p.cut.first_shoot;
}

fn is_gone(id: u32) -> bool {
    return axes[id].saw.state == GONE;
}

// Whether the end of a twig reaches the clipped surface of the plant, where its shoots grow
// more densely.
fn near_cut(at: vec3f) -> bool {
    let c = p.cut;
    return (c.top > 0.0 && at.y > 0.85 * c.top)
        || (c.width > 0.0 && abs(at.x) > 0.85 * c.width)
        || (c.depth > 0.0 && abs(at.z) > 0.85 * c.depth);
}

// Moves one coordinate inside `cap`. The last fifth takes in everything that lies outside.
// `x` is the coordinate, and `y` how far it moves for each metre that the original does.
fn ease(x: f32, cap: f32) -> vec2f {
    let far = abs(x);
    if cap <= 0.0 || far <= 0.8 * cap {
        return vec2f(x, 1.0);
    }
    let over = 5.0 * far / cap - 3.0;
    return vec2f(sign(x) * cap * (1.0 - 0.2 / over), 1.0 / (over * over));
}

// Moves a point of the plant into the box that it is pruned to.
fn prune(at: vec3f) -> vec3f {
    let c = p.cut;
    let y = select(at.y, ease(at.y, c.top).x, at.y > 0.0);
    return vec3f(ease(at.x, c.width).x, y, ease(at.z, c.depth).x);
}

// The direction in which a surface at `at` faces after `prune` has moved it.
fn prune_normal(at: vec3f, normal: vec3f) -> vec3f {
    let c = p.cut;
    let y = select(1.0, ease(at.y, c.top).y, at.y > 0.0);
    return unit(normal / max(vec3f(ease(at.x, c.width).y, y, ease(at.z, c.depth).y), vec3f(1e-4)));
}

// Where a copy of a model goes: its start, the way it points and how much of its size it keeps.
struct Placed {
    start: vec3f,
    way: vec3f,
    share: f32,
}

// Moves a copy of a model into the box. `reach` is the far end of the model from its start, as
// it is placed. The copy keeps close to its size, and turns to follow its twig.
fn prune_copy(at: vec3f, reach: vec3f) -> Placed {
    let start = prune(at);
    let end = prune(at + reach) - start;
    let share = length(end) / max(length(reach), 1e-9);
    // Halfway between the twig's old direction and the one it is bent to.
    let way = unit(unit(end + 1e-7 * reach) + 0.35 * unit(reach));
    return Placed(start, way, clamp(share, 0.7, 1.0));
}

// How much of its size a model that spans `size` keeps, so that it fits in the box that the
// plant is pruned to.
fn box_share(size: vec3f) -> f32 {
    let c = p.cut;
    var share = 1.0;
    if c.width > 0.0 {
        share = min(share, 2.0 * c.width / size.x);
    }
    if c.top > 0.0 {
        share = min(share, c.top / size.y);
    }
    if c.depth > 0.0 {
        share = min(share, 2.0 * c.depth / size.z);
    }
    return share;
}

// How far a model that spans from `low` to `high` must move to lie inside the box that the
// plant is pruned to. It must be small enough, see `box_share`.
//
// `least` and `most` are the corners of the model on the plant before pruning. The shoots that
// were farthest out then still cover the others.
fn into_box(low: vec3f, high: vec3f, least: vec3f, most: vec3f) -> vec3f {
    let c = p.cut;
    var shift = vec3f(0.0);
    if c.width > 0.0 {
        shift.x = inward(low.x, high.x, least.x, most.x, c.width);
    }
    if c.top > 0.0 {
        shift.y = min(0.0, layer(most.y, c.top) - high.y);
    }
    if c.depth > 0.0 {
        shift.z = inward(low.z, high.z, least.z, most.z, c.depth);
    }
    return shift;
}

// The same along one axis, between `-cap` and `cap`.
fn inward(low: f32, high: f32, least: f32, most: f32, cap: f32) -> f32 {
    let shift = min(0.0, layer(most, cap) - high) + max(0.0, -layer(-least, cap) - low);
    return shift + min(0.0, cap - high - shift) + max(0.0, -cap - low - shift);
}

// How far out leaves may reach that reached out to `x` before pruning. They stay in the same
// order, and a little farther out than `ease` takes their twigs, to cover them.
fn layer(x: f32, cap: f32) -> f32 {
    return min(cap, ease(max(x, 0.8 * cap), cap).x + 0.02 * cap);
}

// Whether the plant keeps a leaf, flower or fruit that grows at `at` on limb `id`.
fn stays(id: u32, at: vec3f) -> bool {
    if is_gone(id) {
        return false;
    }
    if is_cut() && !is_regrown(id) {
        if p.cut.clear != 0u {
            return false;
        }
        if axes[id].saw.state == SAWN && !below(id, at) {
            return false;
        }
    }
    // `thin_crown` keeps or removes a twig with all that it bears.
    return is_twig(id) || in_range(id, at);
}

// Whether a point on limb `id` lies between the two heights that the leaves keep to.
fn in_range(id: u32, at: vec3f) -> bool {
    // The two limits wander from twig to twig, or the crown would look clipped.
    let low = p.cut.low;
    let high = p.cut.high;
    let edge = 0.05 * (fract(f32(id) * 0.618034) - 0.5);
    return (low <= 0.0 || at.y > p.height * (low + edge)) && (high >= 1.0 || at.y < p.height * (high + edge));
}

// Whether limb `id` is a leafy twig, a thorn or stalk on one, or the frond of a palm.
fn is_twig(id: u32) -> bool {
    let leafy = axes[id].spray > 0.0;
    if p.s.palm != 0u {
        return leafy && axes[id].level > 0u;
    }
    return axes[id].level == 3u && (leafy || axes[axes[id].parent].level >= 2u);
}

// Whether limb `id` is a small branch, which can go once it bears nothing.
fn is_branch(id: u32) -> bool {
    return p.s.palm == 0u && axes[id].level == 2u && axes[id].landing == 0u;
}

fn middle_of(id: u32) -> vec3f {
    let half = axes[id].segments / 2u;
    let odd = axes[id].segments % 2u;
    return 0.5 * (axes[id].points[half].xyz + axes[id].points[half + odd].xyz);
}

// Removes the twigs outside the heights that the leaves keep to, and the small branches there
// that are left with none. Run it once all limbs have grown, before anything is drawn.
fn thin_crown() {
    if p.cut.low <= 0.0 && p.cut.high >= 1.0 {
        return;
    }

    // A twig goes if its middle lies outside, and thorns go with the twig that they grow on. A
    // branch goes if its tip does, unless a twig on it stays, which is only known afterwards.
    for (var id = 0u; id < p.axis_count; id++) {
        if axes[id].segments == 0u || axes[id].saw.state != WHOLE {
            continue;
        }
        let host = axes[id].parent;
        if is_twig(id) {
            let bare = axes[host].level == 3u && is_gone(host);
            if bare || !in_range(id, middle_of(id)) {
                axes[id].saw.state = GONE;
                drop_branch(host);
            }
        } else if axes[id].spray > 0.0 {
            drop_branch(id);
        }
    }

    // Put back all branches on the way down from what stays.
    for (var id = 0u; id < p.axis_count; id++) {
        if axes[id].segments == 0u || is_gone(id) {
            continue;
        }
        var host = axes[id].parent;
        while is_branch(host) {
            if is_gone(host) {
                axes[host].saw.state = WHOLE;
            }
            host = axes[host].parent;
        }
    }
}

// Removes branch `id`, and those that it grows on, as far as their tips lie outside the heights
// that the leaves keep to.
fn drop_branch(id: u32) {
    var at = id;
    while is_branch(at) && axes[at].saw.state == WHOLE {
        let tip = axes[at].points[axes[at].segments].xyz;
        if in_range(at, tip) {
            return;
        }
        axes[at].saw.state = GONE;
        at = axes[at].parent;
    }
}

// Whether a point near limb `id` lies on the part that a cut left. An arching stem may come
// down again beyond the cut.
fn below(id: u32, at: vec3f) -> bool {
    let saw = axes[id].saw;
    if dot(at - saw.centre, saw.normal) > 0.0 {
        return false;
    }
    return nearest(id, at) <= saw.end + 0.5 / f32(axes[id].segments);
}

// How far along limb `id` its path passes closest to a point, from 0 to 1.
fn nearest(id: u32, at: vec3f) -> f32 {
    let n = axes[id].segments;
    var best = 3.4e38;
    var place = 0.0;
    for (var i = 0u; i < n; i++) {
        let from_ = axes[id].points[i].xyz;
        let step = axes[id].points[i + 1u].xyz - from_;
        let t = saturate(dot(at - from_, step) / max(dot(step, step), 1e-12));
        let d = distance(at, from_ + step * t);
        if d < best {
            best = d;
            place = (f32(i) + t) / f32(n);
        }
    }
    return place;
}

// How far along limb `id` its wood ends, from 0 to 1.
fn wood_end(id: u32) -> f32 {
    return select(1.0, axes[id].saw.end, axes[id].saw.state == SAWN);
}
