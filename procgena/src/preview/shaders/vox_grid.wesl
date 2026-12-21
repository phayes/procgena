import package::camera::decode;

// Work in a unit cube. Every level has the same origin and fits the
// specimen with half a finest cell of padding on both ends.
import constants::SIDE;
fn cube() -> vec4f {
    let lo = -vec3f(decode(0u), decode(1u), decode(2u));
    let hi = vec3f(decode(3u), decode(4u), decode(5u));
    let d = hi - lo;
    let side = max(max(d.x, d.y), max(d.z, 0.0001)) * f32(SIDE) / f32(SIDE - 1u);
    return vec4f(0.5 * (lo + hi - side), side);
}
