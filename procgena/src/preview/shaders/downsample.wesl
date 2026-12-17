// Combine four children in linear light. All view and tile boundaries
// remain aligned to pairs of texels throughout the hierarchy.
@group(0) @binding(0) var colour: texture_2d<f32>;
@group(0) @binding(1) var detail: texture_2d<f32>;

@vertex
fn cover(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    let p = array(vec2f(-1,-1),vec2f(3,-1),vec2f(-1,3));
    return vec4f(p[i], 0, 1);
}

struct Pair {
    @location(0) albedo: vec4f,
    @location(1) surface: vec4f,
}

fn average(image: texture_2d<f32>, p: vec2i) -> vec4f {
    return (textureLoad(image, p, 0) + textureLoad(image, p + vec2i(0,1), 0)
        + textureLoad(image, p + vec2i(1,0), 0) + textureLoad(image, p + vec2i(1,1), 0)) * 0.25;
}

@fragment
fn reduce(@builtin(position) p: vec4f) -> Pair {
    let start = vec2i(p.xy) * 2;
    return Pair(average(colour, start), average(detail, start));
}
