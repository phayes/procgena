// Draws specimen meshes into the stage: their shadows, picking and colour,
// and the backdrop behind them.

import package::camera::{
    camera, clip_ground, decode, frame, grounded, picked_pixel, recentred, toward_eye, unframe,
};
import package::figure::{figure_corner, figure_coverage, figure_ink};
import package::grid::grid_lines;
import package::instance::{
    InstanceTransform, dither, placed, semantic, transform, transition, visible,
};
import package::maps::flip;
import package::material::{Varyings, cutout, finish, pigment};
import package::shadow::visibility;
import package::light::{Substance, surface_light};
import package::sprig::{SprigPlacement, on_tree, tinted, turned};

struct Mask {
    @builtin(position) clip: vec4f,
    @location(0) uv: vec2f,
    @interpolate(flat)
    @location(1) material: u32,
    @interpolate(flat)
    @location(2) id: u32,
    @location(3) @interpolate(flat) fade: f32,
    @location(4) y: f32,
}

@vertex
fn shadow_vertex(
    t: InstanceTransform,
    @location(0) p: vec3f,
    @location(1) part: u32,
    @location(4) mat: u32,
    @location(5) uv: vec2f,
    @location(11) binding: vec2u,
) -> Mask {
    return shadow_corner(t, p, part, mat, uv, binding);
}

@vertex
fn sprig_shadow(
    t: InstanceTransform,
    s: SprigPlacement,
    @location(0) p: vec3f,
    @location(1) part: u32,
    @location(4) mat: u32,
    @location(5) uv: vec2f,
    @location(11) binding: vec2u,
) -> Mask {
    return shadow_corner(t, on_tree(s, p), part, mat, uv, binding);
}

fn shadow_corner(t: InstanceTransform, p: vec3f, part: u32, mat: u32, uv: vec2f, binding: vec2u) -> Mask {
    let pos = frame(placed(t, p));
    return Mask(visible(camera.light * vec4f(pos, 1), semantic(part,binding)), flip(uv), mat, 0u, t.x.w, pos.y);
}

@fragment
fn mask(v: Mask) {
    clip_ground(v.y);
    transition(v.fade, v.clip.xy);
    _ = cutout(v.material, v.uv);
}

@vertex
fn pick_vertex(
    t: InstanceTransform,
    @location(0) p: vec3f,
    @location(1) part: u32,
    @location(4) mat: u32,
    @location(5) uv: vec2f,
    @location(6) instance: u32,
    @location(11) binding: vec2u,
) -> Mask {
    return pick_corner(t, p, part, mat, uv, instance, binding);
}

@vertex
fn sprig_pick(
    t: InstanceTransform,
    s: SprigPlacement,
    @location(0) p: vec3f,
    @location(1) part: u32,
    @location(4) mat: u32,
    @location(5) uv: vec2f,
    @location(6) instance: u32,
    @location(11) binding: vec2u,
) -> Mask {
    // A twig reports its shoot, and a leaf its own number.
    let source = select(s.source.z, s.source.x + instance, mat == 2u);
    return pick_corner(t, on_tree(s, p), part, mat, uv, source, vec2u(source, binding.y));
}

fn pick_corner(t: InstanceTransform, p: vec3f, part: u32, mat: u32, uv: vec2f, instance: u32, binding: vec2u) -> Mask {
    let pos = frame(placed(t, p));
    let clip = recentred(camera.view * vec4f(pos, 1));
    let kind = semantic(part,binding);
    let source = select(instance, binding.x, binding.y >> 24u != 0u);
    let id = select((kind << 24u) | (source & 0xffffffu), u32(camera.entry.x), camera.entry.x > 0.0);
    return Mask(visible(clip, kind), flip(uv), mat, id, t.x.w, pos.y);
}

@fragment
fn id_at(v: Mask) -> @location(0) u32 {
    clip_ground(v.y);
    transition(v.fade, picked_pixel());
    _ = cutout(v.material, v.uv);
    return v.id;
}

@vertex
fn model(
    @builtin(vertex_index) i: u32,
    t: InstanceTransform,
    @location(0) p: vec3f,
    @location(1) part: u32,
    @location(2) n: vec3f,
    @location(3) colour: vec3f,
    @location(4) mat: u32,
    @location(5) uv: vec2f,
    @location(11) binding: vec2u,
) -> Varyings {
    return model_corner(i, t, p, part, n, colour, mat, uv, binding);
}

@vertex
fn sprig_model(
    @builtin(vertex_index) i: u32,
    t: InstanceTransform,
    s: SprigPlacement,
    @location(0) p: vec3f,
    @location(1) part: u32,
    @location(2) n: vec3f,
    @location(3) colour: vec3f,
    @location(4) mat: u32,
    @location(5) uv: vec2f,
    @location(11) binding: vec2u,
) -> Varyings {
    let own = tinted(s, mat, semantic(part, binding), colour);
    return model_corner(i, t, on_tree(s, p), part, turned(s, n), own, mat, uv, binding);
}

