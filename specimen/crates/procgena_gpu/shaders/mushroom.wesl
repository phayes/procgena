// Differential samples use the same narrow meridian interval for all
// tessellation levels. This keeps normal maps stable across LOD switches.
import package::surface::{TAU, UP, Patch, Point, rotate, radial, words};
import package::noise::{derive, fbm};
import package::cap_shape::cap_local;

struct Surface {
    point: Point,
    tangent: vec4f,
    zone: u32,
}

fn position(k: u32, i: u32, angle: f32) -> vec3f {
    let shape = words[k + 2u];
    let lobe = words[k + 3u];
    let stem = words[k + 5u];
    let zone = u32(shape.x);
    let base = words[i];
    let q = words[i + 1u];
    let profile = words[i + 2u].xy;
    let around = radial(angle);
    let seed = bitcast<u32>(lobe.w);
    var pos = vec3f(0);
    if zone <= 2u {
        pos = cap_local(profile, angle, shape, lobe, words[k + 4u]);
    } else if zone <= 5u {
        var r = profile.x;
        if stem.x > 0.0 && r > 0.0 {
            let p = around * 2.0 + UP * (base.w * stem.y);
            r *= 1.0 + stem.x * fbm(p, derive(seed, 1u), 3u);
        }
        pos = around * r + UP * profile.y;
    } else {
        let rag = 1.0 - stem.z * 0.5 * (fbm(around * 3.0, derive(seed, 2u), 3u) + 1.0);
        pos = around * (stem.w + (profile.x - stem.w) * rag) + UP * profile.y * rag;
    }
    return base.xyz + rotate(q, pos);
}

fn sample_surface(p: Patch, xy: vec2u) -> Surface {
    let k = p.data;
    let body = words[k];
    let turn = words[k + 1u];
    let zone = u32(words[k + 2u].x);
    let c0 = words[k + 6u];
    let c1 = words[k + 7u];
    let wart = words[k + 8u];
    let style = words[k + 9u];
    let count = u32(c0.w);
    let idx = k + 10u + count + xy.y * 12u;
    let t = words[idx + 2u].z;
    let a = f32(xy.x % p.sides) / f32(p.sides) * TAU;
    let local = position(k, idx, a);
    let along = position(k, idx + 6u, a) - position(k, idx + 3u, a);
    let around = position(k, idx + 9u, a + 0.001) - position(k, idx + 9u, a - 0.001);
    let n = cross(along, around);
    let dir = select(normalize(n), UP, dot(n, n) == 0.0) * select(1.0, -1.0, (p.flags & 4u) != 0u);
    let tangent = select(normalize(around), vec3f(1, 0, 0), dot(around, around) == 0.0);
    let sign = select(-1.0, 1.0, dot(cross(dir, tangent), along) >= 0.0);
    var colour = mix(c0.xyz, c1.xyz, smoothstep(0.0, 1.0, t));
    var mat = 0u;
    if zone == 0u {
        colour = mix(c1.xyz, c0.xyz, smoothstep(0.1, 0.95, 1.0 - t));
        mat = select(4u, 6u, style.y > 0.0);
    } else if zone == 1u { mat = 4u; }
    else if zone == 2u { mat = 5u; }
    else if zone <= 5u { mat = u32(style.z) * 7u; }
    var cover = 0.0;
    for (var i = 0u; i < count; i++) {
        let w = words[k + 10u + i];
        let reach = max(w.w, c1.w);
        let ratio = w.w / reach;
        cover += ratio * ratio * (1.0 - smoothstep(0.75, 1.15, distance(local, w.xyz) / reach));
    }
    colour = mix(colour, wart.xyz, saturate(cover));
    let point = Point(body.xyz + rotate(turn, local * body.w), rotate(turn, dir), colour,
        vec2f(f32(xy.x) / f32(p.sides), t), mat);
    return Surface(point, vec4f(rotate(turn, tangent), sign), select(min(zone, 3u), 4u, zone == 6u));
}

fn mushroom(p: Patch, xy: vec2u) -> Point {
    return sample_surface(p, xy).point;
}
