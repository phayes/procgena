// Draws specimen meshes into the stage: their shadows, picking and colour,
// and the backdrop behind them.

import package::camera::{camera, clip_ground, decode, frame, grounded, picked_pixel, unframe};
import package::grid::grid_lines;
import package::instance::{InstanceTransform, placed, semantic, transform, transition, visible};
import package::maps::flip;
import package::material::{Varyings, cutout, finish, pigment};
import package::shadow::visibility;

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
    let pos = frame(placed(t, p));
    var clip = camera.view * vec4f(pos, 1);
    // Recenter the original viewport at the requested pixel and clip
    // everything but that one pixel. Retain the original depth range.
    clip = vec4f((clip.xy - camera.selection.zw) * camera.settings.xy, clip.zw);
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
    let sun = camera.sun.xyz;
    let eye = camera.eye.xyz;
    let scale = select(1.0, camera.entry.y, camera.entry.y > 0.0);
    let light = max(dot(n, sun), 0.0) * visibility(v.p + n * (0.001 * scale), 0.0016);
    let rim = pow(1.0 - saturate(dot(n, eye)), 3.0);
    let sky = vec3f(0.39, 0.45, 0.53) * (0.85 + 0.46 * n.y);
    let fill = vec3f(0.21, 0.13, 0.08) * (1.0 - n.y);
    let diffuse = sky + fill + light * camera.sun.w * vec3f(1.0, 0.91, 0.79);
    let mode = camera.settings.z;
    var albedo = pigment(v, n) * surface_detail.ao;
    if mode == 1.0 {
        albedo = vec3f(0.64, 0.57, 0.48);
    }
    if mode == 2.0 {
        let tags = array<vec3f, 16>(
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
            );
        albedo = tags[v.part];
    }
    let rough = clamp(surface_detail.rough, 0.0, 1.0);
    let gloss = pow(saturate(dot(normalize(eye + sun), n)), mix(120.0, 9.0, rough)) * light;
    let reflection = mix(vec3f(0.31 - 0.26 * rough), albedo, camera.surface.w);
    let bark = camera.surface.x < 0.0 && v.material != 2u;
    let transmission = select(camera.stem.w, 0.0, bark);
    let back = transmission * max(-dot(n, sun), 0.0) * camera.sun.w;
    var c = albedo * (diffuse + back) + reflection * gloss + vec3f(0.06 * rim);
    let focus = u32(abs(camera.selection.y));
    if focus != 0u && (focus & (1u << v.part)) == 0u {
        c = mix(c, vec3f(dot(c, vec3f(0.26, 0.64, 0.10))), 0.65) * 0.52;
    }
    if mode == 3.0 {
        c = mix(vec3f(0.019), c, smoothstep(0.25, 1.13, min(px.x, min(px.y, px.z))));
    }
    return vec4f(c, 1);
}

@vertex
fn stage(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    return vec4f(array<vec2f, 3>(vec2f(-1, -1), vec2f(3, -1), vec2f(-1, 3))[i], 0.999, 1);
}

@fragment
fn backdrop(@builtin(position) pixel: vec4f) -> @location(0) vec4f {
    let uv = pixel.xy / camera.settings.xy;
    let ndc = uv * vec2f(2, -2) + vec2f(-1, 1);
    let glow = exp(-1.7 * dot(ndc, ndc));
    let dark = vec3f(0.035, 0.052, 0.062) + vec3f(0.086, 0.107, 0.113) * glow;
    let paper = vec3f(0.64, 0.65, 0.58) + vec3f(0.2, 0.19, 0.19) * glow;
    var c = mix(dark, paper, camera.eye.w);
    // A Biome already draws and shades its own ground.
    if camera.entry.y > 0.0 {
        return vec4f(c, 1);
    }
    let origin = (camera.inverse_view * vec4f(ndc, 0.0, 1)).xyz;
    let floor_y = frame(vec3f(0, select(-decode(1u), 0.0, grounded()), 0)).y;
    let p = origin - camera.eye.xyz * ((origin.y - floor_y) / max(0.01, camera.eye.y));
    let r = length(p.xz);
    if camera.entry.w > 0.0 && max(abs(p.x), abs(p.z)) <= 0.5 && camera.eye.y > 0.0 {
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
    let fade = smoothstep(0.03, 0.28, camera.eye.y);
    let ao = 0.27 * exp(-12.0 * r * r);
    let cast_shadow = 1.0 - visibility(p, 0.012);
    c *= 1.0 + fade * (line * camera.settings.w * exp(-r * r) * 0.32 - ao - cast_shadow * 0.42);
    return vec4f(c, 1);
}
