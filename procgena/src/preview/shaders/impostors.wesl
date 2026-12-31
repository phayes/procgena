// Bakes specimens into impostor atlases and draws them as camera-facing
// cards: their colour, picking and shadows, and the top-down canopy tiles.
// The baker and every draw use the impostor crate's atlas layout.

import package::camera::{
    camera, decode, frame, picked_pixel, pixels_per_metre, recentred, toward_eye,
};
import package::canopy::canopy_share;
import package::impostor::layout::{view_basis, view_cell, view_direction};
import package::instance::{InstanceTransform, dither, placed, transition};
import package::light::lit;
import package::shading::Substance;
import package::maps::{flip, leaf, repeat_sampler, secondary};
import package::material::{Varyings, finish, pigment};
import package::shadow::visibility;
import constants::{FRAMES, VIEW_TEXELS};

const PADDING = 1.04;

fn centre_extent() -> vec4f {
    let lo = -vec3f(decode(0u), decode(1u), decode(2u));
    let hi = vec3f(decode(3u), decode(4u), decode(5u));
    return vec4f((lo + hi) * 0.5, max(length(hi - lo) * PADDING, 0.0001));
}

@vertex
fn bake_model(
    t: InstanceTransform,
    @location(0) p: vec3f,
    @location(1) part: u32,
    @location(2) n: vec3f,
    @location(3) colour: vec3f,
    @location(4) mat: u32,
    @location(5) uv: vec2f,
) -> Varyings {
    let cell = vec2u(t.w.xy);
    let basis = view_basis(view_direction(cell, FRAMES, 0.0));
    let bounds_sphere = centre_extent();
    let q = transpose(basis) * (p - bounds_sphere.xyz) / bounds_sphere.w;
    let pixel = (vec2f(cell) + 0.5 + q.xy * vec2f(1, -1)) / f32(FRAMES);
    let clip = vec4f(pixel * vec2f(2,-2) + vec2f(-1,1), 0.5 + q.z, 1);
    return Varyings(clip, p, n, colour, vec3f(0), part, mat, flip(uv), p, 0.0);
}

struct Baked {
    @location(0) colour: vec4f,
    @location(1) normal_depth: vec4f,
}

@fragment
fn bake_pixel(v: Varyings, @builtin(front_facing) front: bool) -> Baked {
    let surface_detail = finish(v,normalize(select(-v.normal, v.normal, front)));
    let n = surface_detail.n;
    return Baked(vec4f(pigment(v,n)*surface_detail.ao,1), vec4f(n * 0.5 + 0.5, v.clip.z));
}

struct Card {
    @builtin(position) clip: vec4f,
    @location(0) uv: vec2f,
    @location(1) @interpolate(flat) x: vec3f,
    @location(2) @interpolate(flat) y: vec3f,
    @location(3) @interpolate(flat) z: vec3f,
    @location(4) @interpolate(flat) size_lod: vec2f,
    @location(5) @interpolate(flat) height: f32,
    @location(6) @interpolate(flat) frame: vec2f,
    @location(7) @interpolate(flat) fade: f32,
    // The point on the card in world metres.
    @location(8) world: vec3f,
    // The direction the card faces.
    @location(9) @interpolate(flat) eye: vec3f,
    // The card's width in pixels in the camera's view, for shadows only.
    @location(10) @interpolate(flat) on_screen: f32,
}

// Generate a four-vertex triangle strip from the instance alone.
fn corner(i: u32) -> vec2f {
    return vec2f(f32(i & 1u), f32(i >> 1u)) - 0.5;
}

// Project the baked right vector into the eye plane. Even the pole
// rotates with each instance's own orientation when orbiting.
fn billboard(t: InstanceTransform, p: vec2f, eye: vec3f, pixels: f32) -> Card {
    let sphere = centre_extent();
    let size = sphere.w * length(t.x.xyz);
    let centre = placed(t, sphere.xyz);
    let axes = mat3x3f(normalize(t.x.xyz), normalize(t.y.xyz), normalize(t.z.xyz));
    let cell = view_cell(transpose(axes) * eye, FRAMES, 0.0);
    let basis = view_basis(view_direction(cell, FRAMES, 0.0));
    let up = normalize(cross(eye, axes * basis[0]));
    let right = cross(up, eye);
    let pos = centre + size * (p.x * right + p.y * up);
    let uv = vec2f(0.5) + p.xy * vec2f(1,-1);
    let lod = clamp(log2(VIEW_TEXELS / max(size * pixels, 0.001)), 0.0, log2(VIEW_TEXELS / 8.0));
    return Card(vec4f(pos,1), uv, axes[0], axes[1], axes[2], vec2f(size,lod), centre.y - t.w.y, vec2f(cell), t.x.w, pos, eye, 0.0);
}

