// A sprig is a small piece of a plant's crown modelled from triangles. Build each
// model once, then place copies of it through the crown and shade every copy
// according to the foliage above it.
//
// On broadleaf plants a sprig is a shoot with all its leaves, and flowers and fruit
// have models of their own. On conifers it is one small branch with its needles. Palms,
// rosettes and other plants without ordinary shoots have single leaves.
//
// A sprig starts at the origin and points along +X before tilting up or down.
// With +Y as up, turning the sprig to follow a shoot keeps its leaves facing skyward.

import package::flora_paint_common::p as paint;
import package::flora_common::{p, axes, bounds, density, vertices, UP, PI, unit, rng, signed, voxel, deposit_leaf, rotate_fallen, topple, CARD_SPRIGS, FALL, LEAF_SPRIGS, SHOOT_SPRIGS, SNOW, UPROOTED};
import package::flora_sprig_fans::{grow_fan, has_fans};
import package::flora_buds::{cane_share, flat_angle, group_size, shoot_radius, FLAT_BRANCHES, FLAT_RANK, FLAT_ROLL, FLAT_TILT};
import package::flora_limb::{axis_at, wooded};
import package::flora_spray::{Blade, fresh_tint, model_length, organ_tile, roll_about, autumn_tint};
import package::flora_sprig_leaves::unfold_leaf;
import package::flora_sprig_mesh::{begin_model, begin_piece, end_piece, finish_model, kinds, pack_piece, piece, piece_capacity, resume_model, sprig_draws, sprig_vertices, triangle, SHOOT};
import package::flora_organ::{BLOOMS, PETALS};
import package::flora_sprig_organs::{grow_organ, organ_length};
import package::flora_sprig_petals::{grow_truss, grow_trussless, trussless};
import package::flora_sprig_twiglets::grow_twiglet;
import package::flora_trim::{box_share, into_box, is_pruned, prune_copy, stays, SAWN};
import package::streams::{qmul, axis_angle, between};
import package::surface::{Point, rotate};
import nibe_gpu::bits::float::ordered::encode_ordered_vec3f;

// Each combination of slope, length and fullness gives one model of a leafy shoot.
// Keep their product in step with `SHOOT_KINDS` in `src/flora/sprigs.rs`. Models of
// flowers and fruit follow the shoots.
const SLOPES = 4u;
const LENGTHS = 3u;
const VERSIONS = 2u;
const SHOOT_KINDS = SLOPES * LENGTHS * VERSIONS;

// Spacing between twig angles in radians.
const SLOPE_STEP = 0.47;

// Number of sections along a twig and sides around it.
const TWIG_ROWS = 4u;
const TWIG_SIDES = 3u;

struct Placement {
    position: vec3f,
    scale: f32,
    rotation: vec4f,
    // Red, green and blue factors applied to leaf colours.
    tint: vec3f,
    // Brightness factor applied to the twig.
    shade: f32,
    // Starting index for numbering the leaves on this shoot.
    source: u32,
    joint: u32,
    // Index of the shoot, which identifies the twig.
    shoot: u32,
    padding: u32,
}

@group(0) @binding(9) var<storage, read_write> placements: array<Placement>;

// Each model has its own space for placements.
fn placement_capacity() -> u32 {
    return arrayLength(&placements) / kinds();
}

// Angle in radians for a slope index. Negative angles point downwards. Shrubs hold
// their shoots more upright than trees do.
fn slope_of(slope: u32) -> f32 {
    return select(-0.61, -0.03, p.bush != 0u) + SLOPE_STEP * f32(slope);
}

// Twig lengths in metres at the two ends of the model range.
fn length_range() -> vec2f {
    if p.s.wand != 0u {
        return p.s.blade_length * FLAT_BRANCHES;
    }
    if p.bush != 0u {
        return p.height * vec2f(0.055, 0.29);
    }
    let lateral = p.height * p.lateral;
    return 1.1 * vec2f(0.042 * lateral, 0.029 * lateral + 0.084 * p.height * p.spread);
}
fn length_of(length: u32) -> f32 {
    let range = length_range();
    return range.x * pow(range.y / range.x, f32(length) / f32(LENGTHS - 1u));
}

struct Twig {
    chord: vec3f,
    length: f32,
    phase: f32,
    radius: f32,
}

