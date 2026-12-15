import package::surface::{PI, TAU, UP, Patch, Point, rotate, radial, unit, words};
fn angle(s: f32, form: vec4f, mood: vec4f) -> f32 {
    let open = form.x * mix(0.9, 1.4, s) - form.y * 1.6 * s * s;
    return mix(mix(1.45, 1.95, s), open, mood.x) + form.w - mood.y * mix(0.45, 1.35, s);
}

fn petal(p: Patch, xy: vec2u, uv: vec2f) -> Point {
    let k = p.data;
    let pos = words[k];
    let q = words[k + 1u];
    let dims = words[k + 2u];
    let form = words[k + 3u];
    let mood = words[k + 4u];
    let star = mood.z > 0.5;
    let flat = mood.z > 1.5;
    let a = select(pos.w, TAU * f32(xy.x % p.sides) / f32(p.sides), star);
    let dir = radial(select(a, TAU * f32(xy.x + 2u * xy.y) / 3.0, flat));
    let side = cross(UP, dir);
    let s = select(uv.y, select(mood.w, 1.0, xy.x % 2u == 0u || flat), star);
    let rows = select(p.rows, 4u, star);
    var centre = dir * dims.z + UP * dims.w;
    for(var i = 0u; i < rows; i++) {
        let h = angle((f32(i) + 0.5) / f32(rows), form, mood);
        centre += (dir * cos(h) + UP * sin(h)) * (dims.x / f32(rows))
            * clamp(s * f32(rows) - f32(i), 0.0, 1.0);
    }
    let h = angle(s, form, mood);
    let n = UP * cos(h) - dir * sin(h);
    var colour = mix(words[k + 5u].xyz, words[k + 6u].xyz, smoothstep(0.0, 0.6, s));
    if !star {
        let f = (s - 0.55) / 0.55;
        let width = dims.y * 0.5 * max(0.12, sqrt(max(0.0, 1.0 - f * f)));
        let x = uv.x * 2.0 - 1.0;
        centre += width * (x * side + abs(x) * n * mix(0.8, 0.05 + 0.25 * form.x, mood.x));
        if xy.y == rows {
            centre += (dir * cos(h) + UP * sin(h)) * form.z * dims.x;
        }
    } else if !flat && xy.y == 1u {
        centre = vec3f(0);
        colour = words[k + 7u].xyz;
    }
    return Point(pos.xyz + rotate(q, centre), rotate(q, select(n, UP, star)), colour, uv, 0u);
}

fn cluster(p: Patch, xy: vec2u) -> Point {
    let k = p.data;
    let uv = vec2f(xy) / vec2f(f32(p.sides), f32(max(p.rows, 1u)));
    let a = TAU * f32(xy.x % p.sides) / f32(p.sides);
    let pos = words[k];
    let q = words[k + 1u];
    let shape = words[k + 2u];
    if p.mode == 3u {
        return petal(p, xy, uv);
    }
    if p.mode == 7u {
        let i = k + 1u + 2u * xy.y;
        let centre = words[i];
        let dir = select(
                rotate(words[i + 1u], radial(a)),
                words[i + 1u].xyz * (1.0 - 2.0 * uv.x),
                p.sides == 1u,
            );
        return Point(
                centre.xyz + centre.w * dir,
                select(dir, vec3f(0), p.sides == 1u),
                pos.xyz,
                uv,
                0u,
            );
    }
    if p.mode == 6u {
        let off = array<vec3f, 3>(
                cross(UP, radial(a)) * 0.25,
                -cross(UP, radial(a)) * 0.25,
                radial(a),
            )[xy.y];
        return Point(pos.xyz + rotate(q, off) * pos.w, rotate(q, UP), shape.xyz, uv, 0u);
    }
    if p.mode == 5u {
        let dir = q.xyz * cos(a) + shape.xyz * sin(a);
        return Point(
                pos.xyz + dir * (1.0 - uv.y),
                unit(cross(q.xyz, shape.xyz)),
                words[k + 3u].xyz * mix(0.75, 1.0, uv.y),
                uv,
                0u,
            );
    }
    let lobes = words[k + 3u];
    var r = 0.0;
    var y = 0.0;
    if lobes.w > 0.5 {
        let t = select(select(0.0, 0.7, xy.y == 1u), 1.0, xy.y == p.rows);
        r = select(pos.w * cos(PI * 0.5 * t), 0.0, t == 1.0);
        y = shape.x * sin(PI * 0.5 * t);
    } else {
        let theta = PI * uv.y;
        let groove = 0.5 - 0.5 * cos(lobes.x * a + lobes.y);
        let taper = 1.0 - shape.w * smoothstep(0.3, 1.0, uv.y);
        let hollow = max(1.0 - uv.y / 0.45, 0.0);
        r = select(
                pos.w * sin(theta) * taper * (1.0 - lobes.z * groove),
                0.0,
                xy.y == 0u || xy.y == p.rows,
            );
        y = shape.y + shape.x * 0.5 * (1.0 - cos(theta)) + shape.z * hollow * hollow;
    }
    let local = radial(a) * r + UP * y;
    let normal = rotate(q, unit(local - UP * select(shape.y + shape.x * 0.5, 0.0, lobes.w > 0.5)));
    let blush = words[k + 6u];
    let weight = saturate((dot(normal, blush.xyz) + 0.3) / 1.3);
    let color = mix(words[k + 4u].xyz, words[k + 5u].xyz, blush.w * weight * weight);
    return Point(pos.xyz + rotate(q, local), normal, color, uv, 0u);
}
