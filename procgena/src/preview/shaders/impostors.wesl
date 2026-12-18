// Bakes specimens into impostor atlases in the impostor baker's shared
// format, and draws them as camera-facing cards with its shared modules:
// their colour, picking and shadows, and the top-down canopy tiles.

import package::camera::{camera, picked_pixel};
import package::impostor::drawing::{detail_texel, material_texel, view_clip, view_height};
import package::impostor::layout::{view_basis, view_direction};
import package::impostor::lighting::{cone_cosine, make_cone, stored_length};
import package::impostor::place::{ImpostorCamera, ImpostorParams, impostor_corner, quad_across, quad_cell};
import package::impostor::surface::{ImpostorMaterial, ImpostorSurface, impostor_material, impostor_surface, surface_depth};
import package::instance::{InstanceTransform, dither, placed, transition};
import package::light::{ambient, sunlight_colour};
import package::maps::{flip, leaf, repeat_sampler, secondary};
import package::material::{Varyings, finish, pigment};
import package::shadow::visibility;
import constants::{FRAMES, VIEW_TEXELS};

// The sphere that frames the specimen's views: centre x, y and z, then
// radius, in the specimen's own coordinates.
@group(0) @binding(10) var<uniform> sphere: vec4f;
// The specimen's material atlas. Its colour atlas is bound as `leaf`, and
// its normal and depth atlas as `secondary`.
@group(0) @binding(11) var material_atlas: texture_2d<f32>;

// The lowest viewer elevation baked, in degrees: the upper hemisphere.
const LOWEST_ELEVATION = 0.0;
// The channel of the normal and depth atlas that holds depth.
const DEPTH_CHANNEL = 3u;

fn impostor() -> ImpostorParams {
    return ImpostorParams(sphere.xyz, sphere.w, FRAMES, LOWEST_ELEVATION);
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
    // Each instance draws one view, into its own cell of the atlas.
    let cell = vec2u(t.w.xy);
    let basis = view_basis(view_direction(cell, FRAMES, LOWEST_ELEVATION));
    let in_view = view_clip(p, sphere.xyz, sphere.w, basis);
    let at = (vec2f(cell) + 0.5 + in_view.xy * vec2f(0.5, -0.5)) / f32(FRAMES);
    let clip = vec4f(at * vec2f(2, -2) + vec2f(-1, 1), in_view.z, 1);
    return Varyings(clip, p, n, colour, vec3f(0), part, mat, flip(uv), p, 0.0);
}

struct Baked {
    @location(0) colour: vec4f,
    @location(1) normal_depth: vec4f,
    @location(2) material: vec4f,
}

@fragment
fn bake_pixel(v: Varyings, @builtin(front_facing) front: bool) -> Baked {
    let surface_detail = finish(v, normalize(select(-v.normal, v.normal, front)));
    let n = normalize(surface_detail.n);
    return Baked(
        vec4f(pigment(v, n) * surface_detail.ao, 1),
        detail_texel(n, view_height(v.clip.z)),
        material_texel(saturate(surface_detail.rough), 0.5, 0.0, 1.0),
    );
}

struct Card {
    @builtin(position) clip: vec4f,
    // The quad position `impostor_corner` gave.
    @location(0) uv: vec2f,
    // The point on the card in world metres.
    @location(1) world: vec3f,
    // The framing sphere's radius in world metres.
    @location(2) @interpolate(flat) radius: f32,
    // How much of this instance its mesh draws, as `transition` takes it.
    @location(3) @interpolate(flat) fade: f32,
}

// Corner `i` of a four-vertex triangle strip, each of x and y -1 or 1.
fn corner(i: u32) -> vec2f {
    return vec2f(f32(i & 1u), f32(i >> 1u)) * 2.0 - 1.0;
}

// Takes positions in world metres to the positions the stage's cameras
// take: metres divided by the scene's width.
fn scene_from_world() -> mat4x4f {
    let s = 1.0 / camera.entry.w;
    return mat4x4f(vec4f(s, 0, 0, 0), vec4f(0, s, 0, 0), vec4f(0, 0, s, 0), vec4f(0, 0, 0, 1));
}

