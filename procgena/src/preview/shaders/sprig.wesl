// Place a twig and its leaves on a tree and adjust their colours for the local light.

// Vertex inputs matching one `procgena_gpu::Placement`.
struct SprigPlacement {
    // The first three values give the position in metres. The fourth gives the scale.
    @location(12) place: vec4f,
    @location(13) rotation: vec4f,
    // The first three values tint the leaves. The fourth adjusts twig brightness.
    @location(14) tint: vec4f,
    // Index of the first leaf on this shoot, the joint that moves the sprig, and
    // the index of the shoot itself.
    @location(15) source: vec3u,
}

fn turned(s: SprigPlacement, v: vec3f) -> vec3f {
    let q = s.rotation;
    return v + 2.0 * cross(q.xyz, cross(q.xyz, v) + q.w * v);
}

// Convert a point from the sprig's local coordinates to the tree's coordinates.
fn on_tree(s: SprigPlacement, p: vec3f) -> vec3f {
    return s.place.xyz + s.place.w * turned(s, p);
}

// Parts of a plant that flower: flowers and their stalks.
const FLOWER = 9u;
const FLOWER_STALK = 10u;

// Colours one point of a sprig. `part` is its botanical class, from `semantic`.
fn tinted(s: SprigPlacement, material: u32, part: u32, colour: vec3f) -> vec3f {
    if material != 2u {
        return colour * s.tint.w;
    }
    // Flowers are lit like the leaves around them, but don't turn with them in autumn.
    if part == FLOWER || part == FLOWER_STALK {
        return colour * max(s.tint.r, max(s.tint.g, s.tint.b));
    }
    return colour * s.tint.rgb;
}
