// Douglas Fir needle atlas: the "fir" branchlet layout of ProcThreeTree's
// `branchlet.js`, projected as in `paintConifer` (`conifer.js`).
//
// The original rasterises every stem and needle of a shoot. Here each texel
// walks the same shoot and keeps the nearest stroke that covers it. Every draw
// of the random stream has a known offset, so a twig can skip straight to the
// few needles that can reach the texel.

import package::flora_paint_common::{p, Texel, rand, PI};

// Shoot dimensions in metres.
const SHOOT_LENGTH: f32 = 0.57;
const SPAN: f32 = 0.4 * 0.92 * 0.57;
const NEEDLE_LENGTH: f32 = 0.028;
const NEEDLE_RADIUS: f32 = 0.00098;
// Upper bounds of the random needle length and radius.
const MAX_REACH: f32 = NEEDLE_LENGTH * 1.07;
const MAX_NEEDLE_RADIUS: f32 = NEEDLE_RADIUS * 1.05;
const PEAK: f32 = 0.96 * SHOOT_LENGTH - NEEDLE_LENGTH;
const SIDEWAYS: f32 = SPAN * 0.93 - NEEDLE_LENGTH * 0.75;
// Half the width a shoot may fill before it is squeezed into its tile.
const WIDTH_LIMIT: f32 = SPAN * 0.953;

const RISE: f32 = 0.22;
const LATERALS: u32 = 8u;
const FORKS: u32 = 2u;
// Needle pairs over 14, divided by the needle spacing along a twig.
const SITES_PER_METRE: f32 = 13.0 / 14.0 / 0.00265;
// Needles younger than this are left out, and take one random draw, not six.
const BARE_AGE: f32 = 0.065;
const SITE_DRAWS: u32 = 6u;

const WOOD: vec3f = vec3f(0.46, 0.3, 0.18);
const NO_DEPTH: f32 = -1.0e30;

// State of one walk over a shoot. The first walk measures the shoot's width,
// the second finds the stroke nearest to the viewer at one texel.
struct Walk {
    seed: u32,
    draws: u32,
    measuring: bool,
    // Largest |x| so far, starting at WIDTH_LIMIT.
    widest: f32,
    // Horizontal squeeze that fits the shoot to its tile.
    fit: f32,
    // Tile size and texel position in texels.
    side: f32,
    texel: vec2f,
    // Texels per metre, with `fit` included.
    scale: vec2f,
    // The nearest stroke.
    depth: f32,
    along: f32,
    ridge: f32,
    light: f32,
    wood: bool,
}

fn next_random(walk: ptr<function, Walk>) -> f32 {
    let value = rand((*walk).seed, (*walk).draws);
    (*walk).draws += 1u;
    return value;
}

fn next_jitter(walk: ptr<function, Walk>) -> f32 {
    return next_random(walk) * 2.0 - 1.0;
}

fn jitter_at(seed: u32, draw: u32) -> f32 {
    return rand(seed, draw) * 2.0 - 1.0;
}

fn tile_origin(side: f32) -> vec2f {
    return vec2f(side * 0.5, side * 0.005);
}

// Keep the stroke from `a` to `b` if it covers the texel in front of the
// current one. The minimum widths keep fine tips visible at small sizes.
fn stroke(
    walk: ptr<function, Walk>,
    a: vec3f,
    b: vec3f,
    radius: f32,
    light: f32,
    wood: bool,
    tapered: bool,
) {
    let side = (*walk).side;
    let scale = (*walk).scale;
    let size = max(
        max(select(0.78, 1.26, wood), radius * scale.y),
        side * select(0.0025, 0.0037, wood),
    );
    let run = (b.xy - a.xy) * scale;
    let offset = (*walk).texel + 0.5 - tile_origin(side) - a.xy * scale;
    let t = clamp(dot(offset, run) / max(0.00001, dot(run, run)), 0.0, 1.0);
    let gap = offset - run * t;
    let gap_squared = dot(gap, gap);
    let width = size * select(1.0 - 0.16 * t, 1.0 - 0.62 * t * t * t * t, tapered);
    let depth = mix(a.z, b.z, t);
    // A later stroke wins a tie, as in the original depth test.
    if (gap_squared > width * width || depth < (*walk).depth) {
        return;
    }
    (*walk).depth = depth;
    (*walk).along = t;
    (*walk).ridge = 1.0 - gap_squared / (width * width);
    (*walk).light = light;
    (*walk).wood = wood;
}

