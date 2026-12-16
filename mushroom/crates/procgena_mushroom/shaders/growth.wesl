import package::surface::{PI, TAU};
import package::planning::{controls, data, append, publish, push, Cursor};
import package::streams::frame;
import package::body::shape::{body_at, grow_body, centre, tangent, radius, cap_params, wave_params};
import package::body::profiles::{TOP, UNDER, RING, WART, Stations, sample_at, total, evenly, stations};
import package::body::cluster::{member_at, arrange};

struct Sample {
    base: vec4f,
    orientation: vec4f,
    profile: vec2f,
}

fn rim_bottom(k: u32) -> vec2f { return sample_at(k + UNDER, total(k + UNDER)); }
fn rim_top(k: u32) -> vec2f { return sample_at(k + TOP, 0.0); }

fn sample_profile(k: u32, zone: u32, s: f32) -> Sample {
    if zone < 3u {
        var profile = vec2f(0);
        if zone == 1u {
            profile = mix(rim_bottom(k), rim_top(k), s);
        } else {
            profile = sample_at(k + select(TOP, UNDER, zone == 2u), s);
        }
        return Sample(vec4f(data[k + 3u].xyz, 0), data[k + 4u], profile);
    }
    if zone == 6u {
        let t = controls[9].z;
        return Sample(vec4f(centre(k, t), 0), frame(tangent(k, t)), sample_at(k + RING, s));
    }
    var t = s;
    var r = 1.0;
    var y = 0.0;
    if zone == 4u {
        t = 0.0;
        if s < 1.0 {
            r = sin(0.5 * PI * s);
            y = -data[k + 2u].w * cos(0.5 * PI * s);
        }
    } else if zone == 5u {
        t = 1.0;
        r = s;
    }
    return Sample(vec4f(centre(k, t), t), frame(tangent(k, t)), vec2f(radius(k, t) * r, y));
}

var<private> cursor: Cursor;
var<private> vertices: u32;
fn put(word: vec4f) {
    var c = cursor;
    push(&c, word);
    cursor = c;
}

fn station(k: u32, zone: u32, t: f32, along: f32) {
    let s = sample_profile(k, zone, t);
    put(s.base);
    put(s.orientation);
    put(vec4f(s.profile, along, 0));
}

fn sheet(part: u32, member: u32, zone: u32, rows: Stations, flags: u32) {
    let i = member_at(member);
    let k = body_at(u32(data[i + 2u].x));
    let sides = u32(select(controls[12].w, controls[12].y, part == 1u));
    var c = cursor;
    append(&c, 8u, vec2u(part, member), vec2u(sides, rows.rows), flags | 16u | (vertices << 5u));
    cursor = c;
    vertices += (sides + 1u) * (rows.rows + 1u);
    let spots = select(0u, u32(data[k + 6u].z), zone == 0u && controls[13].z > 0.0);
    let colors = array<vec2u, 7>(
        vec2u(16, 17), vec2u(16, 16), vec2u(18, 18), vec2u(19, 20),
        vec2u(19, 19), vec2u(20, 20), vec2u(21, 21))[zone];
    put(data[i]);
    put(data[i + 1u]);
    put(vec4f(f32(zone), cap_params(k).yzw));
    put(wave_params(k));
    put(data[k + 5u]);
    put(vec4f(controls[8].x, data[k + 1u].z / data[k + 1u].w * 0.5, controls[10].y, data[k + 6u].y));
    put(vec4f(controls[colors.x].xyz, f32(spots)));
    put(vec4f(controls[colors.y].xyz, TAU * data[k + 1u].y / f32(sides)));
    put(controls[22]);
    put(controls[23]);
    for (var j = 0u; j < spots; j++) { put(data[k + WART + j]); }
    let start = rows.values[0];
    let end = rows.values[rows.rows];
    let span = end - start;
    let eps = span * 0.001;
    for (var j = 0u; j <= rows.rows; j++) {
        let s = rows.values[j];
        let sn = clamp(s, start + eps, end - eps);
        station(k, zone, s, (s - start) / span);
        station(k, zone, max(sn - eps, start), 0.0);
        station(k, zone, min(sn + eps, end), 0.0);
        station(k, zone, sn, 0.0);
    }
}

@compute @workgroup_size(1)
fn plan_mushroom() {
    let mode = u32(controls[13].w);
    let variants = u32(controls[0].z);
    let imported = mode == 2u;
    // Native attachment export uses the same profiles as the scatter pass,
    // followed by the committed member transforms. The shader places every
    // vertex and rebuilds each part's contiguous index and shell ranges.
    let placed = mode == 4u;
    if !imported && !placed {
        let vary = controls[0].w > 1.0 || mode == 1u;
        for (var j = 0u; j < variants; j++) { grow_body(j, vary); }
    }
    var n = 0u;
    if placed {
        let words = member_at(0u) - 1u;
        for (var i = 0u; i < words; i++) { data[1u + i] = controls[30u + i]; }
        for (var i = 0u; i < u32(controls[0].w); i++) {
            let k = 30u + words + 3u * i;
            let variant = controls[k + 2u].x;
            if controls[15].z > 0.0 && controls[15].z != variant + 1.0 { continue; }
            let target_index = member_at(n);
            data[target_index] = controls[k];
            data[target_index + 1u] = controls[k + 1u];
            data[target_index + 2u] = controls[k + 2u];
            n++;
        }
    } else if mode != 1u { n = arrange(bitcast<u32>(controls[0].x), imported); }
    data[0] = vec4f(f32(variants), f32(n), f32(member_at(0u)), 0);
    if mode != 0u && !placed { return; }

    cursor.word = member_at(n);
    let cap = u32(controls[12].x);
    let stem = u32(controls[12].z);
    let solid = controls[13].x > 0.0;
    for (var part = 1u; part <= 3u; part++) {
        for (var i = 0u; i < n; i++) {
            let k = body_at(u32(data[member_at(i) + 2u].x));
            if part == 1u {
                sheet(part, i, 0u, stations(k + TOP, cap, false), 2u);
                if any(rim_bottom(k) != rim_top(k)) { sheet(part, i, 1u, evenly(1u), 0u); }
                sheet(part, i, 2u, stations(k + UNDER, max(1u, cap / 2u), !solid), u32(solid));
            } else if part == 2u {
                sheet(part, i, 3u, evenly(stem), 0u);
                if data[k + 2u].w >= 0.0 { sheet(part, i, 4u, evenly(max(2u, stem / 3u)), 1u); }
                if solid { sheet(part, i, 5u, evenly(1u), 5u); }
            } else if controls[9].y > 0.0 && controls[13].y > 0.0 {
                let points = stations(k + RING, clamp(stem / 3u, 1u, 4u), false);
                sheet(part, i, 6u, points, 0u);
                if solid { sheet(part, i, 6u, points, 4u); }
            }
        }
    }
    data[0].w = f32(vertices);
    publish(cursor);
}
