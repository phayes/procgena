// Keeps the tiles of different layers clear of each other. `link` sorts the
// solid copies of a tile into bins. `exclude` and `settle` then test another
// tile against them.
import package::copies::{Copy, GIVES_WAY, Site, overlaps};

struct Bins {
    // First corner of the bins from the source tile's origin, and their
    // number on each axis.
    corner: vec2i,
    count: vec2i,
    width: i32,
    // Largest footprint radius among the source's copies.
    largest: i32,
    // The target tile's origin from the source tile's.
    offset: vec2i,
    // Clearance of the target's layer.
    clearance: i32,
    pad: u32,
    pad_end: vec2u,
}

@group(0) @binding(0) var<uniform> bins: Bins;
// The first copy in each bin, counted from 1.
@group(0) @binding(1) var<storage, read_write> heads: array<atomic<u32>>;
// Counts of the source tile: candidates, copies and passes done.
@group(0) @binding(2) var<storage, read_write> counts: array<u32>;
@group(0) @binding(3) var<storage, read_write> source: array<Copy>;
@group(0) @binding(4) var<storage, read_write> sites: array<Site>;
@group(0) @binding(5) var<storage, read_write> probes: array<vec4f>;
@group(0) @binding(6) var<storage, read_write> copies: array<Copy>;
@group(0) @binding(7) var<storage, read_write> target_counts: array<u32>;

@compute @workgroup_size(64)
fn link(@builtin(global_invocation_id) id: vec3u) {
    let i = id.x;
    if i == 0u && counts[2] == 3u { counts[2] = 4u; }
    if i >= counts[1] || i >= arrayLength(&source) { return; }
    let bin = clamp((source[i].at - bins.corner) / bins.width, vec2i(0), bins.count - 1);
    let head = u32(bin.y * bins.count.x + bin.x);
    source[i].link = atomicExchange(&heads[head], i + 1u);
}

// Whether a disc of the target tile overlaps the footprint of any copy of the
// source, or only of those that stay.
fn taken(at: vec2i, radius: i32, staying: bool) -> bool {
    let centre = at + bins.offset - bins.corner;
    let reach = radius + bins.largest;
    // Shifting keeps the division positive, as `reach` is at least zero.
    let far = centre + reach;
    if any(far < vec2i(0)) { return false; }
    let near = max(centre - reach, vec2i(0));
    let lo = near / bins.width;
    let hi = min(far / bins.width, bins.count - 1);
    for (var y = lo.y; y <= hi.y; y++) {
        for (var x = lo.x; x <= hi.x; x++) {
            var next = atomicLoad(&heads[u32(y * bins.count.x + x)]);
            while next != 0u {
                let other = source[next - 1u];
                let stays = (other.link & GIVES_WAY) == 0u;
                if (stays || !staying) && overlaps(at + bins.offset - other.at, radius + other.clearance) {
                    return true;
                }
                next = other.link & ~GIVES_WAY;
            }
        }
    }
    return false;
}

// Drops the target's candidates that stand in a footprint of the source.
@compute @workgroup_size(64)
fn exclude(@builtin(global_invocation_id) id: vec3u) {
    let i = id.x;
    if i >= arrayLength(&sites) { return; }
    let site = sites[i];
    if site.species == 0u || !taken(site.at, site.radius, true) { return; }
    sites[i].species = 0u;
    probes[site.probe].w = 0.;
}

// Makes the target's copies give way to those of an earlier layer with the
// same priority, even to one that gives way itself.
@compute @workgroup_size(64)
fn settle(@builtin(global_invocation_id) id: vec3u) {
    let i = id.x;
    if i == 0u { target_counts[2] += 1u; }
    if i >= target_counts[1] || i >= arrayLength(&copies) { return; }
    let copy = copies[i];
    if taken(copy.at, copy.clearance - bins.clearance, false) {
        copies[i].link = copy.link | GIVES_WAY;
    }
}