// Point along the curved twig, from the base at `t = 0` to the tip at `t = 1`.
fn along(twig: Twig, t: f32) -> vec3f {
    let wander = p.twist * 0.049 * (sin(5.0 * t + twig.phase) - sin(twig.phase));
    return twig.length * (twig.chord * t + UP * (0.16 * sin(PI * t)) + vec3f(0, 0, wander));
}

// Middle of the drawn twig at `t`. Its sections are straight, so they pass a little inside
// the curve that `along` follows.
fn on_twig(twig: Twig, t: f32) -> vec3f {
    let row = min(floor(t * f32(TWIG_ROWS)), f32(TWIG_ROWS - 1u));
    let start = along(twig, row / f32(TWIG_ROWS));
    let end = along(twig, (row + 1.0) / f32(TWIG_ROWS));
    return mix(start, end, t * f32(TWIG_ROWS) - row);
}

// Number of leaves on a sprig. Version 0 has 12.5% fewer than the recipe asks
// for, and version 1 has 12.5% more, before rounding.
fn leaves_in(version: u32) -> u32 {
    let fullness = 0.875 + 0.25 * f32(version);
    return u32(round(select(p.density_hi * p.s.spray, p.shrub_hi, p.bush != 0u) * fullness));
}

// Whether model `id` is a leafy shoot. The other models each take the place of one
// picture.
fn is_shoot(id: u32) -> bool {
    return p.sprigs == SHOOT_SPRIGS && id < SHOOT_KINDS;
}

// The picture that model `id` takes the place of, unless it is a leafy shoot. Where
// `varied_flowers` holds, flowers count on from 2, past the last picture.
fn tile_of(id: u32) -> u32 {
    return select(id, 2u + id - SHOOT_KINDS, p.sprigs == SHOOT_SPRIGS);
}

// Whether model `id` is a flower, fruit or cone.
fn is_organ(id: u32) -> bool {
    return !is_shoot(id) && organ_tile(tile_of(id));
}

// Whether some leaves of each shoot are trusses of flowers instead.
fn opens() -> bool {
    return p.sprigs == SHOOT_SPRIGS && p.s.organ == 1u && p.bush == 0u && p.s.axillary == 0u;
}

// Builds model `id` if it is a flower, fruit or cone, other than a flower with petals or a
// whole head, which `flora_sprig_blooms.wesl` models.
fn grow_organ_model(id: u32) {
    if id >= kinds() || !is_organ(id) || paint.blossom == PETALS || paint.blossom == BLOOMS {
        return;
    }
    begin_model(id);
    grow_organ(tile_of(id));
    finish_model(id);
}

// Builds model `id` if it is a flower with petals, or adds the trusses of flowers to a
// leafy shoot that `grow_sprig` has built.
fn grow_petal_model(id: u32) {
    let shoot = is_shoot(id);
    if id >= kinds() || paint.blossom != PETALS || !(is_organ(id) || (shoot && opens())) {
        return;
    }
    if !shoot && trussless(tile_of(id)) {
        begin_model(id);
        grow_trussless(tile_of(id));
        finish_model(id);
        return;
    }

    if shoot {
        resume_model(id);
    } else {
        begin_model(id);
    }
    // Every leaf of a shoot may be a truss. Other models are a single one.
    var state = shoot_seed(id);
    let twig = shoot_twig(id, &state);
    let count = select(1u, leaves_in(id % VERSIONS), shoot);
    let turn = signed(&state) * PI;
    for (var i = 0u; i < count; i++) {
        var truss = Blade(
            vec3f(0), vec3f(1, 0, 0), vec3f(0, 0, 1), organ_length(), 0.5, UP, 0.0, tile_of(id), vec3f(1), false, true,
        );
        var number = 0u;
        var seed = tile_of(id);
        if shoot {
            truss = leaf_on(twig, i, count, turn, &state);
            number = i;
            seed = i;
        }
        if truss.tile >= 2u {
            grow_truss(truss.base, truss.dir, truss.size, truss.colour, number, seed);
        }
    }
    finish_model(id);
}

// Builds piece `number` of model `id` of a broadleaf plant, unless it is a flower or fruit.
fn grow_sprig(id: u32, number: u32) {
    if id >= kinds() || is_organ(id) || number >= piece_capacity() {
        return;
    }
    begin_piece(id, number);
    grow_piece(id);
    end_piece(id);
}

