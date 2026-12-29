// Cuts what stands in the way of the knife, then turns a finished fruit or vegetable until its
// weight rests over the points that carry it. After ProcThreeTree 2.31.0, nature/produce.js.
// See fruit/LICENSE-TreeGen.
import package::produce_figure::f;
import package::produce_parts::{parts, state, verts, fates, part_of, sampled, turned, joined, rotation, TRIMMED, SOLID,
    GONE, CARRIES};

// Indirect draw arguments.
@group(0) @binding(6) var<storage, read_write> draw: array<u32, 4>;

// Counts the parts that the knife left.
@compute @workgroup_size(1)
fn count() {
    var trims = 0u;
    var end = 0u;
    for (var i = 0u; i < arrayLength(&parts); i++) {
        if atomicLoad(&fates[i].live) != 0u {
            end += 2u * parts[i].kept_rows * parts[i].kept_cols;
            fates[i].trim = trims;
            trims += u32((parts[i].flags & TRIMMED) != 0u);
        }
        fates[i].end = end;
    }
    draw = array<u32, 4>(3u * end, 1u, 0u, 0u);
}

// Finds the leaves and scales whose grid came out with its faces inwards. Which way it winds
// depends on how the skin runs under it.
@compute @workgroup_size(1)
fn orient(@builtin(global_invocation_id) id: vec3u) {
    let p = parts[id.x];
    if p.kind <= SOLID { return; }
    let origin = verts[p.start].at;
    var volume = 0.0;
    for (var cell = 0u; cell < p.rows * p.cols; cell++) {
        let k = p.start + cell / p.cols * (p.cols + 1u) + cell % p.cols;
        let a = verts[k].at - origin;
        let b = verts[k + 1u].at - origin;
        let c = verts[k + p.cols + 2u].at - origin;
        let d = verts[k + p.cols + 1u].at - origin;
        volume += dot(cross(a, c), d - b);
    }
    fates[id.x].inward = u32(volume < 0.0);
}

// Stalks and leaves in the way of the knife end just under the cut, each at a depth of its own
// so that they don't flicker.
@compute @workgroup_size(64)
fn trim(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= arrayLength(&verts) { return; }
    let i = part_of(id.x);
    if atomicLoad(&fates[i].live) == 0u {
        verts[id.x].role = GONE;
        return;
    }
    if (parts[i].flags & TRIMMED) == 0u || state.knife_count == 0u { return; }
    let under = 0.012 + 0.004 * f32(fates[i].trim % 9u);
    var at = verts[id.x].at;
    for (var pass_ = 0u; pass_ < 3u; pass_++) {
        for (var k = 0u; k < state.knife_count; k++) {
            let knife = state.knives[k];
            at -= knife.xyz * max(0.0, dot(knife.xyz, at) - knife.w + under);
        }
    }
    verts[id.x].at = at;
}

// Whether this level draws the vertex `id`. Coarser ones leave some rows and columns out.
fn drawn(id: u32) -> bool {
    let p = parts[part_of(id)];
    let k = id - p.start;
    let full = vec2u(k % (p.cols + 1u), k / (p.cols + 1u));
    let size = vec2u(p.cols, p.rows);
    let kept = vec2u(p.kept_cols, p.kept_rows);
    let below = full * kept / size;
    let above = min(below + 1u, kept);
    return all((sampled(below, size, kept) == full) | (sampled(above, size, kept) == full));
}

const LANES=64u;
// What each lane found, for the first lane to join.
var<workgroup> found: array<vec4f, LANES>;
var<workgroup> found_high: array<vec3f, LANES>;
var<workgroup> best: array<u32, LANES>;
var<workgroup> pose: vec4f;
var<workgroup> centre: vec3f;
var<workgroup> ground: f32;
var<workgroup> resting: u32;

