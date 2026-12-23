import package::stencil::{offset_at, probe_at};
import package::procgena_gradient::terrain_gradients;
import package::patches::{Patch, patch_shift};
import package::survey::Survey;
import nibe_gpu::noise::split::split_from_parts_2d;
import nibe_gpu::noise::gradient::{gradient_noise_cell, gradient_noise_cell_grad};
public import workgroup::context::WORKGROUP_SIZE;

struct Octave {
    cell: vec2i,
    fraction: vec2f,
    step: vec2f,
    seed: u32,
    weight: f32,
}
struct Band { first: u32, count: u32, norm: f32, amount: f32 }
struct Relief {
    bands: array<Band, 4>,
    offset: f32,
    erosion: f32,
    threshold: f32,
    stiffness: f32,
}
struct Zone {
    fade: f32, strip: f32, reach: f32, count: u32,
    edges: array<u32,16>,
}
struct Edge {
    first: u32, count: u32, knots: u32, intervals: u32,
    length: f32, ramp: f32, scale: u32, steps: u32,
    ends: vec2u, weights: vec2f,
}
struct Field {
    elevation: array<Band, 2>,
    relief: array<Relief, 2>,
    // Noise bands for the region lookup offsets in metres, x then z.
    warp: array<Band, 2>,
    tilt: vec2f,
    step: f32,
    stride: u32,
    blocks: u32,
    octaves: u32,
    bumps: u32,
    zone_count: u32,
    edge_count: u32,
    open_border: u32,
    stencil: f32,
    bump_base:u32, extent:f32,
    // When the grid supplies the heights used to measure ground shape,
    // margin gives the extra samples on each side, ring gives the probe
    // offset in grid steps, and sites counts the requested positions.
    // All three are zero for other layouts.
    margin:u32, ring:u32, sites:u32,
    // When margin is zero, each position has one height for the centre, five
    // with slope, or 13 with slope and landform.
    probes:u32, pad:u32,
    zones: array<Zone,2>,
    edges: array<Edge,16>,
}
struct Segment {
    start: vec2f, end: vec2f, direction: vec2f, length: f32, along: f32,
    first: u32, parts: u32, knot: u32, remainder: f32,
}
struct Block { origin: vec2f, tilt: f32, pad: f32 }
@group(0) @binding(0) var<storage, read> field: Field;
@group(0) @binding(1) var<storage, read> octaves: array<Octave>;
@group(0) @binding(2) var<storage, read> blocks: array<Block>;
@group(0) @binding(3) var<storage, read> positions: array<vec4f>;
@group(0) @binding(4) var<storage, read_write> heights: array<vec2f>;
@group(0) @binding(5) var<storage, read> segments: array<Segment>;
@group(0) @binding(6) var<storage, read_write> profile: array<f32>;
@group(0) @binding(7) var<storage, read> scales: array<array<vec4f,2>>;
// Blended ground uses a table of distinct terrains, each block's list of
// region candidates, and their blend widths and bisectors.
@group(0) @binding(8) var<storage, read> reliefs: array<Relief>;
@group(0) @binding(9) var<storage, read> lists: array<u32>;
@group(0) @binding(10) var<storage, read> pairs: array<vec4f>;
@group(0) @binding(12) var<storage, read_write> survey: array<Survey>;

fn band(b: Band, block: u32, p: vec2f, erosion: f32, ridge: bool) -> f32 {
    if b.count == 0u { return 0.; }
    var sum = 0.;
    var prev = 1.;
    var slope = vec2f(0.);
    for (var i = 0u; i < b.count; i++) {
        let o = octaves[field.octaves * block + b.first + i];
        let q = split_from_parts_2d(o.cell,
            o.fraction + (p.x * o.step + p.y * vec2f(-o.step.y, o.step.x)));
        let g = terrain_gradients(q.cell, o.seed);
        if erosion > 0. {
            let a = gradient_noise_cell_grad(q.fraction, g);
            slope += a.yz * o.weight;
            sum += o.weight * a.x / (1. + erosion * dot(slope, slope));
        } else {
            let value = gradient_noise_cell(q.fraction, g);
            if ridge {
                let u = max(0., 1. - abs(1.41421356237 * value));
                sum += o.weight * (u*u) * prev;
                prev = .55 + .45 * u*u;
            } else {
                sum += o.weight * value;
            }
        }
    }
    if ridge { return (sum / b.norm - .541666) / .156966; }
    return b.amount * (sum / b.norm);
}

