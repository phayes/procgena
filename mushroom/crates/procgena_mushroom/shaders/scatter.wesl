// Tag filtering and buffer validation precede this dispatch. The GPU
// chooses the qualifying area, sites, spacing, cluster members and drops.
import package::planning::{controls, data};
import package::surface::{UP, TAU, rotate};
import package::streams::{reset, rand, ranged, frame, qmul, axis_angle};
import package::noise::derive;
import package::body::cluster::{workspace, member_at, arrange};

@group(0) @binding(1) var<storage, read> mesh: array<u32>;
@group(0) @binding(3) var<storage, read_write> instances: array<vec4f>;

fn read_vec(i: u32) -> vec3f {
    return bitcast<vec3f>(vec3u(mesh[i], mesh[i + 1u], mesh[i + 2u]));
}
fn corners(index: u32) -> vec3u {
    let at = 6u * u32(controls[15].z) + 3u * index;
    return vec3u(mesh[at], mesh[at + 1u], mesh[at + 2u]);
}

fn hash(cell: vec3i) -> u32 {
    let v = bitcast<vec3u>(cell) * vec3u(73856093u, 19349663u, 83492791u);
    return (v.x ^ v.y ^ v.z) & 65535u;
}
fn args() -> u32 { return 30u + 2u * u32(controls[0].z); }
fn anchor(site: u32) -> u32 { return u32(data[0].z) + 4u * site; }

fn crowded(point: vec3f, cell: vec3i, spacing: f32, heads: u32) -> bool {
    if spacing <= 0.0 { return false; }
    for (var i = 0u; i < 27u; i++) {
        let offset = vec3i(vec3u(i % 3u, (i / 3u) % 3u, i / 9u)) - vec3i(1);
        var node = u32(data[heads + hash(cell + offset)].x);
        while node != 0u {
            let at = anchor(node - 1u);
            if distance(point, data[at].xyz) < spacing { return true; }
            node = u32(data[at + 3u].x);
        }
    }
    return false;
}

@compute @workgroup_size(1)
fn sites() {
    let i = args();
    let up = normalize(controls[i].xyz);
    let min_facing = cos(radians(controls[i].w)) - 1e-6;
    let params = controls[i + 1u];
    let n = u32(controls[15].w);
    var faces = 0u;
    var total = 0.0;
    for (var j = 0u; j < n; j++) {
        let tri = corners(j) * 3u;
        let a = read_vec(tri.x);
        let normal = cross(read_vec(tri.y) - a, read_vec(tri.z) - a);
        let area = length(normal) * 0.5;
        if area <= 0.0 || dot(normalize(normal), up) < min_facing { continue; }
        faces++;
        total += area;
        data[faces] = vec4f(f32(j), total, 0, 0);
    }
    let heads = n + 1u;
    let wanted = min(u32(controls[i + 2u].w), u32(floor(params.x * total + 0.5)));
    data[0] = vec4f(f32(faces), 0, f32(heads + 65536u), 0);
    if faces == 0u { return; }
    reset(derive(bitcast<u32>(controls[0].x), bitcast<u32>(controls[i + 2u].x)));
    var count = 0u;
    for (var j = 0u; j < 8u * wanted && count < wanted; j++) {
        let pick = rand() * total;
        var lo = 1u;
        var hi = faces;
        while lo < hi {
            let mid = (lo + hi) / 2u;
            if data[mid].y < pick { lo = mid + 1u; } else { hi = mid; }
        }
        let tri = corners(u32(data[lo].x)) * 3u;
        let a = read_vec(tri.x);
        let b = read_vec(tri.y);
        let c = read_vec(tri.z);
        var u = rand();
        var v = rand();
        if u + v > 1.0 { u = 1.0 - u; v = 1.0 - v; }
        let point = a + (b - a) * u + (c - a) * v;
        let cell = vec3i(floor(point / max(params.y, 1e-4)));
        if crowded(point, cell, params.y, heads) { continue; }
        let at = anchor(count);
        let head = heads + hash(cell);
        data[at + 3u].x = data[head].x;
        count++;
        data[head].x = f32(count);
        let normal = tri + vec3u(3u * u32(controls[15].z));
        let n0 = read_vec(normal.x) * (1.0 - u - v) + read_vec(normal.y) * u + read_vec(normal.z) * v;
        let n1 = select(normalize(n0), up, dot(n0, n0) == 0.0);
        let g = mix(up, n1, controls[i + 2u].z);
        let grow = select(normalize(g), up, dot(g, g) == 0.0);
        let rotation = qmul(frame(grow), axis_angle(UP, ranged(0.0, TAU)));
        let scale = ranged(params.z, params.w);
        var variant = 0u;
        if controls[0].w == 1.0 {
            let variants = u32(controls[0].z);
            variant = min(u32(rand() * f32(variants)), variants - 1u);
        }
        data[at] = vec4f(point, scale);
        data[at + 1u] = rotation;
        data[at + 2u] = vec4f(grow, f32(variant));
    }
    data[0].y = f32(count);
    data[0].w = f32(anchor(count));
}

