import package::copies::{Copy, Site, overlaps};
import package::sample::Sample;

// Exact 1/256 m positions relative to a nearby split world origin. Cell
// coordinates are absolute signed integers, including across the origin.
struct Plan {
    size: vec2u,
    seed: u32,
    chance: u32,
    first: vec2i,
    corner: vec2i,
    cell: i32,
    stride: i32,
    neighbours: i32,
    last_round: u32,
    window: vec4i,
    own: vec4i,
    emit: vec4i,
    shift: vec2f,
    total: f32,
    clearance: i32,
    bucket: vec2i,
    buckets: vec2i,
    bin_size: i32,
    edges: u32,
    mode: u32,
    weight: f32,
    accepted: u32,
    required: u32,
    excluded: u32,
    pitch: u32,
    grid_origin: vec2f,
    grid_step: f32,
    points: u32,
    // Native terrain's density nodes: first corner and spacing, in 1/256 m.
    nodes: vec2i,
    node_step: i32,
    // The most candidates there is room for.
    capacity: u32,
    // Offset from the barrier index origin to the tile origin.
    base: vec2i,
    // Largest disc radius and the first disc number this layer ignores.
    largest: i32,
    seen: i32,
    // Number of validity flags after the densities, one per shared square.
    marks: u32,
}

struct Species {
    stream: u32,
    variants: u32,
    density: f32,
    spacing: i32,
    size: vec2f,
    radius: f32,
    slope: f32,
    lean: f32,
    conform: f32,
    sink: f32,
    clustering: f32,
    // Clustering patch holding the local origin, the origin's offset in it
    // and the patch width, both in 1/256 m.
    patch_cell: vec2i,
    patch_rest: vec2i,
    patch_size: i32,
    pad: u32,
}

struct Batch {
    requested: atomic<u32>,
    committed: atomic<u32>,
    // Number of passes completed in order (candidates, number, qualify,
    // commit). A count below four signals an interrupted batch.
    done: u32,
    kept: array<u32>,
}

@group(0) @binding(0) var<uniform> p: Plan;
@group(0) @binding(1) var<storage, read> species: array<Species>;
// The shared layout stores region edges, then the range of discs in each
// bin, then each disc's centre, radius and number.
@group(0) @binding(2) var<storage, read> barriers: array<vec4i>;
@group(0) @binding(3) var<storage, read_write> sites: array<Site>;
// Before terrain evaluation, x and z metres, mask, live. Opaque providers
// return height, two slopes and mask. Native terrain stays on the GPU.
@group(0) @binding(4) var<storage, read_write> probes: array<vec4f>;
@group(0) @binding(5) var<storage, read_write> batch: Batch;
@group(0) @binding(6) var<storage, read_write> copies: array<Copy>;
@group(0) @binding(7) var<storage, read> terrain: array<Sample>;
@group(0) @binding(8) var<storage, read> weights: array<f32>;

// Keeps the choice of a copy's specimen apart from the draws for its place.
const SLOT_SALT = 0x510e527fu;

fn pcg(x: u32) -> u32 {
    let s = x * 747796405u + 2891336453u;
    let word = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u;
    return (word >> 22u) ^ word;
}
fn pcg2(a: u32, b: u32) -> u32 { return pcg(a ^ pcg(b)); }
fn key(c: vec2i) -> u32 { return pcg2(bitcast<u32>(c.x), bitcast<u32>(c.y)); }
fn unit(h: u32, salt: u32) -> f32 { return f32(pcg(h ^ salt) >> 8u) / 16777216.; }

// Which of `slots` specimens a copy shows. When the number of slots changes,
// only copies whose slot appears or disappears change theirs. Gives the same
// slot as `choose_slot` in procgena_core's src/slot.rs: keep the two in step.
fn choose_slot(key: u32, slots: u32) -> u32 {
    var best = 0u;
    var highest = pcg(key ^ pcg(0u));
    for (var slot = 1u; slot < slots; slot++) {
        let score = pcg(key ^ pcg(slot));
        if score > highest {
            best = slot;
            highest = score;
        }
    }
    return best;
}

// Multiply a 24-bit draw by the full cell width without truncating high bits.
fn jitter(x: u32) -> i32 {
    let r = pcg(x) >> 8u;
    let size = u32(p.cell);
    return i32(((r >> 12u) * size + (((r & 4095u) * size) >> 12u)) >> 12u);
}
fn in_rect(a: vec2i, rect: vec4i) -> bool { return all(a >= rect.xy) && all(a < rect.zw); }

// Integer division rounded down, for a positive divisor.
fn floor_div(a: vec2i, b: i32) -> vec2i {
    return (a - select(vec2i(0), vec2i(b - 1), a < vec2i(0))) / b;
}