// Needle sites [x, y) of a twig whose needles can cover the texel. Intersects
// the twig with a disc of the longest needle's reach, in metres.
fn sites_in_reach(walk: ptr<function, Walk>, a: vec3f, b: vec3f, sites: f32) -> vec2u {
    let side = (*walk).side;
    let scale = (*walk).scale;
    let stroke_size = max(max(0.78, MAX_NEEDLE_RADIUS * scale.y), side * 0.0025);
    // The small factor absorbs rounding.
    let reach = (MAX_REACH + stroke_size / min(scale.x, scale.y)) * 1.001;
    let limb = b.xy - a.xy;
    let offset = ((*walk).texel + 0.5 - tile_origin(side)) / scale - a.xy;
    let limb_squared = max(dot(limb, limb), 1.0e-12);
    let centre = dot(offset, limb) / limb_squared;
    let miss = offset - limb * centre;
    let room = reach * reach - dot(miss, miss);
    if (room <= 0.0) {
        return vec2u(0u);
    }
    // Site i lies at (i + 0.55 +- 0.23) / sites.
    let extent = sqrt(room / limb_squared);
    let low = floor((centre - extent) * sites - 0.78);
    let high = floor((centre + extent) * sites - 0.32) + 1.0;
    return vec2u(clamp(vec2f(low, high), vec2f(0.0), vec2f(sites)));
}

// One straight piece of twig with its needles. `young` and `old` are the ages
// at its ends, from 0 at the socket to 1 at the bud.
fn twig(
    walk: ptr<function, Walk>,
    a: vec3f,
    b: vec3f,
    main_axis: bool,
    young: f32,
    old: f32,
) {
    let seed = (*walk).seed;
    let measuring = (*walk).measuring;
    let limb = b - a;
    let run = length(limb);
    let axis = limb / run;
    let sites = max(1.0, floor(run * SITES_PER_METRE + 0.5));
    let count = u32(sites);

    // Ages increase along the twig, so the bare sites come first. Counting
    // them gives the offset of every later draw.
    let first_draw = (*walk).draws;
    var bare = 0u;
    while (bare < count) {
        let t = (f32(bare) + 0.55 + 0.23 * jitter_at(seed, first_draw + bare)) / sites;
        if (young + (old - young) * t >= BARE_AGE) {
            break;
        }
        bare += 1u;
    }
    let needle_draw = first_draw + bare;
    (*walk).draws = needle_draw + SITE_DRAWS * (count - bare);

    let radius = select(0.0024, 0.0037, main_axis) * (1.0 - 0.46 * old);
    var range = vec2u(0u, count);
    if (measuring) {
        let end_width = max(abs(a.x), abs(b.x));
        (*walk).widest = max((*walk).widest, end_width);
        if (end_width + MAX_REACH <= (*walk).widest) {
            return;
        }
    } else {
        stroke(walk, a, b, radius, 0.38, true, false);
        range = sites_in_reach(walk, a, b, sites);
    }

    // `flank` and `face` span the plane across the twig.
    let flank = normalize(cross(axis, vec3f(0.0, 0.0, 1.0)));
    let face = cross(flank, axis);
    for (var i = max(range.x, bare); i < range.y; i += 1u) {
        let draw = needle_draw + SITE_DRAWS * (i - bare);
        let t = (f32(i) + 0.55 + 0.23 * jitter_at(seed, draw)) / sites;
        let socket = mix(a, b, t);
        if (measuring && abs(socket.x) + MAX_REACH <= (*walk).widest) {
            continue;
        }
        let age = young + (old - young) * t;
        let age_2 = age * age;
        let age_4 = age_2 * age_2;
        let reach = NEEDLE_LENGTH * (0.75 + 0.32 * rand(seed, draw + 1u))
            * (1.0 - 0.18 * age_4 * age_4);

        // Flat needles twist into two uneven ranks.
        let bank = 0.15 + 0.52 * jitter_at(seed, draw + 2u) + 0.3 * age;
        let azimuth = select(bank, PI - bank, i % 2u == 1u);
        let tilt = RISE + 0.28 * age + 0.13 * jitter_at(seed, draw + 3u);
        let radial = flank * cos(azimuth) + face * sin(azimuth);
        let direction = radial * cos(tilt) + axis * sin(tilt);
        let tip = socket + direction * reach;
        let mid = mix(socket, tip, 0.51) + axis * (reach * 0.035);
        if (measuring) {
            (*walk).widest = max((*walk).widest, max(abs(tip.x), abs(mid.x)));
            continue;
        }

        let light = 0.23 + 0.49 * age + 0.18 * direction.z + 0.18 * jitter_at(seed, draw + 4u);
        let needle_radius = NEEDLE_RADIUS * (0.92 + 0.13 * rand(seed, draw + 5u));
        stroke(walk, socket, mid, needle_radius, light - 0.09, false, false);
        stroke(walk, mid, tip, needle_radius, light, false, true);
    }

    // A pointed bud ends every shoot. It is added after the shoot is fitted to
    // its tile, so undo the squeeze that `scale` applies to its length.
    if (!measuring && old == 1.0) {
        let bud_radius = radius * 1.6;
        let bud = vec3f(axis.x / (*walk).fit, axis.yz) * (2.2 * bud_radius);
        stroke(walk, b, b + bud, bud_radius, 0.74, true, false);
    }
}