fn set_workspace(site: u32) {
    workspace = u32(data[0].w) + site * 5u * u32(controls[0].w);
}

@compute @workgroup_size(64)
fn clusters(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= u32(data[0].y) { return; }
    set_workspace(id.x);
    let first = derive(bitcast<u32>(controls[0].x), bitcast<u32>(controls[args() + 2u].y));
    let placed = arrange(derive(first, id.x + 1u), true);
    data[anchor(id.x) + 3u].y = f32(placed);
}

fn line_hit(origin: vec3f, dir: vec3f, j: u32) -> f32 {
    let tri = corners(u32(data[j].x)) * 3u;
    let a = read_vec(tri.x);
    let e1 = read_vec(tri.y) - a;
    let e2 = read_vec(tri.z) - a;
    let h = cross(dir, e2);
    let det = dot(e1, h);
    if abs(det) < 1e-12 { return 3e38; }
    let s = origin - a;
    let u = dot(s, h) / det;
    let q = cross(s, e1);
    let v = dot(dir, q) / det;
    let inside = u >= -1e-6 && u <= 1.000001 && v >= -1e-6 && u + v <= 1.000001;
    return select(3e38, dot(e2, q) / det, inside);
}

var<workgroup> closest: array<vec2f, 64>;
fn nearer(a: vec2f, b: vec2f) -> vec2f {
    let earlier = abs(a.x) == abs(b.x) && a.y < b.y;
    return select(b, a, abs(a.x) < abs(b.x) || earlier);
}

@compute @workgroup_size(64)
fn scatter(@builtin(workgroup_id) group: vec3u, @builtin(local_invocation_index) lane: u32) {
    let root = anchor(group.x);
    let base = data[root];
    let turn = data[root + 1u];
    let grow = data[root + 2u];
    let n = u32(controls[0].w);
    let up = normalize(controls[args()].xyz);
    let live = n == 1u || group.y < u32(data[root + 3u].y);
    var planned = base.xyz;
    var scale = base.w;
    var variant = u32(grow.w);
    var rotation = turn;
    var best = vec2f(0);
    if n > 1u && live {
        set_workspace(group.x);
        let k = member_at(group.y);
        planned += rotate(turn, data[k].xyz * scale);
        scale *= data[k].w;
        variant = u32(data[k + 2u].x);
        rotation = qmul(turn, data[k + 1u]);
        best = vec2f(3e38);
        for (var f = lane + 1u; f <= u32(data[0].x); f += 64u) {
            best = nearer(best, vec2f(line_hit(planned, up, f), f32(f)));
        }
    }
    closest[lane] = best;
    workgroupBarrier();
    for (var step = 32u; step > 0u; step /= 2u) {
        if lane < step { closest[lane] = nearer(closest[lane], closest[lane + step]); }
        workgroupBarrier();
    }
    if lane == 0u && live && closest[0].x < 3e38 {
        let k = (n * group.x + group.y) * 3u;
        let sink = controls[30u + 2u * variant].w * scale * controls[args() + 3u].x;
        let point = planned + up * closest[0].x - grow.xyz * sink;
        instances[k] = vec4f(point, scale);
        instances[k + 1u] = rotation;
        instances[k + 2u] = vec4f(f32(variant), 0, 0, 0);
    }
}

@compute @workgroup_size(1)
fn gather() {
    let n = u32(data[0].y) * u32(controls[0].w);
    var count = 0u;
    for (var j = 0u; j < n; j++) {
        if instances[j * 3u].w == 0.0 { continue; }
        let k = 1u + count * 3u;
        data[k] = instances[j * 3u];
        data[k + 1u] = instances[j * 3u + 1u];
        data[k + 2u] = instances[j * 3u + 2u];
        count++;
    }
    data[0].x = f32(count);
}
