// Where a tree's heads of flowers or fruit grow. `flora_sprig_blooms.wesl` models one head, and
// `Bloom` there describes them. ProcThreeTree 2.31.0 src/grow.js, `inflorescences`.
//
// Heads take their random numbers from one stream of their own, so that changing them moves
// neither a leaf nor a branch.

import package::flora_basal::{leader, leader_count};
import package::flora_common::{p, axes, deposit_leaf, radial, rng, signed, unit, PI, UP};
import package::flora_drawn_crowns::{KANUKA, NEINEI};
import package::flora_limb::{axis_at, wooded, DRAW};
import package::flora_sprig_blooms::{bloom, bloom_model, MOP};
import package::flora_sprig_mesh::sprig_draws;
import package::flora_sprig_organs::organ_length;
import package::flora_sprigs::{placement_capacity, placements, shoot_at, Placement};
import package::flora_trim::{is_added, stays};
import package::streams::{axis_angle, qmul};

// Values of `Bloom::pose`, the way that heads face: away from the branch, at the sky from the
// outside of the crown, up, and more or less steeply down.
const SUN = 1u;
const UPRIGHT = 2u;
const DOWN = 3u;
const PLUMB = 4u;
const HANG = 5u;
const DROOP = 6u;

// Number of the first head, past those of all leaves.
const FIRST_HEAD = 1u << 23u;

// Radius in metres at `t` along a limb, or along the trunk where `trunk` is set. `base` is its
// radius at its foot.
fn girth(base: f32, t: f32, trunk: bool) -> f32 {
    let collar = select(1.0 + 0.28 * exp(-15.0 * t), 1.0, trunk);
    return base * collar * (0.027 + 0.973 * pow(max(0.0, 1.0 - t), select(0.86, 0.76, trunk)));
}

var<private> stream: u32;
var<private> placed: u32;

fn draw() -> f32 {
    var state = stream;
    let value = rng(&state);
    stream = state;
    return value;
}

// Places a head at `foot` that faces along `way`, `size` metres long.
fn place(foot: vec3f, way: vec3f, size: f32, light: f32, id: u32) {
    if !stays(id, foot) {
        return;
    }
    let slot = placed;
    placed++;
    if slot >= placement_capacity() {
        return;
    }
    // Turn heads about their own axis, except those that bend over by their weight.
    let turn = select(2.39996 * f32(slot), 0.0, bloom.head == MOP);
    let heading = qmul(
        axis_angle(UP, atan2(-way.z, way.x)), axis_angle(vec3f(0, 0, 1), asin(clamp(way.y, -1.0, 1.0))),
    );
    let rotation = qmul(heading, axis_angle(vec3f(1, 0, 0), turn));
    // Versions of the head take turns.
    let model = bloom_model() + slot % bloom.versions;
    placements[model * placement_capacity() + slot / bloom.versions] = Placement(
        foot, size / organ_length(), rotation, vec3f(light), 1.0, FIRST_HEAD + slot, 1u + wooded(id), id, 0u,
    );
    deposit_leaf(foot);
}

// Places about `count` heads along axis `id`, from `range.x` to `range.y`. Those on a shoot
// grow from its middle, and those on a limb or trunk from its bark, `bark` metres thick at
// its foot. `cluster` is the middle of the foliage around them.
fn heads(id: u32, count: f32, range: vec2f, cluster: vec3f, bark: f32) {
    let trunk = axes[id].level == 0u;
    let hard = bark > 0.0;
    let n = u32(max(0.0, floor(count + draw())));
    for (var i = 0u; i < n; i++) {
        let t = min(1.0, range.x + (range.y - range.x) * (1.0 - (f32(i) + 0.7 * draw()) / f32(n)));
        let around = radial(2.0 * PI * draw());
        var foot = axis_at(id, t);
        // How far the drawn twig passes from the branch that it stands in for.
        var drawn = vec3f(0);
        if hard {
            foot += around * girth(bark, t, trunk);
        } else {
            drawn = shoot_at(id, t) - foot;
        }
        var outward = (foot - cluster) * vec3f(1, 0, 1);
        if dot(outward, outward) < 1e-8 {
            outward = around;
        }
        outward = unit(outward);

        var way: vec3f;
        switch bloom.pose {
            case SUN: {
                let top = axis_at(0u, 1.0);
                way = unit(vec3f(foot.x - 0.6 * top.x, 0, foot.z - 0.6 * top.z)) + 0.75 * UP + 0.4 * around;
            }
            case UPRIGHT: {
                way = UP + 0.26 * around + 0.12 * outward;
            }
            case DOWN: {
                way = 0.3 * around - UP;
            }
            case PLUMB: {
                way = 0.05 * around - UP;
            }
            case HANG: {
                way = 0.75 * around + 0.4 * outward - 0.75 * UP;
            }
            case DROOP: {
                way = 0.8 * around + 0.35 * outward + UP * (0.5 * draw() - 0.35);
            }
            default: {
                way = select(0.62 * outward + 0.62 * around + 0.62 * UP, around + 0.1 * UP, hard);
            }
        }
        let size = bloom.length * (0.86 + 0.28 * draw());

        // Skip two random numbers, which ProcThreeTree uses for the brightness and hue of a leaf.
        draw();
        draw();
        let light = min(1.5 * bloom.light, bloom.most_light);
        place(foot + drawn, unit(way), size, light * (0.94 + 0.12 * draw()), id);
    }
}

