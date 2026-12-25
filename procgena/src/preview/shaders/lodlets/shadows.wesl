// Adds the stored shadows of placed objects to the shadow map.

@group(0) @binding(0) var stored: texture_depth_2d;

@vertex
fn whole_view(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    return vec4f(array<vec2f, 3>(vec2f(-1, -1), vec2f(3, -1), vec2f(-1, 3))[i], 0, 1);
}

@fragment
fn add(@builtin(position) pixel: vec4f) -> @builtin(frag_depth) f32 {
    return textureLoad(stored, vec2i(pixel.xy), 0);
}
