// Turns painted colour and relief into the maps that a renderer reads, and makes their smaller
// levels. After ProcThreeTree 2.31.0, maps.js. See fruit/LICENSE-TreeGen.

@group(0) @binding(0) var painted: texture_2d<f32>;
// Height, roughness and occlusion.
@group(0) @binding(1) var surface: texture_2d<f32>;

@vertex
fn cover(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    return vec4f(f32(i & 1u) * 4.0 - 1.0, f32(i >> 1u) * 4.0 - 1.0, 0.0, 1.0);
}

struct Maps {
    // In linear light. The target encodes it.
    @location(0) albedo: vec4f,
    @location(1) normal: vec4f,
    // Occlusion, roughness, no metal, height.
    @location(2) orm: vec4f,
    // Normal X and Y, roughness, occlusion.
    @location(3) detail: vec4f,
}

fn height(at: vec2i) -> f32 {
    return textureLoad(surface, at & (vec2i(textureDimensions(surface)) - 1), 0).x;
}

@fragment
fn finish(@builtin(position) texel: vec4f) -> Maps {
    let at = vec2i(texel.xy);
    let own = textureLoad(surface, at, 0);

    // The slope of the relief. The maps repeat, so their edges read the other side.
    let scale = f32(textureDimensions(surface).x) * 0.009;
    let x = vec2i(1, 0);
    let y = vec2i(0, 1);
    let slope = vec2f(height(at - x) - height(at + x), height(at - y) - height(at + y)) * scale;
    let normal = (128.0 + 127.0 * normalize(vec3f(slope, 1.0))) / 255.0;

    let c = saturate(textureLoad(painted, at, 0).rgb);
    let linear = select(pow((c + 0.055) / 1.055, vec3f(2.4)), c / 12.92, c <= vec3f(0.04045));
    return Maps(vec4f(linear, 1.0), vec4f(normal, 1.0), vec4f(own.z, own.y, 0.0, saturate(own.x + 0.5)),
        vec4f(normal.xy, own.y, own.z));
}

// The mean of the four texels below each one.
@fragment
fn halve(@builtin(position) texel: vec4f) -> @location(0) vec4f {
    let at = vec2i(texel.xy) * 2;
    return (textureLoad(painted, at, 0) + textureLoad(painted, at + vec2i(1, 0), 0)
        + textureLoad(painted, at + vec2i(0, 1), 0) + textureLoad(painted, at + vec2i(1, 1), 0)) / 4.0;
}
