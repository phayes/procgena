// The Studio camera and the specimen's bounds, which every stage pass
// reads, and the helpers that place a point in the stage's frame.

import nibe_gpu::bits::float::ordered::decode_ordered_f32;

struct Camera {
    view: mat4x4f,
    inverse_view: mat4x4f,
    light: mat4x4f,
    eye: vec4f,
    sun: vec4f,
    // width, height, shading mode, grid
    settings: vec4f,
    selection: vec4f,
    pattern_colour: vec4f,
    pattern: vec4f,
    surface: vec4f,
    stem: vec4f,
    // One-based scene label, shadow span (Biome only), billboard, scene width in metres.
    entry: vec4f,
    // Pixels per metre, canopy fraction, shadow texels per metre, shadow cutoff in pixels.
    lod: vec4f,
    // West and north in local metres, span, and texels per metre.
    tile: vec4f,
    // The scale figure's feet in metres (x, ground height, z) and how to
    // place it (w): 0 hidden, 1 at x and z on the ground (the given height
    // only in a Biome), 2 beside the specimen or scene on the camera's right.
    figure: vec4f,
}
// Voxlets owns binding 0 when tracing a volume.
@if(vox_draw) @group(0) @binding(10) var<uniform> camera: Camera;
@if(!vox_draw) @group(0) @binding(0)
var<uniform> camera: Camera;
struct Bounds {
    extrema: array<u32, 6>,
    embed_depth: f32,
    embed_scale: f32,
}
@group(0) @binding(1)
var<storage, read> bounds: Bounds;

// Returns value `i` of the specimen's bounds: the negated minimum of x, y
// and z, then the maximum.
fn decode(i: u32) -> f32 {
    return decode_ordered_f32(bounds.extrema[i]);
}

// The stage origin (`centre`) and the length of one stage unit (`size`),
// both in metres.
struct Framing {
    centre: vec3f,
    size: f32,
}

// Returns the centre and scale for the current specimen or scene.
// For a scene, one stage unit spans the scene's width.
fn framing() -> Framing {
    if camera.entry.w > 0.0 {
        // The flat Ecotope patch looks five metres above its ground.
        let centre_y = select(5.0, 0.0, camera.entry.y > 0.0);
        return Framing(vec3f(0, centre_y, 0), camera.entry.w);
    }
    // Centre the specimen and fit its longest dimension into one stage unit.
    let low = -vec3f(decode(0u), decode(1u), decode(2u));
    let high = vec3f(decode(3u), decode(4u), decode(5u));
    let d = high - low;
    return Framing(0.5 * (low + high), max(max(d.x, d.y), d.z));
}

// Converts a position `p` in metres to stage coordinates.
fn frame(p: vec3f) -> vec3f {
    let f = framing();
    return (p - f.centre) / f.size;
}

// Converts a position `p` in stage coordinates back to metres.
fn unframe(p: vec3f) -> vec3f {
    let f = framing();
    return p * f.size + f.centre;
}

// Rocks and deadwood have a resting plane at zero, even when their
// lowest vertex is a buried root. Other single specimens sit on the grid.
fn grounded() -> bool {
    return camera.entry.w > 0.0 || bounds.embed_scale > 0.0;
}

// The flat backdrop has no depth buffer of its own. A Biome's terrain
// already occludes buried surfaces in all three passes.
fn clip_ground(y: f32) {
    if camera.entry.y == 0.0 && grounded() && y < frame(vec3f(0)).y { discard; }
}

// Picking renders one pixel. Recover the corresponding stage coordinate.
fn picked_pixel() -> vec2f {
    return (camera.selection.zw * vec2f(0.5, -0.5) + 0.5) * camera.settings.xy;
}
