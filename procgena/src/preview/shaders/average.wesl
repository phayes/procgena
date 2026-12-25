// Smooths a scene by averaging frames that each look through slightly
// different points of every pixel. Nothing in a scene moves, so its depth and
// the last camera tell where a point was in the frame before.

struct Views {
    // From the stage to clip space, now and in the last frame. Neither
    // includes the shift within the pixel.
    now: mat4x4f,
    last: mat4x4f,
    // From this frame's clip space to the stage, including the shift.
    inverse: mat4x4f,
    // The most earlier frames to average with, then 1 to limit their colours to
    // those around the pixel. Without earlier frames, the first is 0.
    limits: vec4f,
}

@group(0) @binding(0) var<uniform> views: Views;
@group(0) @binding(1) var colours: texture_2d<f32>;
@group(0) @binding(2) var depths: texture_depth_2d;
// The average so far, and how many frames are in it.
@group(0) @binding(3) var averages: texture_2d<f32>;
@group(0) @binding(4) var smooth_sampler: sampler;

struct Averaged {
    @location(0) average: vec4f,
    @location(1) picture: vec4f,
}

@vertex
fn whole_view(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    return vec4f(array<vec2f, 3>(vec2f(-1, -1), vec2f(3, -1), vec2f(-1, 3))[i], 0, 1);
}

fn colour_at(at: vec2i) -> vec3f {
    return min(textureLoad(colours, at, 0).rgb, vec3f(1));
}

fn result(colour: vec3f, frames: f32) -> Averaged {
    return Averaged(vec4f(colour, frames), vec4f(colour, 1));
}

@fragment
fn average(@builtin(position) pixel: vec4f) -> Averaged {
    let size = vec2f(textureDimensions(colours));
    let last = vec2i(size) - 1;
    let at = vec2i(pixel.xy);
    let own = colour_at(at);

    // Look around the pixel for the range of colours and the nearest surface,
    // so that edges move with whatever is in front.
    var low = own;
    var high = own;
    var nearest = vec3f(pixel.xy, textureLoad(depths, at, 0));
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let beside = clamp(at + vec2i(x, y), vec2i(0), last);
            let colour = colour_at(beside);
            low = min(low, colour);
            high = max(high, colour);
            let depth = textureLoad(depths, beside, 0);
            if depth > nearest.z { nearest = vec3f(vec2f(beside) + 0.5, depth); }
        }
    }

    // Find where that surface was in the last frame.
    let ndc = nearest.xy / size * vec2f(2, -2) + vec2f(-1, 1);
    let place = views.inverse * vec4f(ndc, nearest.z, 1);
    let now = views.now * place;
    let before = views.last * place;
    let moved = (now.xy / now.w - before.xy / before.w) * vec2f(0.5, -0.5);
    let uv = pixel.xy / size - moved;
    if views.limits.x == 0.0 || before.w <= 0.0 || any(uv < vec2f(0)) || any(uv > vec2f(1)) {
        return result(own, 1.0);
    }

    // Every frame in the average counts the same.
    let average = textureSampleLevel(averages, smooth_sampler, uv, 0.0);
    let earlier = select(average.rgb, clamp(average.rgb, low, high), views.limits.y > 0.0);
    let frames = min(average.a, views.limits.x) + 1.0;
    return result(mix(earlier, own, 1.0 / frames), frames);
}
