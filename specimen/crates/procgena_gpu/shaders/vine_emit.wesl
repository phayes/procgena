// Writes the triangles of a vine: its stems, shoots, stalks and blades. After ProcThreeTree
// 2.31.0, hanging/grow.js. See flora/LICENSE-TreeGen.

import nibe_gpu::bits::float::ordered::encode_ordered_vec3f;
import package::vine_common::{
    setup, tables, arena, points, shoots, leaves, region, count, load, Leaf, Plant, plant, unit,
    flat_on, child, random, unpack_way, place_of, stem_at, STEM_LIVE, STEM_RADIUS, MARKS,
    TRIANGLE_COUNT, UP, TAU, ROW, FACE, BRACT, TUBE, FLOWERS, CUP, PINWHEEL, BRACTS, TRUMPET, PETALS,
};
import package::vine_light::light_at;
import package::vine_parts::{pieces, stride, stem_sides, stalk_triangles, blade_triangles, SHOOT_SIDES};

// As in src/vine.rs.
const MOST_LEAVES: u32 = 131072u;
const MOST_SHOOTS: u32 = 131072u;
const MOST_STEMS: u32 = 768u;

// As in generate.wesl.
struct Vertex {
    position: vec3f,
    part: u32,
    normal: vec3f,
    instance: u32,
    colour: vec3f,
    material: u32,
    uv: vec2f,
    padding: vec2u,
}
struct Bounds {
    extrema: array<atomic<u32>, 6>,
    embed_depth: f32,
    embed_scale: f32,
}
@group(0) @binding(8) var<storage, read_write> vertices: array<Vertex>;
@group(0) @binding(9) var<storage, read_write> bounds: Bounds;

// The parts, as `part` in src/recipe.rs names them.
const STEM: u32 = 1u;
const LEAF: u32 = 2u;
const FLOWER: u32 = 3u;

// The place in the maps of the point (x, y) of a picture. Each plant has four: two leaves, a
// flower and a pale stem. x runs from -0.5 to 0.5, and y from the stalk to the tip.
fn in_picture(row: u32, picture: u32, x: f32, y: f32) -> vec2f {
    let side = setup.map_side;
    let at = 4u * row + picture;
    let inner = vec2f(x + 0.5, y) * (1.0 - 2.0 * setup.map_margin) + setup.map_margin;
    return (vec2f(f32(at % side), f32(at / side)) + inner) / f32(side);
}

// The middle of a tube at one of its points, with its direction and the side that its first
// corner is on.
struct Ring {
    p: vec3f,
    way: vec3f,
    out: vec3f,
    radius: f32,
    colour: vec3f,
}

// The ring of a stem or shoot at its point `i` of `live`, whose points start at `first`.
fn ring_of(first: u32, live: u32, i: u32) -> Ring {
    let a = place_of(points[first + max(i, 1u) - 1u]);
    let own = points[first + i];
    let p = place_of(own);
    let b = place_of(points[first + min(i + 1u, live - 1u)]);
    return Ring((a + 2.0 * p + b) / 4.0, unit(b - a, UP), unpack_way(own.w), 0.0, vec3f(1.0));
}

// The way of the leaflet `f` of `leaf`, and its size as a share of the leaf's.
fn leaflet(leaf: Leaf, kind: Plant, f: u32) -> vec4f {
    let tip = unpack_way(leaf.tip);
    let off = f32(f) - f32(kind.fingers - 1u) / 2.0;
    let a = off / f32(kind.fingers) * 3.7;
    let across = cross(tip, unpack_way(leaf.face));
    return vec4f(tip * cos(a) + across * sin(a), 1.0 - 0.09 * pow(abs(off), 1.6));
}

