// Draws a Biome's ground: the terrain tiles and joins, projected through
// the same camera and light as the specimens on the region.

import package::camera::{camera, recentred};
import package::canopy::canopy_colour;
import package::light::illumination;
import package::maps::{repeat_sampler, surface};
import package::shadow::visibility;
import package::terrain::borders::draw_borders;
import package::terrain::geometry::{Vertex, field_vertex_at, indices, join_sample, vertices};

struct GroundTile {
    tile: vec4f,     // origin XZ, tile size, field width
    seam: vec4f,     // side, start, scale, GroundMode
    anchor: vec4f,   // region origin XYZ and pick label
    paint: vec4f,    // survey centre in local XZ and span, half the region's span
    outline: vec4f,  // outline index centre and radius, whether to draw borders
}
@group(1) @binding(0) var<uniform> ground: GroundTile;

// Paint for the whole region, for ground outside the survey.
@group(0) @binding(10) var beyond: texture_2d<f32>;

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
        clip = recentred(clip);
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

// Clip all passes to the square that cover is placed on, which the tiles
// reach beyond.
fn clip_region(local: vec2f) {
    if max(abs(local.x), abs(local.y)) > ground.paint.w { discard; }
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

// Reads a paint texture, whose outer samples lie on the edges of its square.
fn painted(paint: texture_2d<f32>, uv: vec2f) -> vec3f {
    let dim = vec2f(textureDimensions(paint));
    let texel = (uv * (dim - 1.) + 0.5) / dim;
    return textureSampleLevel(paint, repeat_sampler, texel, 0.).rgb;
}

@fragment
fn ground_colour(v: Land) -> @location(0) vec4f {
    let px = v.bary / max(fwidth(v.bary), vec3f(0.00001));
    let dx = dpdx(v.local.xz);
    let dy = dpdy(v.local.xz);
    clip_region(v.local.xz);
    let uv = (v.local.xz - ground.paint.xy) / ground.paint.z + 0.5;
    var albedo: vec3f;
    if all(uv == saturate(uv)) {
        albedo = painted(surface, uv);
    } else {
        albedo = painted(beyond, saturate(0.5 * v.local.xz / ground.paint.w + 0.5));
    }
    let mode = camera.settings.z;
    if mode == 1. { albedo = vec3f(0.64, 0.57, 0.48); }
    if mode == 2. { albedo = vec3f(0.15, 0.44, 0.6); }
    let n = normalize(v.normal);
    let visible_light = visibility(v.local / camera.entry.w + n * (0.001 * camera.entry.y), 0.0016);
    var colour = albedo * illumination(n, visible_light);
    if mode == 3. {
        colour = mix(vec3f(0.019), colour, smoothstep(0.25, 1.13, min(px.x, min(px.y, px.z))));
    }
    colour = canopy_colour(v.local, colour);
    if ground.outline.w > 0. {
        let p = v.local.xz + ground.anchor.xz - ground.outline.xy;
        colour = draw_borders(colour, p, ground.outline.z, dx, dy);
    }
    return vec4f(colour, 1.);
}