// Finds this lane's vertex that lies lowest in the current pose.
fn scan(lane: u32) {
    let down = turned(vec4f(-pose.xyz, pose.w), vec3f(0.0, -1.0, 0.0));
    var depth = -1e30;
    var at = 0u;
    for (var i = lane; i < arrayLength(&verts); i += LANES) {
        if verts[i].role != CARRIES { continue; }
        let k = dot(down, verts[i].at);
        if k > depth {
            depth = k;
            at = i;
        }
    }
    found[lane].x = depth;
    best[lane] = at;
}
// The lowest point of all lanes as the piece now lies, seen from its centre of gravity.
fn lowest() -> vec3f {
    var at = 0u;
    for (var i = 1u; i < LANES; i++) {
        if found[i].x > found[at].x || (found[i].x == found[at].x && best[i] < best[at]) { at = i; }
    }
    return turned(pose, verts[best[at]].at - centre);
}

@compute @workgroup_size(LANES)
fn settle(@builtin(local_invocation_index) lane: u32) {
    // The centre of gravity of the closed mesh.
    var sum = vec4f(0.0);
    for (var i = 0u; i < arrayLength(&parts); i++) {
        if atomicLoad(&fates[i].live) == 0u { continue; }
        let start = parts[i].start;
        let cols = parts[i].cols;
        let facing = select(1.0, -1.0, fates[i].inward != 0u);
        for (var cell = lane; cell < parts[i].rows * cols; cell += LANES) {
            let k = start + cell / cols * (cols + 1u) + cell % cols;
            let a = verts[k].at;
            let c = verts[k + cols + 2u].at;
            for (var half = 0u; half < 2u; half++) {
                let b = verts[select(k + 1u, k + cols + 1u, half == 1u)].at;
                let volume = dot(a, cross(b, c)) * select(1.0, -1.0, half == 1u);
                sum += facing * volume * vec4f((a + b + c) / 4.0, 1.0);
            }
        }
    }
    found[lane] = sum;
    workgroupBarrier();
    if lane == 0u {
        var all = vec4f(0.0);
        for (var i = 0u; i < LANES; i++) { all += found[i]; }
        centre = all.xyz / all.w;
        pose = state.pose;
        resting = u32(f.upright > 0.0);
    }
    workgroupBarrier();

    // A round fruit comes to lie on its heavier side.
    var reach = 0.16;
    for (var i = 0u; i < 90u; i++) {
        if workgroupUniformLoad(&resting) != 0u { break; }
        scan(lane);
        workgroupBarrier();
        if lane == 0u {
            let p = lowest();
            let off = length(p.xz);
            if off < 1e-4 {
                resting = 1u;
            } else {
                let axis = vec3f(-p.z, 0.0, p.x) / off;
                pose = normalize(joined(rotation(axis, min(0.6 * off / f.wide, reach)), pose));
            }
        }
        reach *= 0.95;
        workgroupBarrier();
    }
    scan(lane);
    workgroupBarrier();
    if lane == 0u { ground = lowest().y; }
    workgroupBarrier();

    // Its weight presses the underside a little flat.
    let soft = 0.014 * f.wide / f.firm;
    var low = vec3f(1e30);
    var high = vec3f(-1e30);
    var touch = 1e30;
    for (var i = lane; i < arrayLength(&verts); i += LANES) {
        if verts[i].role == GONE { continue; }
        var at = turned(pose, verts[i].at - centre);
        let h = at.y - ground - soft;
        at.y = (h + sqrt(h * h + soft * soft * 0.1225)) / 2.0;
        verts[i].at = at;
        low = min(low, at);
        high = max(high, at);
        if drawn(i) { touch = min(touch, at.y); }
    }
    found[lane] = vec4f(low, touch);
    found_high[lane] = high;
    workgroupBarrier();
    if lane == 0u {
        for (var i = 1u; i < LANES; i++) {
            low = min(low, found[i].xyz);
            high = max(high, found_high[i]);
            touch = min(touch, found[i].w);
        }
        state.low = low;
        state.high = high;
        state.ground = touch;
        state.scale = f.height / (high.y - low.y);
        if state.given_scale > 0.0 { state.scale = state.given_scale; }
    }
}