// The stage's orthographic camera.
fn eye_view() -> ImpostorCamera {
    return ImpostorCamera(vec3f(0), camera.eye.xyz, true, false, camera.view * scene_from_world());
}

// The sun's orthographic shadow camera.
fn sun_view() -> ImpostorCamera {
    return ImpostorCamera(vec3f(0), camera.sun.xyz, true, true, camera.light * scene_from_world());
}

// Takes world positions into the specimen's own coordinates: the inverse
// of `placed` for instance `t`.
fn local_from_world(t: InstanceTransform) -> mat4x4f {
    let a = t.x.xyz;
    let b = t.y.xyz;
    let c = t.z.xyz;
    let inverse = transpose(mat3x3f(cross(b, c), cross(c, a), cross(a, b))) * (1.0 / dot(a, cross(b, c)));
    let origin = placed(t, vec3f(0));
    return mat4x4f(
        vec4f(inverse[0], 0),
        vec4f(inverse[1], 0),
        vec4f(inverse[2], 0),
        vec4f(-(inverse * origin), 1),
    );
}

// Corner `i` of instance `t`'s card, facing `view`.
fn place_card(t: InstanceTransform, i: u32, view: ImpostorCamera) -> Card {
    let placement = impostor_corner(view, impostor(), corner(i), local_from_world(t), vec3f(0));
    let world = placed(t, placement.position);
    var out: Card;
    out.clip = view.clip_from_world * vec4f(world, 1);
    out.uv = placement.uv;
    out.world = world;
    out.radius = sphere.w * length(t.x.xyz);
    out.fade = t.x.w;
    return out;
}

// What the card shows at a fragment, as `view` sees it. Call it before any
// discard.
fn card_surface(v: Card, view: ImpostorCamera) -> ImpostorSurface {
    return impostor_surface(
        view, impostor(), leaf, secondary, secondary, DEPTH_CHANNEL, repeat_sampler, v.world, v.uv,
    );
}

@vertex
fn card_model(t: InstanceTransform, @builtin(vertex_index) i: u32) -> Card {
    return place_card(t, i, eye_view());
}

@vertex
fn card_selection(t: InstanceTransform, @builtin(vertex_index) i: u32) -> Card {
    var v = place_card(t, i, eye_view());
    v.clip = vec4f((v.clip.xy - camera.selection.zw) * camera.settings.xy, v.clip.zw);
    return v;
}

// Shadows need the view from the sun, at the shadow map's own scale. Cards
// too small in the shadow map or on screen cast none.
@vertex
fn card_cast(t: InstanceTransform, @builtin(vertex_index) i: u32) -> Card {
    var v = place_card(t, i, sun_view());
    let diameter = 2.0 * v.radius;
    if diameter * camera.lod.z < 1.0 || diameter * camera.lod.x < camera.lod.w {
        v.clip = vec4f(2, 2, 2, 1);
    }
    return v;
}

@fragment
fn card_mask(v: Card) -> @builtin(frag_depth) f32 {
    let view = sun_view();
    let s = card_surface(v, view);
    transition(v.fade, v.clip.xy);
    let diameter = 2.0 * v.radius;
    let strength = smoothstep(1.0, 2.0, camera.lod.x)
        * smoothstep(1.0, 3.0, diameter * camera.lod.z)
        * smoothstep(1.0, 1.5, diameter * camera.lod.x / camera.lod.w);
    // The depth map has one sample per texel. Keep partial leaf cover
    // with a second pattern, independent of the mesh transition.
    if s.coverage * strength <= dither(v.clip.yx + vec2f(13, 47)) { discard; }
    return surface_depth(view, s);
}

struct CardPick {
    @location(0) id: u32,
    @builtin(frag_depth) depth: f32,
}

@fragment
fn pick_card(v: Card) -> CardPick {
    let view = eye_view();
    let s = card_surface(v, view);
    transition(v.fade, picked_pixel());
    if s.coverage < 0.5 { discard; }
    return CardPick(u32(camera.entry.x), surface_depth(view, s));
}

