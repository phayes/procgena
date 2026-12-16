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
}
@group(0) @binding(0)
var<uniform> camera: Camera;
struct Bounds {
    extrema: array<u32, 6>,
    embed_depth: f32,
    embed_scale: f32,
}
@group(0) @binding(1)
var<storage, read> bounds: Bounds;
@group(0) @binding(2)
var shadow: texture_depth_2d;
@group(0) @binding(3)
var comparison: sampler_comparison;

// Undo the ordered keys in GpuMesh::bounds.
fn decode(i: u32) -> f32 {
    let key = bounds.extrema[i];
    return bitcast<f32>(select(~key, key ^ 0x80000000u, key >= 0x80000000u));
}

fn frame(p: vec3f) -> vec3f {
    if camera.entry.w > 0.0 {
        // The flat Ecotope patch looks five metres above its ground.
        let centre_y = select(5.0, 0.0, camera.entry.y > 0.0);
        return (p - vec3f(0, centre_y, 0)) / camera.entry.w;
    }
    let low = -vec3f(decode(0u), decode(1u), decode(2u));
    let high = vec3f(decode(3u), decode(4u), decode(5u));
    let d = high - low;
    return (p - 0.5 * (low + high)) / max(max(d.x, d.y), d.z);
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

@group(0) @binding(4)
var surface: texture_2d<f32>;
@group(0) @binding(5)
var leaf: texture_2d<f32>;
@group(0) @binding(6)
var secondary: texture_2d<f32>;
@group(0) @binding(7)
var repeat_sampler: sampler;

@group(0) @binding(8) var bark_detail: texture_2d<f32>;
@group(0) @binding(9) var leaf_detail: texture_2d<f32>;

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

fn flip(uv: vec2f) -> vec2f {
    // Generated maps start at the petiole in row zero. Downloaded
    // textures use the opposite image origin.
    return select(vec2f(uv.x, 1.0 - uv.y), uv, camera.surface.x < 0.0);
}

fn cutout(material: u32, uv: vec2f) -> vec3f {
    let dx = dpdx(uv);
    let dy = dpdy(uv);
    if material == 2u {
        let sample = textureSampleGrad(leaf, repeat_sampler, uv, dx, dy);
        if sample.a < camera.selection.x {
            discard;
        }
        return sample.rgb;
    }
    return vec3f(1);
}
// A negative mask isolates the selection, a positive one dims its neighbours.
fn visible(position: vec4f, part: u32) -> vec4f {
    let excluded = camera.selection.y < 0.0 && (u32(abs(camera.selection.y)) & (1u << part)) == 0u;
    return select(position, vec4f(2.0, 2.0, 2.0, 1.0), excluded);
}

struct InstanceTransform {
    @location(7) x: vec4f,
    @location(8) y: vec4f,
    @location(9) z: vec4f,
    @location(10) w: vec4f,
}
// Both draws carry the same mesh weight in the affine matrix's unused
// x.w. Use complementary pixels in colour, selection and light space.
fn dither(pixel: vec2f) -> f32 {
    return fract(52.982 * fract(dot(floor(pixel), vec2f(0.06711056, 0.00583715))));
}

fn transition(fade: f32, pixel: vec2f) {
    if fade > 0.0 && (dither(pixel) < fade) == (camera.entry.z > 0.0) {
        discard;
    }
}

// Picking renders one pixel. Recover the corresponding stage coordinate.
fn picked_pixel() -> vec2f {
    return (camera.selection.zw * vec2f(0.5, -0.5) + 0.5) * camera.settings.xy;
}

fn transform(t: InstanceTransform) -> mat4x4f {
    return mat4x4f(t.x, t.y, t.z, t.w);
}

// The entry's sink is already in the translation. Lower the instance
// vertically by its scaled specimen depth, including on sloping ground.
fn placed(t: InstanceTransform, p: vec3f) -> vec3f {
    var pos = (transform(t) * vec4f(p, 1)).xyz;
    pos.y -= bounds.embed_depth * bounds.embed_scale * length(t.y.xyz);
    return pos;
}

// Flora keeps the original material batches. Picking, highlighting and
// shadow isolation use the botanical class and the source ordinal.
fn semantic(part: u32, binding: vec2u) -> u32 {
    let kind = binding.y >> 24u;
    return select(part, kind, kind > 0u && kind <= 15u);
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

struct Varyings {
    @builtin(position) clip: vec4f,
    @location(0) p: vec3f,
    @location(1) normal: vec3f,
    @location(2) colour: vec3f,
    @location(3) bary: vec3f,
    @interpolate(flat)
    @location(4) part: u32,
    @interpolate(flat)
    @location(5) material: u32,
    @location(6) uv: vec2f,
    @location(7) local: vec3f,
    @location(8) @interpolate(flat) fade: f32,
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

fn visibility(p: vec3f, radius: f32) -> f32 {
    let projected = camera.light * vec4f(p, 1);
    let uv = projected.xy * vec2f(0.5, -0.5) + 0.5;
    if any(abs(uv - 0.5) > vec2f(0.495)) {
        return 1.0;
    }
    var sum = 0.0;
    for(var i = 0; i < 12; i++) {
        let a = f32(i) * 2.39996;
        let tap = vec2f(cos(a), sin(a)) * sqrt(f32(i) / 12.0) * radius;
        sum += textureSampleCompareLevel(shadow, comparison, uv + tap, projected.z - 0.00075);
    }
    return sum / 12.0;
}

// Match procgena_mushroom_bevy's object-space cap patterns.
fn hash3(cell: vec3<f32>) -> vec3<f32> {
    var p = vec3<u32>(vec3<i32>(cell) + vec3<i32>(4096));
    p = p * 1664525u + 1013904223u;
    p.x += p.y * p.z;
    p.y += p.z * p.x;
    p.z += p.x * p.y;
    p ^= p >> vec3<u32>(16u);
    p.x += p.y * p.z;
    p.y += p.z * p.x;
    p.z += p.x * p.y;
    return vec3<f32>(p >> vec3<u32>(8u)) / 16777216.0;
}

/// Returns the distances from `p` to the nearest and second-nearest of a
/// set of random points, one per grid cell. Where the two are nearly equal,
/// `p` is on a boundary between cells, which draws cracks.
fn voronoi(p: vec3<f32>) -> vec2<f32> {
    let cell = floor(p);
    var d = vec2<f32>(10.0);
    for(var z = -1; z <= 1; z++) {
        for(var y = -1; y <= 1; y++) {
            for(var x = -1; x <= 1; x++) {
                let c = cell + vec3<f32>(f32(x), f32(y), f32(z));
                let dist = length(c + hash3(c) - p);
                if dist < d.x {
                    d = vec2<f32>(dist, d.x);
                } else if dist < d.y {
                    d.y = dist;
                }
            }
        }
    }
    return d;
}

/// Returns how much of the pattern colour shows at `p`, a position in the
/// mesh's coordinates, from 0 to 1. Using mesh coordinates keeps the
/// pattern fixed to the mushroom as it moves.
fn pattern_cover(p: vec3<f32>) -> f32 {
    let q = p * camera.pattern.y;
    switch u32(camera.pattern.x) {
        case 1u { return step(0.88, hash3(floor(q * 4.0)).x); }
        case 2u {
            let d = voronoi(q);
            return 1.0 - smoothstep(0.02, 0.06, d.y - d.x);
        }
        case 3u { return 1.0 - smoothstep(0.24, 0.3, voronoi(q).x); }
        default { return 0.0; }
    }
}

fn projected(map: texture_2d<f32>, p: vec3f, n: vec3f, size: f32) -> vec3f {
    let w = pow(abs(n), vec3f(4));
    let uvw = p / max(size, 0.0001);
    return (textureSampleLevel(map, repeat_sampler, uvw.zy, 0.0).rgb * w.x
            + textureSampleLevel(map, repeat_sampler, uvw.xz, 0.0).rgb * w.y
            + textureSampleLevel(map, repeat_sampler, uvw.xy, 0.0).rgb * w.z)
        / max(w.x + w.y + w.z, 0.001);
}

// Generated maps pack tangent normal XY, roughness and occlusion. Build
// the frame after instancing so it also works on mirrored leaf charts.
struct Finish { n: vec3f, rough: f32, ao: f32 }
fn finish(v: Varyings, n: vec3f) -> Finish {
    let dx = dpdx(v.p);
    let dy = dpdy(v.p);
    let du = dpdx(v.uv);
    let dv = dpdy(v.uv);
    if camera.surface.x >= 0.0 {
        return Finish(n, camera.surface.z, 1.0);
    }
    var detail = vec4f(0);
    if v.material == 2u {
        detail = textureSampleGrad(leaf_detail,repeat_sampler,v.uv,du,dv);
    } else {
        detail = textureSampleGrad(bark_detail,repeat_sampler,v.uv,du,dv);
    }
    let a = cross(dy,n);
    let b = cross(n,dx);
    let t = a * du.x + b * dv.x;
    let h = a * du.y + b * dv.y;
    let scale = inverseSqrt(max(max(dot(t,t),dot(h,h)),1e-24));
    let xy = detail.xy*2.0-1.0;
    let z = sqrt(max(0.01,1.0-dot(xy,xy)));
    return Finish(normalize(n*z + scale*(t*xy.x+h*xy.y)),detail.z,detail.w);
}

fn pigment(v: Varyings, n: vec3f) -> vec3f {
    let dx = dpdx(v.uv);
    let dy = dpdy(v.uv);
    var texture = cutout(v.material, v.uv);
    if v.material == 1u {
        texture = textureSampleGrad(surface, repeat_sampler, v.uv, dx, dy).rgb;
    }
    if v.material == 3u {
        texture = textureSampleLevel(secondary, repeat_sampler, v.uv, 0.0).rgb;
    }
    var albedo = v.colour * texture;
    if v.material == 4u && camera.pattern.x > 0.0 {
        albedo = mix(
                albedo,
                camera.pattern_colour.rgb,
                pattern_cover(v.local) * camera.pattern_colour.a,
            );
    }
    if v.material == 5u && camera.pattern.z > 0.0 {
        albedo *= 1.0
            - camera.pattern.w * pow(abs(sin(v.uv.x * 3.14159265 * camera.pattern.z)), 6.0);
    }
    if v.material == 6u {
        albedo = projected(surface, v.local, n, camera.surface.x);
    }
    if v.material == 7u {
        albedo = clamp(
                albedo * projected(secondary, v.local, n, camera.surface.y)
                / max(camera.stem.xyz, vec3f(0.0001)),
                vec3f(0),
                vec3f(1),
            );
    }
    if v.material == 8u {
        albedo *= projected(surface, v.local, n, camera.surface.x);
    }
    return albedo;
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
    let grid = p.xz * 8.0;
    let lines = abs(fract(grid + 0.5) - 0.5) / max(fwidth(grid), vec2f(0.0001));
    let line = 1.0 - smoothstep(0.0, 1.0, min(lines.x, lines.y));
    let fade = smoothstep(0.03, 0.28, camera.eye.y);
    let ao = 0.27 * exp(-12.0 * r * r);
    let cast_shadow = 1.0 - visibility(p, 0.012);
    c *= 1.0 + fade * (line * camera.settings.w * exp(-r * r) * 0.32 - ao - cast_shadow * 0.42);
    return vec4f(c, 1);
}
