// One workgroup per view of a smaller level: halves the alpha of the level
// above into this level's unscaled alpha, then picks the scale that keeps
// the share of the view's texels at or above the cut-off nearest to the
// full-size level's share.

import package::atlas::{Level, stored_byte, to_byte};
import package::shares::{scaled, share};
import constants::BINS;

@group(0) @binding(0) var<uniform> level: Level;
// The colour of the level above. Its alpha is read only for level 1, where
// the level above is the full-size one and is unscaled.
@group(0) @binding(1) var previous: texture_2d<f32>;
// Unscaled alpha bytes of every smaller level, one word per texel.
@group(0) @binding(3) var<storage, read_write> alpha: array<u32>;
// Per view, the full-size level's texels at or above the cut-off. Written
// at level 1, read at the levels after it.
@group(0) @binding(4) var<storage, read_write> targets: array<u32>;
// Per level and view, the scale for the level's alpha.
@group(0) @binding(5) var<storage, read_write> scales: array<f32>;

// How many of the view's texels have each alpha byte.
var<workgroup> histogram: array<atomic<u32>, BINS>;
// The full-size view's texels at or above the cut-off, at level 1.
var<workgroup> covered: atomic<u32>;

// The unscaled alpha byte of texel `p` of the level above.
fn previous_alpha(p: vec2u) -> u32 {
    if level.level == 1u {
        return stored_byte(textureLoad(previous, vec2i(p), 0).a);
    }
    return alpha[level.previous_offset + p.y * level.size * 2u + p.x];
}

@compute @workgroup_size(BINS)
fn coverage(@builtin(workgroup_id) group: vec3u, @builtin(local_invocation_index) lane: u32) {
    let view = group.y * level.views + group.x;
    atomicStore(&histogram[lane], 0u);
    if lane == 0u {atomicStore(&covered, 0u);}
    workgroupBarrier();

    // At level 1, count the full-size view's texels that pass the cut-off.
    let texels = level.view * level.view;
    if level.level == 1u {
        let full = level.view * 2u;
        for (var i = lane; i < full * full; i += BINS) {
            let p = group.xy * full + vec2u(i % full, i / full);
            if share(previous_alpha(p)) >= level.cutoff {atomicAdd(&covered, 1u);}
        }
    }

    // Halve the alpha of the level above, as a byte, in the order the CPU
    // reference sums it.
    for (var i = lane; i < texels; i += BINS) {
        let p = group.xy * level.view + vec2u(i % level.view, i / level.view);
        var total = 0.;
        for (var corner = 0u; corner < 4u; corner++) {
            total += share(previous_alpha(p * 2u + vec2u(corner & 1u, corner >> 1u)));
        }
        let byte = to_byte(total / 4.);
        alpha[level.alpha_offset + p.y * level.size + p.x] = byte;
        atomicAdd(&histogram[byte], 1u);
    }
    workgroupBarrier();
    if lane != 0u {return;}

    var goal = 0u;
    if level.level == 1u {
        goal = atomicLoad(&covered);
        targets[view] = goal;
    } else {
        goal = targets[view];
    }
    var scale = 1.;
    if level.kept == 1u && goal > 0u {
        scale = kept_scale(goal);
    }
    scales[level.scale_offset + view] = scale;
}

// The scale whose share of texels at or above the cut-off is nearest the
// full-size share `goal` (a count of full-size texels). Searches as the
// CPU reference does, with 24 halvings of 0–256 and then the nearer of the
// two ends, but tests each texel's alpha as the byte it will be stored as.
fn kept_scale(goal: u32) -> f32 {
    // Texels with each alpha byte or more.
    var at_least: array<u32, 257>;
    at_least[BINS] = 0u;
    for (var byte = BINS; byte > 0u; byte--) {
        at_least[byte - 1u] = at_least[byte] + atomicLoad(&histogram[byte - 1u]);
    }
    // Full-size texels per texel of this level.
    let ratio = 1u << (2u * level.level);

    var low = 0.;
    var high = 256.;
    for (var halving = 0; halving < 24; halving++) {
        let middle = (low + high) / 2.;
        if count(&at_least, middle) * ratio < goal {
            low = middle;
        } else {
            high = middle;
        }
    }
    let below = i32(count(&at_least, low) * ratio);
    let above = i32(count(&at_least, high) * ratio);
    if i32(goal) - below < above - i32(goal) {return low;}
    return high;
}

// The texels whose alpha, scaled by `scale` and stored as a byte, is at or
// above the cut-off, as the drawing shader will test it.
fn count(at_least: ptr<function, array<u32, 257>>, scale: f32) -> u32 {
    // The passing bytes are those from the first that passes up.
    var low = 0u;
    var high = BINS;
    while low < high {
        let middle = (low + high) / 2u;
        if share(scaled(middle, scale)) >= level.cutoff {
            high = middle;
        } else {
            low = middle + 1u;
        }
    }
    return (*at_least)[low];
}
