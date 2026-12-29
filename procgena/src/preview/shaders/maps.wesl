// The specimen's texture maps. Impostors bind their atlas as `leaf` and
// `secondary`, and a Biome's ground binds its paint as `surface`.

import package::camera::camera;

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
@group(0) @binding(10) var secondary_detail: texture_2d<f32>;

fn flip(uv: vec2f) -> vec2f {
    // Generated maps start at the petiole in row zero. Downloaded
    // textures use the opposite image origin.
    return select(vec2f(uv.x, 1.0 - uv.y), uv, camera.surface.x < 0.0);
}
