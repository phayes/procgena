import package::surface::{Point, rotate, unit, words};

fn card(k: u32, corner: u32, second: bool) -> Point {
    let r = words[k];
    let q = words[k + 1u];
    let c = words[k + 2u];
    let h = r.w * c.w * 0.5;
    let uv = array<vec2f, 4>(vec2f(0, 1), vec2f(0, 0), vec2f(1, 0), vec2f(1, 1))[corner];
    let x = (uv.x * 2.0 - 1.0) * h;
    let local = vec3f(x, r.w - h + select(-h, h, uv.y > 0.5), 0);
    let turn = vec4f(q.x - q.z, q.y + q.w, q.z + q.x, q.w - q.y) * 0.707106781;
    let corner_position = r.xyz + rotate(select(q, turn, second), local);
    let face = rotate(q, vec3f(0, 0, 1));
    let normal = face * 0.1 + corner_position - r.xyz;
    let rounded = words[k + 3u].x > 0.0 && dot(normal, normal) > 1e-14;
    return Point(corner_position, select(face, unit(normal), rounded), c.xyz, uv, 2u);
}