// Puts piece `number` of model `id` in its place once `grow_sprig` has built all of them. Every
// lane of `lanes` must call this.
fn pack_sprig(id: u32, number: u32, lane: u32, lanes: u32) {
    if id < kinds() && !is_organ(id) && number < piece_capacity() {
        pack_piece(id, number, lane, lanes);
    }
}

// Adds the current piece of model `id`.
fn grow_piece(id: u32) {
    if is_shoot(id) {
        grow_leafy_shoot(id);
    } else {
        grow_single_leaf(id);
    }
}

// One leaf, level and pointing along +X.
fn grow_single_leaf(tile: u32) {
    if has_fans() {
        grow_fan(tile);
        return;
    }
    // Light the leaves as part of the rounded tuft that they grow in.
    let normal = unit(vec3f(1.3, 0.65, 0));
    let blade = Blade(
        vec3f(0), vec3f(1, 0, 0), vec3f(0, 0, 1), model_length(tile), p.leaf_width, normal, 0.085, tile, vec3f(1), false, false,
    );
    // `grow_twiglets` builds the ones that hold twiglets.
    if p.s.twig_style == 0u || tile == 0u {
        unfold_leaf(blade, 0u);
    }
}

// Adds the twiglets of model `id` once `grow_sprig` has built the rest of it.
fn grow_twiglets(id: u32) {
    if id >= kinds() || is_organ(id) || (!is_shoot(id) && id == 0u) {
        return;
    }
    resume_model(id);

    // A leafy shoot has a twiglet in place of some leaves. Other models are a single one.
    let shoot = is_shoot(id);
    var state = shoot_seed(id);
    let twig = shoot_twig(id, &state);
    let count = select(1u, leaves_in(id % VERSIONS), shoot);
    let turn = signed(&state) * PI;
    for (var i = 0u; i < count; i++) {
        var blade = Blade(
            vec3f(0), vec3f(1, 0, 0), vec3f(0, 0, 1), model_length(id), 0.0, unit(vec3f(1.3, 0.65, 0)), 0.0, id, vec3f(1), true, false,
        );
        if shoot {
            blade = leaf_on(twig, i, count, turn, &state);
        }
        if blade.twig && !(shoot && (is_shed(i, turn) || is_thinned(i, count, turn))) {
            grow_twiglet(blade, i);
        }
    }
    finish_model(id);
}

// Whether the tree goes without leaf `i` of a shoot while it flowers. Missing leaves are
// spread evenly along the shoot, from a place that `turn` sets.
fn is_shed(i: u32, turn: f32) -> bool {
    let rank = f32(i) + fract(3.0 * turn);
    let kept = 1.0 - p.s.leafless;
    return kept < 1.0 && floor((rank + 1.0) * kept) == floor(rank * kept);
}

// Whether a twiglet takes the place of leaf `i` of a shoot. Twiglets are spread evenly along the
// shoot, from a place that `turn` sets.
fn is_twiglet(i: u32, turn: f32) -> bool {
    let rank = f32(i) + fract(turn);
    return p.s.twig_style != 0u && floor((rank + 1.0) * p.s.twig_chance) > floor(rank * p.s.twig_chance);
}

// Whether leaf or twiglet `i` of `count` is left out of a plant that would not fit in memory
// with all of them. The last of each kind stays, at the tip of the shoot, and the others that
// stay are spread evenly from there. `Detail::leaves` in `src/flora/sprigs.rs` counts them.
fn is_thinned(i: u32, count: u32, turn: f32) -> bool {
    let kept = p.s.leaf_share;
    if kept >= 1.0 {
        return false;
    }
    let twig = is_twiglet(i, turn);
    var later = 0u;
    for (var j = i + 1u; j < count; j++) {
        later += u32(is_twiglet(j, turn) == twig);
    }
    return later > 0u && floor(f32(later) * kept) == floor(f32(later - 1u) * kept);
}

// How much longer leaves grow to cover for those that `is_thinned` leaves out. The limit keeps
// the look of the species.
fn leaf_growth() -> f32 {
    return select(1.0, min(1.25, 1.0 / sqrt(p.s.leaf_share)), p.s.leaf_share < 1.0);
}

// Seed each sprig model by its index so changing the tree seed preserves its shape.
fn shoot_seed(id: u32) -> u32 {
    return 0x51ed270bu * (id + 1u);
}