// Walk the leader, its alternating laterals and their two forks, in the order
// of the original random draws.
fn walk_shoot(walk: ptr<function, Walk>, tile: u32) {
    (*walk).draws = 0u;
    let bend = 0.16 * next_jitter(walk);
    // The original draws a needle phase that the fir layout doesn't use.
    (*walk).draws += 1u;
    let count = LATERALS + u32(next_random(walk) * 2.0);

    var base = vec3f(0.0);
    var base_age = 0.0;
    for (var i = 0u; i <= count; i += 1u) {
        var t = 1.0;
        if (i < count) {
            t = 0.1 + 0.72 * (f32(i) + 0.42 + 0.17 * next_jitter(walk)) / f32(count);
        }
        let node = vec3f(
            SPAN * (bend * t + 0.085 * sin(PI * t)),
            PEAK * t,
            SPAN * (0.21 * t * t - 0.07 * t),
        );
        twig(walk, base, node, true, base_age, t);
        base = node;
        base_age = t;
        if (i == count) {
            break;
        }

        let turn = select(1.0, -1.0, (i + tile) % 2u == 1u);
        let breadth = 0.74 + 0.24 * next_random(walk);
        let climb = 0.25 + 0.32 * next_random(walk);
        let sweep = 0.36 * next_jitter(walk) + 0.08;
        let tip = vec3f(
            node.x * 0.62 + turn * SIDEWAYS * breadth * (1.0 - 0.31 * t * t),
            node.y + (PEAK - node.y) * climb,
            node.z + SPAN * sweep,
        );

        // Split the lateral where its forks leave it.
        var last = node;
        var last_age = 0.0;
        for (var k = 0u; k <= FORKS; k += 1u) {
            var at = 1.0;
            if (k < FORKS) {
                at = 0.22 + 0.59 * (f32(k) + 0.35 + 0.14 * next_jitter(walk)) / f32(FORKS);
            }
            let fork = mix(node, tip, at);
            twig(walk, last, fork, false, last_age, at);
            if (k < FORKS) {
                let hand = turn * select(-1.0, 1.0, k % 2u == 1u);
                let ahead = 0.48 + 0.22 * next_random(walk);
                let spread = 0.135 + 0.08 * next_random(walk);
                let lift = 0.31 * SPAN * next_jitter(walk);
                let fork_tip = mix(fork, tip, ahead) + vec3f(
                    hand * (tip.y - node.y) * spread,
                    -hand * (tip.x - node.x) * 0.16,
                    lift,
                );
                twig(walk, fork, fork_tip, false, 0.0, 1.0);
            }
            last = fork;
            last_age = at;
        }
    }
}

fn paint_needles(pixel: vec2u) -> Texel {
    let side = p.size / 2u;
    let cell = pixel / side;
    let tile = cell.x + 2u * cell.y;
    // paintConifer fills all four shoot variants at balanced detail.
    // Only a close-up tree mesh reserves the fourth tile for detail.
    if (p.close != 0u && tile == 3u) {
        return Texel(vec4f(0.0), vec3f(0.0), 0.0);
    }

    // Carry the needle colour through the cutout, so mipmaps don't sample a
    // dark outline.
    let roughness = sqrt(p.leaf_roughness);
    let background = Texel(vec4f(p.leaf, 0.0), vec3f(239.0 / 255.0, roughness, 0.0), 0.05);
    // A transparent border separates the tiles.
    let local = pixel % side;
    if (any(local == vec2u(0u)) || any(local >= vec2u(side - 1u))) {
        return background;
    }

    let extent = f32(side);
    var walk: Walk;
    walk.seed = p.seed + 9901u + 7297u * tile;
    walk.side = extent;
    walk.texel = vec2f(local);
    walk.depth = NO_DEPTH;

    // Only the width can need fitting. With these dimensions no point rises
    // above 0.98 of the shoot length or falls below 0.002 of it, except the
    // root at zero, so the original's vertical fit never changes anything.
    walk.measuring = true;
    walk.widest = WIDTH_LIMIT;
    walk_shoot(&walk, tile);

    walk.measuring = false;
    walk.fit = WIDTH_LIMIT / walk.widest;
    walk.scale = vec2f(extent * 0.495 / SPAN * walk.fit, extent * 0.99 / SHOOT_LENGTH);
    walk_shoot(&walk, tile);
    if (walk.depth == NO_DEPTH) {
        return background;
    }

    // Younger side shoots shade the centre of the spray.
    let light = walk.light;
    let ridge = walk.ridge;
    let place = walk.texel / extent;
    let exposure = clamp(place.y + 0.8 * abs(place.x - 0.5), 0.0, 1.0);
    let value = 0.57 + 0.32 * light + 0.13 * ridge * p.veins + 0.18 * walk.along
        + 0.22 * exposure - 0.12 * p.spots * (1.0 - light);
    let needle_colour = mix(p.leaf, p.tips, clamp(light * 0.59, 0.0, 0.78));
    let colour = select(needle_colour, WOOD, walk.wood) * value;
    let occlusion = min(1.0, 0.67 + 0.21 * light + 0.18 * exposure);
    let surface = select(roughness + 0.06 - 0.08 * ridge, 0.84, walk.wood);
    return Texel(
        vec4f(clamp(colour, vec3f(0.0), vec3f(1.0)), 1.0),
        vec3f(occlusion, clamp(surface, 0.0, 1.0), 0.0),
        0.05 + 0.086 * ridge + 0.058 * light,
    );
}