// Returns corner `i` of the card that a copy shows to the camera, with its
// place in world metres as `clip`.
fn facing_camera(t: InstanceTransform, i: u32) -> Card {
    let centre = placed(t, centre_extent().xyz);
    return billboard(t, corner(i), toward_eye(frame(centre)), pixels_per_metre(centre));
}

// Moves every corner of a copy that isn't drawn, whose transform ends in 0,
// to the same point outside the view. Other copies keep `clip`.
fn shown(t: InstanceTransform, clip: vec4f) -> vec4f {
    return select(clip, vec4f(2, 2, 2, 1), t.w.w == 0.0);
}

@vertex
fn card_model(t: InstanceTransform, @builtin(vertex_index) i: u32) -> Card {
    var v = facing_camera(t, i);
    v.clip = shown(t, camera.view * vec4f(frame(v.clip.xyz), 1));
    return v;
}

@vertex
fn card_selection(t: InstanceTransform, @builtin(vertex_index) i: u32) -> Card {
    var v = facing_camera(t, i);
    v.clip = shown(t, recentred(camera.view * vec4f(frame(v.clip.xyz), 1)));
    return v;
}

struct Sampled {
    colour: vec3f,
    normal: vec3f,
    coverage: f32,
    offset: f32,
}

fn read_specimen(v: Card) -> Sampled {
    // Clamp within this frame at the coarser mip of the trilinear pair.
    // Neighbouring views may have a completely different silhouette.
    let inset = 0.5 * exp2(ceil(v.size_lod.y)) / VIEW_TEXELS;
    let uv = (v.frame + clamp(v.uv, vec2f(inset), vec2f(1.0-inset))) / f32(FRAMES);
    let a = textureSampleLevel(leaf, repeat_sampler, uv, v.size_lod.y);
    if a.a < 0.015 { discard; }
    let b = textureSampleLevel(secondary, repeat_sampler, uv, v.size_lod.y) / a.a;
    let n = mat3x3f(v.x, v.y, v.z) * (b.xyz * 2.0 - 1.0);
    return Sampled(a.rgb / a.a, normalize(n + vec3f(0, 0.001, 0)), a.a,
        (saturate(b.w) - 0.5) * v.size_lod.x);
}

fn card_depth(v: Card, offset: f32) -> f32 {
    // Apply the baked depth along the camera ray in the same projection
    // as the terrain. Roots can then meet the ground on sloping sites.
    let clip = camera.view * vec4f(frame(v.world + v.eye * offset), 1);
    return saturate(clip.z / clip.w);
}

// Shadows need the view from the sun, at the shadow map's own scale.
// Use the baked depth along that ray, just as for a camera-facing card.
@vertex
fn card_cast(t: InstanceTransform, @builtin(vertex_index) i: u32) -> Card {
    var v = billboard(t, corner(i), camera.sun.xyz, camera.lod.z);
    v.clip = shown(t, camera.light * vec4f(frame(v.clip.xyz), 1));
    v.on_screen = v.size_lod.x * pixels_per_metre(placed(t, centre_extent().xyz));
    if v.size_lod.x * camera.lod.z < 1.0 || v.on_screen < PADDING * camera.lod.w {
        v.clip = vec4f(2,2,2,1);
    }
    return v;
}

@fragment
fn card_mask(v: Card) -> @builtin(frag_depth) f32 {
    transition(v.fade, v.clip.xy);
    let s = read_specimen(v);
    let strength = smoothstep(1.0, 2.0, camera.lod.x)
        * smoothstep(1.0, 3.0, v.size_lod.x * camera.lod.z)
        * smoothstep(1.0, 1.5, v.on_screen / (PADDING * camera.lod.w));
    // The depth map has one sample per texel. Keep partial leaf cover
    // with a second pattern, independent of the mesh transition.
    if s.coverage * strength <= dither(v.clip.yx + vec2f(13, 47)) { discard; }
    let shift = camera.light * vec4f(camera.sun.xyz * (s.offset / camera.entry.w), 0);
    return saturate(v.clip.z + shift.z);
}

