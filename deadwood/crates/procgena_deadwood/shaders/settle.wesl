// The support cloud always uses 32 sides independent of render detail.
// A 512-direction descent and three ordered refinement rounds use that
// cloud. Drops are applied in parent order so branch junctions stay joined.
import package::surface::{UP, TAU, PI};
import package::planning::{controls, data};
import package::body::axis::{X,Z,FIRST,limb,frame_at,nominal,support_at,transport};
import package::body::limb::{point,wall,end_point};

const SIDES = 32u;
fn stump() -> bool { return controls[0].y == 2.0; }
fn enabled() -> bool { return !stump() && controls[1].z > 0.0; }

@compute @workgroup_size(1)
fn measure() {
    if stump() { return; }
    var sum = vec3f(0);
    var mass = 0.0;
    var start = 0u;
    for (var i = 0u; i < u32(data[0].x); i++) {
        let k = limb(i);
        let len = data[k + 1u].z;
        let n = u32(data[k + 2u].x);
        let rings = u32(clamp(len / (2.0 * data[k + 1u].x) * 4.0, 8.0, 160.0));
        data[k + 3u].w = f32(start);
        data[k + 4u].x = f32(rings);
        start += (rings + 5u) * SIDES;
        if data[8].z == 0.0 && enabled() {
            let ds = len / f32(n - 1u);
            let hollow = select(0.0, controls[12].x * controls[12].x, data[k + 3u].z > 0.0);
            for (var j = 0u; j < n; j++) {
                let r = nominal(k, f32(j) / f32(n - 1u), 0.0);
                let m = PI * r * r * (1.0 - hollow) * ds;
                sum += data[frame_at(k,j)].xyz * m;
                mass += m;
            }
        }
    }
    if start > 0u && support_at(start) > arrayLength(&data) { data[7].w = 2.0; }
    data[8].x = f32(start);
    data[7] = vec4f(select(vec3f(0), sum / mass, mass > 0.0), data[7].w);
}

@compute @workgroup_size(64)
fn sample_support(@builtin(global_invocation_id) id: vec3u) {
    if stump() || id.y >= u32(data[0].x) || data[7].w > 0.0 { return; }
    let k = limb(id.y);
    let rings = u32(data[k + 4u].x);
    let width = rings + 5u;
    let j = id.x / width;
    if j >= SIDES { return; }
    let row = id.x % width;
    let a = f32(j) / f32(SIDES) * TAU;
    var p: vec3f;
    if row <= rings {
        let u = wall(k, f32(row) / f32(rings), a);
        p = point(k, u, a);
    } else {
        let index = row - rings - 1u;
        p = end_point(k, index / 2u, f32(index % 2u) * 0.5, a);
    }
    let dst = u32(data[k + 3u].w) + id.x;
    data[support_at(dst)] = vec4f(p - data[7].xyz, 0);
}

fn direction(i: u32) -> vec3f {
    let y = 1.0 - f32(2u * i + 1u) / 512.0;
    let r = sqrt(max(0.0, 1.0 - y * y));
    let a = fract(f32(i) * 0.38196602) * TAU;
    return vec3f(r * cos(a), y, r * sin(a));
}

var<workgroup> heights: array<f32, 64>;
fn reduce_max(lane: u32, value: f32) -> f32 {
    heights[lane] = value;
    workgroupBarrier();
    for (var step = 32u; step > 0u; step /= 2u) {
        if lane < step { heights[lane] = max(heights[lane], heights[lane + step]); }
        workgroupBarrier();
    }
    return workgroupUniformLoad(&heights[0]);
}

fn height(lane: u32, down: vec3f, end: u32) -> f32 {
    var h = -3e38;
    for (var i = lane; i < end; i += 64u) {
        h = max(h, dot(data[support_at(i)].xyz, down));
    }
    return reduce_max(lane, h);
}

@compute @workgroup_size(64)
fn support_heights(@builtin(workgroup_id) group: vec3u, @builtin(local_invocation_index) lane: u32) {
    let d = direction(group.x);
    let n = select(0u, u32(data[8].x), enabled() && data[7].w == 0.0);
    let h = height(lane, d, n);
    if lane == 0u { data[16u + group.x] = vec4f(d, h); }
}

fn rotation(down: vec3f) -> mat3x3f {
    let half = select(1.0, -1.0, down.y > 0.0);
    let d = down * vec3f(1, half, half);
    let v = cross(d, -UP);
    let k = mat3x3f(vec3f(0, v.z, -v.y), vec3f(-v.z, 0, v.x), vec3f(v.y, -v.x, 0));
    let id = mat3x3f(X, UP, Z);
    let r = id + k + k * k * (1.0 / (1.0 - d.y));
    return mat3x3f(r[0], r[1] * half, r[2] * half);
}

var<workgroup> choice: vec4f;