fn layers(r: Relief, block: u32, p: vec2f) -> vec3f {
    let swells = band(r.bands[0], block, p, 0., false);
    let hills = band(r.bands[1], block, p, r.erosion, false);
    var mountains = 0.;
    if r.bands[3].amount != 0. {
        let a = max(0., (band(r.bands[2], block, p, 0., false) - r.threshold) / .6);
        let mask = 1. - exp(-2. * a*a);
        if mask > 0. {
            let crest = max(0., .5 + .25 * band(r.bands[3], block, p, 0., true));
            mountains = r.bands[3].amount * mask * crest;
        }
    }
    return vec3f(swells, hills, mountains);
}

fn elevation(block: u32, p: vec2f) -> f32 {
    var e = blocks[block].tilt + dot(field.tilt, p);
    e += band(field.elevation[0], block, p, 0., false);
    e += band(field.elevation[1], block, p, 0., false);
    for (var i = 0u; i < field.bumps; i++) {
        let b = blocks[field.bump_base + block * field.bumps + i];
        let d = (p - b.origin) / b.tilt;
        let fall = max(0., 1. - dot(d,d));
        e += b.pad * fall * fall * fall;
    }
    return e;
}

fn smoother(x: f32) -> f32 {
    let t = clamp(x,0.,1.);
    return t*t*t * (t*(6.*t-15.) + 10.);
}

fn scale_at(edge: Edge, side: u32, along: f32) -> vec3f {
    if edge.steps == 0u { return scales[edge.scale][side].xyz; }
    let t = clamp(along/edge.length,0.,1.) * f32(edge.steps);
    let a = min(u32(t),edge.steps-1u);
    let i = edge.scale+a;
    return mix(scales[i][side].xyz, scales[i+1u][side].xyz, t-f32(a));
}

fn scaled(side: u32, block: u32, p: vec2f, scale: vec3f) -> f32 {
    let r = field.relief[side];
    return r.offset + dot(layers(r,block,p),scale);
}

fn weighted_mean(a: f32, b: f32) -> f32 {
    let x = field.relief[0].stiffness;
    let y = field.relief[1].stiffness;
    return (x*a + y*b)/(x+y);
}

// Store the shared height at each end of the edge, relative to world elevation.
@compute @workgroup_size(WORKGROUP_SIZE)
fn edge_ends(@builtin(global_invocation_id) id: vec3u) {
    let i = id.x/2u;
    if i >= field.edge_count { return; }
    let k = id.x%2u;
    let edge = field.edges[i];
    let block = edge.ends[k];
    let sigma = scales[edge.scale+k*edge.steps];
    let a = scaled(0u, block, vec2f(0.), sigma[0].xyz);
    let b = scaled(1u, block, vec2f(0.), sigma[1].xyz);
    profile[id.x] = weighted_mean(a,b);
}

// The complete binary subdivision of each 32 m interval is small enough
// to sample in parallel. Both sides traverse the same adaptive subtree.
@compute @workgroup_size(WORKGROUP_SIZE)
fn edge_profile(@builtin(global_invocation_id) id: vec3u) {
    let out = 2u*field.edge_count+id.x;
    if out >= arrayLength(&profile) { return; }
    var i = 0u;
    var hi = field.edge_count;
    while hi-i > 1u {
        let mid = (i+hi)/2u;
        if field.edges[mid].knots > id.x { hi = mid; } else { i = mid; }
    }
    let edge = field.edges[i];
    let j = id.x-edge.knots;
    if j == 0u { profile[out] = profile[2u*i]; return; }
    if j == 32u*edge.intervals { profile[out] = profile[2u*i+1u]; return; }
    let s = f32(j) * (edge.length / f32(edge.intervals) / 32.);
    var lo = edge.first;
    hi = lo+edge.count;
    while hi-lo > 1u {
        let mid = (lo+hi)/2u;
        if segments[mid].along > s { hi = mid; } else { lo = mid; }
    }
    let seg = segments[lo];
    let len = seg.length / f32(seg.parts);
    // Keep phase local to the segment. Subtracting two rounded distances
    // in kilometres can change the adaptive subdivision decision.
    let phase = (f32(j)-f32(seg.knot)) * (edge.length/f32(edge.intervals)/32.);
    let t = clamp(phase-seg.remainder, 0., seg.length);
    let part = min(u32(t/len),seg.parts-1u);
    let p = seg.direction * (t - f32(part)*len);
    let a = scaled(0u,seg.first+part,p,scale_at(edge,0u,s));
    let b = scaled(1u,seg.first+part,p,scale_at(edge,1u,s));
    profile[out] = weighted_mean(a,b);
}

