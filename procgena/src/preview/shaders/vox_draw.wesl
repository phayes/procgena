import package::render::{
    view, trace, Hit, Ray, RayBounds, local_ray, word, EMPTY, key, pixel_shift, packet, packet_ray, sample_normal, local_normal_vector,
};
import package::tiles::{
    CAP, TILE, write_bins, bins, list_header, count_rect, reserve_list, fill_rect, order_range,
};
import package::vox_trace::{instance, grid_instance};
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

// Half-widths in the unit bake cube, rounded outward to whole
// cells of the selected mip. Reuse them for raster, depth and ray bounds.
fn grid_radius(n: f32, width: f32) -> vec3f {
    let lo = -vec3f(decode(0u), decode(1u), decode(2u));
    let hi = vec3f(decode(3u), decode(4u), decode(5u));
    return min(vec3f(0.5), ceil(0.5 * (hi - lo) * n / width + 0.001) / n);
}

// A copy whose transform ends in 0 isn't drawn: its box lies off the screen.
fn proxy(t: InstanceTransform, i: u32, projection: mat4x4f, ppm: f32, screen: vec2f) -> Proxy {
    if t.w.w == 0. { var skip: Proxy; skip.clip = vec4f(2,2,2,1); return skip; }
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
    let extent = 2. * grid_radius(f32(level.x), grid.w);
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
// The prepared ray basis replaces the original model columns. Use
// the same basis to transform normals for the winning samples.
struct Placed {
    radius_fade: vec4f,
    grid: vec4u, // side, field base, placement seed, pixel hash origin
    rect: vec4f, // half-open range of integer pixels
    // u and v map NDC offsets to local offsets. Their w components
    // store the projected centre. base.w is the starting camera depth,
    // dir.w is the local distance per unit of Studio depth.
    u: vec4f, v: vec4f, base: vec4f, dir: vec4f,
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
    if m[3].w == 0. {
        // The fill pass also sees copies that aren't drawn.
        write_scene[range_info.z + id.x].rect = vec4f(0.);
        return;
    }
    let t = InstanceTransform(m[0], m[1], m[2], m[3]);
    let a = proxy(t, 0u, camera.view,camera.lod.x,camera.settings.xy);
    let b = proxy(t, 3u, camera.view,camera.lod.x,camera.settings.xy);
    let size = camera.settings.xy;
    // The four optical samples share one pixel-centre ray. Store the
    // half-open integer range of pixels whose centres lie in the closed
    // projected rectangle. This also drops empty subpixel rectangles.
    let low = vec2f(0.5 + 0.5 * a.clip.x, 0.5 - 0.5 * b.clip.y) * size;
    let high = vec2f(0.5 + 0.5 * b.clip.x, 0.5 - 0.5 * a.clip.y) * size;
    let lo = max(ceil(low - 0.5), vec2f(0.));
    let hi = min(floor(high - 0.5) + 1., size);
    if any(hi <= lo) {
        // The fill pass also sees placements outside this frame.
        write_scene[range_info.z + id.x].rect = vec4f(0.);
        return;
    }
    let i = range_info.z + id.x;
    let radius = grid_radius(f32(a.grid.x), cube().w);
    let centre = a.origin_fade.xyz + 0.5 * (a.x + a.y + a.z);
    let projected = camera.view * vec4f(centre, 1);
    let axis_depths = vec3f((camera.view * vec4f(a.x, 0)).z,
        (camera.view * vec4f(a.y, 0)).z, (camera.view * vec4f(a.z, 0)).z);
    // Round the depth bound towards the eye before pruning a candidate.
    let near = projected.z - dot(radius, abs(axis_depths)) - 0.000002;
    // In an orthographic view, all rays through one placement have
    // the same direction. Compose the transforms once during binning.
    let item = instance(a.x, a.y, a.z, a.origin_fade.xyz, a.grid.x);
    let affine = item.inv * camera.inverse_view;
    let axis = affine[2].xyz / camera.inverse_view[3].w;
    let dir = vec4f(normalize(axis), length(axis));
    // Start one local unit in front of the centre (the cube fits in
    // a sphere of radius sqrt(3)/2). Keep the camera near plane when
    // inside it. Small local coordinates avoid cancellation in the DDA.
    let shift = min(1., projected.z * dir.w);
    let base = vec4f(0.5 - dir.xyz * shift, max(0., projected.z - 1. / dir.w));
    write_scene[i] = Placed(vec4f(radius, a.origin_fade.w),
        vec4u(a.grid.x, a.grid.y + range_info.w, a.seed, a.shift), vec4f(lo, hi),
        vec4f(affine[0].xyz / camera.inverse_view[3].w, projected.x),
        vec4f(affine[1].xyz / camera.inverse_view[3].w, projected.y), base, dir,
        vec4f(camera.surface.zw, camera.stem.w, near));
    count_rect(lo, hi, size);
}

// The lists share one ID pool. Allocate contiguous space only for
// occupied tiles, then scatter from the already projected placements.
@compute @workgroup_size(8,8)
fn reserve_lists(@builtin(global_invocation_id) id: vec3u) {
    reserve_list(id.xy, vec2u(camera.settings.xy));
}

@compute @workgroup_size(64)
fn fill_lists(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= arrayLength(&scene) || atomicLoad(&write_bins[0]) != 0u {return;}
    let rect = scene[id.x].rect;
    if all(rect.zw > rect.xy) {
        fill_rect(rect.xy, rect.zw, camera.settings.xy, id.x);
    }
}

// Order the first CAP candidates to tighten the four depth limits early.
@compute @workgroup_size(CAP)
fn order_tiles(@builtin(workgroup_id) tile: vec3u, @builtin(local_invocation_index) lane: u32) {
    let k = list_header(tile.xy, vec2u(camera.settings.xy));
    let base = atomicLoad(&write_bins[k+1u]);
    let count = select(0u, atomicLoad(&write_bins[k]), atomicLoad(&write_bins[0]) == 0u);
    var index = 0u;
    var nearest = 0.;
    if lane < count {
        index = atomicLoad(&write_bins[base + lane]);
        nearest = scene[index].material.w;
    }
    order_range(base, lane, count, index, nearest);
}

// Sort independent blocks front to back. A lane can stop at a depth
// bound within a block and must resume at the start of the next block.
var<workgroup> list_range: vec2u;
@compute @workgroup_size(CAP)
fn order_blocks(@builtin(workgroup_id) tile: vec3u, @builtin(local_invocation_index) lane: u32) {
    let k = list_header(tile.xy, vec2u(camera.settings.xy));
    if lane == 0u {
        let count = atomicLoad(&write_bins[k]);
        let base = atomicLoad(&write_bins[k+1u]);
        list_range = vec2u(base, select(0u, count, atomicLoad(&write_bins[0]) == 0u));
    }
    let list = workgroupUniformLoad(&list_range);
    for (var start = 0u; start < list.y; start += CAP) {
        var index = 0u;
        var nearest = 0.;
        if start + lane < list.y {
            index = atomicLoad(&write_bins[list.x + start + lane]);
            nearest = scene[index].material.w;
        }
        order_range(list.x + start, lane, list.y - start, index, nearest);
        workgroupBarrier();
    }
}

fn prepared_ray(v: Placed, ndc: vec2f) -> Ray {
    let uv = ndc - vec2f(v.u.w, v.v.w);
    return Ray(v.base.xyz + v.u.xyz * uv.x + v.v.xyz * uv.y, v.dir.xyz);
}

// Negative alpha in layer zero tells the resolve to ignore all four
// layers. This avoids reading stale colours after a pan. A miss in
// lane zero alone still uses ordinary zero alpha.
const NO_SAMPLES = vec4f(0., 0., 0., -1.);

@compute @workgroup_size(8,8)
fn trace_tiles(@builtin(global_invocation_id) id: vec3u) {
    trace_candidates(id, false);
}

@compute @workgroup_size(8,8)
fn trace_blocks(@builtin(global_invocation_id) id: vec3u) {
    trace_candidates(id, true);
}

fn trace_candidates(id: vec3u, ordered_blocks: bool) {
    let xy = vec2i(id.xy);
    let pixel = vec2f(xy) + 0.5;
    if bins[0] != 0u || any(pixel >= camera.settings.xy) {return;}
    let k = list_header(id.xy / TILE, vec2u(camera.settings.xy));
    let count = bins[k];
    if count == 0u {
        textureStore(results, xy, 0, NO_SAMPLES);
        return;
    }
    let ndc = (pixel / view.viewport.zw - 0.5) * vec2f(2., -2.);
    var owners = vec4u(EMPTY);
    var offsets = vec4u(EMPTY);
    var depth = vec4f(textureLoad(opaque, xy, 0),textureLoad(opaque, xy, 1),
        textureLoad(opaque, xy, 2),textureLoad(opaque, xy, 3));
    let base = bins[k+1u];
    for (var j = 0u; j < count; j++) {
        let index = bins[base + j];
        let v = scene[index];
        let limit = max(max(depth.x,depth.y),max(depth.z,depth.w));
        if limit < v.material.w {
            // Equality can still win a depth tie. In the fully ordered
            // path only this block's suffix is known to be farther away.
            if ordered_blocks { j |= CAP - 1u; }
            continue;
        }
        if any(pixel < v.rect.xy) || any(pixel > v.rect.zw) {continue;}
        if v.radius_fade.w != 0. && dither(pixel) < abs(v.radius_fade.w) {continue;}
        let ray = prepared_ray(v, ndc);
        let item = grid_instance(v.grid.x);
        let seed = key(pixel, v.grid.w, v.grid.z);
        let radius = v.radius_fade.xyz;
        // Clip conservatively at the farthest remaining sample, then
        // compare each lane at exact depth. Resolve ties by original ID.
        let bounds = RayBounds(0.5 - radius, 0.5 + radius, (limit - v.base.w) * v.dir.w);
        let events = packet_ray(index, item, ray, bounds, seed, v.grid.y);
        if all(events.offsets == vec4u(EMPTY)) {continue;}
        let z = v.base.w + events.distances / v.dir.w;
        let ties = (owners == vec4u(EMPTY)) | (vec4u(index) >= owners);
        let wins = (events.offsets != vec4u(EMPTY)) & (z >= vec4f(0.)) &
            ((z < depth) | ((z == depth) & ties));
        depth = select(depth, z, wins);
        owners = select(owners, vec4u(index), wins);
        offsets = select(offsets, events.offsets, wins);
    }
    if all(owners == vec4u(EMPTY)) {
        textureStore(results, xy, 0, NO_SAMPLES);
        return;
    }
    for (var lane = 0u; lane < 4u; lane++) {
        var colour = vec4f(0.);
        if owners[lane] != EMPTY {
            let v = scene[owners[lane]];
            // Reconstruct position directly from the winning depth.
            // For normals only the linear part of world-to-local is
            // needed. Studio camera depth grows along the local ray.
            let p = camera.inverse_view * vec4f(ndc, depth[lane], 1.);
            let pos = p.xyz / p.w;
            let seed = key(pixel, v.grid.w, v.grid.z);
            let local = local_normal_vector(offsets[lane], v.dir.xyz, seed, 0u, lane);
            let basis = mat3x3f(v.u.xyz, v.v.xyz, v.dir.xyz * v.dir.w);
            let n = normalize((vec4f(local * basis, 0.) * camera.view).xyz);
            let rgb = unpack4x8unorm(word(offsets[lane])).rgb;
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
    let first = textureLoad(colours, vec2i(p.xy), 0, 0);
    if first.a < 0. { discard; }
    let result = textureLoad(colours, vec2i(p.xy), i32(sample), 0);
    if result.a == 0. { discard; }
    return result;
}
