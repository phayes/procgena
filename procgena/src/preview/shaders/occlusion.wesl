// Finds how much of the sky each pixel sees past what is drawn around it.
import package::camera::{camera, toward_eye};

@if(multisampled) @group(1) @binding(0) var depths: texture_depth_multisampled_2d;
@if(!multisampled) @group(1) @binding(0) var depths: texture_depth_2d;

// How far to look, as a share of the picture's shorter side.
const REACH = 0.11;
const SLICES = 3;
const STEPS = 6;

@vertex
fn whole_view(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    return vec4f(array<vec2f, 3>(vec2f(-1, -1), vec2f(3, -1), vec2f(-1, 3))[i], 0, 1);
}

// Returns the point in the stage's frame at `pixel` and this depth.
fn unprojected(pixel: vec2f, depth: f32) -> vec3f {
    let ndc = pixel / camera.settings.xy * vec2f(2, -2) + vec2f(-1, 1);
    let place = camera.inverse_view * vec4f(ndc, depth, 1);
    return place.xyz / place.w;
}

// A number from 0 to 1 that differs between the pixels of every 4 by 4 block,
// and between the frames that get averaged.
fn scatter(at: vec2i) -> f32 {
    let order = array<u32, 16>(0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5);
    let own = order[u32((at.x & 3) + 4 * (at.y & 3))];
    return fract((f32(own) + 0.5) / 16.0 + camera.lens.y);
}

@fragment
fn occlusion(@builtin(position) pixel: vec4f) -> @location(0) vec4f {
    // A one-sample view can fill green and blue with grid occlusion next.
    return vec4f(screen_share(pixel), 0.0, 0.0, 0.0);
}

fn screen_share(pixel: vec4f) -> f32 {
    let at = vec2i(pixel.xy);
    let depth = textureLoad(depths, at, 0);
    if depth == 0.0 { return 1.0; }
    let place = unprojected(pixel.xy, depth);
    let eye = toward_eye(place);

    // Look as far in space as on the screen.
    let pixels = REACH * min(camera.settings.x, camera.settings.y);
    let reach = pixels * length(unprojected(pixel.xy + vec2f(1, 0), depth) - place);
    let last = vec2i(camera.settings.xy) - 1;
    let turn = scatter(at);
    let start = fract(turn * 7.0 + 0.37);

    // In each slice through the pixel, find the angle between the things that
    // stand out furthest on both sides. A flat surface leaves half a turn.
    var open = 0.0;
    for (var slice = 0; slice < SLICES; slice++) {
        let angle = (f32(slice) + turn) * 3.14159265 / f32(SLICES);
        let along = vec2f(cos(angle), sin(angle));
        var seen = 0.0;
        for (var side = -1; side <= 1; side += 2) {
            var highest = -1.0;
            for (var i = 0; i < STEPS; i++) {
                let share = (f32(i) + start) / f32(STEPS);
                let ahead = f32(side) * (1.0 + pixels * share * share) * along;
                let there = at + vec2i(round(ahead));
                if any(there < vec2i(0)) || any(there > last) { break; }
                let other = textureLoad(depths, there, 0);
                if other == 0.0 { continue; }
                let beside = unprojected(vec2f(there) + 0.5, other) - place;
                let distance = max(length(beside), 1e-9);
                let near = saturate(1.0 - pow(distance / reach, 2.0));
                highest = max(highest, mix(-1.0, dot(beside, eye) / distance, near));
            }
            seen += acos(clamp(highest, -1.0, 1.0));
        }
        open += saturate(seen / 3.14159265);
    }
    return open / f32(SLICES);
}