fn profile_at(i: u32, along: f32, h: vec3f) -> f32 {
    let edge = field.edges[i];
    let s = clamp(along,0.,edge.length);
    if field.open_border == 2u {
        // A resolved world supplies the shared adaptive knots in pairs.
        // Relative edges carry two corner offsets from the regional plan.
        if edge.intervals == 0u {
            var value = field.relief[0].offset + dot(h,scale_at(edge,0u,s));
            if edge.ramp > 0. {
                value += edge.weights.x * (1.-smoother(s/edge.ramp))
                       + edge.weights.y * (1.-smoother((edge.length-s)/edge.ramp));
            }
            return value;
        }
        var a = edge.knots;
        var b = a+edge.intervals;
        while b-a > 1u {
            let m = (a+b)/2u;
            if profile[2u*m] > s { b = m; } else { a = m; }
        }
        let share = saturate((s-profile[2u*a])/(profile[2u*b]-profile[2u*a]));
        return mix(profile[2u*a+1u], profile[2u*b+1u], share);
    }
    let base = 2u*field.edge_count+edge.knots;
    let interval = edge.length / f32(edge.intervals);
    let t = s/interval;
    var a = min(u32(t),edge.intervals-1u)*32u;
    var b = a+32u;
    for (var level = 0u; level < 5u; level++) {
        if f32(b-a)*interval < 64. { break; }
        let m = (a+b)/2u;
        if abs(profile[base+m] - .5*(profile[base+a]+profile[base+b])) <= .1 { break; }
        if 32.*t <= f32(m) { b = m; } else { a = m; }
    }
    return mix(profile[base+a], profile[base+b], clamp((32.*t-f32(a))/f32(b-a),0.,1.));
}

fn power16(x: f32) -> f32 {
    let x2 = x*x;
    let x4 = x2*x2;
    let x8 = x4*x4;
    return x8*x8;
}

// For an open border, return 0 on the west side and 1 on the east side.
fn owner(p: vec2f) -> u32 {
    // Planned regions are sampled one at a time and combined during carving.
    if field.open_border == 2u { return 0u; }
    for (var k = 0u; k < field.edges[0].count; k++) {
        let a = segments[k].start;
        let b = segments[k].end;
        if p.y >= min(a.y,b.y) && p.y <= max(a.y,b.y) {
            return select(0u,1u,p.x > mix(a.x,b.x,(p.y-a.y)/(b.y-a.y)));
        }
    }
    return 0u;
}

// Distance and scales use the clamped foot. The target follows the
// segment's line beyond the foot to the end of the whole polyline.
fn foot(seg: Segment, p: vec2f) -> vec3f {
    let v = p - seg.start;
    let t = dot(v,seg.direction);
    let u = clamp(t,0.,seg.length);
    return vec3f(length(v-seg.direction*u),seg.along+t,seg.along+u);
}

fn joined(block: u32, local: vec2f) -> f32 {
    let p = blocks[block].origin + local;
    let zone = owner(p);
    let side = zone;
    let r = field.relief[side];
    let h = layers(r,block,local);
    let own = r.offset + h.x+h.y+h.z;
    let reach = field.zones[zone].reach;
    var m = reach;
    for (var j = 0u; j < field.zones[zone].count; j++) {
        let i = field.zones[zone].edges[j];
        let edge = field.edges[i];
        for (var k = edge.first; k < edge.first+edge.count; k++) {
            let f = foot(segments[k],p);
            if f.x < 1e-5 { return profile_at(i,f.y,h); }
            m = min(m,f.x);
        }
    }
    if m >= reach { return own; }
    // Factor out the largest inverse-sixteenth power. Every summand
    // stays between zero and one even arbitrarily close to the border.
    let cutoff = power16(m/reach);
    var total = 0.;
    var weighted = 0.;
    var sigma = vec3f(0.);
    for (var j = 0u; j < field.zones[zone].count; j++) {
        let i = field.zones[zone].edges[j];
        let edge = field.edges[i];
        for (var k = edge.first; k < edge.first+edge.count; k++) {
            let f = foot(segments[k],p);
            if f.x >= reach { continue; }
            let w = max(0., power16(m/f.x)-cutoff);
            total += w;
            weighted += w * profile_at(i,f.y,h);
            sigma += w * scale_at(edge,side,f.z);
        }
    }
    if total <= 0. { return own; }
    let distance = m * pow(total,-.0625);
    let scale = mix(sigma/total, vec3f(1.), smoother(distance/field.zones[zone].fade));
    return mix(weighted/total, r.offset+dot(h,scale), smoother(distance/field.zones[zone].strip));
}

