// Tile geometry and joins are shared with terrain.wgsl. Project them
// through the same camera and light as the instances on this region.
struct GroundTile {
    tile: vec4f,     // origin XZ, tile size, field width
    seam: vec4f,     // side, start, scale, GroundMode
    anchor: vec4f,   // region origin XYZ and pick label
    paint: vec4f,    // survey centre in local XZ and span
    outline: vec4f,  // outline index centre and radius
}
@group(1) @binding(0) var<uniform> ground: GroundTile;
@group(1) @binding(1) var<storage, read> vertices: array<Vertex>;
@group(1) @binding(2) var<storage, read> indices: array<u32>;
@group(1) @binding(7) var<storage, read> outlines: Outlines;
@group(1) @binding(10) var<storage, read> samples: array<vec2f>;
@group(1) @binding(13) var<storage, read> fine_edge: array<f32>;
@group(1) @binding(14) var<storage, read> coarse_edge: array<f32>;

struct Land {
    @builtin(position) clip: vec4f,
    @location(0) local: vec3f,
    @location(1) normal: vec3f,
    @location(2) bary: vec3f,
}

fn ground_point(v: Vertex, corner_index: u32) -> Land {
    let local = v.position + vec3f(ground.tile.x,0.,ground.tile.y) - ground.anchor.xyz;
    let p = vec4f(local / camera.entry.w, 1.);
    var clip = camera.view * p;
    if ground.seam.w == 1. {
        clip = camera.light * p;
    } else if ground.seam.w == 2. {
        clip = vec4f((clip.xy - camera.selection.zw) * camera.settings.xy, clip.zw);
    }
    var bary = vec3f(0.);
    bary[corner_index % 3u] = 1.;
    return Land(clip, local, v.normal, bary);
}

@vertex
fn ground_mesh(@builtin(vertex_index) i: u32) -> Land {
    return ground_point(vertices[indices[i]], i);
}

@vertex
fn ground_field(@builtin(vertex_index) i: u32) -> Land {
    return ground_point(field_vertex_at(i, ground.tile.z, ground.tile.w), i);
}

@vertex
fn ground_join(@builtin(vertex_index) i: u32) -> Land {
    return ground_point(join_sample(i, ground.seam.xyz, ground.tile.z), i);
}

// Clip all passes against the region's actual polyline. Crossing parity
// is independent of mesh resolution and the current placement window.
fn clip_region(local: vec2f) {
    let p = local + ground.anchor.xz - ground.outline.xy;
    let row = u32(clamp((p.y / ground.outline.z + 1.) * 32., 0., 63.));
    let ids = outlines.ranges[64u * row];
    var inside = false;
    for (var i = ids.x; i < ids.y; i++) {
        let e = outlines.lines[i];
        if (e.y > p.y) != (e.w > p.y) {
            let t = (p.y - e.y) / (e.w - e.y);
            if p.x < mix(e.x, e.z, t) { inside = !inside; }
        }
    }
    if !inside { discard; }
}

@fragment
fn ground_mask(v: Land) {
    clip_region(v.local.xz);
}

@fragment
fn ground_pick(v: Land) -> @location(0) u32 {
    clip_region(v.local.xz);
    return u32(ground.anchor.w);
}

@fragment
fn ground_colour(v: Land) -> @location(0) vec4f {
    let px = v.bary / max(fwidth(v.bary), vec3f(0.00001));
    clip_region(v.local.xz);
    let uv = saturate((v.local.xz - ground.paint.xy) / ground.paint.z + 0.5);
    let dim = vec2f(textureDimensions(surface));
    let texel = (uv * (dim - 1.) + 0.5) / dim;
    var albedo = textureSampleLevel(surface, repeat_sampler, texel, 0.).rgb;
    let mode = camera.settings.z;
    if mode == 1. { albedo = vec3f(0.64, 0.57, 0.48); }
    if mode == 2. { albedo = vec3f(0.15, 0.44, 0.6); }
    let n = normalize(v.normal);
    let visible_light = visibility(v.local / camera.entry.w + n * (0.001 * camera.entry.y), 0.0016);
    var colour = albedo * illumination(n, visible_light);
    if mode == 3. {
        colour = mix(vec3f(0.019), colour, smoothstep(0.25, 1.13, min(px.x, min(px.y, px.z))));
    }
    if camera.lod.y > 0. { colour = canopy_colour(v.local.xz, colour); }
    return vec4f(colour, 1.);
}
