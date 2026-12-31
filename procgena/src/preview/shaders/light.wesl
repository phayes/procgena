// Lights everything on the stage: like outdoors in the Beautiful view, and with
// even white light in the others.

import package::camera::{camera, toward_eye};
import package::shading::{Lit, Substance, neutral, outdoors};
import package::shadow::visibility;

// The strength of the sun that `outdoors` and `neutral` count as 1.
const USUAL_SUN = 1.18;

// Whether to light things like outdoors.
fn is_beautiful() -> bool { return camera.settings.z == 0.0; }

// Returns the light that a surface at `p` in the stage's frame, facing the unit
// vector `n`, sends to the camera. Includes shadows.
fn surface_light(p: vec3f, n: vec3f, own: Substance) -> Lit {
    let scale = select(1.0, camera.entry.y, camera.entry.y > 0.0);
    let sunlight = visibility(p + n * (0.001 * scale), 0.0016);
    return lit(own, n, toward_eye(p), sunlight);
}

// The same for a surface seen from the direction `eye`, where `sunlight` is the
// sun's share, from 0 in full shadow to 1 in full sun.
fn lit(own: Substance, n: vec3f, eye: vec3f, sunlight: f32) -> Lit {
    let strength = sunlight * camera.sun.w / USUAL_SUN;
    if is_beautiful() {
        var light = outdoors(own, n, eye, camera.sun.xyz, strength);
        light.direct.a = sunlight;
        return light;
    }
    return neutral(own, n, eye, camera.sun.xyz, strength);
}