// A sample's block index and (x, z) offset in metres from the block origin.
struct Spot { block: u32, p: vec2f }

// Locate the sample for an output index and apply any probe offset. On a chunk
// grid the outer row and column start in the preceding blocks, so adjacent
// chunks agree on the local coordinates of shared samples.
fn spot(index: u32) -> Spot {
    if field.margin > 0u {
        // The grid, including its margin, holds the centre and shape samples.
        // Four groups of slope samples follow, one per direction, with one
        // sample per requested position in each group.
        let lattice = arrayLength(&heights) - 4u*field.sites;
        if index < lattice { return locate(index); }
        let probe = index - lattice;
        let at = locate(within(probe % field.sites));
        return Spot(at.block, at.p + offset_at(9u + probe/field.sites, 0.));
    }
    let size = arrayLength(&heights) / field.probes;
    let at = locate(index%size);
    return Spot(at.block, at.p + offset_at(probe_at(index/size, field.probes),field.stencil));
}

// Converts a position's index in the requested grid to its index in the
// wider grid that includes the margin.
fn within(site: u32) -> u32 {
    let width = field.stride - 2u*field.margin;
    return (site / width + field.margin) * field.stride + site % width + field.margin;
}

// The block and local position of a sample, before any probe offset.
fn locate(site: u32) -> Spot {
    let xy = vec2u(site % field.stride, site / field.stride) + 7u;
    if field.extent>0. { return place(positions[site].xy); }
    return Spot((xy.y / 8u) * field.blocks + xy.x / 8u, vec2f(xy % 8u) * field.step);
}

// Convert a point in metres relative to the caller's block origin to a
// block index and a position within that block.
fn place(at: vec2f) -> Spot {
    let position=at+field.extent*0.5;
    let cell=min(vec2u(position/(8.*field.step)),vec2u(field.blocks-2u));
    return Spot((cell.y+1u)*field.blocks+cell.x+1u, position-vec2f(cell)*(8.*field.step));
}

// Whether a caller's point is marked as unused, by a zero in its last float.
fn unused(site: u32) -> bool {
    return field.extent > 0. && positions[site].w == 0.;
}

// Skip unused points and their probes. On a widened grid, skip the outer
// rows and columns that no shape probe reaches.
fn idle(index: u32) -> bool {
    if field.margin > 0u {
        let lattice = arrayLength(&heights) - 4u*field.sites;
        if index >= lattice { return false; }
        let at = vec2u(index % field.stride, index / field.stride);
        let end = vec2u(field.stride, lattice / field.stride);
        let spare = field.margin - field.ring;
        return any(at < vec2u(spare)) || any(at >= end - spare);
    }
    return unused(index % (arrayLength(&heights) / field.probes));
}

@compute @workgroup_size(WORKGROUP_SIZE)
fn sample_field(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= arrayLength(&heights) || idle(id.x) { return; }
    let at = spot(id.x);
    let block = at.block;
    let p = at.p;
    let e = elevation(block, p);
    if field.zone_count != 0u {
        heights[id.x] = vec2f(e+joined(block,p),e);
        return;
    }
    let r = field.relief[0];
    let h = layers(r, block, p);
    heights[id.x] = vec2f(e + (r.offset + h.x + h.y + h.z), e);
}

// Each block has a three-word header in `lists`. Read `count` terrain
// indices from `lists[first]`, with equal terrain indices grouped together.
//
// One index covers a whole block of identical ground. Otherwise, read one row
// per region starting at `pairs[rows]`. Each row gives the blend width and
// the site's (x, z) offset from the block origin in metres. The lines halfway
// between each pair of sites follow these rows.
struct Listed { first: u32, count: u32, rows: u32 }

// Maximum candidates per block. Must match `MAX_LISTED` in blended.rs.
const MOST = 96u;

// Cap squared distances at FARTHEST so DONE sorts after every unvisited site.
// DONE marks a site we have already processed.
const FARTHEST = 1.0e38;
const DONE = 3.0e38;

fn listed(block: u32) -> Listed {
    let k = 3u * block;
    return Listed(lists[k], lists[k+1u], lists[k+2u]);
}

// Ground height at `p` for terrain `index`, in metres relative to the World
// elevation.
fn ground(index: u32, block: u32, p: vec2f) -> f32 {
    let r = reliefs[index];
    let h = layers(r, block, p);
    return r.offset + h.x + h.y + h.z;
}