@compute @workgroup_size(64)
fn choose(@builtin(local_invocation_index) lane: u32) {
    if lane == 0u {
        var best = data[16u + 511u];
        for (var step = 0u; step < 64u; step++) {
            let here = best;
            for (var i = 0u; i < 512u; i++) {
                let candidate = data[16u + i];
                if dot(candidate.xyz, here.xyz) >= 0.95 && candidate.w < best.w { best = candidate; }
            }
            if best.w == here.w { break; }
        }
        choice = best;
    }
    let n = select(0u, u32(data[8].x), enabled() && data[7].w == 0.0);
    var spread = 0.157;
    for (var round_index = 0u; round_index < 3u; round_index++) {
        for (var j = 1u; j < 48u; j++) {
            let current = workgroupUniformLoad(&choice);
            let d = current.xyz;
            let helper = select(X, UP, abs(d.y) < 0.9);
            let u = normalize(cross(helper, d));
            let v = cross(d, u);
            let r = spread * sqrt(f32(j) / 47.0);
            let a = fract(f32(j) * 0.38196602) * TAU;
            let candidate = normalize(d + r * (cos(a) * u + sin(a) * v));
            let h = height(lane, candidate, n);
            if lane == 0u && h < current.w { choice = vec4f(candidate, h); }
        }
        spread *= 0.5;
    }
    let result = workgroupUniformLoad(&choice);
    let low = height(lane, -UP, select(0u, u32(data[8].x), data[7].w == 0.0));
    if lane == 0u && !stump() {
        var translation = UP * low;
        if enabled() {
            let r = rotation(result.xyz);
            data[4] = vec4f(r[0],0);
            data[5] = vec4f(r[1],0);
            data[6] = vec4f(r[2],0);
            translation = UP * result.w - r * data[7].xyz;
        }
        data[3] = vec4f(translation, data[3].w);
        data[8].z = 1.0;
    }
}

@compute @workgroup_size(64)
fn transform_axes(@builtin(global_invocation_id) id: vec3u) {
    if stump() || id.x >= u32(data[0].x) { return; }
    let k = limb(id.x);
    let r = mat3x3f(data[4].xyz,data[5].xyz,data[6].xyz);
    for (var i = 0u; i < u32(data[k + 2u].x); i++) {
        let j = frame_at(k, i);
        data[j] = vec4f(r * data[j].xyz + data[3].xyz, 0);
        data[j+1u] = vec4f(r * data[j+1u].xyz, 0);
        data[j+2u] = vec4f(r * data[j+2u].xyz, 0);
        data[j+3u] = vec4f(r * data[j+3u].xyz, 0);
    }
    data[k + 2u].z = data[2].x;
}

@compute @workgroup_size(64)
fn gaps(@builtin(global_invocation_id) id: vec3u) {
    if stump() || data[2].y <= 0.0 || id.y >= u32(data[0].x) { return; }
    let k = limb(id.y);
    let n = u32(data[k + 2u].x);
    if id.x >= n { return; }
    let u = f32(id.x) / f32(n - 1u);
    var y = 3e38;
    for (var i = 0u; i < SIDES; i++) {
        y = min(y, point(k, u, f32(i) / f32(SIDES) * TAU).y);
    }
    data[support_at(id.y * 512u + id.x)].x = max(0.0, y);
}

@compute @workgroup_size(1)
fn sag() {
    let amount = data[2].y;
    if stump() || amount <= 0.0 { return; }
    for (var i = 0u; i < u32(data[0].x); i++) {
        let k = limb(i);
        let n = u32(data[k + 2u].x);
        let radius = max(1u, n / 16u);
        let up = data[frame_at(k,0u)+2u].xyz;
        let parent = u32(data[k].y);
        var attach = 0.0;
        if parent > 0u {
            let p = limb(parent - 1u);
            let last = u32(data[p + 2u].x) - 1u;
            let x = saturate(data[k].z) * f32(last);
            let j = min(u32(x), last - 1u);
            let a = data[frame_at(p,j)].w;
            attach = a + (data[frame_at(p,j+1u)].w - a) * (x - f32(j));
        }
        for (var j = 0u; j < n; j++) {
            let a = max(j,radius) - radius;
            let b = min(n,j + radius + 1u);
            var sum = 0.0;
            for (var t = a; t < b; t++) { sum += data[support_at(i*512u+t)].x; }
            var drop = amount * (sum / f32(b-a));
            if parent > 0u { drop = attach + (drop - attach) * smoothstep(0.0,0.5,f32(j)/f32(n-1u)); }
            let at = frame_at(k,j);
            data[at] = vec4f(data[at].xyz - UP * drop, drop);
        }
        transport(k, up);
    }
}

@compute @workgroup_size(64)
fn lift(@builtin(local_invocation_index) lane: u32) {
    let count = select(0u, u32(data[8].x), !stump() && data[7].w == 0.0);
    let main = min(count, (u32(data[FIRST+4u].x) + 5u) * SIDES);
    let main_low = -height(lane,-UP,main);
    let all_low = -height(lane,-UP,count);
    let amount = main_low + (all_low - main_low) * (1.0 - data[2].y);
    if count == 0u { return; }
    if lane == 0u { data[3].y -= amount; }
    for (var i = 0u; i < u32(data[0].x); i++) {
        let k = limb(i);
        for (var j = lane; j < u32(data[k+2u].x); j += 64u) {
            data[frame_at(k,j)].y -= amount;
        }
    }
}