fn shoot_twig(id: u32, state: ptr<function, u32>) -> Twig {
    let slope = slope_of(id / (LENGTHS * VERSIONS));
    return Twig(
        vec3f(cos(slope), sin(slope), 0),
        length_of(id / VERSIONS % LENGTHS),
        signed(state) * PI,
        select(max(0.0011 * p.height / 10.0, 0.017 * p.radius), shoot_radius(p.radius * cane_share()), p.bush != 0u),
    );
}

// Adds the current piece of leafy shoot `id`: its twig, or the leaf after that many others.
// `grow_petal_model` adds the flowers and `grow_twiglets` the twiglets that take the place of
// some leaves.
fn grow_leafy_shoot(id: u32) {
    var state = shoot_seed(id);
    let twig = shoot_twig(id, &state);
    if piece == 0u {
        grow_twig(twig);
        return;
    }

    let count = leaves_in(id % VERSIONS);
    let turn = signed(&state) * PI;
    if piece > count {
        return;
    }
    // The leaves before this one only use up their random numbers.
    var blade: Blade;
    for (var i = 0u; i < piece; i++) {
        blade = leaf_on(twig, i, count, turn, &state);
    }

    // Build the leaf after the loop, not in it. The invocations of a workgroup run in step, so
    // they would build their leaves one after another in there.
    let leaf = piece - 1u;
    if p.s.sun_tile > 0.0 {
        // `place_sprigs` puts each version where its picture belongs.
        blade.tile = id % VERSIONS;
    }
    if !blade.twig && (blade.tile < 2u || !opens()) && !is_shed(leaf, turn) && !is_thinned(leaf, count, turn) {
        unfold_leaf(blade, leaf);
    }
}

fn twig_point(twig: Twig, row: u32, column: u32) -> Point {
    let t = f32(row) / f32(TWIG_ROWS);
    let f = f32(column) / f32(TWIG_SIDES);

    // Project Z onto the twig's cross section. The twig never runs parallel to Z.
    let dir = unit(along(twig, t + 0.02) - along(twig, t - 0.02));
    let across = unit(vec3f(0, 0, 1) - dir * dir.z);
    let normal = across * cos(2.0 * PI * f) + cross(dir, across) * sin(2.0 * PI * f);
    // A shrub's twig stays thick enough at its tip to hold the last leaf.
    let tip = clamp(p.tip_radius, select(0.01, 0.4, p.bush != 0u), 0.5);
    let radius = twig.radius * (tip + (1.0 - tip) * pow(max(0.0, 1.0 - t), 0.86));

    // Match the bark texture size and young wood colour used for ordinary shoots.
    let around = 2.0 * PI * twig.radius;
    let tile = min(1.14 * p.bark_scale, max(around * 1.6, 0.15));
    let age = min(1.0, (3.0 + t) * 0.44) * p.twig_smooth;
    let colour = (1.0 + (p.young - 1.0) * age * 0.38) * (0.6 + 0.4 * min(t * 7.0, 1.0));
    return Point(along(twig, t) + normal * radius, normal, colour, vec2f(f, t * twig.length / tile), 1u);
}

fn grow_twig(twig: Twig) {
    for (var row = 0u; row < TWIG_ROWS; row++) {
        for (var side = 0u; side < TWIG_SIDES; side++) {
            let a = twig_point(twig, row, side);
            let b = twig_point(twig, row, side + 1u);
            let c = twig_point(twig, row + 1u, side + 1u);
            let d = twig_point(twig, row + 1u, side);
            triangle(a, b, c, SHOOT, 0u);
            triangle(a, c, d, SHOOT, 0u);
        }
    }
}