fn noise_patch(entry: Species, at: vec2i) -> f32 {
    let spot = entry.patch_rest + at;
    let step = floor_div(spot, entry.patch_size);
    let c = entry.patch_cell + step;
    let rest = vec2f(spot - step * entry.patch_size) / f32(entry.patch_size);
    let t = smoothstep(vec2f(0.), vec2f(1.), rest);
    let a = mix(unit(key(c), entry.stream), unit(key(c + vec2i(1,0)), entry.stream), t.x);
    let b = mix(unit(key(c + vec2i(0,1)), entry.stream), unit(key(c + 1), entry.stream), t.x);
    return mix(a, b, t.y);
}

fn blocked(at: vec2i, radius: i32) -> bool {
    if p.bin_size == 0 { return false; }
    let centre = at + p.base;
    let reach = radius + p.largest;
    let far = centre + reach - p.bucket;
    if any(far < vec2i(0)) { return false; }
    let lo = max(centre - reach - p.bucket, vec2i(0)) / p.bin_size;
    let hi = min(far / p.bin_size, p.buckets - 1);
    for (var y = lo.y; y <= hi.y; y++) {
        for (var x = lo.x; x <= hi.x; x++) {
            let span = barriers[p.edges + u32(y * p.buckets.x + x)].xy;
            for (var i = span.x; i < span.y; i++) {
                let other = barriers[i];
                // Excluded discs (-1) come first, then discs in order.
                // Stop at the first disc numbered p.seen or higher.
                if other.w >= p.seen { break; }
                if overlaps(centre - other.xy, radius + other.z) { return true; }
            }
        }
    }
    return false;
}

// Exact signed product: high word, then low word.
fn wide(a: i32, b: i32) -> vec2u {
    let x = u32(abs(a));
    let y = u32(abs(b));
    let low = (x & 0xffffu) * (y & 0xffffu);
    let mid = (x >> 16u) * (y & 0xffffu) + (low >> 16u);
    let other = (x & 0xffffu) * (y >> 16u) + (mid & 0xffffu);
    let high = (x >> 16u) * (y >> 16u) + (mid >> 16u) + (other >> 16u);
    let product = vec2u(high, (other << 16u) | (low & 0xffffu));
    if (a < 0) == (b < 0) { return product; }
    return vec2u(~product.x + select(0u, 1u, product.y == 0u), ~product.y + 1u);
}

// Even-odd test in 1/256 m. Exact, so a spot on a shared edge belongs to the
// same region in every request.
fn inside_region(local: vec2i) -> bool {
    if p.edges == 0u { return true; }
    let at = local + p.base;
    var inside = false;
    for (var i = 0u; i < p.edges; i++) {
        let edge = barriers[i];
        if (edge.y > at.y) == (edge.w > at.y) { continue; }
        // Read every edge upwards, whichever way its region lists it.
        let up = edge.w > edge.y;
        let a = select(edge.zw, edge.xy, up);
        let b = select(edge.xy, edge.zw, up);
        let left = wide(at.x - a.x, b.y - a.y);
        let right = wide(at.y - a.y, b.x - a.x);
        let below = bitcast<i32>(left.x) < bitcast<i32>(right.x);
        if below || (left.x == right.x && left.y < right.y) { inside = !inside; }
    }
    return inside;
}

fn coords(i: u32) -> vec2i { return vec2i(i32(i % p.size.x), i32(i / p.size.x)); }
fn count() -> u32 { return p.size.x * p.size.y; }

// Check every shared square before marking the batch complete. An earlier
// request may have left a square unwritten.
fn weighed() -> bool {
    let end = arrayLength(&weights);
    for (var i = end - p.marks; i < end; i++) {
        if weights[i] != 1. { return false; }
    }
    return true;
}

// Reset probes before reusing the previous tile's buffers.
@compute @workgroup_size(64)
fn vacate(@builtin(global_invocation_id) gid: vec3u) {
    if gid.x < arrayLength(&probes) { probes[gid.x] = vec4f(0.); }
}