// Signed distance in metres from q to the bisector of sites a and b. Positive
// means a is closer. Each pair is stored once, lower index first.
fn past(list: Listed, a: u32, b: u32, q: vec2f) -> f32 {
    let lo = min(a, b);
    let hi = max(a, b);
    let row = list.rows + list.count + lo*(2u*list.count - lo - 1u)/2u + (hi - lo - 1u);
    let line = pairs[row];
    let t = dot(line.xy, q) + line.z;
    return select(-t, t, a < b);
}

// Beyond the border, measure distance u in units of the region's blend width.
// The share falls from ½ at an initial rate of `slope` per width and levels
// off at zero when u reaches 1.
fn falling(u: f32, slope: f32) -> f32 {
    let v = clamp(u, 0., 1.);
    let k = 1. - v;
    return k*k*k * (.5 + (1.5 - slope)*v + (3. - 3.*slope)*v*v);
}

// This region's share in a two-region blend. The signed distance t in metres
// is positive on this region's side. The share rises from 0 at -own through ½
// on the border to 1 at other.
fn standing(t: f32, own: f32, other: f32) -> f32 {
    let widest = max(own, other);
    if t < 0. { return falling(-t/own, .9375*own/widest); }
    return 1. - falling(t/other, .9375*other/widest);
}

// How much each listed region can influence its neighbours. Set by `attend`.
var<private> present: array<f32, MOST>;

// Fill `present` for sample point p. Returns the point shifted to bend the
// borders, which `share_of` compares with them.
fn attend(list: Listed, block: u32, p: vec2f) -> vec2f {
    var q = p;
    present[0] = 1.;
    if list.count > 1u {
        q += vec2f(
            band(field.warp[0], block, p, 0., false),
            band(field.warp[1], block, p, 0., false));
        // Visit sites from nearest to furthest using squared distance to q.
        // Unvisited sites have no influence until we reach them.
        var far: array<f32, MOST>;
        for (var i = 0u; i < list.count; i++) {
            let from_site = q - pairs[list.rows + i].yz;
            far[i] = min(dot(from_site, from_site), FARTHEST);
            present[i] = 0.;
        }
        for (var n = 0u; n < list.count; n++) {
            var next = 0u;
            var least = DONE;
            for (var i = 0u; i < list.count; i++) {
                if far[i] < least {
                    least = far[i];
                    next = i;
                }
            }
            // The nearest site has full influence. Nearer regions reduce this
            // site's influence beyond their shared borders. Clamp each step
            // and the final influence to [0, 1] to allow for rounding.
            var gate = 1.;
            for (var j = 0u; j < list.count; j++) {
                if present[j] <= 0. { continue; }
                let t = past(list, next, j, q);
                if t < 0. {
                    let step = clamp(smoother(1. + t/pairs[list.rows + next].x), 0., 1.);
                    gate *= (1. - present[j]) + present[j]*step;
                }
            }
            present[next] = clamp(gate, 0., 1.);
            far[next] = DONE;
        }
    }
    return q;
}

// Region i's share before dividing by the sum of all shares. Reduced
// according to each neighbour's influence and the distance from their border.
fn share_of(list: Listed, i: u32, q: vec2f) -> f32 {
    if present[i] <= 0. { return 0.; }
    var w = 1.;
    for (var j = 0u; j < list.count; j++) {
        if j == i || present[j] <= 0. { continue; }
        let against = clamp(standing(
            past(list, i, j, q), pairs[list.rows + i].x, pairs[list.rows + j].x), 0., 1.);
        w *= (1. - present[j]) + present[j]*against;
    }
    return w;
}

// Return ground height in metres relative to the World elevation. Only the
// lookup of the regions is shifted: hills are sampled at p and stay put.
fn blended(block: u32, p: vec2f) -> f32 {
    let list = listed(block);
    let q = attend(list, block, p);

    var total = 0.;
    var sum = 0.;
    var terrains = 0u;
    var only = 0.;
    var share = 0.;
    for (var i = 0u; i < list.count; i++) {
        share += share_of(list, i, q);
        // Combine the weights of consecutive regions with the same terrain.
        // Sample it once at the end of the group.
        let terrain = lists[list.first + i];
        if i + 1u == list.count || lists[list.first + i + 1u] != terrain {
            if share > 0. {
                only = ground(terrain, block, p);
                total += share;
                sum += share * only;
                terrains++;
            }
            share = 0.;
        }
    }
    // Keep the exact terrain height when only one terrain has weight.
    return select(sum/total, only, terrains == 1u);
}