// Returns the place of leaf `i` on the twig. As with leaf cards, measure its angle around
// the vertical axis even when the shoot slopes. Where `opens` holds, a truss of flowers
// takes the leaf's place if its picture is 2 or 3. A twiglet takes it if `twig` is set.
fn leaf_on(twig: Twig, i: u32, count: u32, turn: f32, state: ptr<function, u32>) -> Blade {
    let group = group_size();
    var rank = f32(i) + rng(state);
    var angle = f32(i) * select(2.39996, PI, p.arrangement == 1u) + turn
        + signed(state) * select(0.072, 0.45, p.arrangement == 0u);
    if group > 1u {
        rank = (f32(i / group) + 0.5) * f32(count) / f32((count + group - 1u) / group);
        angle = turn + f32(i / group) * PI * 0.5 + f32(i % group) * 2.0 * PI / f32(group);
    }
    // A wand's branches are flat sprays, with leaves left and right and one at the tip.
    let flat = p.s.wand != 0u;
    if flat {
        rank = f32(i) + FLAT_RANK;
        angle = flat_angle(i, count) + signed(state) * 0.2;
    }
    let tilt = signed(state) * select(0.74, FLAT_TILT, flat) + select(0.39, 0.08, flat) - p.droop;
    var dir = unit(vec3f(cos(angle), tilt, sin(angle)) + twig.chord * 0.47 + UP * p.s.upright);
    var roll = select(0.97, FLAT_ROLL, flat);
    if p.s.plates > 0.0 {
        // The leaves of flat-topped trees lie almost level.
        dir = unit(dir * vec3f(1, 0.45, 1));
        roll = 0.6;
    }
    let side = roll_about(vec3f(-sin(angle), 0, cos(angle)), dir, signed(state) * roll);
    let size = p.s.blade_length * (1.0 + signed(state) * 0.31);
    let normal = unit(twig.chord * 0.7 + UP * 0.65 + dir * 0.32);
    let base = on_twig(twig, 0.045 + 0.955 * rank / f32(count));

    // Vary brightness and the mix of leaf and tip colours from leaf to leaf. Plants
    // with flowers keep the tip colour for their petals. In autumn, each placement
    // supplies the colour for the whole sprig.
    let blooms = p.s.organ != 0u;
    let shade = 0.945 + signed(state) * 0.22;
    let ratio = (0.06 + rng(state) * 0.63) * p.variation;
    let mean = max(vec3f(0.012), mix(p.leaf_colour, p.tip_colour, 0.3));
    var colour = min(vec3f(4.2), mix(p.leaf_colour, p.tip_colour, ratio) / mean) * shade;
    if blooms {
        colour = vec3f(shade * (1.0 + (ratio - 0.3) * 0.45));
    }
    if paint.autumn > 0.0 {
        colour = vec3f(shade);
    }
    let curl = (rng(state) * 2.0 - 1.0) * 0.12 + 0.085;

    // Flowers take two of the four pictures. On some trees they open in place of leaves.
    let tile = i % select(4u, 2u, blooms || p.organ_none != 0u);
    var blade = Blade(base, dir, side, size, p.leaf_width, normal, curl, tile, colour, false, false);
    if opens() && rng(state) < p.s.bloom {
        blade.tile = 2u + tile;
        blade.size *= p.s.bloom_scale;
    } else {
        blade.size *= leaf_growth();
        if p.s.twig_style != 0u {
            blade.twig = is_twiglet(i, turn);
            blade.size *= p.s.twig_span * select(p.s.twig_leaf, 1.0, blade.twig);
        }
    }
    return blade;
}

// The leafy model that stands in for a shoot, and how to turn and scale it.
struct Fit {
    kind: u32,
    scale: f32,
    rotation: vec4f,
}

// Chooses the model for leafy shoot `id`. `state` starts as the shoot's `leaf_seed`.
fn fit_shoot(id: u32, state: ptr<function, u32>) -> Fit {
    let origin = axes[id].points[0].xyz;
    let chord = axes[id].points[axes[id].segments].xyz - origin;
    let span = max(1e-4, length(chord));
    let range = length_range();

    // Match the shoot's slope and length, then choose the fullness at random. The forks of a
    // shrub carry fewer leaves than its shoots.
    let slope = asin(clamp(chord.y / span, -1.0, 1.0));
    let slope_id = u32(clamp(round((slope - slope_of(0u)) / SLOPE_STEP), 0.0, f32(SLOPES - 1u)));
    let steps = f32(LENGTHS - 1u) * log(span / range.x) / log(range.y / range.x);
    let length_id = u32(clamp(round(steps), 0.0, f32(LENGTHS - 1u)));
    var version = min(VERSIONS - 1u, u32(rng(state) * f32(VERSIONS)));
    if p.bush != 0u && axes[id].level < 3u {
        version = 0u;
    }
    if p.s.sun_tile > 0.0 {
        // Leaves that get the most light, high up and at the edge of the crown, differ from
        // the others.
        let height = origin.y / p.height;
        let out = length(origin.xz) / (p.height * p.spread);
        version = u32(height + 0.7 * out + 0.3 * (rng(state) - 0.5) > p.s.sun_tile);
    }

    // Align the sprig with the shoot. Limit scaling so unusually short or long shoots still
    // have leaves close to their usual size.
    let heading = axis_angle(UP, atan2(-chord.z, chord.x));
    let pitch = axis_angle(vec3f(0, 0, 1), slope - slope_of(slope_id));
    return Fit(
        (slope_id * LENGTHS + length_id) * VERSIONS + version,
        clamp(span / length_of(length_id), 0.8, 1.25), qmul(heading, pitch),
    );
}