fn model_corner(
    i: u32,
    t: InstanceTransform,
    p: vec3f,
    part: u32,
    n: vec3f,
    colour: vec3f,
    mat: u32,
    uv: vec2f,
    binding: vec2u,
) -> Varyings {
    let pos = frame(placed(t, p));
    let kind = semantic(part,binding);
    let bary = vec3f(vec3u(i % 3u) == vec3u(0, 1, 2));
    return Varyings(
            visible(camera.view * vec4f(pos, 1), kind),
            pos,
            normalize((transform(t) * vec4f(n, 0)).xyz),
            colour,
            bary,
            kind,
            mat,
            flip(uv),
            p,
            t.x.w,
        );
}

@fragment
fn shade(v: Varyings, @builtin(front_facing) front: bool) -> @location(0) vec4f {
    clip_ground(v.p.y);
    transition(v.fade, v.clip.xy);
    let surface_detail = finish(v,select(-v.normal, v.normal, front));
    let n = surface_detail.n;
    let px = v.bary / max(fwidth(v.bary), vec3f(0.00001));
    let mode = camera.settings.z;
    var albedo = pigment(v, n) * surface_detail.ao;
    if mode == 1.0 {
        albedo = vec3f(0.64, 0.57, 0.48);
    }
    if mode == 2.0 {
        let tags = array<vec3f, 19>(
                vec3f(0.15, 0.44, 0.6),
                vec3f(0.93, 0.43, 0.13),
                vec3f(0.36, 0.8, 0.41),
                vec3f(0.64, 0.31, 0.72),
                vec3f(0.94, 0.74, 0.14),
                vec3f(0.14, 0.64, 0.27),
                vec3f(0.93, 0.16, 0.12),
                vec3f(0.99, 0.34, 0.61),
                vec3f(0.17, 0.54, 0.85),
                vec3f(1.0, 0.45, 0.65),
                vec3f(0.72, 0.85, 0.29),
                vec3f(0.29, 0.62, 0.51),
                vec3f(0.98, 0.66, 0.18),
                vec3f(0.52, 0.85, 0.31),
                vec3f(0.38, 0.57, 0.82),
                vec3f(0.64, 0.27, 0.14),
                vec3f(0.86, 0.13, 0.31),
                vec3f(0.55, 0.42, 0.24),
                vec3f(0.97, 0.85, 0.57),
            );
        albedo = tags[v.part];
    }
    let bark = camera.surface.x < 0.0 && v.material != 2u;
    let transmission = select(camera.stem.w, 0.0, bark);
    let substance = Substance(albedo, surface_detail.rough, camera.surface.w, transmission);
    var c = surface_light(v.p, n, substance);
    let focus = u32(abs(camera.selection.y));
    if focus != 0u && (focus & (1u << v.part)) == 0u {
        c = mix(c, vec3f(dot(c, vec3f(0.26, 0.64, 0.10))), 0.65) * 0.52;
    }
    if mode == 3.0 {
        c = mix(vec3f(0.019), c, smoothstep(0.25, 1.13, min(px.x, min(px.y, px.z))));
    }
    return vec4f(c, 1);
}

// Returns the height in metres of the flat floor under a specimen or an
// Ecotope: zero for scenes and resting specimens, otherwise the
// specimen's lowest point.
fn floor_metres() -> f32 {
    return select(-decode(1u), 0.0, grounded());
}

struct FloorPoint {
    // In stage coordinates.
    p: vec3f,
    // The sine of the angle at which the camera looks down onto it. 0 or less
    // if the camera doesn't see the floor there.
    slope: f32,
}

// Returns the point on the flat floor that the screen position `ndc` (-1 to
// 1, y up) shows. The point means nothing if its `slope` is 0 or less.
fn floor_point(ndc: vec2f) -> FloorPoint {
    // Any point on the ray will do. One further from a perspective camera gives
    // its direction more exactly.
    let depth = select(1.0, 0.01, camera.position.w > 0.0);
    let on_ray = camera.inverse_view * vec4f(ndc, depth, 1);
    let origin = on_ray.xyz / on_ray.w;
    let eye = toward_eye(origin);
    let floor_y = frame(vec3f(0, floor_metres(), 0)).y;
    // From under the floor, a perspective camera's rays only meet it behind the camera.
    let under = camera.position.w > 0.0 && camera.position.y <= floor_y;
    let slope = select(eye.y, 0.0, under);
    return FloorPoint(origin - eye * ((origin.y - floor_y) / max(0.01, eye.y)), slope);
}

// Writes the clicked point on the flat floor into a one-pixel target:
// x and z in metres, then 1 if the camera looks down onto the floor
// there and 0 if not.
@fragment
fn floor_pick() -> @location(0) vec4f {
    let floor = floor_point(camera.selection.zw);
    let metres = unframe(floor.p);
    return vec4f(metres.x, metres.z, f32(floor.slope > 0.01), 0);
}