@compute @workgroup_size(64)
fn candidates(@builtin(global_invocation_id) gid: vec3u) {
    let i = gid.x;
    if i == 0u && weighed() { batch.done = 1u; }
    // Later passes read the entire last workgroup, including unused sites.
    if i < arrayLength(&sites) { sites[i] = Site(); }
    if i >= count() { return; }
    // Nested quadtree representatives keep distant previews stable on pan.
    var cell = p.first + coords(i) * p.stride;
    for (var half_width = p.stride / 2; half_width > 0; half_width /= 2) {
        let choice = pcg2(p.seed ^ u32(half_width), key(cell));
        cell += vec2i(i32(choice & 1u), i32((choice >> 1u) & 1u)) * half_width;
    }
    let corner = p.corner + (cell - p.first) * p.cell;
    if !in_rect(corner, p.window) { return; }
    let h = pcg2(p.seed, key(cell));
    let rank = pcg(h ^ 0x1b56c4e9u) >> 8u;
    if rank >= p.chance { return; }
    let at = corner + vec2i(jitter(h ^ 0x68e31da4u), jitter(h ^ 0xb5297a4du));
    if !inside_region(at) { return; }
    var draw = unit(h, 0x74387u) * p.total;
    var k = 0u;
    while k + 1u < arrayLength(&species) {
        draw -= species[k].density;
        if draw < 0. { break; }
        k++;
    }
    let entry = species[k];
    let hash = pcg2(entry.stream, key(cell));
    if unit(hash, 0x4352u) < entry.clustering && noise_patch(entry, at) < 0.45 { return; }
    let scale = entry.size.x + (entry.size.y - entry.size.x) * unit(hash, 0x532u);
    let extent = entry.radius * scale;
    let radius = i32(floor(extent * 256. + 0.5));
    sites[i] = Site(cell, at, rank, 0u, k + 1u, 0u, radius, entry.spacing, scale, extent);
}

// Assign a ground probe to each surviving candidate outside known footprints.
@compute @workgroup_size(64)
fn number(@builtin(global_invocation_id) gid: vec3u) {
    let i = gid.x;
    if i == 0u && batch.done == 1u { batch.done = 2u; }
    if i >= count() || sites[i].species == 0u { return; }
    let at = sites[i].at;
    if blocked(at, sites[i].radius) {
        sites[i].species = 0u;
        return;
    }
    // Compact the sparse probes. The lattice slot stays fixed for spacing,
    // and atomics never participate in random draws or ranks. The host sees
    // from the count when some had no room.
    let probe = atomicAdd(&batch.requested, 1u);
    if probe >= p.capacity {
        sites[i].species = 0u;
        return;
    }
    sites[i].probe = probe;
    probes[probe] = vec4f(vec2f(at) / 256., 1., 1.);
}

// A regional overview follows the same two triangles as the displayed patch.
fn survey(pos: vec2f) -> vec4f {
    let uv = (pos - p.grid_origin) / p.grid_step;
    if any(uv < vec2f(0.)) || any(uv >= vec2f(f32(p.pitch - 1u))) { return vec4f(0.); }
    let a = u32(uv.y) * p.pitch + u32(uv.x);
    let b = a + p.pitch;
    let t = fract(uv);
    var tri = vec3u(a, a + 1u, b);
    var bary = vec3f(1. - t.x - t.y, t);
    if t.x + t.y > 1. {
        tri = vec3u(b + 1u, b, a + 1u);
        bary = vec3f(t.x + t.y - 1., 1. - t);
    }
    var sample = vec4f(0.);
    for (var j = 0u; j < 3u; j++) {
        let s = terrain[tri[j]];
        let vertex = vec2f(f32(tri[j] % p.pitch), f32(tri[j] / p.pitch));
        let inside = inside_region(vec2i(round((p.grid_origin + vertex * p.grid_step) * 256.)));
        sample += vec4f(s.height, s.gradient, select(0., weights[tri[j]], inside)) * bary[j];
    }
    return sample;
}

fn sample_point(i: u32) -> vec4f {
    let pos = probes[i].xy;
    if p.mode == 0u { return probes[i]; }
    if p.mode == 1u { return vec4f(0., 0., 0., probes[i].z); }
    if p.mode == 2u { return survey(pos) * vec4f(1., 1., 1., probes[i].z); }
    let s = terrain[i];
    if (s.flags & p.required) != p.required || (s.flags & p.excluded) != 0u { return vec4f(0.); }
    var density = 0.;
    if p.pitch == 0u {
        density = select(0., p.weight, (p.accepted & (1u << s.landform)) != 0u);
    } else {
        // Blend the densities at the four surrounding grid nodes. The survey
        // may have skipped the landform at this candidate.
        // Probe positions are whole 1/256 m, so this conversion is exact.
        let offset = vec2i(pos * 256.) - p.nodes;
        let node = offset / p.node_step;
        let t = vec2f(offset - node * p.node_step) / f32(p.node_step);
        let a = u32(node.y) * p.pitch + u32(node.x);
        let b = a + p.pitch;
        let top = mix(weights[a], weights[a + 1u], t.x);
        let bottom = mix(weights[b], weights[b + 1u], t.x);
        density = mix(top, bottom, t.y);
    }
    return vec4f(s.height, s.gradient, density * probes[i].z);
}