// The point at `t` along shoot `id` as it is drawn. The twig of a leafy model differs a little
// from the branch it stands in for, so flowers and fruit must grow from here, not `axis_at`.
fn shoot_at(id: u32, t: f32) -> vec3f {
    if p.sprigs != SHOOT_SPRIGS || axes[id].level != 3u || axes[id].spray <= 0.0 {
        return axis_at(id, t);
    }
    var state = axes[id].leaf_seed;
    let fit = fit_shoot(id, &state);
    var seed = shoot_seed(fit.kind);
    let twig = shoot_twig(fit.kind, &seed);
    return axes[id].points[0].xyz + fit.scale * rotate(fit.rotation, on_twig(twig, t));
}

// Assign a sprig to each leafy shoot once the crown, leaf counts and shared
// sprig models are ready.
fn place_sprigs() {
    var counts: array<u32, SHOOT_KINDS>;
    // Leaves placed so far, so that each one gets a number of its own.
    var leaves = 0u;
    for (var id = 0u; id < p.axis_count; id++) {
        if axes[id].spray <= 0.0 || axes[id].segments == 0u {
            continue;
        }
        // Branches that only carry flowers have no leafy shoot.
        if p.bush == 0u && axes[id].level < 3u && axes[id].leaf_count == 0u {
            continue;
        }
        // A twig that a cut goes through leaves a bare stub.
        if !stays(id, axis_at(id, 0.5)) || axes[id].saw.state == SAWN {
            continue;
        }
        let origin = axes[id].points[0].xyz;
        var state = axes[id].leaf_seed;
        let fit = fit_shoot(id, &state);
        let kind = fit.kind;

        let light = axes[id].light * (1.0 + signed(&state) * 0.21);
        var tint = light * fresh_tint(id);
        if paint.autumn > 0.0 {
            tint = autumn_tint(origin, rng(&state), tint, light, p.s.organ != 0u);
        }

        // Any one model can cover all the shoots, so each has room for that many placements.
        let slot = kind * placement_capacity() + counts[kind];
        placements[slot] = Placement(
            origin, fit.scale, fit.rotation, tint, 1.0,
            leaves, 1u + wooded(axes[id].parent), id, 0u,
        );
        counts[kind]++;
        leaves += leaves_in(kind % VERSIONS);

        // Record how much light the foliage blocks below this shoot.
        for (var i = 0u; i < axes[id].leaf_count; i++) {
            if is_shed(i, f32(id)) {
                continue;
            }
            deposit_leaf(axis_at(id, (f32(i) + 0.5) / f32(axes[id].leaf_count)));
        }
    }
    for (var kind = 0u; kind < SHOOT_KINDS; kind++) {
        sprig_draws[kind].instances = counts[kind];
    }
}

// Collects the copies of model `kind` that `record_card` in `flora_spray.wesl`
// left in the list of cards, in the order of their cards.
fn gather_cards(kind: u32) {
    if kind >= kinds() || is_shoot(kind) {
        return;
    }
    let tile = tile_of(kind);
    let start = kind * placement_capacity();
    var count = 0u;
    for (var i = 0u; i < arrayLength(&vertices); i++) {
        if vertices[i].part != 1u + tile || count >= placement_capacity() {
            continue;
        }
        let card = vertices[i];
        placements[start + count] = Placement(
            card.position, card.uv.y, vec4f(card.normal, card.uv.x), card.colour, 1.0,
            card.instance, card.material, card.padding.x, 0u,
        );
        count++;
    }
    sprig_draws[kind].instances = count;
}

