// Where a shrub's heads of flowers and clusters of fruit grow. `flora_sprig_heads.wesl` models
// them. ProcThreeTree 2.31.0 src/plants/shrub-blooms.js, `shrubBloom`.

import package::flora_common::{axes, deposit_leaf, p, radial, rng, unit, UP};
import package::flora_limb::{axis_at, wooded};
import package::flora_sprig_heads::{
    first_head, heads, tilt_of, ALONG, AROUND, EVEN, LEAFLESS, TILTS, VERSIONS,
};
import package::flora_sprig_mesh::sprig_draws;
import package::flora_sprigs::{placement_capacity, placements, shoot_at, Placement};
import package::flora_trim::{is_added, stays};
import package::streams::axis_angle;

// Number of the first head, past those of all leaves.
const FIRST_HEAD = 1u << 23u;
// The most kinds of head that one shrub has: its flowers and its fruit.
const ORGANS = 2u;
// The most large heads that keep their distance from each other.
const APART = 256u;

var<private> placed: array<u32, VERSIONS * ORGANS>;
var<private> total: u32;
var<private> apart: array<vec4f, APART>;
var<private> spaced: u32;

// Whether a head `gap` metres wide at `at` would run into an earlier one.
fn crowded(at: vec3f, gap: f32) -> bool {
    for (var i = 0u; i < min(spaced, APART); i++) {
        if distance(apart[i].xyz, at) < gap {
            return true;
        }
    }
    if spaced < APART {
        apart[spaced] = vec4f(at, 0);
        spaced++;
    }
    return false;
}

// Places the heads of kind `organ` that grow on shoot `id`, the `m`th on its fork.
fn on_shoot(id: u32, m: u32, organ: u32, state: ptr<function, u32>) {
    let head = heads[organ];
    let along = (head.flags & ALONG) != 0u;
    if !along && m < 2u {
        return;
    }

    // Most open where light reaches the outside of the crown.
    let tip = axis_at(id, 1.0);
    let exposed = length(tip / vec3f(p.spread * 1.15, 1.0, p.spread * 1.15)) / p.height;
    let reach = select(saturate(3.0 * (exposed - 0.4)), 1.0, (head.flags & EVEN) != 0u);
    let outward = vec3f(tip.x, 0.55 * max(0.0, tip.y - 0.35 * p.height), tip.z);
    let around = (head.flags & AROUND) != 0u;
    for (var k = 0u; k < head.sites; k++) {
        if rng(state) >= head.odds * reach {
            continue;
        }
        let t = select(head.seat, 0.12 + 0.86 * (f32(k) + 0.7 * rng(state)) / f32(head.sites), along);
        let at = shoot_at(id, t);
        // Fruit on a drooping shoot would otherwise lie on the ground.
        if !stays(id, at) || at.y < head.low || (head.apart > 0.0 && crowded(at, head.apart)) {
            continue;
        }

        // Heads along a shoot face all ways, and those at its end face out of the shrub.
        var out = outward;
        if dot(out, out) < 1e-8 {
            out = vec3f(0.3, 0, 1);
        }
        out = unit(out);
        let turn = 2.39996323 * f32(k) + 6.2831853 * rng(state);
        if around {
            out = unit(radial(turn) + UP * (1.4 * rng(state) - 0.7));
        } else if along {
            out = unit(out + 0.6 * radial(turn));
        }

        // Take the model that faces up most nearly as steeply, one of two at random.
        let tilt = asin(clamp(out.y, -1.0, 1.0));
        let step = tilt_of(1u, around) - tilt_of(0u, around);
        let tilted = u32(clamp(round((tilt - tilt_of(0u, around)) / step), 0.0, f32(TILTS - 1u)));
        let version = tilted + TILTS * u32(rng(state) < 0.5);
        let size = 0.88 + 0.24 * rng(state);
        let light = axes[id].light * head.light * (0.94 + 0.12 * rng(state));
        place(at, axis_angle(UP, atan2(-out.z, out.x)), size, light, id, VERSIONS * organ + version);
    }
}

fn place(at: vec3f, turn: vec4f, size: f32, light: f32, id: u32, version: u32) {
    let slot = placed[version];
    if slot >= placement_capacity() {
        return;
    }
    placed[version]++;
    placements[(first_head() + version) * placement_capacity() + slot] = Placement(
        at, size, turn, vec3f(light), 1.0, FIRST_HEAD + total, 1u + wooded(id), id, 0u,
    );
    total++;
    deposit_leaf(at);
}

// Places all heads once the shrub has grown and its leaves are placed. Leaves keep random
// numbers of their own, so the shrub looks the same without its flowers.
fn place_heads() {
    for (var organ = 0u; organ < arrayLength(&heads); organ++) {
        spaced = 0u;
        let bare = (heads[organ].flags & LEAFLESS) != 0u;
        for (var id = 1u; id < p.axis_count; id++) {
            var state = p.seed + 7919u * id + 60607u * (organ + 1u);
            // `flora_shrub.wesl` numbers the shoots of a fork from 1.
            // Twigs that broke out after a cut are too young to flower.
            if axes[id].segments == 0u || is_added(id) {
                continue;
            }
            if axes[id].bells != 0u {
                on_shoot(id, axes[id].bells - 1u, organ, &state);
            } else if bare && axes[id].level == 2u {
                on_shoot(id, 0u, organ, &state);
            }
        }
        for (var v = 0u; v < VERSIONS; v++) {
            let model = VERSIONS * organ + v;
            sprig_draws[first_head() + model].instances = placed[model];
        }
    }
}
