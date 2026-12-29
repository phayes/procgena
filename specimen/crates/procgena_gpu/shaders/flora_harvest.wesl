// Where a tree's clusters of fruit grow. `flora_sprig_harvest.wesl` models them. ProcThreeTree
// 2.31.0 src/plants/tree-fruit.js.
//
// Fruit on shoots spreads evenly around the edge of the crown. Fruit on old wood grows on the
// trunk or hangs from the underside of heavy limbs.

import package::flora_blooms::girth;
import package::flora_common::{p, axes, deposit_leaf, radial, rng, unit, PI, UP};
import package::flora_limb::{axis_at, wooded};
import package::flora_sprig_harvest::{harvest, harvest_model, SAUSAGE, TRUNK, TWIG, VERSIONS};
import package::flora_sprig_mesh::sprig_draws;
import package::flora_sprigs::{placement_capacity, placements, shoot_at, Placement};
import package::flora_trim::{is_gone, is_regrown, stays};
import package::streams::axis_angle;

// Number of the first cluster, past those of all leaves and flower heads.
const FIRST_CLUSTER = 3u << 22u;

var<private> stream: u32;
var<private> placed: array<u32, VERSIONS>;
var<private> clusters: u32;

fn draw() -> f32 {
    var state = stream;
    let value = rng(&state);
    stream = state;
    return value;
}

// Places a cluster at `at` on axis `id`. `out` points away from the wood.
fn place(at: vec3f, out: vec3f, id: u32, version: u32) {
    if !stays(id, at) {
        return;
    }
    let slot = placed[version];
    placed[version]++;
    clusters++;
    if slot >= placement_capacity() {
        return;
    }
    let turn = axis_angle(UP, atan2(-out.z, out.x));
    placements[(harvest_model() + version) * placement_capacity() + slot] = Placement(
        at, 1.0, turn, vec3f(1), 1.0, FIRST_CLUSTER + clusters, 1u + wooded(id), id, 0u,
    );
    deposit_leaf(at);
}

// Sectors around the trunk and layers up it, which show how far out a crown reaches there.
const SECTORS = 12u;
const LAYERS = 16u;
var<workgroup> widest: array<f32, SECTORS * LAYERS>;

fn is_shoot(id: u32) -> bool {
    return axes[id].level >= 2u && axes[id].segments > 0u && !is_regrown(id) && stays(id, axis_at(id, 1.0));
}

// How far a shoot's end lies inside the edge of the crown, in metres.
fn depth_of(at: vec3f) -> f32 {
    let layer = u32(clamp(floor(8.0 * at.y / p.height), 0.0, f32(LAYERS - 1u)));
    let sector = SECTORS * layer + min(SECTORS - 1u, u32((atan2(at.z, at.x) / PI + 1.0) * 5.99));
    let reach = length(at.xz);
    widest[sector] = max(widest[sector], reach);
    return widest[sector] - reach;
}

fn on_shoots() {
    let twigs = harvest.site == TWIG;
    var shoots = 0u;
    for (var id = p.s.first; id < p.axis_count; id++) {
        if is_shoot(id) {
            depth_of(axis_at(id, 1.0));
            shoots++;
        }
    }

    // Find the depth that takes in at least the outer 30% of shoots, by halving the range of
    // positive floating-point numbers until one is left.
    let wanted = max(min(harvest.count, shoots), u32(ceil(0.3 * f32(shoots))));
    var low = 0u;
    var high = bitcast<u32>(4.0 * p.height);
    while !twigs && low < high {
        let half = (low + high) / 2u;
        var inside = 0u;
        for (var id = p.s.first; id < p.axis_count; id++) {
            if is_shoot(id) {
                inside += u32(depth_of(axis_at(id, 1.0)) <= bitcast<f32>(half));
            }
        }
        if inside >= wanted {
            high = half;
        } else {
            low = half + 1u;
        }
    }

    // Count the shoots that may bear fruit, and then give it to some at even intervals.
    var able = 0u;
    var next = 0u;
    var n = 0u;
    for (var pass_ = 0u; pass_ < 2u; pass_++) {
        var i = 0u;
        for (var id = p.s.first; id < p.axis_count; id++) {
            if !is_shoot(id) {
                continue;
            }
            let at = axis_at(id, 1.0);
            // The lowest strands stay clear.
            if select(depth_of(at) > bitcast<f32>(low), at.y <= 0.24 * p.height, twigs) {
                continue;
            }
            if pass_ == 1u && next < n && i == u32((f32(next) + 0.5) * f32(able) / f32(n)) {
                place(shoot_at(id, 1.0), unit(vec3f(at.x, 0, at.z) + vec3f(1e-5, 0, 0)), id, u32(draw() * 5.999));
                next++;
            }
            i++;
        }
        able = i;
        n = min(harvest.count, able);
    }
}

// Whether axis `id` is a limb that is high enough to bear fruit.
fn is_bough(id: u32) -> bool {
    return axes[id].level == 1u && axes[id].segments > 0u && !is_gone(id) && axis_at(id, 1.0).y > 0.2 * p.height;
}

fn on_old_wood() {
    var boughs = 0u;
    for (var id = 0u; id < p.axis_count; id++) {
        boughs += u32(is_bough(id));
    }
    let on_trunk = select(0u, u32(round(0.45 * f32(harvest.count))), harvest.site == TRUNK);
    for (var k = 0u; k < harvest.count; k++) {
        let bole = k < on_trunk || boughs == 0u;
        if bole && harvest.site != TRUNK {
            break;
        }

        // Go through the limbs in steps that spread the fruit over all of them.
        var id = 0u;
        var t = 0.17 + 0.5 * (f32(k) + 0.6 * draw()) / f32(max(1u, on_trunk));
        if !bole {
            var left = u32(fract(f32(k - on_trunk) * 0.618034 + 0.05 * draw()) * f32(boughs));
            for (id = 1u; id < p.axis_count; id++) {
                if is_bough(id) {
                    if left == 0u {
                        break;
                    }
                    left--;
                }
            }
            t = select(0.12 + 0.42 * draw(), 0.42 + 0.5 * draw(), harvest.form == SAUSAGE);
        }

        let foot = axis_at(id, t);
        var out = radial(2.0 * PI * draw());
        if !bole {
            // Stay clear of the exact underside, where fruit would hide in shade.
            let lean = 1.1 * (draw() - 0.5);
            let along = unit(axis_at(id, min(1.0, t + 0.05)) - axis_at(id, max(0.0, t - 0.05)));
            let under = vec3f(-lean, -1, -lean);
            out = unit(under - along * dot(under, along));
        }
        let radius = girth(select(axes[id].radius, p.radius, bole), t, bole);
        let at = foot + out * (radius - 0.25 * min(radius, 0.05));
        if at.y < 2.0 * harvest.size + 0.25 {
            continue;
        }
        let versions = VERSIONS / 2u;
        let version = u32(draw() * (f32(versions) - 0.001));
        place(at, unit(vec3f(out.x, 0, out.z) + vec3f(1e-5, 0, 0)), id, version + select(versions, 0u, bole));
    }
}

// Places every cluster once the crown has grown and the leaves are placed.
fn place_harvest() {
    stream = p.seed + 60607u;
    if harvest.site >= 2u {
        on_old_wood();
    } else {
        on_shoots();
    }
    for (var v = 0u; v < VERSIONS; v++) {
        sprig_draws[harvest_model() + v].instances = min(placed[v], placement_capacity());
    }
}
