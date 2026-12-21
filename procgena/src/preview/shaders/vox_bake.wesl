// Rasterize each axis once. Discard leaf cutouts with the mesh material
// before recording the nearest surface per ray in each depth interval.
import package::maps::flip;
import package::material::{Varyings, finish, pigment};
import package::vox_grid::cube;
import package::vox_rays::{ray, backwards, rays};
import constants::SIDE;

@vertex
fn sample_mesh(
    @location(0) p: vec3f, @location(1) part: u32,
    @location(2) n: vec3f, @location(3) colour: vec3f,
    @location(4) mat: u32, @location(5) uv: vec2f,
    @location(7) axis: f32,
) -> Varyings {
    let grid = cube();
    let q = (p - grid.xyz) / grid.w;
    let uvw = select(select(q, q.yzx, axis == 0.), q.zxy, axis == 1.);
    let clip = vec4f(uvw.xy * vec2f(2, -2) + vec2f(-1, 1), uvw.z, 1);
    return Varyings(clip, p, n, colour, vec3f(0), part, mat, flip(uv), p, axis);
}

@fragment
fn observe(v: Varyings, @builtin(front_facing) front: bool) -> @location(0) vec4f {
    let surface = finish(v, normalize(select(-v.normal, v.normal, front)));
    let rgb = pigment(v, surface.n) * surface.ao;
    let xy = vec2u(v.clip.xy);
    let depth = v.clip.z * f32(SIDE);
    let z = u32(depth);
    if z >= SIDE { discard; }
    // One indivisible winner, including its colour and normal. SGGX uses
    // unsigned outer products so a hemisphere suffices for the octahedron.
    let n = surface.n * select(-1., 1., surface.n.z >= 0.);
    let oct = n.xy / dot(abs(n), vec3f(1));
    let ab = vec2u(round(saturate(0.5 + 0.5 * oct) * 63.));
    let c = vec3u(round(sqrt(saturate(rgb)) * 31.));
    let priority = 1u + u32(round(select(1. - fract(depth), fract(depth), backwards(xy)) * 30.));
    let packed = (priority << 27u) | (ab.x << 21u) | (ab.y << 15u)
        | (c.x << 10u) | (c.y << 5u) | c.z;
    atomicMax(&rays[ray(u32(v.fade), xy, z)], packed);
    return vec4f(0);
}
