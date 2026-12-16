// All positions and cell sizes are in the specimen's local frame. Reserve
// ordered zero for a sample without a covering triangle.
@group(0) @binding(0) var<storage,read_write> grid: array<atomic<u32>,8>;
@group(0) @binding(1) var<storage,read> positions: array<f32>;
@group(0) @binding(2) var<storage,read> indices: array<u32>;
@group(0) @binding(3) var<storage,read_write> samples: array<atomic<u32>>;
@group(0) @binding(4) var<uniform> cell: f32;

fn encode(x: f32) -> u32 {
    let bits = bitcast<u32>(x);
    return bits ^ select(0x80000000u,0xffffffffu,bits >= 0x80000000u);
}
fn decode(x: u32) -> f32 {
    return bitcast<f32>(x ^ select(0xffffffffu,0x80000000u,x >= 0x80000000u));
}
fn position(index: u32) -> vec3f {
    let i = index * 3u;
    return vec3f(positions[i],positions[i + 1u],positions[i + 2u]);
}

@compute @workgroup_size(64)
fn measure(@builtin(global_invocation_id) id: vec3u, @builtin(num_workgroups) groups: vec3u) {
    for (var i = id.x; i < arrayLength(&positions) / 3u; i += groups.x * 64u) {
        let p = position(i);
        atomicMax(&grid[0],encode(-p.x));
        atomicMax(&grid[1],encode(-p.z));
        atomicMax(&grid[2],encode(p.x));
        atomicMax(&grid[3],encode(p.z));
    }
}

@compute @workgroup_size(1)
fn layout_grid() {
    for (var i = 0u; i < 2u; i++) {
        let lo = -decode(atomicLoad(&grid[i]));
        let hi = decode(atomicLoad(&grid[2u + i]));
        atomicStore(&grid[4u + i],u32(ceil((hi - lo) / cell)) + 1u);
        atomicStore(&grid[6u + i],bitcast<u32>(lo));
    }
}

fn perp_dot(a: vec2f,b: vec2f) -> f32 { return a.x * b.y - a.y * b.x; }

// A workgroup owns the clipped XZ rectangle of one triangle at a time.
// Specimen grids include both ends of the lattice. A centred field samples
// texel centres and uses signed edge weights in texel space.
fn triangle(a: vec3f, b: vec3f, c: vec3f, dims: vec2u, origin: vec2f,
    step: f32, lane: u32, centred: bool) {
    let first = max(vec2f(0.0),ceil((min(a.xz,min(b.xz,c.xz)) - origin) / step));
    let last = min(vec2f(dims - 1u),floor((max(a.xz,max(b.xz,c.xz)) - origin) / step));
    let area = perp_dot(b.xz - a.xz,c.xz - a.xz);
    if any(first > last) || abs(area) < select(1e-12,1e-9,centred) { return; }
    let extent = vec2u(last - first) + 1u;
    for (var j = lane; j < extent.x * extent.y; j += 64u) {
        let xy = vec2u(first) + vec2u(j % extent.x, j / extent.x);
        let p = origin + vec2f(xy) * step;
        var height: f32;
        if centred {
            let w = vec3f(perp_dot(c.xz - b.xz,p - b.xz),
                perp_dot(a.xz - c.xz,p - c.xz),perp_dot(b.xz - a.xz,p - a.xz));
            if any(w * sign(area) < vec3f(-1e-4 * abs(area))) { continue; }
            height = (w.x * a.y + w.y * b.y + w.z * c.y) / area;
        } else {
            let u = perp_dot(p - a.xz,c.xz - a.xz) / area;
            let v = perp_dot(b.xz - a.xz,p - a.xz) / area;
            let w = 1.0 - u - v;
            if min(w,min(u,v)) < -1e-5 { continue; }
            height = w*a.y + u*b.y + v*c.y;
        }
        if (bitcast<u32>(height) & 0x7fffffffu) <= 0x7f800000u {
            atomicMax(&samples[xy.y * dims.x + xy.x],encode(height));
        }
    }
}

@compute @workgroup_size(64)
fn raster(@builtin(workgroup_id) group: vec3u, @builtin(local_invocation_index) lane: u32,
    @builtin(num_workgroups) groups: vec3u) {
    let dims = vec2u(atomicLoad(&grid[4]),atomicLoad(&grid[5]));
    let origin = bitcast<vec2f>(vec2u(atomicLoad(&grid[6]),atomicLoad(&grid[7])));
    for (var i = group.x; i < arrayLength(&indices) / 3u; i += groups.x) {
        let ids = vec3u(indices[3u*i],indices[3u*i + 1u],indices[3u*i + 2u]);
        if any(ids >= vec3u(arrayLength(&positions) / 3u)) { continue; }
        triangle(position(ids.x),position(ids.y),position(ids.z),dims,origin,cell,lane,false);
    }
}

struct Field {
    size: vec2f,
    dims: vec2u,
    stride: u32,
    indexed: u32,
    hole: f32,
    count: u32,
}
@group(0) @binding(5) var<uniform> field: Field;

fn to_texels(index: u32) -> vec3f {
    let p = position(index);
    let scale = vec2f(field.dims) / max(field.size,vec2f(1e-6));
    let at = (p.xz + field.size * 0.5) * scale - 0.5;
    return vec3f(at.x,p.y,at.y);
}

@compute @workgroup_size(64)
fn raster_field(@builtin(workgroup_id) group: vec3u, @builtin(local_invocation_index) lane: u32,
    @builtin(num_workgroups) groups: vec3u) {
    for (var i = group.x; i < field.count; i += groups.x) {
        let base = i * field.stride;
        var ids = vec3u(base,base + 1u,base + 2u);
        if field.indexed != 0u {
            ids = vec3u(indices[base],indices[base + 1u],indices[base + 2u]);
        }
        if any(ids >= vec3u(arrayLength(&positions) / 3u)) { continue; }
        triangle(to_texels(ids.x),to_texels(ids.y),to_texels(ids.z),field.dims,
            vec2f(0.0),1.0,lane,true);
    }
}

@compute @workgroup_size(64)
fn resolve(@builtin(global_invocation_id) id: vec3u,@builtin(num_workgroups) groups: vec3u) {
    for (var i = id.x; i < arrayLength(&samples); i += groups.x * 64u) {
        let value = atomicLoad(&samples[i]);
        atomicStore(&samples[i],select(bitcast<u32>(decode(value)),0x7fc00000u,value == 0u));
    }
}

@compute @workgroup_size(64)
fn resolve_field(@builtin(global_invocation_id) id: vec3u,@builtin(num_workgroups) groups: vec3u) {
    for (var i = id.x; i < arrayLength(&samples); i += groups.x * 64u) {
        let value = max(atomicLoad(&samples[i]),encode(field.hole));
        atomicStore(&samples[i],bitcast<u32>(decode(value)));
    }
}
