// Dense Catmull-Rom splines with independent tangent runs at sharp corners.
// Each row is (radius, height, arc length, unused). The header stores the
// last index, number of runs, and the two possible interior break lengths.
import package::planning::data;
const TOP = 16u;
const UNDER = 140u;
const RING = 240u;
const WART = 292u;

fn build(at: u32, points: array<vec2f, 6>, n: u32, sharp: bool) {
    let last = n - 1u;
    var previous = points[0];
    data[at + 1u] = vec4f(previous, 0, 0);
    var len = 0.0;
    var breaks = vec2f(0);
    for (var i = 0u; i < last; i++) {
        let p1 = points[i];
        let p2 = points[i + 1u];
        let p0 = select(points[max(i, 1u) - 1u], p1, sharp && i <= 2u);
        let p3 = select(points[min(i + 2u, last)], p2, sharp && i < 2u);
        for (var j = 1u; j <= 24u; j++) {
            let t = f32(j) / 24.0;
            let t2 = t * t;
            let t3 = t2 * t;
            let curve = 0.5 * (2.0 * p1 + (p2 - p0) * t
                + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2
                + (3.0 * p1 - p0 - 3.0 * p2 + p3) * t3);
            let p = select(curve, p2, j == 24u);
            len += distance(p, previous);
            data[at + 1u + i * 24u + j] = vec4f(p, len, 0);
            previous = p;
        }
        if i < 2u && sharp { breaks[i] = len; }
    }
    data[at] = vec4f(f32(24u * last), select(1.0, f32(min(3u, last)), sharp), breaks);
}

fn total(at: u32) -> f32 {
    return data[at + 1u + u32(data[at].x)].z;
}

fn sample_at(at: u32, s: f32) -> vec2f {
    let first = at + 1u;
    let last = first + u32(data[at].x);
    if s <= 0.0 { return data[first].xy; }
    if s >= data[last].z { return data[last].xy; }
    var low = first + 1u;
    var high = last;
    while low < high {
        let mid = (low + high) / 2u;
        if data[mid].z < s { low = mid + 1u; } else { high = mid; }
    }
    let a = data[low - 1u];
    let b = data[low];
    let t = select(0.0, (s - a.z) / (b.z - a.z), b.z > a.z);
    return mix(a.xy, b.xy, t);
}

struct Stations {
    rows: u32,
    values: array<f32, 260>,
}

fn evenly(n: u32) -> Stations {
    var result: Stations;
    result.rows = n;
    for (var i = 0u; i <= n; i++) { result.values[i] = f32(i) / f32(n); }
    return result;
}

fn stations(at: u32, steps: u32, omit_neck: bool) -> Stations {
    let header = data[at];
    let spans = u32(header.y);
    let segments = max(steps, spans);
    let len = total(at);
    let stops = vec4f(0, header.zw, len);
    var result: Stations;
    var assigned = 0u;
    for (var i = 0u; i < spans; i++) {
        let a = stops[i];
        let final_span = i + 1u == spans;
        let b = select(stops[i + 1u], len, final_span);
        var n = max(1u, u32(floor((b - a) / len * f32(segments) + 0.5)));
        if final_span { n = max(1u, segments - min(assigned, segments)); }
        assigned += n;
        if i == 0u && omit_neck {
            result.values[0] = b;
            continue;
        }
        for (var j = 1u; j <= n; j++) {
            result.rows++;
            result.values[result.rows] = select(a + (b - a) * f32(j) / f32(n), b, j == n);
        }
    }
    return result;
}
