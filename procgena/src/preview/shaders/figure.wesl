// A flat person silhouette, 1.75 m tall, that the specimen, Ecotope,
// Biome and Terrain previews can stand on the ground to show scale.
// It is a camera-facing card: it turns about its vertical axis to face
// the camera and always stands upright.

// The person's height in metres, from the soles to the top of the head.
const FIGURE_HEIGHT: f32 = 1.75;
// Half the width of the card in metres. The arms fit inside it.
const FIGURE_HALF_WIDTH: f32 = 0.34;

// Returns the corner `i` (0 to 3) of the card, for a four-vertex
// triangle strip, in metres: x across from the centre line, y up from
// the soles.
fn figure_corner(i: u32) -> vec2f {
    return vec2f(select(-FIGURE_HALF_WIDTH, FIGURE_HALF_WIDTH, (i & 1u) != 0u),
                 select(0.0, FIGURE_HEIGHT + 0.02, (i & 2u) != 0u));
}

// Returns the distance in metres from `p` to the edge of the segment
// from `a` to `b` widened to radius `r`: negative inside.
fn capsule(p: vec2f, a: vec2f, b: vec2f, r: f32) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let h = clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0);
    return length(pa - ba * h) - r;
}

// Returns the signed distance in metres from `p` to the silhouette's
// outline: negative inside the person, positive outside. `p` is a point
// on the card in the same units as `figure_corner`.
fn figure_distance(p: vec2f) -> f32 {
    // The figure is left-right symmetric, so model one side.
    let q = vec2f(abs(p.x), p.y);
    let head = length(q - vec2f(0.0, 1.64)) - 0.11;
    let neck = capsule(q, vec2f(0.0, 1.44), vec2f(0.0, 1.54), 0.05);
    let torso = capsule(q, vec2f(0.08, 1.02), vec2f(0.11, 1.36), 0.1);
    let arm = capsule(q, vec2f(0.21, 1.38), vec2f(0.27, 0.75), 0.045);
    let leg = capsule(q, vec2f(0.09, 0.95), vec2f(0.1, 0.065), 0.065);
    return min(min(min(head, neck), min(torso, arm)), leg);
}

// Returns how much of the current pixel the silhouette covers, from 0 to
// 1, for the card point `p`. Call in uniform control flow, before any
// discard, so neighbouring pixels run this together.
fn figure_coverage(p: vec2f) -> f32 {
    let d = figure_distance(p);
    return saturate(0.5 - d / max(fwidth(d), 1e-6));
}

// Returns the silhouette's colour: a light grey on the dark backdrop
// (`paper` 0) and a dark grey on the light one (`paper` 1).
fn figure_ink(paper: f32) -> vec3f {
    return mix(vec3f(0.58, 0.62, 0.66), vec3f(0.14, 0.15, 0.16), paper);
}
