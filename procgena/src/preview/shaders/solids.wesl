// Prepares a Biome's solid copies for drawing. `seat` puts them on the
// ground of a window once. `choose` then picks each copy's level of detail
// for one frame. A transform whose last element is 0 is not drawn.

struct Ground {
    // Steps between samples per metre, and the height of the origin.
    scale: f32,
    origin: f32,
    // Samples along each axis.
    side: u32,
    runs: u32,
    rows: u32,
}

// Keep in step with `SeatRun` in tiles.rs.
struct Run {
    low: vec2f,
    high: vec2f,
    offset: vec2f,
    fraction: vec2f,
    cell: vec2i,
    source: u32,
    first: u32,
    sink: f32,
    pad_a: u32,
    pad_b: u32,
    pad_c: u32,
}

@group(0) @binding(0) var<uniform> ground: Ground;
@group(0) @binding(1) var<storage, read> runs: array<Run>;
@group(0) @binding(2) var<storage, read> heights: array<f32>;
// Three axes and a root for each copy.
@group(0) @binding(3) var<storage, read> solids: array<f32>;
@group(0) @binding(4) var<storage, read_write> seats: array<mat4x4f>;

fn triple(i: u32) -> vec3f {
    return vec3f(solids[i], solids[i + 1u], solids[i + 2u]);
}

// The height of the survey's triangles, as in `Survey::height`. The last
// row and column belong to the cells before them.
fn height(run: Run, xz: vec2f) -> f32 {
    let pos = run.fraction + xz * ground.scale;
    let whole = floor(pos);
    let step = run.cell + vec2i(whole);
    let cell = clamp(step, vec2i(0), vec2i(i32(ground.side) - 2));
    let t = pos - whole + vec2f(step - cell);
    let a = u32(cell.x) + u32(cell.y) * ground.side;
    let b = a + ground.side;
    if t.x + t.y <= 1. {
        return dot(vec3f(heights[a], heights[a + 1u], heights[b]),
            vec3f(1. - t.x - t.y, t.x, t.y));
    }
    return dot(vec3f(heights[b + 1u], heights[b], heights[a + 1u]),
        vec3f(t.x + t.y - 1., 1. - t.x, 1. - t.y));
}

@compute @workgroup_size(64)
fn seat(@builtin(global_invocation_id) id: vec3u) {
    let row = id.x;
    if row >= ground.rows { return; }

    // Find the last run that starts at or before this row.
    var lo = 0u;
    var hi = ground.runs;
    while hi - lo > 1u {
        let middle = (lo + hi) / 2u;
        if runs[middle].first <= row { lo = middle; } else { hi = middle; }
    }
    let run = runs[lo];

    // Leave out a copy outside the window, or on its edge.
    let at = 12u * (run.source + row - run.first);
    let root = triple(at + 9u).xz;
    let inside = all(root > run.low) && all(root < run.high);
    let xz = run.offset + root;
    var y = 0.;
    if inside { y = height(run, root) - run.sink - ground.origin; }
    seats[row] = mat4x4f(
        vec4f(triple(at), 0.),
        vec4f(triple(at + 3u), 0.),
        vec4f(triple(at + 6u), 0.),
        vec4f(xz.x, y, xz.y, select(0., 1., inside)),
    );
}

// Keep in step with `Look` in solids.rs.
struct Look {
    // The view's right and up axes, and how far it is panned along them.
    right: vec4f,
    up: vec4f,
    // Half of the viewport in metres.
    edge: vec2f,
    // The specimen's longest side in pixels and its diagonal in metres, at
    // scale 1.
    pixels: f32,
    diagonal: f32,
    // The size in pixels at which meshes start to replace the far level.
    start: f32,
    // Whether a simplified mesh comes before the full one.
    reduced: u32,
    first: u32,
    count: u32,
    // The first word of the draws of both meshes in `draws`.
    args: u32,
    // Where a perspective camera stands, and the distance at which the sizes
    // above hold. Zero for parallel rays.
    eye: vec4f,
}

@group(0) @binding(5) var<uniform> look: Look;
@group(0) @binding(6) var<storage, read> seated: array<mat4x4f>;
// The same rows as `seated`, with a weight for those that are fading.
@group(0) @binding(7) var<storage, read_write> distant: array<mat4x4f>;
// Only the copies to draw, from `look.first` on.
@group(0) @binding(8) var<storage, read_write> lower: array<mat4x4f>;
@group(0) @binding(9) var<storage, read_write> full: array<mat4x4f>;
// Four words for each draw: vertices, instances, first vertex and first
// instance.
@group(0) @binding(10) var<storage, read_write> draws: array<atomic<u32>>;

fn smooth_step(t: f32) -> f32 {
    let u = clamp(t, 0., 1.);
    return u * u * (3. - 2. * u);
}

fn draw_lower(copy: mat4x4f, fade: f32) {
    let i = look.first + atomicAdd(&draws[look.args + 1u], 1u);
    lower[i] = faded(copy, fade);
}

fn draw_full(copy: mat4x4f, fade: f32) {
    let i = look.first + atomicAdd(&draws[look.args + 5u], 1u);
    full[i] = faded(copy, fade);
}

fn faded(copy: mat4x4f, fade: f32) -> mat4x4f {
    var m = copy;
    m[0].w = fade;
    return m;
}

@compute @workgroup_size(64)
fn choose(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= look.count { return; }
    let row = look.first + id.x;
    let copy = seated[row];
    var hidden = copy;
    hidden[3].w = 0.;

    // Leave room for the entire specimen beyond each viewport edge.
    let root = copy[3].xyz - look.eye.xyz;
    var p = vec2f(dot(root, look.right.xyz) + look.right.w,
        look.up.w - dot(root, look.up.xyz));
    let scale = length(copy[0].xyz);
    let reach = look.diagonal * scale;

    // In perspective, things closer to the camera are larger. Measure copies
    // around the camera as if they were in front of it.
    var larger = 1.;
    var behind = false;
    if look.eye.w > 0. {
        let ahead = dot(root, cross(look.up.xyz, look.right.xyz));
        larger = look.eye.w / max(ahead, 0.02 * look.eye.w);
        behind = ahead < -reach;
        p *= larger;
    }
    if copy[3].w == 0. || behind || any(abs(p) > look.edge + reach * larger) {
        distant[row] = hidden;
        return;
    }

    // Close to the camera, the full mesh replaces the simplified one.
    let pixels = look.pixels * scale * larger;
    if look.reduced != 0u && pixels > 176. {
        let weight = smooth_step((pixels - 176.) / 64.);
        if weight < 1. { draw_lower(copy, -weight); }
        if weight > 0. { draw_full(copy, select(0., weight, weight < 1.)); }
        distant[row] = hidden;
        return;
    }

    // Further away, meshes replace the far level.
    let weight = smooth_step((pixels - look.start) / 32.);
    let fade = select(0., weight, weight < 1.);
    if weight > 0. {
        if look.reduced != 0u { draw_lower(copy, fade); } else { draw_full(copy, fade); }
    }
    distant[row] = select_copy(hidden, faded(copy, fade), weight < 1.);
}

fn select_copy(no: mat4x4f, yes: mat4x4f, pick: bool) -> mat4x4f {
    if pick { return yes; }
    return no;
}