@compute @workgroup_size(WORKGROUP_SIZE)
fn sample_blended(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= arrayLength(&heights) || idle(id.x) { return; }
    let at = spot(id.x);
    let e = elevation(at.block, at.p);
    heights[id.x] = vec2f(e + blended(at.block, at.p), e);
}

// Region key and patch group for a map texel. NOBODY means this region's
// cover cannot reach any sample.
struct MapRegion { key: vec2i, group: u32, pad: u32 }
// Cover map window with regions in rank order. For a block-local point p
// in metres, the texel offset from the block's cell is
// fraction + across * p.x + down * p.y.
struct CoverMap {
    across: vec2f,
    down: vec2f,
    width: u32,
    groups: u32,
    regions: array<MapRegion>,
}
struct MapBlock { cell: vec2i, fraction: vec2f }
// Patch pattern and reach in metres for one group in one block.
struct Reach { shape: Patch, metres: f32, pad: f32 }
const NOBODY = 0xffffffffu;
@group(0) @binding(13) var<storage, read> cover_map: CoverMap;
@group(0) @binding(14) var<storage, read> texels: array<u32>;
@group(0) @binding(15) var<storage, read> map_blocks: array<MapBlock>;
// Store all groups for each block together, in block order.
@group(0) @binding(16) var<storage, read> reaches: array<Reach>;

// Find the region at p before mixing. Must match CoverMap::owner in cover_map.rs.
fn mapped(block: u32, p: vec2f) -> u32 {
    let own = map_blocks[block];
    let at = own.fraction + cover_map.across * p.x + cover_map.down * p.y;
    let step = floor(at);
    let f = at - step;
    let cell = vec2u(own.cell + vec2i(step));
    let first = cell.y * cover_map.width + cell.x;
    let a = texels[first + 1u];
    let b = texels[first + cover_map.width];
    var c = texels[first];
    var shares = vec3f(f.x, f.y, 1. - f.x - f.y);
    if f.x + f.y > 1. {
        c = texels[first + cover_map.width + 1u];
        shares = vec3f(1. - f.y, 1. - f.x, f.x + f.y - 1.);
    }

    // Sum the weights of texels belonging to the same region.
    if a == b { return select(c, a, shares.x + shares.y > shares.z); }
    if a == c { return select(b, a, shares.x + shares.z >= shares.y); }
    if b == c { return select(a, b, shares.y + shares.z >= shares.x); }
    if shares.z >= shares.x && shares.z >= shares.y { return c; }
    return select(b, a, shares.x >= shares.y);
}

// Return the key of the region supplying cover. Each patch offsets the map
// lookup. The lowest rank wins competing claims. Without a claim, use the
// region at the original point.
fn taker(at: Spot) -> vec2i {
    var winner = NOBODY;
    for (var g = 0u; g < cover_map.groups; g++) {
        let reach = reaches[at.block * cover_map.groups + g];
        let shifted = at.p + reach.metres * patch_shift(reach.shape, at.p);
        let region = mapped(at.block, shifted);
        if cover_map.regions[region].group == g { winner = min(winner, region); }
    }
    if winner == NOBODY { winner = mapped(at.block, at.p); }
    return cover_map.regions[winner].key;
}

// Record one cover region per survey point.
@compute @workgroup_size(WORKGROUP_SIZE)
fn pick_mapped(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= arrayLength(&survey) || unused(id.x) { return; }
    survey[id.x].region = taker(locate(within(id.x)));
}

// Caller records span `stride` words each. Read x and z in units of 1/256 m
// at offsets `at` and `at + 1`. Zero at offset `used` marks an unused record.
struct Claim {
    region: vec2i,
    count: u32,
    stride: u32,
    at: u32,
    used: u32,
}
@group(0) @binding(17) var<storage, read> claim: Claim;
@group(0) @binding(18) var<storage, read_write> records: array<u32>;

// Mark points belonging to another cover region as unused.
@compute @workgroup_size(WORKGROUP_SIZE)
fn claim_mapped(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= claim.count { return; }
    let first = id.x * claim.stride;
    if records[first + claim.used] == 0u { return; }
    let at = vec2i(vec2u(records[first + claim.at], records[first + claim.at + 1u]));
    if any(taker(place(vec2f(at) / 256.)) != claim.region) { records[first + claim.used] = 0u; }
}
