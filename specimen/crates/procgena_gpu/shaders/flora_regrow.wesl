// The twigs that a plant grows after it was cut or pruned: shoots that break from the bark just
// below a cut, and buds behind the clipped ends of its twigs. ProcThreeTree 2.31.0 src/grow.js,
// `regrow` and `spray`.
import package::flora_common::{p, axes, radial, rng, unit, PI, UP};
import package::flora_continuation::FRAMES;
import package::flora_limb::{axis_at, limb, mark_spray, size_spray, Limb};
import package::flora_saw::{column_end, grid_of, read_rings, sawn_point};
import package::flora_sprigs::length_of;
import package::flora_trim::{is_cut, is_pruned, near_cut, SAWN};
import package::streams::frame;

// The random stream of the leaves on new shoots, apart from that of all other leaves.
const LEAF_SALT = 6899u;

// Segments along a new shoot.
const SHOOT_SEGMENTS = 10u;

// Lets a bud break behind every leafy twig that ends at the clipped surface of the plant. Run
// it before the plant is cut.
fn grow_buds() {
    if !is_pruned() {
        return;
    }
    var next = p.cut.first_bud;
    for (var id = 0u; id < p.cut.first_bud && next < p.cut.first_shoot; id++) {
        let bearing = axes[id].spray > 0.0 && axes[id].segments > 0u && axes[id].level >= 2u;
        if p.s.palm != 0u || !bearing || !near_cut(axis_at(id, 1.0)) {
            continue;
        }
        // Each bud has a stream of its own, so that pruning turns no other part of the plant.
        let seed = p.seed + 719u * id;
        var state = seed;
        let step = radial(rng(&state) * 2.0 * PI) * (p.height * 0.045) + UP * (p.height * 0.018);
        let radius = min(p.radius * 0.018, 0.001 * p.height);
        limb(next, &state, Limb(id, 0.66, axis_at(id, 0.66), step, radius, 3u, 3u, 3u, 0.0, 0.0));
        dress(next, axes[id].cluster, axes[id].light, 0.48, seed + 893u);
        next++;
    }
}

// Puts leaves on twig `id`, which faces away from `cluster`.
fn dress(id: u32, cluster: vec3f, light: f32, amount: f32, seed: u32) {
    mark_spray(id, cluster, light, amount);
    axes[id].bud_seed = max(seed, 1u);
    if p.bush != 0u {
        // Marks a leafy shoot, see `shrub_part` in `flora_buds.wesl`.
        axes[id].bells = 1u;
    }
    if p.s.continuation != 0u {
        // Leaves of these plants turn with the frames along their twig.
        for (var i = 0u; i <= axes[id].segments; i++) {
            let k = min(i, axes[id].segments - 1u);
            axes[id].points[FRAMES + i] = frame(unit(axes[id].points[k + 1u].xyz - axes[id].points[k].xyz));
        }
    }
}

// Grows new shoots around the ends of the stoutest stems. Run it once `saw_stems` has decided
// where they end.
fn regrow() {
    if !is_cut() || p.cut.shoots == 0u {
        return;
    }

    // Thin stems bear none. The others share the shoots by their girth.
    var widest = 0.0;
    for (var id = 0u; id < p.cut.first_shoot; id++) {
        if axes[id].segments > 0u && axes[id].saw.state == SAWN {
            widest = max(widest, axes[id].saw.radius);
        }
    }
    var stout = 0u;
    var girth = 0.0;
    for (var id = 0u; id < p.cut.first_shoot; id++) {
        if is_stout(id, widest) {
            stout++;
            girth += axes[id].saw.radius;
        }
    }
    let total = f32(min(p.cut.most, max(max(6u, p.branches), 2u * stout)));

    var state = p.seed + 6007u;
    var count = 0u;
    for (var id = 0u; id < p.cut.first_shoot; id++) {
        if !is_stout(id, widest) {
            continue;
        }
        let shoots = max(1u, u32(total * axes[id].saw.radius / girth + 0.5));
        read_rings(grid_of(id));
        for (var i = 0u; i < shoots && count < p.cut.shoots; i++) {
            sprout(id, i, count, &state);
            count++;
        }
    }
}

fn is_stout(id: u32, widest: f32) -> bool {
    return axes[id].segments > 0u && axes[id].saw.state == SAWN && axes[id].saw.radius > 0.35 * widest;
}

// Where a new shoot breaks from the bark: the place, the way out of the stem, and how far along
// the stem it is.
struct Spot {
    base: vec3f,
    out: vec3f,
    t: f32,
}