// Whether axis `id` is a leafy shoot that can carry heads. The twigs around the tip of a stem
// carry none.
fn is_bearing(id: u32) -> bool {
    // New twigs of a plant that was cut or pruned carry no heads either.
    if axes[id].spray <= 0.0 || axes[id].segments == 0u || is_added(id) {
        return false;
    }
    if p.s.drawn == KANUKA {
        // The last two of the four twigs on each fork.
        return ((id - p.s.first) % p.stride - 1u) % 5u >= 3u;
    }
    if p.s.drawn == NEINEI {
        // Every fifth rosette, from the second.
        var before = 0u;
        for (var other = p.s.first; other < id; other++) {
            before += u32(axes[other].spray > 0.0);
        }
        return before % 5u == 1u;
    }
    return axes[id].level == 3u && axes[axes[id].parent].level == 2u;
}

// The middle of the foliage around shoot `id`.
fn cluster_of(id: u32) -> vec3f {
    if p.s.drawn != 0u {
        return axes[id].points[0].xyz;
    }
    return axes[id].cluster;
}

fn middle_of(id: u32) -> vec3f {
    return axes[id].points[(axes[id].segments + 1u) / 2u].xyz;
}

// Sectors around the trunk and layers up it, which show how far out a crown reaches there.
const SECTORS = 12u;
const LAYERS = 16u;
var<workgroup> widest: array<f32, SECTORS * LAYERS>;
// Cells across the crown, seen from above, which show how high it reaches there.
const ROOF = 48u;
var<workgroup> roof: array<f32, ROOF * ROOF>;

fn sector_of(at: vec3f) -> u32 {
    let layer = u32(clamp(floor(10.0 * at.y / p.height), 0.0, f32(LAYERS - 1u)));
    return SECTORS * layer + min(SECTORS - 1u, u32((atan2(at.z, at.x) / PI + 1.0) * 5.99));
}
fn roof_of(at: vec3f) -> u32 {
    let cell = vec2i(floor(at.xz / (0.05 * p.height) + 0.5)) + i32(ROOF / 2u);
    let inside = vec2u(clamp(cell, vec2i(0), vec2i(i32(ROOF) - 1)));
    return ROOF * inside.x + inside.y;
}

// The height below which 3% of the `count` leafy shoots have their middle.
fn lowest(count: u32) -> f32 {
    let rank = u32(f32(count) * 0.03);
    // Halve the range of positive floating-point numbers until one is left.
    var low = 0u;
    var high = bitcast<u32>(4.0 * p.height);
    while low < high {
        let half = (low + high) / 2u;
        var below = 0u;
        for (var id = p.s.first; id < p.axis_count; id++) {
            below += u32(is_bearing(id) && middle_of(id).y <= bitcast<f32>(half));
        }
        if below > rank {
            high = half;
        } else {
            low = half + 1u;
        }
    }
    return bitcast<f32>(low);
}

// How many heads shoot `id` gets compared with others, so that they gather on the outside of
// the crown. `low` is from `lowest`.
fn share_of(id: u32, low: f32) -> f32 {
    let at = middle_of(id);
    let h = p.height;
    let up = at.y / h;
    // The few lowest shoots hang in front of the bole and stay leafy, as do sprouts on it.
    if at.y < low {
        return 0.0;
    }
    let bole = axis_at(0u, clamp(up, 0.0, 1.0));
    let stem = max(p.radius * (h / 10.0) * 1.6, 0.095 * h);
    if up < p.start + 0.18 && length(at.xz - bole.xz) < stem {
        return 0.0;
    }
    let reach = max(length(at.xz) / max(0.01, widest[sector_of(at)]), 2.5 * (up - 0.6));
    var share = 1.0 - bloom.outer * (1.0 - reach * reach);
    if bloom.crest > 0.0 {
        // They favour the sunlit top of each dome of the crown.
        let depth = (roof[roof_of(at)] - at.y) / (bloom.crest * h);
        share *= max(0.0, 1.0 - depth) * clamp(3.0 * (up - p.start), 0.1, 1.0);
    }
    return share;
}

