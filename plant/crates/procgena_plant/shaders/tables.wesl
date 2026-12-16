// Linked after the crown primitives used by the Studio and Bevy generators.
fn bits_to_unit(h: u32) -> f32 { return f32(h >> 8u) * (1.0 / 16777216.0); }
fn hash_pair(a: u32,b: u32) -> u32 { return crown_hash(a ^ crown_hash(b)); }

@group(0) @binding(0) var<storage,read_write> tile: array<u32>;
@group(0) @binding(1) var<storage,read_write> clumps: array<u32>;
@group(0) @binding(2) var<storage,read_write> tufts: array<u32>;
@group(0) @binding(3) var<storage,read_write> values: array<f32>;
@group(0) @binding(4) var<storage,read_write> extrema: array<atomic<u32>,2>;
@group(0) @binding(5) var<storage,read_write> gust: array<u32>;

var<workgroup> points: array<vec2f,1024>;
var<workgroup> candidates: array<vec2f,12>;
var<workgroup> distances: array<f32,96>;

// Mitchell's progressive best-candidate tile. The ordered PCG stream and
// first-winner tie rule match every prefix of the original placement table.
@compute @workgroup_size(96)
fn blue_noise(@builtin(local_invocation_index) lane: u32) {
    var rng = 0x6b8a3a00u;
    for (var i = 0u; i < 1024u; i++) {
        if lane == 0u {
            for (var j = 0u; j < 12u; j++) {
                rng = crown_hash(rng);
                let x = bits_to_unit(rng);
                rng = crown_hash(rng);
                candidates[j] = vec2f(x,bits_to_unit(rng));
            }
        }
        workgroupBarrier();
        let candidate = candidates[lane / 8u];
        var nearest = 3e38;
        for (var k = lane % 8u; k < i; k += 8u) {
            let delta = abs(points[k] - candidate);
            let d = min(delta,1.0 - delta);
            nearest = min(nearest,dot(d,d));
        }
        distances[lane] = nearest;
        workgroupBarrier();
        if lane == 0u {
            var best = -1.0;
            var p = vec2f(0);
            for (var j = 0u; j < 12u; j++) {
                var score = 3e38;
                for (var k = 0u; k < 8u; k++) { score = min(score,distances[8u*j + k]); }
                if score > best { best = score; p = candidates[j]; }
            }
            points[i] = p;
            let q = vec2u(floor(p * 65536.0 + 0.5)) & vec2u(0xffffu);
            tile[i] = q.x | (q.y << 16u);
        }
        workgroupBarrier();
    }
}

fn feature(index: u32, salt: u32) -> u32 {
    let p = (vec2f(f32(index % 256u),f32(index / 256u)) + 0.5) / 4.0;
    let cell = floor(p);
    var nearest = 3e38;
    var id = 0u;
    var offset = vec2f(0);
    for (var z = -1i; z <= 1i; z++) {
        for (var x = -1i; x <= 1i; x++) {
            let neighbour = cell + vec2f(f32(x),f32(z));
            let wrapped = vec2u(vec2i(neighbour)) & vec2u(63u);
            let key = hash_pair(wrapped.x,wrapped.y) ^ salt;
            let delta = neighbour + vec2f(bits_to_unit(key),crown_unit(key)) - p;
            let d = dot(delta,delta);
            if d < nearest {
                nearest = d;
                id = key;
                offset = delta;
            }
        }
    }
    if salt == 0u { return crown_hash(id ^ 0xc1u) >> 26u; }
    let packed = vec2u(floor(saturate(offset / 4.0 + 0.5) * 255.0 + 0.5));
    return packed.x | (packed.y << 8u) | ((crown_hash(id ^ 0x3cu) >> 24u) << 16u);
}

@compute @workgroup_size(64)
fn features(@builtin(global_invocation_id) id: vec3u) {
    var word = 0u;
    for (var j = 0u; j < 4u; j++) {
        let index = id.x * 4u + j;
        word |= feature(index,0u) << (j * 8u);
        tufts[index] = feature(index,0x7f4a7c15u);
    }
    clumps[id.x] = word;
}

fn lattice(x: u32,y: u32,n: u32,octave: u32) -> f32 {
    return bits_to_unit(hash_pair(hash_pair(x % n,y % n),octave));
}

@compute @workgroup_size(64)
fn gust_values(@builtin(global_invocation_id) id: vec3u) {
    let uv = vec2f(f32(id.x % 256u),f32(id.x / 256u)) / 256.0;
    var value = 0.0;
    for (var j = 0u; j < 3u; j++) {
        let n = 4u << j;
        let p = uv * f32(n);
        let h = vec2u(p);
        let t = fract(p);
        let w = t*t*(3.0 - 2.0*t);
        let a = lattice(h.x,h.y,n,j) * (1.0 - w.x) + lattice(h.x+1u,h.y,n,j) * w.x;
        let b = lattice(h.x,h.y+1u,n,j) * (1.0 - w.x) + lattice(h.x+1u,h.y+1u,n,j) * w.x;
        value += (a * (1.0 - w.y) + b * w.y) * array<f32,3>(0.6,0.28,0.12)[j];
    }
    values[id.x] = value;
    atomicMax(&extrema[0],~bitcast<u32>(value));
    atomicMax(&extrema[1],bitcast<u32>(value));
}

@compute @workgroup_size(64)
fn gust_pixels(@builtin(global_invocation_id) id: vec3u) {
    let lo = bitcast<f32>(~atomicLoad(&extrema[0]));
    let hi = bitcast<f32>(atomicLoad(&extrema[1]));
    let span = max(hi-lo,1e-6);
    var word = 0u;
    for (var j = 0u; j < 4u; j++) {
        let v = values[id.x * 4u + j];
        word |= u32(floor((v - lo) / span * 255.0 + 0.5)) << (j * 8u);
    }
    gust[id.x] = word;
}

struct Request {
    config: vec4f,
    seed: u32,
    share: f32,
}
@group(0) @binding(6) var<uniform> request: Request;
@group(0) @binding(7) var<storage,read_write> crowns: array<vec4f>;

@compute @workgroup_size(64)
fn crown_query(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= arrayLength(&crowns) { return; }
    let c = crown_at(request.seed,id.x,request.config);
    crowns[id.x] = vec4f(c.offset,bitcast<f32>(c.seed),c.facing);
}

@compute @workgroup_size(1)
fn accent_query() {
    crowns[0].x = f32(crown_unit(request.seed ^ 0x2c1b3c6du) < request.share);
}
