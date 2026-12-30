// Settlement is complete before a spray samples the outside wall. Rejected
// attempts still consume their draws to keep different sprays independent.
import nibe_gpu::hash::float::hash_to_unit_f32;
import package::noise::derive;
import package::surface::{UP, PI, TAU, rotate, Patch};
import package::streams::{reset, rand, ranged, jitter, axis_angle};
import package::planning::{controls, headers, data, draw};
import package::body::axis::{X, Z, FIRST, limb, frame, card_at, safe, seed};
import package::body::limb::{visible, point, end_at, hollow_limit};
import package::body::sprout::sprout_size;

fn basis(x: vec3f, y: vec3f, z: vec3f) -> vec4f {
    if z.z <= 0.0 {
        if y.y - x.x <= 0.0 {
            return normalize(vec4f(1.0 + x.x - y.y - z.z, x.y + y.x, x.z + z.x, y.z - z.y));
        }
        return normalize(vec4f(x.y + y.x, 1.0 + y.y - x.x - z.z, y.z + z.y, z.x - x.z));
    }
    if y.y + x.x <= 0.0 {
        return normalize(vec4f(x.z + z.x, y.z + z.y, 1.0 + z.z - x.x - y.y, x.y - y.x));
    }
    return normalize(vec4f(y.z - z.y, z.x - x.z, x.y - y.x, 1.0 + x.x + y.y + z.z));
}

fn flatten(q: vec4f, amount: f32) -> vec4f {
    if amount <= 0.0 { return q; }
    let level = vec3f(1,0,1);
    let v = safe(rotate(q, UP) * level, -normalize(rotate(q, Z) * level));
    var flat = basis(cross(v, UP), v, UP);
    if dot(q, flat) < 0.0 { flat = -flat; }
    let cosine = dot(q, flat);
    if cosine > 0.9995 { return normalize(mix(q, flat, amount)); }
    let angle = acos(cosine);
    return (q * sin((1.0 - amount) * angle) + flat * sin(amount * angle)) / sin(angle);
}

fn across(v: vec3f) -> vec3f { return normalize(cross(v, select(Z, X, abs(v.x) < 0.9))); }

@compute @workgroup_size(1)
fn sprays() {
    let l = controls[19];
    let span = visible();
    let len = data[FIRST + 1u].z;
    let du = 0.01 / max(len,0.01);
    let count = u32(floor(l.x * (span.y - span.x) * len + 0.5));
    let clearance = data[0].z + 0.02 * controls[0].w;
    let keep = seed(controls[18].z);
    reset(seed(controls[18].y));
    var written = 0u;
    for (var i = 0u; i < count; i++) {
        var found = false;
        var p = vec3f(0);
        var n = UP;
        for (var trial = 0u; trial < 12u; trial++) {
            let close = rand() < l.z;
            let far = rand() < 0.5;
            let r = rand();
            let dist = r * r * 0.12 * (span.y - span.x);
            let u = select(ranged(span.x,span.y), select(span.x + dist, span.y - dist, far), close);
            let a = ranged(0.0, TAU);
            let roll = rand();
            if found { continue; }
            p = point(FIRST, u, a);
            if p.y < clearance { continue; }
            let along = point(FIRST, min(u + du,1.0), a) - point(FIRST, max(u - du,0.0), a);
            let around = point(FIRST, u, a + 0.01) - point(FIRST, u, a - 0.01);
            let outward = p - frame(FIRST,u).p;
            n = safe(cross(along, around), safe(outward, UP));
            if dot(n, outward) < 0.0 { n = -n; }
            let facing = 0.5 + 0.5 * n.y;
            // Below zero, keep to the sides, away from the top and the underside.
            let suits = select(facing * facing, smoothstep(0.7, 0.35, abs(n.y)), l.w < 0.0);
            found = roll <= 1.0 - abs(l.w) * (1.0 - suits) && suits > 0.0;
        }
        let lean = radians(controls[20].x) * rand();
        let lean_dir = rotate(axis_angle(n,ranged(0.0, TAU)), across(n));
        let first = ranged(0.0, TAU);
        let leaned = normalize(n * cos(lean) + lean_dir * sin(lean));
        let axis = safe(mix(leaned, UP, controls[20].y), UP);
        let side = across(axis);
        for (var j = 0u; j < u32(l.y); j++) {
            let spread = min(radians(controls[20].z) * jitter(0.3), 0.5 * PI);
            let turn = first + TAU / l.y * (f32(j) + ranged(-0.3,0.3));
            let size = controls[21].x * (1.0 + controls[21].y * ranged(-1.0,1.0));
            if !found { continue; }
            if written >= u32(controls[23].w) { data[7].w = 3.0; return; }
            let outward = rotate(axis_angle(axis, turn), side);
            let tip = normalize(axis * cos(spread) + outward * sin(spread));
            let width = normalize(cross(axis, outward));
            let j0 = card_at(written);
            data[j0] = vec4f(p - n * (0.05 * size), size);
            data[j0 + 1u] = flatten(basis(width, tip, normalize(cross(width,tip))), controls[20].w);
            data[j0 + 2u] = vec4f(f32(i), hash_to_unit_f32(derive(keep,i)),0,0);
            written++;
        }
    }
    data[0].y = f32(written);
}

