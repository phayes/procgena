import package::surface::{TAU, UP, Patch, Point, rotate, radial, unit, words};
import package::noise::{derive, fbm};

fn mushroom(p: Patch, xy: vec2u) -> Point {
    let k = p.data;
    let body = words[k];
    let turn = words[k + 1u];
    let shape = words[k + 2u];
    let zone = u32(shape.x);
    let lobe = words[k + 3u];
    let seed = bitcast<u32>(lobe.w);
    let stem = words[k + 5u];
    let c0 = words[k + 6u];
    let c1 = words[k + 7u];
    let wart = words[k + 8u];
    let style = words[k + 9u];
    let count = u32(c0.w);
    let idx = k + 10u + count + xy.y * 4u;
    let base = words[idx];
    let q = words[idx + 1u];
    let profile = words[idx + 2u];
    let t = profile.z;
    let tangent = words[idx + 3u];
    let a = TAU * f32(xy.x % p.sides) / f32(p.sides);
    let around = radial(a);
    var r = profile.x;
    var pos = around * r + UP * profile.y;
    var colour = mix(c0.xyz, c1.xyz, smoothstep(0.0, 1.0, t));
    var mat = 0u;
    if zone <= 2u {
        if lobe.x > 0.0 {
            r *= 1.0 + lobe.y * r * r * sin(lobe.x * a + lobe.z);
        }
        pos = around * r + UP * profile.y;
        if shape.z > 0.0 {
            let h = shape.z * fbm(pos * (shape.w * 2.0), derive(seed, 0u), 3u);
            pos = vec3f(pos.x * (1.0 + h), pos.y + h, pos.z * (1.0 + h));
        }
        let d = words[k + 4u];
        pos *= shape.y
            * vec3f(1.0 + select(d.y, d.x, pos.x > 0.0), 1, 1.0 + select(d.w, d.z, pos.z > 0.0));
        if zone == 0u {
            colour = mix(c1.xyz, c0.xyz, smoothstep(0.1, 0.95, 1.0 - t));
            mat = select(4u, 6u, style.y > 0.0);
        } else if zone == 2u {
            mat = 5u;
        } else {
            mat = 4u;
        }
    } else if zone <= 5u {
        if stem.x > 0.0 {
            r *= 1.0 + stem.x * fbm(around * 2.0 + UP * base.w * stem.y, derive(seed, 1u), 3u);
        }
        pos = around * r + UP * profile.y;
        mat = u32(style.z) * 7u;
    } else {
        let rag = 1.0 - stem.z * 0.5 * (fbm(around * 3.0, derive(seed, 2u), 3u) + 1.0);
        pos = around * mix(stem.w, r, rag) + UP * profile.y * rag;
    }
    let local = base.xyz + rotate(q, pos);
    var cover = 0.0;
    for(var i = 0u; i < count; i++) {
        let w = words[k + 10u + i];
        let reach = max(w.w, c1.w);
        let ratio = w.w / reach;
        cover += ratio * ratio * (1.0 - smoothstep(0.75, 1.15, distance(local, w.xyz) / reach));
    }
    colour = mix(colour, wart.xyz, saturate(cover));
    let dir = unit(around * tangent.y - UP * tangent.x) * select(1.0, -1.0, (p.flags & 4u) != 0u);
    return Point(
            body.xyz + rotate(turn, local * body.w),
            rotate(turn, rotate(q, dir)),
            colour,
            vec2f(f32(xy.x) / f32(p.sides), t),
            mat,
        );
}
