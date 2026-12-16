// Identical cap coordinates for growth (wart rejection and collision
// proxies) and for sampling emitted surface vertices.
import package::surface::{UP, radial};
import package::noise::{derive, fbm};

fn cap_local(p: vec2f, theta: f32, shape: vec4f, lobes: vec4f, asym: vec4f) -> vec3f {
    var r = p.x;
    if lobes.x > 0.0 && lobes.y > 0.0 {
        r *= 1.0 + lobes.y * p.x * p.x * sin(lobes.x * theta + lobes.z);
    }
    var local = radial(theta) * r + UP * p.y;
    if shape.z > 0.0 {
        let n = fbm(local * shape.w * 2.0, derive(bitcast<u32>(lobes.w), 0u), 3u) * shape.z;
        local = vec3f(local.x * (1.0 + n), local.y + n, local.z * (1.0 + n));
    }
    local.x *= 1.0 + select(asym.y, asym.x, local.x > 0.0);
    local.z *= 1.0 + select(asym.w, asym.z, local.z > 0.0);
    return local * shape.y;
}
