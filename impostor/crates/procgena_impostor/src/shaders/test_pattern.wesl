// Tests only: draws a known pattern into a multisampled first level of
// 4 × 4 views of 16 texels. Each instance is one layer, drawn over the
// layer before, into the samples its mask picks. `tests/resolve.rs`
// mirrors every value.

struct Corner {
    @builtin(position) position: vec4f,
    @location(0) @interpolate(flat) layer: u32,
}

struct Out {
    @location(0) colour: vec4f,
    @location(1) detail: vec4f,
    @builtin(sample_mask) mask: u32,
}

@vertex fn screen(@builtin(vertex_index) i: u32, @builtin(instance_index) layer: u32) -> Corner {
    let corner = vec4f(f32(i & 1u) * 4. - 1., f32(i >> 1u) * 4. - 1., 0., 1.);
    return Corner(corner, layer);
}

// The PCG hash.
fn hash(value: u32) -> u32 {
    let state = value * 747796405u + 2891336453u;
    let word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;
    return (word >> 22u) ^ word;
}

// A byte for texel `p`, layer `layer` and purpose `salt`.
fn byte(p: vec2u, layer: u32, salt: u32) -> u32 {
    return hash(p.x + 256u * p.y + 65536u * (layer * 8u + salt)) & 255u;
}

// That byte's share of 255.
fn unit(p: vec2u, layer: u32, salt: u32) -> f32 {
    return f32(byte(p, layer, salt)) / 255.;
}

// `pattern`, with a material target too: its first channel is the depth,
// and the others are bytes of their own.
struct OutWithMaterial {
    @location(0) colour: vec4f,
    @location(1) detail: vec4f,
    @location(2) material: vec4f,
    @builtin(sample_mask) mask: u32,
}

@fragment fn pattern_with_material(corner: Corner) -> OutWithMaterial {
    let out = pattern_values(corner);
    let p = vec2u(corner.position.xy);
    let layer = corner.layer;
    let material = vec4f(out.detail.a, unit(p, layer, 8u), unit(p, layer, 9u), unit(p, layer, 10u));
    return OutWithMaterial(out.colour, out.detail, material, out.mask);
}

@fragment fn pattern(corner: Corner) -> Out {
    return pattern_values(corner);
}

// What `pattern` draws.
fn pattern_values(corner: Corner) -> Out {
    let p = vec2u(corner.position.xy);
    let layer = corner.layer;

    // The first view stays empty, and so does a third of each other view.
    var mask = byte(p, layer, 0u) & 15u;
    if all(p < vec2u(16u)) || byte(p, 0u, 1u) % 3u == 0u {mask = 0u;}

    let colour = vec3f(unit(p, layer, 2u), unit(p, layer, 3u), unit(p, layer, 4u));
    let normal = normalize(vec3f(unit(p, layer, 5u) - .5, unit(p, layer, 6u) - .5, 1.));
    return Out(vec4f(colour, 1.), vec4f(normal * .5 + .5, unit(p, layer, 7u)), mask);
}