// End/data are exclusive vertex/index ends. End rings retain the split bark
// edge. A blind hollow borrows the matching inner-wall rim for its first row.
var<private> vertices: u32;
var<private> indices: u32;
var<private> patches: u32;

fn add(mode: u32, flags: u32, sides: u32, rows: u32, part: u32, id: u32, v: u32, t: u32) {
    vertices += v;
    indices += 3u * t;
    patches++;
    if patches < arrayLength(&headers) {
        headers[patches] = Patch(vertices, indices, mode, flags, sides, rows, part, id);
    }
}

fn resolution(k: u32) -> vec3u {
    let r = data[k + 1u].x;
    let main_r = data[FIRST + 1u].x;
    let ratio = min(r / main_r, 1.0);
    let d = controls[22];
    let sides = max(3.0,min(floor(d.x * pow(ratio,0.6) + 0.5), max(6.0,ceil(TAU * r / 0.002))));
    let spacing = max(2.0 * r, 0.4 * main_r) / d.y;
    let rings = clamp(ceil(data[k + 1u].z / spacing), 1.0, max(1.0,ceil(16.0 * d.y)));
    return vec3u(u32(sides), u32(rings), u32(max(1.0,floor(d.z * sqrt(ratio) + 0.5))));
}

fn solid(i: u32, k: u32) {
    let d = resolution(k);
    let s = d.x;
    let size = select(2u, u32(controls[0].y == 1.0), i == 0u);
    add(0u,0u,s,d.y,size,i,(s + 1u) * (d.y + 1u),2u * s * d.y);
    let open = data[k + 3u].xy;
    for (var e = 0u; e < 2u; e++) {
        let wood = u32(data[end_at(k,e)].x != 4.0);
        let closed = u32(open[e] == 0.0);
        let rings = d.z + 2u * wood + 1u - closed;
        add(1u,e,s,d.z,size,i,rings * s + closed,s * (2u * (d.z + wood) - closed));
    }
    if all(open == vec2f(0)) { return; }
    let span = abs(hollow_limit(k,1u,0.0) - hollow_limit(k,0u,0.0));
    let rows = max(1u,u32(ceil(f32(d.y) * span)));
    let rim = vertices;
    add(2u,0u,s,rows,size,i,(s + 1u) * (rows + 1u),2u * s * rows);
    for (var e = 0u; e < 2u; e++) {
        if open[e] == 0.0 {
            let n = max(1u, d.z / 2u);
            add(3u,rim + e * rows * (s + 1u),s,n,e,i,(n - 1u) * s + 1u,(2u * n - 1u) * s);
        }
    }
}

fn ribbons(mode: u32) {
    for (var i = 1u; i < u32(data[0].x); i++) {
        let k = limb(i);
        let r = data[k + 1u].x;
        if r < controls[22].w || r >= controls[23].x { continue; }
        let rows = resolution(k).y;
        add(mode,0u,1u,rows,2u,i,2u * (rows + 1u),2u * rows);
    }
}

@compute @workgroup_size(1)
fn layout_mesh() {
    for (var i = 0u; i < u32(data[0].x); i++) {
        let k = limb(i);
        if i == 0u || data[k + 1u].x >= max(controls[22].w, controls[23].x) { solid(i,k); }
    }
    ribbons(4u);
    var card = 0u;
    let panes = 1u + u32(controls[21].z > 0.0);
    let size = panes * sprout_size();
    for (var i = 0u; i < u32(data[0].y); i++) {
        if data[card_at(i) + 2u].y < controls[23].y {
            add(5u,card,1u,panes,3u,i,size.x,size.y);
            card++;
        }
    }
    let visible_indices = indices;
    if draw[2] != 0u { ribbons(6u); }
    let ok = data[7].w == 0.0 && patches < arrayLength(&headers)
        && vertices <= draw[1] && indices <= draw[0];
    draw[0] = select(0u,visible_indices,ok);
    draw[1] = 1u;
    draw[2] = 0u;
    draw[3] = 0u;
    draw[4] = vertices;
    draw[5] = patches;
    draw[6] = u32(!ok);
    draw[7] = indices;
}
