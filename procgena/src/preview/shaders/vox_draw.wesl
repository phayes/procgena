import package::render::{view, trace, Hit, local_ray, word, EMPTY, key, pixel_shift, packet, sample_normal};
import package::tiles::{bins, bucket, candidate, insert_rect, TILE};
import package::vox_trace::instance;
import package::camera::{camera, decode, clip_ground, frame, picked_pixel};
import package::vox_grid::cube;
import package::instance::{InstanceTransform, placed, transition, dither};
import package::light::{surface_light, material_light};
import constants::SIDE;

// Studio is orthographic. Project the whole transformed box to a tight
// rectangle and let the Voxlets hit supply depth, including for picks.
struct Proxy {
    @builtin(position) clip: vec4f,
    @location(0) @interpolate(flat) x: vec3f,
    @location(1) @interpolate(flat) y: vec3f,
    @location(2) @interpolate(flat) z: vec3f,
    @location(3) @interpolate(flat) origin_fade: vec4f,
    @location(4) @interpolate(flat) shift: u32,
    @location(5) @interpolate(flat) grid: vec2u,
    @location(6) @interpolate(flat) seed: u32,
}

fn words(side: u32) -> u32 {
    let cells = side * side * side;
    return 3u * (cells / 64u) + 6u * cells;
}

fn proxy(t: InstanceTransform, i: u32, projection: mat4x4f, ppm: f32, screen: vec2f) -> Proxy {
    let grid = cube();
    let size = grid.w / camera.entry.w;
    let x = t.x.xyz * size;
    let y = t.y.xyz * size;
    let z = t.z.xyz * size;
    let origin = frame(placed(t, grid.xyz));
    let px = grid.w * length(t.x.xyz) * ppm;
    let seed = bitcast<u32>(t.w.x) ^ (bitcast<u32>(t.w.z) * 0x85ebca6bu);
    // One shared buffer per specimen. Stagger the two mip changes across
    // instances. Use texels per metre for the independent sun view.
    let scale = px * (0.9 + 0.2 * f32((seed >> 8u) & 255u) / 255.);
    var level = vec2u(SIDE, 0u);
    if scale < 16. { level = vec2u(SIDE / 2u, words(SIDE)); }
    if scale < 8. { level = vec2u(SIDE / 4u, words(SIDE) + words(SIDE / 2u)); }
    // Round out to cell faces on the chosen grid. The trace still uses
    // the original shared cube, including its padding.
    let n = f32(level.x);
    let lo = -vec3f(decode(0u), decode(1u), decode(2u));
    let hi = vec3f(decode(3u), decode(4u), decode(5u));
    let extent = 2. * ceil(0.5 * (hi - lo) * n / grid.w + 0.001) / n;
    let centre = projection * vec4f(origin + 0.5 * (x + y + z), 1);
    let dx = abs((projection * vec4f(x,0)).xy);
    let dy = abs((projection * vec4f(y,0)).xy);
    let dz = abs((projection * vec4f(z,0)).xy);
    let span = dx * extent.x + dy * extent.y + dz * extent.z;
    let uv = vec2f(f32(i & 1u), f32(i >> 1u)) - 0.5;
    // Keep a half-pixel guard for centre rays at MSAA edges.
    let clip = vec4f(centre.xy + uv * min(dx + dy + dz, span + 2. / screen), 0.5, 1);
    // Translate the pixel hash with the instance instead of redrawing
    // its optical threshold and SGGX sample on every screen-space pan.
    let shift = pixel_shift((centre.xy * vec2f(0.5,-0.5) + 0.5) * screen);
    return Proxy(clip, x, y, z, vec4f(origin, t.x.w), shift, level, seed);
}

@vertex fn vox_model(t: InstanceTransform, @builtin(vertex_index) i: u32) -> Proxy {
    if bins[0] == 0u { var skip: Proxy; skip.clip = vec4f(2,2,2,1); return skip; }
    return proxy(t, i, camera.view,camera.lod.x,camera.settings.xy);
}
@vertex fn vox_cast(t: InstanceTransform, @builtin(vertex_index) i: u32) -> Proxy {
    return proxy(t, i, camera.light,camera.lod.z,view.viewport.zw);
}
@vertex fn vox_selection(t: InstanceTransform, @builtin(vertex_index) i: u32) -> Proxy {
    var p = proxy(t, i, camera.view,camera.lod.x,camera.settings.xy);
    p.clip = vec4f((p.clip.xy - camera.selection.zw) * camera.settings.xy, p.clip.zw);
    return p;
}

