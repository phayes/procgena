// LODlets supplies the density grid in group 0 and light_path in LIGHT_GRID.
// Reconstruct the receiver in metres, including jitter, for the whole stage.
struct View {
    from_clip: mat4x4f,
    sun: vec4f,
    // Sky occlusion, voxel shadows, sample within the 32-frame average.
    effects: vec4f,
}
@group(1) @binding(0) var<uniform> view: View;
@group(1) @binding(1) var depths: texture_depth_2d;

@vertex
fn whole_view(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    return vec4f(array<vec2f, 3>(vec2f(-1, -1), vec2f(3, -1), vec2f(-1, 3))[i], 0, 1);
}

// Each pixel visits a Fibonacci hemisphere in one complete average. Start
// neighbours in different directions so even moving frames sample the sky.
fn sky_ray(at: vec2f) -> vec3f {
    let offset = floor(32.0 * fract(dot(at, vec2f(0.75487767, 0.56984029))));
    let i = (view.effects.z * 13.0 + offset) % 32.0;
    let y = (i + 0.5) / 32.0;
    let angle = i * 2.39996323;
    let r = sqrt(1.0 - y * y);
    return vec3f(r * cos(angle), y, r * sin(angle));
}

@fragment
fn visibility(@builtin(position) pixel: vec4f) -> @location(0) vec4f {
    let depth = textureLoad(depths, vec2i(pixel.xy), 0);
    if depth == 0.0 { discard; }
    let ndc = pixel.xy / vec2f(textureDimensions(depths)) * vec2f(2, -2) + vec2f(-1, 1);
    let place = view.from_clip * vec4f(ndc, depth, 1);
    let p = place.xyz / place.w;
    let level = light_level(p, 0.0);
    if level == 4u { discard; }
    // Leave contact detail to the shadow map and screen-space occlusion.
    let bias = 1.25 * light_boxes.origin[level].w;
    var sky = 1.0;
    var sun = 1.0;
    if view.effects.x > 0.0 {
        let ray = sky_ray(pixel.xy);
        let path = light_path(p + bias * ray, ray, 56.0, 0.35);
        sky = mix(1.0, path.transmission, 0.68);
    }
    if view.effects.y > 0.0 {
        let ray = view.sun.xyz;
        let path = light_path(p + bias * ray, ray, 144.0, 0.01);
        sun = path.transmission;
    }
    // Green and blue hold occlusion. Zero also means the pass was skipped.
    return vec4f(0.0, 1.0 - sky, 1.0 - sun, 0.0);
}