// Where the far end of model `kind` lies, in its own coordinates.
fn end_of(kind: u32) -> vec3f {
    if !is_shoot(kind) {
        return vec3f(model_length(tile_of(kind)), 0, 0);
    }
    let slope = slope_of(kind / (LENGTHS * VERSIONS));
    return length_of(kind / VERSIONS % LENGTHS) * vec3f(cos(slope), sin(slope), 0);
}

// The lowest and highest corners of a box around model `kind` where `place` puts it.
fn extent_of(kind: u32, place: Placement) -> array<vec3f, 2> {
    let draw = sprig_draws[kind];
    var low = vec3f(3.4e38);
    var high = vec3f(-3.4e38);
    for (var i = 0u; i < draw.vertices; i++) {
        let local = sprig_vertices[draw.first + i].position;
        let at = place.position + place.scale * rotate(place.rotation, local);
        low = min(low, at);
        high = max(high, at);
    }
    return array(low, high);
}

// The most that a sprig is raised to keep its leaves above the ground, in lengths of its twig.
const MOST_LIFT = 0.4;

// Moves a sprig of an uprooted plant to where it lies once the plant has fallen. `reach` runs
// from its foot to its far end. A twig that would end in the ground lies along it instead.
fn fell(place: Placement, reach: vec3f) -> Placement {
    var fallen = place;
    fallen.position = topple(place.position);
    let way = unit(rotate_fallen(reach));
    let bent = unit(topple(place.position + reach) - fallen.position);
    let turned = qmul(axis_angle(vec3f(0, 0, 1), FALL), place.rotation);
    fallen.rotation = qmul(between(way, bent), turned);
    return fallen;
}

// Once the shade from overhead leaves is known, darken the sprig in `slot` of the
// placements and expand the specimen's bounds to include its twig and leaves. Lay it down if
// the plant is uprooted.
fn settle_sprig(slot: u32) {
    let kind = slot / placement_capacity();
    if kind >= kinds() || slot % placement_capacity() >= sprig_draws[kind].instances {
        return;
    }
    var place = placements[slot];
    let reach = place.scale * rotate(place.rotation, end_of(kind));
    var shade = 0.0;
    for (var i = 0u; i < 3u; i++) {
        let cell = voxel(place.position + reach * (0.2 + 0.4 * f32(i)));
        let depth = bitcast<f32>(atomicLoad(&density[cell]));
        shade += (0.18 + 0.82 * exp(-1.28 * depth)) / 3.0;
    }
    var tint = place.tint;
    if p.s.habit == SNOW {
        // Snow is as white on every leaf, whatever the leaf's own hue.
        tint = vec3f(min(1.0, max(tint.r, max(tint.g, tint.b))));
    }
    placements[slot].tint = tint * shade;
    placements[slot].shade = shade;

    if sprig_draws[kind].vertices == 0u {
        return;
    }
    let grown = extent_of(kind, place);
    var low = grown[0];
    var high = grown[1];
    if is_pruned() {
        let kept = prune_copy(place.position, reach);
        place.position = kept.start;
        place.scale *= kept.share;
        place.rotation = qmul(between(unit(reach), kept.way), place.rotation);
        let bent = extent_of(kind, place);

        // Leaves that spread from the end of the twig may still reach out of the box, and a
        // long twig may not fit in a small one.
        let share = box_share(bent[1] - bent[0]);
        low = mix(place.position, bent[0], share);
        high = mix(place.position, bent[1], share);
        let shift = into_box(low, high, grown[0], grown[1]);
        low += shift;
        high += shift;
        place.position += shift;
        place.scale *= share;
    }
    if p.s.habit == UPROOTED {
        place = fell(place, place.scale * rotate(place.rotation, end_of(kind)));
        var lying = extent_of(kind, place);
        // Leaves that hang from the far end of the twig rest on the ground too.
        let lift = clamp(-lying[0].y, 0.0, MOST_LIFT * length(reach));
        place.position.y += lift;
        low = max(lying[0] + UP * lift, vec3f(-3.4e38, 0.0, -3.4e38));
        high = lying[1] + UP * lift;
    }
    placements[slot].position = place.position;
    placements[slot].scale = place.scale;
    placements[slot].rotation = place.rotation;
    let lows = encode_ordered_vec3f(-low);
    let highs = encode_ordered_vec3f(high);
    for (var d = 0u; d < 3u; d++) {
        atomicMax(&bounds.extrema[d], lows[d]);
        atomicMax(&bounds.extrema[d + 3u], highs[d]);
    }
}