// The place on ring `row` of stem `id` that lies farthest towards `way`.
fn find_spot(id: u32, row: u32, way: vec3f) -> Spot {
    let g = grid_of(id);
    var middle = vec3f(0.0);
    var base = vec3f(0.0);
    var most = -3.4e38;
    for (var col = 0u; col < g.cols; col++) {
        let at = sawn_point(g, row, col, column_end(g, col).x, false).p;
        middle += at / f32(g.cols);
        if dot(at, way) > most {
            most = dot(at, way);
            base = at;
        }
    }
    let out = unit((base - middle) * vec3f(1, 0, 1) + 1e-6 * way);
    let saw = axes[id].saw;
    return Spot(base, out, saw.end * f32(max(row, g.extra) - g.extra) / f32(max(saw.top, g.extra + 1u) - g.extra));
}

// Grows shoot `i` of stem `id` with its leaves. It is number `count` of the plant's new shoots.
fn sprout(id: u32, i: u32, count: u32, state: ptr<function, u32>) {
    let saw = axes[id].saw;
    let stool = p.cut.height < 0.6;
    let deep = rng(state);
    let row = max(1u, max(saw.top, 1u) - 1u - u32(floor(f32(saw.top) * 0.25 * deep * deep)));
    // The first shoot of a stem breaks on the side that faces out of the clump. A stem in the
    // very middle has no such side, and must not divide by 0.
    let heading = atan2(saw.centre.z, saw.centre.x + 1e-9) +2.4 * f32(i) + 0.8 * (rng(state) - 0.5);
    let spot = find_spot(id, row, radial(heading));

    // Some race for the light. The others lean out from the crowd and stay shorter.
    let aside = fract(f32(count) * 0.7549 + 0.21 * rng(state));
    let lean = 0.14 + select(0.86, 0.62, stool) * aside;
    let tall = p.cut.reach * (1.05 - 0.4 * aside) * (0.8 + 0.3 * rng(state));
    let radius = min(0.3 * saw.radius, 0.013 * tall);
    let base = spot.base - spot.out * (0.6 * radius);

    // Break out sideways, then turn up.
    let shoot = p.cut.first_shoot + count * (1u + p.cut.pieces + p.cut.twigs);
    let rise = tall / sqrt(1.0 + lean * lean);
    var unused = *state;
    _ = rng(state);
    limb(shoot, &unused, Limb(id, spot.t, base, UP * rise, radius, SHOOT_SEGMENTS, 7u, 2u, 0.0, 0.0));
    for (var k = 1u; k <= SHOOT_SEGMENTS; k++) {
        let t = f32(k) / f32(SHOOT_SEGMENTS);
        // Some devices have no power of 0.
        let side = rise * lean * (1.0 - pow(max(1.0 - t, 1e-6), 1.9)) + 1.4 * radius * min(1.0, 6.0 * t);
        axes[shoot].points[k] = vec4f(base + spot.out * side + UP * (rise * (0.74 * t + 0.26 * t * t)), 0.0);
    }

    // The upper part is leafy. Models of whole twigs are too short for it, so several share it.
    let seed = p.seed + LEAF_SALT;
    let usual = select(0.0, length_of(1u), p.cut.pieces > 0u);
    if p.cut.pieces == 0u {
        if p.s.continuation == 0u {
            dress(shoot, base, 1.0, 0.85, seed + 719u * shoot);
            size_spray(shoot, 1.0, 0.42);
            axes[shoot].bells = 0u;
        }
    } else {
        let pieces = clamp(u32(round(0.58 * tall / usual)), 1u, p.cut.pieces);
        for (var k = 0u; k < pieces; k++) {
            let from_ = axis_at(shoot, 0.42 + 0.58 * f32(k) / f32(pieces));
            let to = axis_at(shoot, 0.42 + 0.58 * f32(k + 1u) / f32(pieces));
            let piece = shoot + 1u + k;
            var own = seed + 719u * piece;
            limb(piece, &own, Limb(shoot, 0.42, from_, to - from_, 0.28 * radius, 2u, 3u, 3u, 0.0, 0.0));
            dress(piece, base, 1.0, 0.85, seed + 719u * piece);
        }
    }

    for (var k = 0u; k < p.cut.twigs; k++) {
        let t = 0.22 + 0.76 * f32(k) / f32(p.cut.twigs);
        var step = radial(1.7 * f32(count) + 2.4 * f32(k)) * (tall * (0.09 + 0.18 * rng(state)) * (1.0 - 0.58 * t));
        step.y = tall * (0.05 + 0.12 * rng(state));
        if usual > 0.0 {
            step = unit(step) * clamp(length(step), 0.55 * usual, 1.15 * usual);
        }
        let twig = shoot + 1u + p.cut.pieces + k;
        limb(twig, state, Limb(shoot, t, axis_at(shoot, t), step, 0.28 * radius, 4u, 4u, 3u, 0.0, 0.0));
        dress(twig, base, 1.0, 1.2, seed + 719u * twig);
    }
}
