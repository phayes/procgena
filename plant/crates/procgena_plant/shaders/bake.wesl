// Raw samples come from the Ground and Mask callbacks. Slopes, holes,
// coverage and exact disc versus texel rejection are evaluated here.
struct Grid {
    size: vec2f,
    columns: u32,
    rows: u32,
    first: u32,
    count: u32,
    max_slope: f32,
    padding: u32,
}
struct Texel {
    height: u32,
    density: atomic<u32>,
}
@group(0) @binding(0) var<uniform> grid: Grid;
@group(0) @binding(1) var<storage,read> samples: array<vec4f>;
@group(0) @binding(2) var<storage,read_write> result: array<Texel>;
@group(0) @binding(3) var<storage,read> discs: array<vec4f>;

@compute @workgroup_size(64)
fn bake(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= grid.columns || id.y >= grid.count { return; }
    let i = id.y * grid.columns + id.x;
    let s = samples[i];
    let valid = (bitcast<u32>(s.x) & 0x7fffffffu) < 0x7f800000u;
    let slope = clamp(grid.max_slope,0.0,90.0);
    let steep = slope < 90.0 && length(s.yz) > tan(radians(slope));
    let invalid_mask = (bitcast<u32>(s.w) & 0x7fffffffu) > 0x7f800000u;
    result[i].height = select(0x7fc00000u,bitcast<u32>(s.x),valid);
    let density = select(0.0,saturate(s.w),valid && !steep && !invalid_mask);
    atomicStore(&result[i].density,bitcast<u32>(density));
}

// One group per footprint, striding over only its clipped bounding box.
// Overlapping footprints can clear the same texel concurrently.
@compute @workgroup_size(64)
fn exclude(@builtin(workgroup_id) group: vec3u, @builtin(num_workgroups) count: vec3u,
    @builtin(local_invocation_index) lane: u32) {
    let cell = grid.size / vec2f(f32(grid.columns),f32(grid.rows));
    for (var i = group.x; i < arrayLength(&discs); i += count.x) {
        let d = discs[i];
        if d.z <= 0.0 { continue; }
        let centre = d.xy + grid.size * 0.5;
        let first = max(vec2f(0,f32(grid.first)),floor((centre - d.z) / cell));
        let last = min(vec2f(f32(grid.columns - 1u),f32(grid.first + grid.count - 1u)),
            floor((centre + d.z) / cell));
        if any(last < first) { continue; }
        let extent = vec2u(last - first) + 1u;
        for (var j = lane; j < extent.x * extent.y; j += 64u) {
            let xy = vec2u(first) + vec2u(j % extent.x, j / extent.x);
            let lo = vec2f(xy) * cell;
            let delta = clamp(centre,lo,lo + cell) - centre;
            if dot(delta,delta) < d.z * d.z {
                atomicStore(&result[(xy.y - grid.first) * grid.columns + xy.x].density,0u);
            }
        }
    }
}
