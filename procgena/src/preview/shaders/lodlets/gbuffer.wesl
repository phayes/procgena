// What every pixel of a placed object stores, before `lit.wesl` lights it.
import lodlets::surface::Surface;

struct Stored {
    // Linear colour, then how metallic the surface is.
    @location(0) albedo: vec4f,
    // The world space normal as `fold` packs it, then the roughness, then how
    // much light passes through from behind, where 0 is none and 3 is the maximum.
    @location(1) finish: vec4f,
}

fn store(own: Surface) -> Stored {
    return Stored(
        vec4f(own.color, own.metallic), vec4f(fold(own.normal), own.roughness, 3.0 * own.diffuse_transmission),
    );
}

fn signs(v: vec2f) -> vec2f { return select(vec2f(-1), vec2f(1), v >= vec2f(0)); }

// Packs a unit vector into two numbers from -1 to 1. `unfold` reverses it.
fn fold(n: vec3f) -> vec2f {
    let p = n.xy / (abs(n.x) + abs(n.y) + abs(n.z));
    return select((1.0 - abs(p.yx)) * signs(p), p, n.z >= 0.0);
}

fn unfold(p: vec2f) -> vec3f {
    let z = 1.0 - abs(p.x) - abs(p.y);
    let xy = select((1.0 - abs(p.yx)) * signs(p), p, z >= 0.0);
    return normalize(vec3f(xy, z));
}