struct CardPixel {
    @location(0) colour: vec4f,
    @builtin(frag_depth) depth: f32,
}

// How far the shadow lookup moves the surface an impostor shows towards
// the sun and out along its normal, as a fraction of its framing sphere's
// diameter. The impostor's surface lies only roughly where its mesh's
// does, so while the two are drawn together, halfway through the switch
// between them, the mesh would shadow the impostor in speckles. In
// exchange, anything closer to the surface than this casts no shadow on
// it: the specimen's own branches, or a neighbour whose crown overlaps it.
const SELF_SHADOW = 0.2;

// Returns how much sunlight, from 0 to 1, reaches the surface `s` found on
// a card with framing radius `radius`, in world metres. Meshes and other
// impostors both cast shadows on it.
fn sunlit(s: ImpostorSurface, radius: f32) -> f32 {
    let lifted = s.world_position + (camera.sun.xyz + s.world_normal) * (SELF_SHADOW * 2.0 * radius);
    return visibility(lifted / camera.entry.w, 0.0016);
}

@fragment
fn shade_card(v: Card) -> CardPixel {
    let view = eye_view();
    let s = card_surface(v, view);
    transition(v.fade, v.clip.xy);
    if s.coverage < 0.5 { discard; }

    let material = impostor_material(impostor(), material_atlas, repeat_sampler, s);
    let albedo = select(s.color, vec3f(0.64, 0.57, 0.48), camera.settings.z == 1.0);
    let lit = spread_shading(s, material, albedo, sunlit(s, v.radius));

    // Alpha-to-coverage fades the cards out as the canopy takes over.
    return CardPixel(vec4f(lit, 1.0 - camera.lod.y), surface_depth(view, s));
}

// Returns Studio's mesh shading (`stage.wesl`'s `shade`) averaged over the
// spread of surfaces the impostor texel `s` stands for, with `material`
// read where `s` is, base colour `albedo`, and `sunlight` of the sun
// reaching it, from 0 to 1. The spread is an even cone around the stored
// mean normal, as long as that normal was before it was made unit length.
//
// The sky and bounce are exact: they change linearly with the normal, so
// their average is their value at the mean normal. The sun's cosine is
// averaged over the cone. The highlight is the mesh's, at the cone's axis,
// widened by Toksvig's factor for the shorter normal. The mesh's rim light
// and its light through leaves from behind are left out.
fn spread_shading(s: ImpostorSurface, material: ImpostorMaterial, albedo: vec3f, sunlight: f32) -> vec3f {
    let spread = stored_length(s.normal_length);
    let axis = s.world_normal;
    let mean = axis * spread;
    let sun = camera.sun.xyz;

    // Sky, ground bounce and sun on the spread.
    let facing_sun = cone_cosine(dot(axis, sun), make_cone(spread)) * sunlight;
    let diffuse = ambient(mean) * material.occlusion + facing_sun * sunlight_colour();

    // The mesh's highlight, its exponent lowered for the spread.
    let rough = saturate(material.roughness);
    let exponent = mix(120.0, 9.0, rough);
    let widened = exponent * spread / (spread + exponent * (1.0 - spread));
    let halfway = normalize(camera.eye.xyz + sun);
    let gloss = pow(saturate(dot(halfway, axis)), widened) * max(dot(axis, sun), 0.0) * sunlight;
    let reflection = mix(vec3f(0.31 - 0.26 * rough), albedo, camera.surface.w);

    return albedo * diffuse + reflection * gloss;
}

// A card drawn into the canopy's top-down tiles.
struct TileCard {
    @builtin(position) clip: vec4f,
    // The quad position `impostor_corner` gave.
    @location(0) uv: vec2f,
    // The instance's axes, unit length.
    @location(1) @interpolate(flat) x: vec3f,
    @location(2) @interpolate(flat) y: vec3f,
    @location(3) @interpolate(flat) z: vec3f,
    // The framing sphere's radius in world metres, and the atlas level to
    // read.
    @location(4) @interpolate(flat) radius_level: vec2f,
    // How far the sphere's centre is above the instance's root, in metres.
    @location(5) @interpolate(flat) height: f32,
}