@group(0) @binding(12) var opaque: texture_depth_multisampled_2d;
struct Surface { pos: vec3f, n: vec3f, rgb: vec3f }
fn intersect(v: Proxy, pixel: vec2f, sample: u32, multisampled: bool) -> Surface {
    transition(v.origin_fade.w, pixel);
    let item = instance(v.x,v.y,v.z,v.origin_fade.xyz,v.grid.x);
    let seed = key(pixel, v.shift, v.seed);
    var hit: Hit;
    if multisampled {
        let hits = packet(0u, item, pixel, seed, 0., v.grid.y);
        let ray = local_ray(item,pixel);
        hit = Hit(ray.o + ray.d * hits.distances[sample], hits.offsets[sample], ray.d);
    } else {
        hit = trace(0u, item, pixel, seed, 0., v.grid.y);
    }
    if hit.offset == EMPTY { discard; }
    let pos = (item.model * vec4f(hit.pos, 1)).xyz;
    clip_ground(pos.y);
    return Surface(pos, sample_normal(hit, item, seed, 0u, sample), unpack4x8unorm(word(hit.offset)).rgb);
}

struct Pixel { @location(0) colour: vec4f, @builtin(frag_depth) depth: f32 }
@fragment fn vox_shade(v: Proxy, @builtin(sample_index) sample: u32) -> Pixel {
    let s = intersect(v, v.clip.xy, sample, true);
    let depth = (camera.view * vec4f(s.pos,1)).z;
    let albedo = select(s.rgb, vec3f(0.64, 0.57, 0.48), camera.settings.z == 1.);
    let colour = surface_light(s.pos, s.n, albedo, camera.surface.z, camera.stem.w);
    return Pixel(vec4f(colour, 1), depth);
}
@fragment fn vox_mask(v: Proxy) -> @builtin(frag_depth) f32 {
    let s = intersect(v, v.clip.xy, 0u, false);
    return (camera.light * vec4f(s.pos,1)).z;
}
struct Selection { @location(0) id: u32, @builtin(frag_depth) depth: f32 }
@fragment fn vox_pick(v: Proxy) -> Selection {
    let s = intersect(v, picked_pixel(), 0u, false);
    return Selection(u32(camera.entry.x), (camera.view * vec4f(s.pos,1)).z);
}

// All Biome batches, including fading placements, contribute to a shared
// Voxlets list. The viewport keeps its own materials and MSAA resolve.
struct Placed {
    x: vec4f, y: vec4f, z: vec4f,
    origin_fade: vec4f,
    grid: vec4u, // side, field base, placement seed, pixel hash origin
    rect: vec4f,
    material: vec4f, // roughness, metallic, transmission, minimum depth
}
@group(0) @binding(13) var<storage, read> copies: array<mat4x4f>;
@group(0) @binding(14) var<uniform> range_info: vec4u;
@group(0) @binding(16) var<storage, read_write> write_scene: array<Placed>;
@group(0) @binding(18) var<storage, read> scene: array<Placed>;
@group(0) @binding(19) var results: texture_storage_2d_array<rgba16float, write>;
@group(0) @binding(20) var colours: texture_2d_array<f32>;

@compute @workgroup_size(64)
fn bin_copies(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= range_info.y {return;}
    let m = copies[range_info.x + id.x];
    let t = InstanceTransform(m[0], m[1], m[2], m[3]);
    let a = proxy(t, 0u, camera.view,camera.lod.x,camera.settings.xy);
    let b = proxy(t, 3u, camera.view,camera.lod.x,camera.settings.xy);
    let size = camera.settings.xy;
    let lo = vec2f(0.5 + 0.5 * a.clip.x, 0.5 - 0.5 * b.clip.y) * size;
    let hi = vec2f(0.5 + 0.5 * b.clip.x, 0.5 - 0.5 * a.clip.y) * size;
    if any(hi <= vec2f(0.)) || any(lo >= size) { return; }
    let i = range_info.z + id.x;
    let z = (camera.view * vec4f(a.origin_fade.xyz, 1)).z;
    let near = z + min(0., (camera.view * vec4f(a.x,0)).z)
        + min(0., (camera.view * vec4f(a.y,0)).z) + min(0., (camera.view * vec4f(a.z,0)).z);
    write_scene[i] = Placed(vec4f(a.x,0),vec4f(a.y,0),vec4f(a.z,0),a.origin_fade,
        vec4u(a.grid.x, a.grid.y + range_info.w, a.seed, a.shift), vec4f(lo,hi),
        vec4f(camera.surface.zw, camera.stem.w, near - 0.000002));
    insert_rect(lo, hi, size, i);
}

