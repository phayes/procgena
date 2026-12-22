// Answers the probes of a tile from ground and masks that were uploaded whole.
// `mask` thins them and leaves their positions. `grid` then replaces each with
// a height, two slopes and a density, as a host would.

// Heights on a regular grid, blended between samples. The tile is worked out
// in World blocks, each with its own place in the grid, so that a spot gets the
// same answer in every tile.
struct Grid {
    // Number of samples on each axis.
    size: vec2i,
    // The block of the first entry of `blocks`, from the tile's origin, and the
    // number of blocks along x.
    first: vec2i,
    across: i32,
    // Width of a block in 1/256 m, at most 1 << 14.
    width: i32,
    // Samples per 1/256 m, as a fraction of 64 bits. Always below one.
    pitch_high: u32,
    pitch_low: u32,
    // Metres per sample.
    step: f32,
    pad: u32,
}

// Where a block starts on one axis of the grid: the sample before it, and how
// far past that sample, as a fraction of 64 bits.
struct Block {
    cell: i32,
    high: u32,
    low: u32,
}

// The sample before a spot on one axis, and how far past it the spot is.
struct Place {
    cell: i32,
    rest: f32,
}

struct Mask {
    // The texel that holds the tile's origin, from the mask's first one, and
    // the origin's place in it in 1/256 m.
    texel: vec2i,
    rest: vec2i,
    // Number of texels on each axis.
    size: vec2i,
    // A texel is 1 << shift wide, in 1/256 m.
    shift: u32,
    pad: u32,
}

@group(0) @binding(0) var<uniform> area: Grid;
// Along x, then along z.
@group(0) @binding(1) var<storage, read> blocks: array<Block>;
@group(0) @binding(2) var<storage, read> heights: array<u32>;
// x and z in metres from the tile's origin, mask, live.
@group(0) @binding(3) var<storage, read_write> probes: array<vec4f>;
@group(0) @binding(4) var<uniform> cover: Mask;
// The density of each of the 256 values, as the bits of an f32. Then the
// texels, four in each word, the first in the lowest byte.
@group(0) @binding(5) var<storage, read> texels: array<u32>;

// The spot `offset` past the start of `block`, in 1/256 m. Rounded to 1/2^24 of
// a cell, as HeightGrid does.
fn place(block: Block, offset: u32) -> Place {
    // The offset in cells, with a fraction of 64 bits.
    let a = offset * (area.pitch_low & 0xffffu);
    let b = offset * (area.pitch_low >> 16u) + (a >> 16u);
    let c = offset * (area.pitch_high & 0xffffu) + (b >> 16u);
    let d = offset * (area.pitch_high >> 16u) + (c >> 16u);
    let low = (b << 16u) | (a & 0xffffu);
    let high = (d << 16u) | (c & 0xffffu);

    // Add where the block starts, then round to the upper 24 bits.
    let sum = high + block.high;
    let whole = sum + u32(low + block.low < low);
    let rounded = whole + 0x80u;
    let carried = u32(sum < high) + u32(whole < sum) + u32(rounded < whole);
    let rest = f32(rounded >> 8u) / 16777216.;
    return Place(block.cell + i32((d >> 16u) + carried), rest);
}

struct Height {
    value: f32,
    // Whether there is ground.
    known: bool,
}

fn height(at: vec2i, rest: vec2f) -> Height {
    // The far edge belongs to the cell before it.
    let last = area.size - 1;
    let edge = (at == last) & (rest == vec2f(0.));
    let cell = select(at, at - 1, edge);
    let t = select(rest, vec2f(1.), edge);
    if any(cell < vec2i(0)) || any(cell >= last) { return Height(0., false); }

    let i = u32(cell.y * area.size.x + cell.x);
    let below = i + u32(area.size.x);
    let bits = vec4u(heights[i], heights[i + 1u], heights[below], heights[below + 1u]);
    // Not a number.
    if any((bits & vec4u(0x7fffffffu)) > vec4u(0x7f800000u)) { return Height(0., false); }
    let h = bitcast<vec4f>(bits);
    let top = h.x + (h.y - h.x) * t.x;
    let bottom = h.z + (h.w - h.z) * t.x;
    return Height(top + (bottom - top) * t.y, true);
}

// The slope between the samples on both sides, or on the only side with
// ground.
fn slope(behind: Height, here: Height, ahead: Height) -> Height {
    if ahead.known && behind.known {
        return Height((ahead.value - behind.value) / (2. * area.step), true);
    }
    if ahead.known { return Height((ahead.value - here.value) / area.step, here.known); }
    return Height((here.value - behind.value) / area.step, here.known && behind.known);
}

@compute @workgroup_size(64)
fn grid(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= arrayLength(&probes) { return; }
    let probe = probes[id.x];
    if probe.w == 0. { return; }

    // Positions are whole 1/256 m, so this conversion is exact.
    let at = vec2i(probe.xy * 256.);
    let block = (at - select(vec2i(0), vec2i(area.width - 1), at < vec2i(0))) / area.width;
    let entry = block - area.first;
    let offset = vec2u(at - block * area.width);
    let x = place(blocks[entry.x], offset.x);
    let z = place(blocks[area.across + entry.y], offset.y);
    let cell = vec2i(x.cell, z.cell);
    let rest = vec2f(x.rest, z.rest);

    let here = height(cell, rest);
    let dx = slope(height(cell - vec2i(1, 0), rest), here, height(cell + vec2i(1, 0), rest));
    let dz = slope(height(cell - vec2i(0, 1), rest), here, height(cell + vec2i(0, 1), rest));
    let known = here.known && dx.known && dz.known;
    probes[id.x] = select(vec4f(0.), vec4f(here.value, dx.value, dz.value, probe.z), known);
}

// A texel's value, or full density outside the mask.
fn texel(at: vec2i) -> u32 {
    if any(at < vec2i(0)) || any(at >= cover.size) { return 255u; }
    let i = u32(at.y) * u32(cover.size.x) + u32(at.x);
    return (texels[256u + i / 4u] >> (8u * (i % 4u))) & 255u;
}

@compute @workgroup_size(64)
fn mask(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= arrayLength(&probes) { return; }
    let probe = probes[id.x];
    if probe.w == 0. { return; }

    // The four nearest texels, weighted in 1/256 of a texel.
    let spot = cover.rest + vec2i(probe.xy * 256.);
    let step = spot >> vec2u(cover.shift);
    let rest = vec2u(spot - (step << vec2u(cover.shift)));
    let up = vec2u(8u - min(cover.shift, 8u));
    let down = vec2u(max(cover.shift, 8u) - 8u);
    let t = (rest << up) >> down;
    let at = cover.texel + step;
    let top = texel(at) * (256u - t.x) + texel(at + vec2i(1, 0)) * t.x;
    let bottom = texel(at + vec2i(0, 1)) * (256u - t.x) + texel(at + 1) * t.x;
    let value = (top * (256u - t.y) + bottom * t.y) >> 16u;
    probes[id.x].z = bitcast<f32>(texels[value]);
}