// Top-down coverage shares one depth buffer, including overhangs at
// tile edges. Store heights relative to the root so terrain refinement
// cannot leave floating or buried canopy tiles.
@vertex
fn tile_model(t: InstanceTransform, @builtin(vertex_index) i: u32) -> TileCard {
    // The card faces straight down from above. Only its direction counts.
    let identity = mat4x4f(vec4f(1, 0, 0, 0), vec4f(0, 1, 0, 0), vec4f(0, 0, 1, 0), vec4f(0, 0, 0, 1));
    let above = ImpostorCamera(vec3f(0), vec3f(0, 1, 0), true, false, identity);
    let p = corner(i);
    let placement = impostor_corner(above, impostor(), p, local_from_world(t), vec3f(0));
    let world = placed(t, placement.position);
    let centre = placed(t, sphere.xyz);
    let radius = sphere.w * length(t.x.xyz);
    var level = clamp(
        log2(VIEW_TEXELS / max(2.0 * radius * camera.tile.w, 0.001)), 0.0, log2(VIEW_TEXELS / 8.0),
    );

    // A subtexel stone can fall entirely between raster samples. Deposit
    // its last level at its centre, weighted by projected area below.
    var at = (world.xz - camera.tile.xy) / camera.tile.z;
    if 2.0 * radius * camera.tile.w < 1.0 {
        let pixel = floor((centre.xz - camera.tile.xy) * camera.tile.w);
        at = (pixel + 0.5 + 0.5 * p) / (camera.tile.z * camera.tile.w);
        level = log2(VIEW_TEXELS);
    }

    var out: TileCard;
    out.clip = vec4f(at * vec2f(2, -2) + vec2f(-1, 1), 0.5, 1);
    out.uv = placement.uv;
    out.x = normalize(t.x.xyz);
    out.y = normalize(t.y.xyz);
    out.z = normalize(t.z.xyz);
    out.radius_level = vec2f(radius, level);
    out.height = centre.y - t.w.y;
    return out;
}

struct Crown {
    @location(0) colour: vec4f,
    @location(1) normal_height: vec4f,
    @builtin(frag_depth) depth: f32,
}

@fragment
fn tile_pixel(v: TileCard) -> Crown {
    // The top view under this fragment, kept within its cell at the coarser
    // level of the trilinear pair: neighbouring views may have a completely
    // different silhouette.
    let across = quad_across(v.uv);
    if any(abs(across) > vec2f(1.0)) { discard; }
    let level = v.radius_level.y;
    let inset = 0.5 * exp2(ceil(level)) / VIEW_TEXELS;
    let in_cell = vec2f(across.x * 0.5 + 0.5, 0.5 - across.y * 0.5);
    let at = (vec2f(quad_cell(v.uv)) + clamp(in_cell, vec2f(inset), vec2f(1.0 - inset))) / f32(FRAMES);
    let colour = textureSampleLevel(leaf, repeat_sampler, at, level);
    let detail = textureSampleLevel(secondary, repeat_sampler, at, level);
    let n = normalize(mat3x3f(v.x, v.y, v.z) * (detail.xyz * 2.0 - 1.0) + vec3f(0, 0.001, 0));

    // Depth is the surface's height above the sphere's centre, -1 to 1 over
    // its radius.
    let height = v.height + (detail.w * 2.0 - 1.0) * v.radius_level.x;
    if height < 0.0 { discard; }
    let side = min(1.0, 2.0 * v.radius_level.x * camera.tile.w);
    let a = saturate(colour.a * (1.0 + min(level, 4.0) * 0.32)) * side * side;
    if a < 0.5 / 255.0 { discard; }
    return Crown(vec4f(colour.rgb * a, a),
        vec4f(n * 0.5 + 0.5, saturate(height / 64.0)) * a,
        1.0 / (1.0 + height));
}