struct CardPick {
    @location(0) id: u32,
    @builtin(frag_depth) depth: f32,
}

@fragment
fn pick_card(v: Card) -> CardPick {
    transition(v.fade, picked_pixel());
    let s = read_specimen(v);
    if s.coverage < 0.08 { discard; }
    return CardPick(u32(camera.entry.x), card_depth(v, s.offset));
}

struct CardPixel {
    @location(0) direct: vec4f,
    @location(1) ambient: vec4f,
    @builtin(frag_depth) depth: f32,
}

// How far the shadow lookup moves the surface an impostor shows towards
// the sun and out along its normal, as a fraction of the card's width.
// The camera and the sun see an impostor through different baked views,
// which agree only roughly on where its surface is; without this offset
// a lone impostor shadows itself in speckles. In exchange, anything
// closer to the surface than this casts no shadow on it: the impostor's
// own branches, or a neighbour whose crown overlaps it.
const SELF_SHADOW = 0.2;

// Returns how much sunlight, from 0 to 1, reaches the surface point the
// card shows. Meshes and the card's own shadow both count.
fn sunlit(v: Card, s: Sampled) -> f32 {
    let surface = v.world + v.eye * s.offset;
    let lifted = surface + (camera.sun.xyz + s.normal) * (SELF_SHADOW * v.size_lod.x);
    return visibility(frame(lifted), 0.0016);
}

fn lit_card(v: Card, dithered: bool) -> CardPixel {
    transition(v.fade, v.clip.xy);
    let s = read_specimen(v);
    // Alpha-to-coverage retains partial leaf coverage on the stage MSAA target.
    let alpha = saturate(s.coverage * (1.0 + 0.28 * v.size_lod.y));
    let own = lit(Substance(s.colour, 0.9, 0.0, 0.0), s.normal, v.eye, sunlit(v, s));
    let shown = alpha * (1.0 - canopy_share(v.world));
    if dithered {
        if shown <= dither(v.clip.yx + vec2f(13, 47)) { discard; }
        return CardPixel(own.direct, own.ambient, card_depth(v, s.offset));
    }
    return CardPixel(vec4f(own.direct.rgb, shown), own.ambient, card_depth(v, s.offset));
}

@fragment
fn shade_card(v: Card) -> CardPixel {
    return lit_card(v, false);
}

// The same for a target with one sample per pixel. Partly covered pixels are
// drawn whole or not at all, in a pattern.
@fragment
fn shade_card_dithered(v: Card) -> CardPixel {
    return lit_card(v, true);
}

// Top-down coverage shares one depth buffer, including overhangs at
// tile edges. Store heights relative to the root so terrain refinement
// cannot leave floating or buried canopy tiles.
@vertex
fn tile_model(t: InstanceTransform, @builtin(vertex_index) i: u32) -> Card {
    let p = corner(i);
    var v = billboard(t, p, vec3f(0,1,0), camera.lod.x);
    var uv = (v.clip.xz - camera.tile.xy) / camera.tile.z;
    // A subtexel stone can fall entirely between raster samples. Deposit
    // its last mip at its centre, weighted by projected area below.
    if v.size_lod.x * camera.tile.w < 1.0 {
        let centre = placed(t, centre_extent().xyz).xz;
        let pixel = floor((centre - camera.tile.xy) * camera.tile.w);
        uv = (pixel + 0.5 + p.xy) / (camera.tile.z * camera.tile.w);
        v.size_lod.y = log2(VIEW_TEXELS);
    }
    v.clip = vec4f(uv * vec2f(2,-2) + vec2f(-1,1), 0.5, 1);
    return v;
}

struct Crown {
    @location(0) colour: vec4f,
    @location(1) normal_height: vec4f,
    @builtin(frag_depth) depth: f32,
}

@fragment
fn tile_pixel(v: Card) -> Crown {
    let s = read_specimen(v);
    let height = v.height + s.offset;
    if height < 0.0 { discard; }
    let side = min(1.0, v.size_lod.x * camera.tile.w);
    let a = saturate(s.coverage * (1.0 + min(v.size_lod.y,4.0) * 0.32)) * side * side;
    if a < 0.5 / 255.0 { discard; }
    return Crown(vec4f(s.colour * a, a),
        vec4f(s.normal * 0.5 + 0.5, saturate(height / 64.0)) * a,
        height / (1.0 + height));
}