// A corner of a blade at the point `at` of its outline.
fn blade_corner(leaf: Leaf, kind: Plant, f: u32, at: vec2f) -> Vertex {
    let one = leaflet(leaf, kind, f);
    let way = one.xyz;
    let size = leaf.size * one.w;
    let face = unpack_way(leaf.face);
    let across = cross(way, face);
    let out = unpack_way(leaf.out);

    // A slight fold along the midrib and a falling tip catch the light like a real blade.
    let fold = 0.13 + 0.1 * leaf.shade;
    let curl = select(0.2, 0.12, kind.fingers > 1u);
    let drop = -curl * at.y * at.y + fold * abs(at.x) - 0.12 * at.x * at.x;
    let p = leaf.at + (across * at.x + way * (at.y * (1.0 - 0.1 * at.y)) + face * drop) * size;
    let lean = unit(face - across * (sign(at.x) * fold) + way * (2.0 * curl * at.y), face);
    let normal = unit(lean + out * 0.7 + UP * 0.2, face);

    let tint = leaf.shade * mix(vec3f(1.0), kind.young, 0.75 * leaf.young) * leaf.light / 1.12;
    let picture = select(0u, 1u, fract(leaf.shade * 977.0) < 0.5);
    return Vertex(p, LEAF, normal, 0u, saturate(tint), 2u, in_picture(leaf.row, picture, at.x, at.y), vec2u(0u));
}

// How deep the middle of a flower lies, as a share of its width.
fn dish(form: u32) -> f32 {
    if form == TRUMPET || form == CUP { return 0.3; }
    return select(0.12, 0.14, form == PETALS);
}

// A corner of a flower or a bract at the point `at` of its outline.
fn petal_corner(leaf: Leaf, kind: Plant, at: vec2f) -> Vertex {
    let face = unpack_way(leaf.face);
    let way = unpack_way(leaf.tip);
    let across = cross(way, face);
    let out = unpack_way(leaf.out);
    var p: vec3f;
    var normal: vec3f;
    if (leaf.row & BRACT) != 0u {
        // Both halves fold up from the midrib.
        p = leaf.at + (across * at.x + way * at.y + face * (0.35 * abs(at.x))) * leaf.size;
        normal = face - across * (0.4 * sign(at.x)) + out * 0.9 + UP * 0.4;
    } else {
        // A shallow dish that faces the light.
        let deep = dish(kind.flower);
        let from_middle = at - vec2f(0.0, 0.5);
        let sunk = min(1.0, 2.0 * length(from_middle)) - 1.0;
        p = leaf.at + (across * from_middle.x + way * from_middle.y + face * (deep * sunk)) * leaf.size;
        normal = face - (across * from_middle.x + way * from_middle.y) * (1.6 * deep) + out * 0.5 + UP * 0.3;
    }
    let tint = vec3f(min(1.0, leaf.light * leaf.shade));
    return Vertex(p, FLOWER, unit(normal, face), 0u, tint, 2u, in_picture(leaf.row & ROW, 2u, at.x, at.y), vec2u(0u));
}

// One end of the stalk of a leaf or a flower: the upper one with `upper`.
fn stalk_end(leaf: Leaf, kind: Plant, upper: bool) -> Ring {
    var joint = leaf.at;
    var radius = 0.0007 + leaf.size * 0.006;
    var colour = kind.bark * 0.85;
    if (leaf.row & FACE) != 0u {
        // It ends behind the flower. That of a trumpet widens into its throat.
        joint -= unpack_way(leaf.face) * (leaf.size * dish(kind.flower));
        radius = 0.0008;
        colour = kind.green;
        if kind.flower == TRUMPET { radius = select(0.001, 0.0055, upper); }
    } else if (leaf.row & TUBE) != 0u {
        radius = 0.0013;
        colour = kind.bark;
        if kind.flower == BRACTS {
            radius = select(0.0011, 0.0024, upper);
            colour = vec3f(0.85, 0.8, 0.55);
        }
    } else {
        // Leaflets spread from the end of the stalk. Other blades have a notch there.
        let to = select(kind.notch, 0.0, kind.fingers > 1u);
        joint += leaflet(leaf, kind, 0u).xyz * (to * leaf.size);
    }
    return Ring(select(leaf.foot, joint, upper), unit(joint - leaf.foot, UP), unpack_way(leaf.out), radius, colour);
}