@compute @workgroup_size(64)
fn qualify(@builtin(global_invocation_id) gid: vec3u) {
    let i = gid.x;
    if i == 0u && batch.done == 2u { batch.done = 3u; }
    if i >= count() || sites[i].species == 0u { return; }
    let probe = sites[i].probe;
    let sample = sample_point(probe);
    if any((bitcast<vec4u>(sample) & vec4u(0x7f800000u)) == vec4u(0x7f800000u)) { return; }
    let share = u32(floor(clamp(sample.w, 0., 1.) * 255. + 0.5));
    if sites[i].rank * 255u >= p.chance * share { return; }
    if degrees(atan(length(sample.yz))) > species[sites[i].species - 1u].slope { return; }
    sites[i].share = share;
    probes[probe] = sample;
    batch.kept[i] = 1u;
}

// The cross products fit in u32: a 24-bit rank and an 8-bit density.
// CellId compares the bit patterns of x then z as unsigned integers.
fn earlier(a: Site, b: Site) -> bool {
    let left = a.rank * b.share;
    let right = b.rank * a.share;
    if left != right { return left < right; }
    let x = bitcast<vec2u>(a.cell);
    let y = bitcast<vec2u>(b.cell);
    return x.x < y.x || (x.x == y.x && x.y < y.y);
}

fn free_space(i: u32, offset: u32) -> u32 {
    let site = sites[i];
    if site.share == 0u { return 0u; }
    let coord = coords(i);
    let lo = max(coord - p.neighbours, vec2i(0));
    let hi = min(coord + p.neighbours, vec2i(p.size) - 1);
    for (var y = lo.y; y <= hi.y; y++) {
        for (var x = lo.x; x <= hi.x; x++) {
            let j = u32(y) * p.size.x + u32(x);
            if batch.kept[offset + j] == 0u { continue; }
            let other = sites[j];
            let reach = max(max(site.spacing, other.spacing), site.radius + other.radius);
            if earlier(other, site) && overlaps(site.at - other.at, reach) { return 0u; }
        }
    }
    return 1u;
}

@compute @workgroup_size(64)
fn space_odd(@builtin(global_invocation_id) gid: vec3u) {
    if gid.x < count() { batch.kept[count() + gid.x] = free_space(gid.x, 0u); }
}
@compute @workgroup_size(64)
fn space_even(@builtin(global_invocation_id) gid: vec3u) {
    if gid.x < count() { batch.kept[gid.x] = free_space(gid.x, count()); }
}

fn multiply(a: vec4f, b: vec4f) -> vec4f {
    return vec4f(a.w * b.xyz + b.w * a.xyz + cross(a.xyz,b.xyz), a.w * b.w - dot(a.xyz,b.xyz));
}
fn turn(axis: vec3f, angle: f32) -> vec4f { return vec4f(axis * sin(angle * 0.5), cos(angle * 0.5)); }
fn rotate(q: vec4f, v: vec3f) -> vec3f { return v + 2. * cross(q.xyz, cross(q.xyz, v) + q.w * v); }

@compute @workgroup_size(64)
fn commit(@builtin(global_invocation_id) gid: vec3u) {
    let i = gid.x;
    if i == 0u && batch.done == 3u { batch.done = 4u; }
    if i >= count() || batch.kept[count() * p.last_round + i] == 0u || !in_rect(coords(i), p.emit) { return; }
    let site = sites[i];
    let corner = p.corner + (site.cell - p.first) * p.cell;
    let owned = in_rect(corner, p.own);
    if !owned && p.points == 0u { return; }
    let entry = species[site.species - 1u];
    let sample = probes[site.probe];
    let hash = pcg2(entry.stream, key(site.cell));
    let pos = vec2f(site.at) / 256. + p.shift;
    let tau = 6.283185307179586;
    var q = turn(vec3f(0.,1.,0.), unit(hash, 0x903u) * tau);
    if entry.lean > 0. {
        let angle = unit(hash, 0x913u) * tau;
        let axis = vec3f(cos(angle), 0., sin(angle));
        q = multiply(turn(axis, unit(hash, 0x914u) * entry.lean), q);
    }
    let slope = length(sample.yz);
    if entry.conform > 0. && slope > 0. {
        let axis = vec3f(-sample.z, 0., sample.y) / slope;
        q = multiply(turn(axis, atan(slope) * entry.conform), q);
    }
    let scale = site.scale;
    // The specimen depends on the copy's address alone.
    let variant = choose_slot(pcg(pcg2(p.seed, key(site.cell)) ^ SLOT_SALT), entry.variants);
    let slot = atomicAdd(&batch.committed, 1u);
    copies[slot] = Copy(site.cell, site.species, variant,
        vec4f(rotate(q,vec3f(scale,0.,0.)), pos.x),
        vec4f(rotate(q,vec3f(0.,scale,0.)), sample.x - entry.sink),
        vec4f(rotate(q,vec3f(0.,0.,scale)), pos.y),
        sample.yz, site.extent, u32(owned), site.at, site.radius + p.clearance, 0u);
}
