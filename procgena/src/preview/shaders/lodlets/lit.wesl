// Lights the placed objects that the other shaders in this folder stored, in
// the same way as everything else on the stage.
import package::camera::camera;
import package::light::{Substance, surface_light};
import package::lodlets::gbuffer::unfold;

@group(1) @binding(0) var albedos: texture_2d<f32>;
@group(1) @binding(1) var finishes: texture_2d<f32>;
@group(1) @binding(2) var depths: texture_depth_2d;

@vertex
fn whole_view(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    return vec4f(array<vec2f, 3>(vec2f(-1, -1), vec2f(3, -1), vec2f(-1, 3))[i], 0, 1);
}

@fragment
fn light(@builtin(position) pixel: vec4f) -> @location(0) vec4f {
    let at = vec2i(pixel.xy);
    let depth = textureLoad(depths, at, 0);
    if depth == 0.0 { discard; }

    // Find the point that the pixel shows.
    let ndc = pixel.xy / camera.settings.xy * vec2f(2, -2) + vec2f(-1, 1);
    let place = camera.inverse_view * vec4f(ndc, depth, 1);

    let albedo = textureLoad(albedos, at, 0);
    let finish = textureLoad(finishes, at, 0);
    let clay = camera.settings.z == 1.0;
    let colour = select(albedo.rgb, vec3f(0.64, 0.57, 0.48), clay);
    let own = Substance(colour, finish.z, albedo.w, finish.w);
    return vec4f(surface_light(place.xyz / place.w, unfold(finish.xy), own), 1);
}
