import package::surface::{TAU, UP, Patch, Point, rotate, radial, unit, words};

fn wood(p: Patch, xy: vec2u) -> Point {
    let k = p.data;
    let c = words[k];
    let i = k + 1u + 3u * xy.y;
    let r = words[i];
    let q = words[i + 1u];
    let uv = words[i + 2u];
    // The tip fan shares the first vertex of the last ring, including
    // its radial normal and the start of the bark seam.
    let col = select(xy.x, 0u, (p.flags & 2u) != 0u && xy.y == p.rows);
    let a = TAU * f32(col % p.sides) / f32(p.sides);
    let dir = rotate(q, radial(a));
    return Point(
            r.xyz + r.w * dir,
            unit(dir),
            c.xyz,
            vec2f(uv.x * f32(col) / f32(p.sides), uv.y),
            u32(c.w),
        );
}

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