@compute @workgroup_size(64)
fn emit(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= count(TRIANGLE_COUNT) { return; }

    // The stem, shoot or leaf that this triangle belongs to.
    let marks = region(MARKS);
    var low = 0u;
    var high = MOST_STEMS + MOST_SHOOTS + MOST_LEAVES;
    while high - low > 1u {
        let middle = (low + high) / 2u;
        if arena[marks + middle] <= id.x { low = middle; } else { high = middle; }
    }
    var t = id.x - arena[marks + low];

    // What its corners are read from.
    var sides = SHOOT_SIDES;
    var first = 0u;
    var live = 0u;
    var row = 0u;
    var leaf: Leaf;
    var is_blade = false;
    var is_stalk = false;
    var leaflet_number = 0u;
    let is_stem = low < MOST_STEMS;
    if is_stem {
        var depth = 0u;
        while depth < 3u && low >= setup.generations[depth + 1u].x { depth += 1u; }
        let generation = setup.generations[depth];
        first = generation.w + (low - generation.x) * generation.z;
        live = arena[stem_at(low) + STEM_LIVE];
        sides = stem_sides(setup.detail);
        row = setup.woody;
    } else if low < MOST_STEMS + MOST_SHOOTS {
        let shoot = shoots[low - MOST_STEMS];
        first = shoot.first;
        live = shoot.live;
        row = shoot.flags & 15u;
    } else {
        leaf = leaves[low - MOST_STEMS - MOST_SHOOTS];
        row = leaf.row & ROW;
        let own = plant(row);
        let stalk = stalk_triangles(own, leaf.row, leaf.size, setup.detail);
        is_stalk = t < stalk;
        is_blade = !is_stalk;
        if is_blade {
            t -= stalk;
            let blade = max(1u, blade_triangles(own, leaf.row, setup.detail));
            leaflet_number = t / blade;
            t %= blade;
        }
    }
    let kind = plant(row);
    let is_flower = is_blade && (leaf.row & FLOWERS) != 0u;

    for (var corner = 0u; corner < 3u; corner++) {
        var v: Vertex;
        if is_flower {
            v = petal_corner(leaf, kind, tables[kind.face + 3u * t + corner].xy);
        } else if is_blade {
            v = blade_corner(leaf, kind, leaflet_number, tables[kind.blade + 3u * t + corner].xy);
        } else {
            // Two triangles for each side of each piece of the tube.
            let side = t / 2u % sides;
            let piece = t / 2u / sides;
            let corners = array<vec2u, 6>(vec2u(0u, 0u), vec2u(1u, 0u), vec2u(1u, 1u), vec2u(0u, 0u),
                vec2u(1u, 1u), vec2u(0u, 1u));
            let c = corners[t % 2u * 3u + corner];
            let end = piece + c.y;
            let i = min(end * stride(setup.detail), max(live, 1u) - 1u);

            var ring: Ring;
            if is_stalk {
                ring = stalk_end(leaf, kind, end == 1u);
            } else {
                ring = ring_of(first, live, i);
                let along = f32(i) / f32(live - 1u);
                if is_stem {
                    // Stems hold on to the surface with a third of their thickness. Old wood is
                    // greener towards the tips.
                    let r = load(stem_at(low) + STEM_RADIUS) * (1.0 - 0.8 * along)
                        * (1.0 + 0.12 * sin(f32(i) * 1.9 + f32(live)));
                    ring.p += ring.out * (r * 0.7);
                    ring.radius = r;
                    ring.colour = mix(setup.wood, kind.bark * 0.7, saturate(along * 1.3 - 0.5));
                } else {
                    ring.radius = shoots[low - MOST_STEMS].radius * (1.0 - 0.65 * along);
                    ring.colour = mix(kind.bark * 0.8, kind.green, saturate(along * 1.4 - 0.3));
                }
            }

            let beside = unit(flat_on(ring.out, ring.way), unit(cross(ring.way, vec3f(0.0, 0.0, 1.0)), UP));
            let q = TAU * f32((side + c.x) % sides) / f32(sides);
            let normal = beside * cos(q) + cross(ring.way, beside) * sin(q);
            let uv = in_picture(row, 3u, f32(side + c.x) / f32(sides) - 0.5, abs(fract(f32(i) * 0.065) * 2.0 - 1.0));
            let part = select(STEM, select(LEAF, FLOWER, (leaf.row & FLOWERS) != 0u), is_stalk);
            v = Vertex(ring.p + normal * ring.radius, part, normal, 0u,
                saturate(ring.colour * light_at(ring.p, ring.out)), 2u, uv, vec2u(0u));
        }
        v.instance = low;
        vertices[3u * id.x + corner] = v;

        let least = encode_ordered_vec3f(-v.position);
        let most = encode_ordered_vec3f(v.position);
        for (var d = 0u; d < 3u; d++) {
            atomicMax(&bounds.extrema[d], least[d]);
            atomicMax(&bounds.extrema[d + 3u], most[d]);
        }
    }
}
