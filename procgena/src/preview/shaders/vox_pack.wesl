// Resolve the same high-resolution geometric observations independently
// for each mip. Several hits on a ray through a larger cell still count
// only once. Never average the finer level's extinction coefficients.
import package::bake::{Accum, cfg, encode};
import package::vox_rays::{ray, backwards, rays, RAY_WORDS};
import constants::{SIDE, STRATA};

@group(0) @binding(11) var<storage, read_write> field: array<u32>;
var<workgroup> mask: array<atomic<u32>, 2>;
var<workgroup> first: u32;

fn observe_cell(cell: vec3u, step: u32) -> Accum {
    var sum: Accum;
    sum.directional = 1u;
    let width = STRATA * step;
    for (var axis = 0u; axis < 3u; axis++) {
        let base = select(select(cell, cell.yzx, axis == 0u), cell.zxy, axis == 1u) * step;
        for (var i = 0u; i < width * width; i++) {
            let xy = base.xy * STRATA + vec2u(i % width, i / width);
            for (var j = 0u; j < step; j++) {
                let z = base.z + select(j, step - 1u - j, backwards(xy));
                let word = atomicLoad(&rays[ray(axis, xy, z)]);
                if word == 0u { continue; }
                let c = vec3f(vec3u(word >> 10u, word >> 5u, word) & vec3u(31u)) / 31.;
                let ab = vec2f(vec2u(word >> 21u, word >> 15u) & vec2u(63u)) * (2. / 63.) - 1.;
                let n = normalize(vec3f(ab, max(0., 1. - abs(ab.x) - abs(ab.y))));
                sum.hits[axis] += 1u;
                sum.weight += 1.;
                sum.color += c * c;
                sum.diag += n * n;
                sum.off += n.xxy * n.yzz;
                break;
            }
        }
    }
    return sum;
}

// One 4³ block per workgroup. cfg.root is the mip's word offset and
// cfg.seed is its index. The masks and bases are relative to this mip.
@compute @workgroup_size(64)
fn pack_field(@builtin(workgroup_id) block: vec3u, @builtin(local_invocation_index) lane: u32) {
    let xyz = vec3u(lane, lane >> 2u, lane >> 4u) & vec3u(3u);
    let sum = observe_cell(4u * block + xyz, SIDE / cfg.dims.x);
    let bit = 1u << (lane & 31u);
    let half = lane >> 5u;
    if sum.weight > 0. { atomicOr(&mask[half], bit); }
    workgroupBarrier();
    let low = atomicLoad(&mask[0]);
    let high = atomicLoad(&mask[1]);
    let dim = cfg.dims.x / 4u;
    if lane == 0u {
        let header = cfg.root + 3u * (block.x + dim * (block.y + dim * block.z));
        first = atomicAdd(&rays[RAY_WORDS + cfg.seed], countOneBits(low) + countOneBits(high));
        field[header] = low;
        field[header + 1u] = high;
        field[header + 2u] = first;
    }
    workgroupBarrier();
    if sum.weight == 0. { return; }
    let rank = select(0u, countOneBits(low), half != 0u)
        + countOneBits(select(low, high, half != 0u) & (bit - 1u));
    let i = cfg.root + 3u * dim * dim * dim + 6u * (first + rank);
    let r = encode(sum, cfg.samples * cfg.samples);
    field[i] = r.rgb;
    field[i + 1u] = r.ab;
    field[i + 2u] = r.ce;
    field[i + 3u] = r.fg;
    field[i + 4u] = r.k;
    field[i + 5u] = r.z;
}