@compute @workgroup_size(8,8)
fn trace_tiles(@builtin(global_invocation_id) id: vec3u) {
    let xy = vec2i(id.xy);
    let pixel = vec2f(xy) + 0.5;
    if bins[0] != 0u || any(pixel >= camera.settings.xy) {return;}
    let k = bucket(id.xy / TILE, vec2u(camera.settings.xy));
    let count = bins[k];
    var owners = vec4u(EMPTY);
    var offsets = vec4u(EMPTY);
    var distances = vec4f(0.);
    var depth = vec4f(textureLoad(opaque, xy, 0),textureLoad(opaque, xy, 1),
        textureLoad(opaque, xy, 2),textureLoad(opaque, xy, 3));
    var node = bins[k+1u];
    for (var j = 0u; j < count; j++) {
        let index = candidate(k, j, &node);
        let v = scene[index];
        let limit = max(max(depth.x,depth.y),max(depth.z,depth.w));
        if limit < v.material.w || any(pixel < v.rect.xy) || any(pixel > v.rect.zw) { continue; }
        if v.origin_fade.w != 0. && dither(pixel) < abs(v.origin_fade.w) {continue;}
        let item = instance(v.x.xyz,v.y.xyz,v.z.xyz,v.origin_fade.xyz,v.grid.x);
        // Studio depth increases away from the camera. The Voxlets View
        // uses reverse Z. Stop at the farthest remaining sample.
        let seed = key(pixel, v.grid.w, v.grid.z);
        let events = packet(index, item, pixel, seed, 1. - limit, v.grid.y);
        if all(events.offsets == vec4u(EMPTY)) {continue;}
        let ray = local_ray(item, pixel);
        for (var lane = 0u; lane < 4u; lane++) {
            if events.offsets[lane] == EMPTY {continue;}
            let pos = item.model * vec4f(ray.o + ray.d * events.distances[lane], 1.);
            let z = (camera.view * pos).z;
            if z < 0. || z > depth[lane] || (z == depth[lane] && owners[lane] != EMPTY && index < owners[lane]) {continue;}
            depth[lane] = z;
            owners[lane] = index;
            offsets[lane] = events.offsets[lane];
            distances[lane] = events.distances[lane];
        }
    }
    for (var lane = 0u; lane < 4u; lane++) {
        var colour = vec4f(0.);
        if owners[lane] != EMPTY {
            let v = scene[owners[lane]];
            let item = instance(v.x.xyz,v.y.xyz,v.z.xyz,v.origin_fade.xyz,v.grid.x);
            let ray = local_ray(item, pixel);
            let hit = Hit(ray.o + ray.d * distances[lane], offsets[lane], ray.d);
            let pos = (item.model * vec4f(hit.pos,1.)).xyz;
            let n = sample_normal(hit, item, key(pixel, v.grid.w, v.grid.z), 0u, lane);
            let rgb = unpack4x8unorm(word(hit.offset)).rgb;
            let albedo = select(rgb, vec3f(0.64, 0.57, 0.48), camera.settings.z == 1.);
            colour = vec4f(material_light(pos,n,albedo,v.material.x,v.material.z,v.material.y),1.);
        }
        textureStore(results, xy, i32(lane), colour);
    }
}

@vertex fn samples_vertex(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    if bins[0] != 0u { return vec4f(2,2,2,1); }
    return vec4f(vec2f(f32(i & 1u), f32(i >> 1u)) * 4. - 1., 0., 1.);
}
@fragment fn show_samples(@builtin(position) p: vec4f, @builtin(sample_index) sample: u32) -> @location(0) vec4f {
    let result = textureLoad(colours, vec2i(p.xy), i32(sample), 0);
    if result.a == 0. { discard; }
    return result;
}