struct FigureCard {
    @builtin(position) clip: vec4f,
    // Metres across the card and up from the soles.
    @location(0) card: vec2f,
}

// Returns where the scale figure's feet stand, in metres.
fn figure_feet() -> vec3f {
    let placed = camera.figure;
    if placed.w == 1.0 {
        // A Biome gives the terrain height; the other previews are flat.
        let y = select(floor_metres(), placed.y, camera.entry.y > 0.0);
        return vec3f(placed.x, y, placed.z);
    }
    // Stand beside the specimen or scene, on the camera's right.
    let right = normalize(cross(vec3f(0, 1, 0), camera.eye.xyz));
    if camera.entry.w > 0.0 {
        return right * (0.5 * camera.entry.w + 1.0);
    }
    let low = -vec3f(decode(0u), decode(1u), decode(2u));
    let high = vec3f(decode(3u), decode(4u), decode(5u));
    let reach = 0.5 * length((high - low).xz);
    let side = 0.5 * (low + high) + right * (reach + 0.45);
    return vec3f(side.x, floor_metres(), side.z);
}

// Draws the scale figure as a four-vertex triangle strip.
@vertex
fn figure_vertex(@builtin(vertex_index) i: u32) -> FigureCard {
    let corner = figure_corner(i);
    let right = normalize(cross(vec3f(0, 1, 0), camera.eye.xyz));
    let p = figure_feet() + right * corner.x + vec3f(0, corner.y, 0);
    return FigureCard(camera.view * vec4f(frame(p), 1), corner);
}

@fragment
fn figure_pixel(v: FigureCard) -> @location(0) vec4f {
    let coverage = figure_coverage(v.card);
    if coverage <= 0.0 { discard; }
    return vec4f(figure_ink(camera.eye.w), coverage);
}

// The same for a target with one sample per pixel.
@fragment
fn figure_dithered(v: FigureCard) -> @location(0) vec4f {
    if figure_coverage(v.card) <= dither(v.clip.xy) { discard; }
    return vec4f(figure_ink(camera.eye.w), 1);
}

@vertex
fn stage(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    return vec4f(array<vec2f, 3>(vec2f(-1, -1), vec2f(3, -1), vec2f(-1, 3))[i], 0, 1);
}

// Returns the screen position of a pixel, from -1 to 1 with y up.
fn screen_position(pixel: vec4f) -> vec2f {
    return pixel.xy / camera.settings.xy * vec2f(2, -2) + vec2f(-1, 1);
}

@fragment
fn backdrop(@builtin(position) pixel: vec4f) -> @location(0) vec4f {
    return backdrop_colour(screen_position(pixel));
}

struct Backdrop {
    @location(0) colour: vec4f,
    @builtin(frag_depth) depth: f32,
}

// The same, but a flat floor hides what is below it.
@fragment
fn solid_backdrop(@builtin(position) pixel: vec4f) -> Backdrop {
    let ndc = screen_position(pixel);
    let floor = floor_point(ndc);
    let clip = camera.view * vec4f(floor.p, 1);
    let has_floor = camera.entry.y == 0.0 && floor.slope > 0.01;
    let depth = select(0.0, saturate(clip.z / clip.w), has_floor);
    return Backdrop(backdrop_colour(ndc), depth);
}

fn backdrop_colour(ndc: vec2f) -> vec4f {
    let glow = exp(-1.7 * dot(ndc, ndc));
    let dark = vec3f(0.035, 0.052, 0.062) + vec3f(0.086, 0.107, 0.113) * glow;
    let paper = vec3f(0.64, 0.65, 0.58) + vec3f(0.2, 0.19, 0.19) * glow;
    var c = mix(dark, paper, camera.eye.w);
    // A Biome already draws and shades its own ground.
    if camera.entry.y > 0.0 {
        return vec4f(c, 1);
    }
    let floor = floor_point(ndc);
    let p = floor.p;
    let r = length(p.xz);
    if camera.entry.w > 0.0 && max(abs(p.x), abs(p.z)) <= 0.5 && floor.slope > 0.0 {
        c = vec3f(0.19, 0.205, 0.16);
    }
    // Measure from the ground origin so the main lines mark whole metres at
    // any zoom level. Around small specimens or when you zoom in, fainter
    // lines appear every 10 cm once there's room to tell them apart on screen.
    let metres = unframe(p).xz;
    let line = max(
        grid_lines(metres, 1.0, vec2f(3.0, 6.0)),
        0.45 * grid_lines(metres, 0.1, vec2f(8.0, 16.0)),
    );
    let fade = smoothstep(0.03, 0.28, floor.slope);
    let ao = 0.27 * exp(-12.0 * r * r);
    let cast_shadow = 1.0 - visibility(p, 0.012);
    c *= 1.0 + fade * (line * camera.settings.w * exp(-r * r) * 0.32 - ao - cast_shadow * 0.42);
    return vec4f(c, 1);
}