// Places heads on the shoots at the surface of the crown.
fn heads_outside() {
    var count = 0u;
    for (var id = p.s.first; id < p.axis_count; id++) {
        if is_bearing(id) {
            let at = middle_of(id);
            let sector = sector_of(at);
            widest[sector] = max(widest[sector], length(at.xz));
            let cell = roof_of(at);
            roof[cell] = max(roof[cell], at.y);
            count++;
        }
    }
    let low = lowest(count);
    var total = 0.0;
    for (var id = p.s.first; id < p.axis_count; id++) {
        if is_bearing(id) {
            total += share_of(id, low);
        }
    }
    let mean = total / f32(max(1u, count));
    for (var id = p.s.first; id < p.axis_count; id++) {
        if is_bearing(id) {
            let share = share_of(id, low);
            if share > 0.0 {
                heads(id, bloom.per * share / mean, bloom.along, cluster_of(id), 0.0);
            }
        }
    }
}

// Places racemes around the end of cane `id`, and a little way back along it. Most canes have
// them. ProcThreeTree 2.31.0 src/plants/woody-shoots.js, `cane`.
fn racemes(id: u32) {
    // These random numbers follow those of the leaves, in the stream that `flora_buds.wesl`
    // skips along.
    var leaves = axes[id].leaf_seed + 7u * axes[id].leaf_count * DRAW;
    if signed(&leaves) >= 0.71 {
        return;
    }
    hang_racemes(id, 0.029 * p.height * (1.0 + 0.13 * signed(&leaves)));
}

// Places the heads that cane `id` has on the day of a tree with a season.
fn racemes_of_the_day(id: u32) {
    // The canes with heads must not change with the number of leaves.
    var chances = p.seed + 7717u + DRAW * 31u * id;
    let chance = signed(&chances);
    let uneven = 1.0 + 0.13 * signed(&chances);
    if bloom.pose == UPRIGHT {
        // One head at the end of the cane. Three out of four canes have it.
        if chance < 0.5 {
            place(axis_at(id, 1.0), unit(axis_at(id, 1.0) - axis_at(id, 0.7) + 0.5 * UP), bloom.length * uneven,
                1.0, id);
        }
    } else if chance < 0.71 {
        hang_racemes(id, bloom.grown * 0.029 * p.height * uneven);
    }
}

fn hang_racemes(id: u32, size: f32) {
    for (var k = 0u; k < 5u; k++) {
        let back = f32(k);
        let way = unit(radial(axes[id].flower_angle + 2.39996 * back) + (0.45 - 0.3 * back) * UP);
        // Skip two random numbers, which ProcThreeTree uses for the brightness and hue of a leaf.
        draw();
        draw();
        let light = min(2.3, bloom.most_light) * (0.94 + 0.12 * draw());
        place(axis_at(id, 1.0 - 0.18 * back), way, size * (1.0 - 0.06 * back), light, id);
    }
}

// Places every head once the crown has grown and the leaves are placed.
fn place_blooms() {
    stream = p.seed + 7717u;
    placed = 0u;
    if p.s.cane != 0u {
        for (var id = p.s.first; id < p.axis_count; id++) {
            if axes[id].spray > 0.0 && p.organ_native != 0u && !is_added(id) {
                if bloom.grown > 0.0 {
                    racemes_of_the_day(id);
                } else {
                    racemes(id);
                }
            }
        }
        count_placed();
        return;
    }

    // Limbs and shoots take turns, in the order that they grew.
    for (var id = p.s.first; id < p.axis_count; id++) {
        if bloom.wood > 0.0 && (id - p.s.first) % p.stride == 0u && axes[id].segments > 0u && !is_added(id) {
            heads(id, bloom.wood, vec2f(0.16, 0.9), axes[id].points[0].xyz, 0.9 * axes[id].radius);
        }
        if bloom.outer == 0.0 && is_bearing(id) {
            heads(id, bloom.per, bloom.along, cluster_of(id), 0.0);
        }
    }
    if bloom.outer > 0.0 {
        heads_outside();
    }
    if bloom.apex > 0.0 {
        let stems = leader_count();
        for (var i = 0u; i < stems; i++) {
            let id = leader(i);
            heads(id, bloom.apex, bloom.apex_at, axes[id].points[0].xyz, 0.8 * p.radius);
        }
    }
    if bloom.trunk > 0.0 {
        heads(0u, bloom.trunk, vec2f(0.03, 0.62), axes[0].points[0].xyz, 0.94 * p.radius);
    }
    count_placed();
}

// Records how many heads there are of each version.
fn count_placed() {
    let total = min(placed, placement_capacity());
    for (var i = 0u; i < bloom.versions; i++) {
        sprig_draws[bloom_model() + i].instances = (total + bloom.versions - 1u - i) / bloom.versions;
    }
}
