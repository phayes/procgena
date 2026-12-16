// The first header describes the active patch range. The indirect draw
// publishes only complete geometry, even when the reservation is too small.
import package::surface::Patch;

@group(0) @binding(0) var<storage, read> controls: array<vec4f>;
@group(0) @binding(1) var<storage, read_write> headers: array<Patch>;
@group(0) @binding(2) var<storage, read_write> data: array<vec4f>;
@group(0) @binding(3) var<storage, read_write> draw: array<u32>;

struct Cursor {
    count: u32,
    triangles: u32,
    word: u32,
}

fn append(c: ptr<function, Cursor>, mode: u32, tag: vec2u, grid: vec2u, flags: u32) {
    (*c).count++;
    let triangles = select(grid.x * (2u * grid.y - countOneBits(flags & 3u)), grid.x, mode == 6u);
    (*c).triangles += triangles;
    if (*c).count < arrayLength(&headers) {
        headers[(*c).count] = Patch((*c).triangles, (*c).word, mode, flags, grid.x, grid.y, tag.x, tag.y);
    }
}

fn push(c: ptr<function, Cursor>, v: vec4f) {
    if (*c).word < arrayLength(&data) { data[(*c).word] = v; }
    (*c).word++;
}

fn publish(c: Cursor) {
    let ok = c.count < arrayLength(&headers) && c.word <= arrayLength(&data)
        && c.triangles <= draw[0] / 3u && c.count > 0u;
    headers[0] = Patch(0u, select(0u, c.count, ok), 0u, 0u, 0u, 0u, 0u, 0u);
    draw[0] = select(0u, 3u * c.triangles, ok);
}
