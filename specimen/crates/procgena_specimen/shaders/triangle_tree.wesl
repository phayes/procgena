// A search tree over triangles (a bounding volume hierarchy, or BVH), with
// the ray and closest-point queries that use it.
//
// Everything lives in one buffer of `u32` words that the importing crate
// owns. That crate provides a module `package::tree_words` with two
// functions: `tree_word(at)`, which returns the word at an offset, and
// `set_tree_word(at, word)`, which writes it. A `Tree` says where in that
// buffer each part of one tree is.
//
// The tree is a linear BVH (Karras 2012): triangles sorted by the Morton
// code of their centroid are the leaves, and node `i` of a tree with `n`
// triangles (`0 <= i < n - 1`) is an inner node; node 0 is the root. Each
// inner node stores both children and both children's bounds.
//
// To build a tree:
// 1. Write `morton_code` of each triangle slot to `Tree.morton`.
// 2. Sort the list of triangle slots by it (30 bits) into `Tree.sorted`.
// 3. Run `link_node` for every triangle slot, then `fit_node` for every
//    slot once per pass, counting passes from 1. The tree needs 31 passes
//    plus one for each bit of its triangle count.

import package::tree_words::{tree_word, set_tree_word};

/// Largest finite `f32`.
const F32_MAX: f32 = 3.40282347e38f;

/// Words per inner node: left and right child, then each child's bounds
/// (min xyz, max xyz), padded.
const NODE_WORDS: u32 = 16u;

/// Child references with this bit set are leaves: sorted triangle positions.
const LEAF: u32 = 0x80000000u;

/// The value in `Tree.ready` of a node not finished yet.
const NOT_READY: u32 = 0xffffffffu;

/// Deepest a traversal stack goes. The tree is at most as deep as its sort
/// key is long: 30 Morton bits plus the tie-breaking position bits.
const STACK_SIZE: u32 = 64u;

/// Where one tree and its triangles are, as word offsets into the buffer.
struct Tree {
    /// How many triangles the tree holds.
    count: u32,
    /// Points, `position_stride` words apart, position first.
    positions: u32,
    position_stride: u32,
    /// Triangles, `corner_stride` words apart: three point numbers first.
    corners: u32,
    corner_stride: u32,
    /// The Morton code of each triangle slot.
    morton: u32,
    /// The tree's triangle slots in order of their Morton codes.
    sorted: u32,
    /// Inner nodes, `NODE_WORDS` each, and the pass each was finished in.
    nodes: u32,
    ready: u32,
}

fn dot3(a: vec3<f32>, b: vec3<f32>) -> f32 {
    return a.x * b.x + a.y * b.y + a.z * b.z;
}

fn length_squared(v: vec3<f32>) -> f32 {
    return v.x * v.x + v.y * v.y + v.z * v.z;
}

fn load3(at: u32) -> vec3<f32> {
    return vec3<f32>(
        bitcast<f32>(tree_word(at)),
        bitcast<f32>(tree_word(at + 1u)),
        bitcast<f32>(tree_word(at + 2u)),
    );
}

fn store3(at: u32, v: vec3<f32>) {
    set_tree_word(at, bitcast<u32>(v.x));
    set_tree_word(at + 1u, bitcast<u32>(v.y));
    set_tree_word(at + 2u, bitcast<u32>(v.z));
}

/// Returns `x` encoded so unsigned order matches float order.
fn order_bits(x: f32) -> u32 {
    let bits = bitcast<u32>(x);
    return select(bits | 0x80000000u, ~bits, (bits & 0x80000000u) != 0u);
}

/// Undoes [`order_bits`].
fn from_order_bits(bits: u32) -> f32 {
    return bitcast<f32>(select(~bits, bits & 0x7fffffffu, (bits & 0x80000000u) != 0u));
}

/// Returns the corners of the triangle in slot `slot`.
fn slot_corners(t: Tree, slot: u32) -> array<vec3<f32>, 3> {
    let at = t.corners + t.corner_stride * slot;
    return array<vec3<f32>, 3>(
        load3(t.positions + t.position_stride * tree_word(at)),
        load3(t.positions + t.position_stride * tree_word(at + 1u)),
        load3(t.positions + t.position_stride * tree_word(at + 2u)),
    );
}

/// Returns the triangle slot at sorted position `position`.
fn sorted_slot(t: Tree, position: u32) -> u32 {
    return tree_word(t.sorted + position);
}

/// Returns the centroid of triangle `corners`.
fn centroid(corners: array<vec3<f32>, 3>) -> vec3<f32> {
    return (corners[0] + corners[1] + corners[2]) / 3.0;
}

/// Returns the bounds of triangle `corners`, as (min, max).
fn triangle_bounds(corners: array<vec3<f32>, 3>) -> array<vec3<f32>, 2> {
    return array<vec3<f32>, 2>(
        min(min(corners[0], corners[1]), corners[2]),
        max(max(corners[0], corners[1]), corners[2]),
    );
}

// Building.

/// Spreads the low 10 bits of `x` to every third bit.
fn spread_bits(x: u32) -> u32 {
    var v = x & 0x3ffu;
    v = (v | (v << 16u)) & 0x030000ffu;
    v = (v | (v << 8u)) & 0x0300f00fu;
    v = (v | (v << 4u)) & 0x030c30c3u;
    v = (v | (v << 2u)) & 0x09249249u;
    return v;
}

/// Returns the 30-bit Morton code of point `c`: its place in the box
/// `lo`..`hi`, in 1024 steps per axis. Points that are close together have
/// close codes.
fn morton_code(c: vec3<f32>, lo: vec3<f32>, hi: vec3<f32>) -> u32 {
    var code = 0u;
    for (var k = 0u; k < 3u; k++) {
        var f = 0.0;
        if hi[k] > lo[k] {
            f = clamp((c[k] - lo[k]) / (hi[k] - lo[k]), 0.0, 1.0);
        }
        code |= spread_bits(min(u32(f * 1024.0), 1023u)) << (2u - k);
    }
    return code;
}

/// Returns the length of the common prefix of the sort keys at sorted
/// positions `i` and `j`: the Morton codes, then the positions themselves to
/// break ties. -1 if `j` is out of range.
fn common_prefix(t: Tree, i: i32, j: i32) -> i32 {
    if j < 0 || j >= i32(t.count) {
        return -1;
    }
    let a = tree_word(t.morton + sorted_slot(t, u32(i)));
    let b = tree_word(t.morton + sorted_slot(t, u32(j)));
    if a != b {
        return i32(countLeadingZeros(a ^ b));
    }
    return 32 + i32(countLeadingZeros(u32(i) ^ u32(j)));
}

/// Finds the children of inner node `node` (Karras 2012), and marks it as
/// not finished. Run it for each `node` below the capacity of `Tree.ready`.
fn link_node(t: Tree, node: u32) {
    set_tree_word(t.ready + node, NOT_READY);
    if t.count < 2u || node >= t.count - 1u {
        return;
    }
    let i = i32(node);

    // Which way this node's range runs, and how far.
    let d = select(-1, 1, common_prefix(t, i, i + 1) > common_prefix(t, i, i - 1));
    let shortest = common_prefix(t, i, i - d);
    var span = 2;
    while common_prefix(t, i, i + span * d) > shortest {
        span *= 2;
    }
    var length = 0;
    for (var step = span / 2; step >= 1; step /= 2) {
        if common_prefix(t, i, i + (length + step) * d) > shortest {
            length += step;
        }
    }
    let j = i + length * d;

    // Where the range splits.
    let prefix = common_prefix(t, i, j);
    var split = 0;
    var step = length;
    loop {
        step = (step + 1) / 2;
        if common_prefix(t, i, i + (split + step) * d) > prefix {
            split += step;
        }
        if step <= 1 {
            break;
        }
    }
    let gamma = i + split * d + min(d, 0);
    let first = min(i, j);
    let last = max(i, j);
    let at = t.nodes + NODE_WORDS * node;
    set_tree_word(at, select(u32(gamma), LEAF | u32(gamma), first == gamma));
    set_tree_word(at + 1u, select(u32(gamma + 1), LEAF | u32(gamma + 1), last == gamma + 1));
}

/// Returns whether the bounds of child `child` are known, and writes them to
/// `bounds` if so: a leaf's always are, an inner node's once it was finished
/// in a pass before pass `current`.
fn child_bounds(
    t: Tree,
    child: u32,
    current: u32,
    bounds: ptr<function, array<vec3<f32>, 2>>,
) -> bool {
    if (child & LEAF) != 0u {
        *bounds = triangle_bounds(slot_corners(t, sorted_slot(t, child & ~LEAF)));
        return true;
    }
    if tree_word(t.ready + child) >= current {
        return false;
    }
    let at = t.nodes + NODE_WORDS * child;
    (*bounds)[0] = min(load3(at + 2u), load3(at + 8u));
    (*bounds)[1] = max(load3(at + 5u), load3(at + 11u));
    return true;
}

/// Stores the bounds of inner node `node`'s children once both are known.
/// Run it for each node once per pass, with `current` counting passes from 1.
fn fit_node(t: Tree, node: u32, current: u32) {
    if t.count < 2u || node >= t.count - 1u || tree_word(t.ready + node) != NOT_READY {
        return;
    }
    let at = t.nodes + NODE_WORDS * node;
    var left: array<vec3<f32>, 2>;
    var right: array<vec3<f32>, 2>;
    if !child_bounds(t, tree_word(at), current, &left)
        || !child_bounds(t, tree_word(at + 1u), current, &right) {
        return;
    }
    store3(at + 2u, left[0]);
    store3(at + 5u, left[1]);
    store3(at + 8u, right[0]);
    store3(at + 11u, right[1]);
    set_tree_word(t.ready + node, current);
}

// Queries.

/// Returns the entry distance of a ray from `origin` with direction
/// reciprocal `inv_dir` into box `lo`..`hi`, or -1 if it misses the box
/// before `t_max`.
fn ray_entry(lo: vec3<f32>, hi: vec3<f32>, origin: vec3<f32>, inv_dir: vec3<f32>, t_max: f32) -> f32 {
    let t0 = (lo - origin) * inv_dir;
    let t1 = (hi - origin) * inv_dir;
    let near_t = max(max(max(min(t0.x, t1.x), min(t0.y, t1.y)), min(t0.z, t1.z)), 0.0);
    let far_t = min(min(min(max(t0.x, t1.x), max(t0.y, t1.y)), max(t0.z, t1.z)), t_max);
    return select(-1.0, near_t, near_t <= far_t);
}

/// Returns the squared distance from `p` to box `lo`..`hi`; 0 inside it.
fn box_distance_squared(lo: vec3<f32>, hi: vec3<f32>, p: vec3<f32>) -> f32 {
    return length_squared(max(max(lo - p, p - hi), vec3<f32>(0.0)));
}

/// A ray set up for the watertight triangle test (Woop, Benthin and Wald
/// 2013): rows mapping a point relative to the origin into a frame where
/// the ray runs along z.
struct Ray {
    origin: vec3<f32>,
    x: vec3<f32>,
    y: vec3<f32>,
    z: vec3<f32>,
    z_scale: f32,
}

/// Prepares a ray from `origin` along unit direction `dir`.
fn make_ray(origin: vec3<f32>, dir: vec3<f32>) -> Ray {
    // Run the ray along its largest axis, swapping the other two when it
    // points the negative way, so triangles keep their winding.
    let a = abs(dir);
    var kz = 2u;
    if a.x >= a.y && a.x >= a.z {
        kz = 0u;
    } else if a.y >= a.z {
        kz = 1u;
    }
    var kx = (kz + 1u) % 3u;
    var ky = (kz + 2u) % 3u;
    if dir[kz] < 0.0 {
        let swap = kx;
        kx = ky;
        ky = swap;
    }
    var ux = vec3<f32>(0.0);
    ux[kx] = 1.0;
    var uy = vec3<f32>(0.0);
    uy[ky] = 1.0;
    var uz = vec3<f32>(0.0);
    uz[kz] = 1.0;
    return Ray(origin, ux - uz * (dir[kx] / dir[kz]), uy - uz * (dir[ky] / dir[kz]), uz, 1.0 / dir[kz]);
}

/// Returns which side of the edge from `p` to `q`, in a ray's frame, the ray
/// passes: `p.x q.y - p.y q.x`. Swapping `p` and `q` gives exactly the
/// negated value, as the triangle on the other side of a shared edge needs,
/// however the GPU fuses the multiplies.
fn edge_side(p: vec3<f32>, q: vec3<f32>) -> f32 {
    let in_order = p.x < q.x || (p.x == q.x && p.y < q.y);
    let a = select(q, p, in_order);
    let b = select(p, q, in_order);
    let side = a.x * b.y - a.y * b.x;
    return select(-side, side, in_order);
}

/// Returns the distance along `ray` where it meets triangle `corners` from
/// either side, or -1 if it misses. A ray starting on the triangle hits it
/// at 0; a triangle seen exactly edge-on is never hit.
fn ray_triangle(ray: Ray, corners: array<vec3<f32>, 3>) -> f32 {
    var p: array<vec3<f32>, 3>;
    for (var k = 0u; k < 3u; k++) {
        let q = corners[k] - ray.origin;
        p[k] = vec3<f32>(dot3(ray.x, q), dot3(ray.y, q), dot3(ray.z, q));
    }
    let u = edge_side(p[2], p[1]);
    let v = edge_side(p[0], p[2]);
    if (u < 0.0 && v > 0.0) || (u > 0.0 && v < 0.0) {
        return -1.0;
    }
    let w = edge_side(p[1], p[0]);
    if (u < 0.0 || v < 0.0 || w < 0.0) && (u > 0.0 || v > 0.0 || w > 0.0) {
        return -1.0;
    }
    let det = u + v + w;
    if det == 0.0 {
        return -1.0;
    }
    let t = (u * p[0].z + v * p[1].z + w * p[2].z) * ray.z_scale / det;
    return select(-1.0, t, t >= 0.0);
}

/// A ray hit: the distance and triangle slot, or `slot` = `LEAF` for no hit.
struct Hit {
    t: f32,
    slot: u32,
}

/// Returns the first triangle hit before `t_max` by the ray from `origin`
/// along unit direction `dir`, from either side. Ties go to the lowest
/// sorted position.
fn first_hit(tree: Tree, origin: vec3<f32>, dir: vec3<f32>, t_max: f32) -> Hit {
    var best = Hit(t_max, LEAF);
    var best_position = 0xffffffffu;
    if tree.count == 0u {
        return best;
    }
    let ray = make_ray(origin, dir);
    let inv_dir = 1.0 / dir;

    // Walk nodes nearest first; a lone triangle is its own root.
    var stack: array<vec2<u32>, STACK_SIZE>;
    var top = 1u;
    stack[0] = vec2<u32>(select(0u, LEAF, tree.count == 1u), bitcast<u32>(0.0));
    while top > 0u {
        top -= 1u;
        let entry = stack[top];
        if bitcast<f32>(entry.y) > best.t {
            continue;
        }
        if (entry.x & LEAF) != 0u {
            let position = entry.x & ~LEAF;
            let slot = sorted_slot(tree, position);
            let t = ray_triangle(ray, slot_corners(tree, slot));
            let found = best.slot != LEAF;
            if t >= 0.0 && ((!found && t < best.t) || (found && (t < best.t || (t == best.t && position < best_position)))) {
                best = Hit(t, slot);
                best_position = position;
            }
            continue;
        }
        let at = tree.nodes + NODE_WORDS * entry.x;
        let left = ray_entry(load3(at + 2u), load3(at + 5u), origin, inv_dir, best.t);
        let right = ray_entry(load3(at + 8u), load3(at + 11u), origin, inv_dir, best.t);
        // Push the farther child first, so the nearer one is popped first.
        var near_child = vec2<u32>(tree_word(at), bitcast<u32>(left));
        var far_child = vec2<u32>(tree_word(at + 1u), bitcast<u32>(right));
        if left >= 0.0 && right >= 0.0 && right < left {
            let swap = near_child;
            near_child = far_child;
            far_child = swap;
        }
        if bitcast<f32>(far_child.y) >= 0.0 && top < STACK_SIZE {
            stack[top] = far_child;
            top += 1u;
        }
        if bitcast<f32>(near_child.y) >= 0.0 && top < STACK_SIZE {
            stack[top] = near_child;
            top += 1u;
        }
    }
    return best;
}

/// Returns whether the ray from `origin` along unit direction `dir` hits any
/// of the tree's triangles before `t_max`.
fn any_hit(tree: Tree, origin: vec3<f32>, dir: vec3<f32>, t_max: f32) -> bool {
    if tree.count == 0u {
        return false;
    }
    let ray = make_ray(origin, dir);
    let inv_dir = 1.0 / dir;
    var stack: array<u32, STACK_SIZE>;
    var top = 1u;
    stack[0] = select(0u, LEAF, tree.count == 1u);
    while top > 0u {
        top -= 1u;
        let node = stack[top];
        if (node & LEAF) != 0u {
            let t = ray_triangle(ray, slot_corners(tree, sorted_slot(tree, node & ~LEAF)));
            if t >= 0.0 && t < t_max {
                return true;
            }
            continue;
        }
        let at = tree.nodes + NODE_WORDS * node;
        if ray_entry(load3(at + 8u), load3(at + 11u), origin, inv_dir, t_max) >= 0.0 && top < STACK_SIZE {
            stack[top] = tree_word(at + 1u);
            top += 1u;
        }
        if ray_entry(load3(at + 2u), load3(at + 5u), origin, inv_dir, t_max) >= 0.0 && top < STACK_SIZE {
            stack[top] = tree_word(at);
            top += 1u;
        }
    }
    return false;
}

/// The closest point on a tree's triangles to a query point.
struct Closest {
    point: vec3<f32>,
    /// The triangle slot it lies on.
    slot: u32,
    /// Barycentric weights of `point` on that triangle's corners.
    barycentric: vec3<f32>,
    distance_squared: f32,
}

/// Returns the closest point to `p` on triangle `corners` and its
/// barycentric weights (Ericson, "Real-Time Collision Detection", 5.1.5).
/// Its `slot` and `distance_squared` are 0.
fn closest_on_triangle(p: vec3<f32>, corners: array<vec3<f32>, 3>) -> Closest {
    let a = corners[0];
    let b = corners[1];
    let c = corners[2];
    let ab = b - a;
    let ac = c - a;
    let ap = p - a;
    let d1 = dot3(ab, ap);
    let d2 = dot3(ac, ap);
    if d1 <= 0.0 && d2 <= 0.0 {
        return Closest(a, 0u, vec3<f32>(1.0, 0.0, 0.0), 0.0);
    }
    let bp = p - b;
    let d3 = dot3(ab, bp);
    let d4 = dot3(ac, bp);
    if d3 >= 0.0 && d4 <= d3 {
        return Closest(b, 0u, vec3<f32>(0.0, 1.0, 0.0), 0.0);
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3);
        return Closest(a + ab * v, 0u, vec3<f32>(1.0 - v, v, 0.0), 0.0);
    }
    let cp = p - c;
    let d5 = dot3(ab, cp);
    let d6 = dot3(ac, cp);
    if d6 >= 0.0 && d5 <= d6 {
        return Closest(c, 0u, vec3<f32>(0.0, 0.0, 1.0), 0.0);
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6);
        return Closest(a + ac * w, 0u, vec3<f32>(1.0 - w, 0.0, w), 0.0);
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return Closest(b + (c - b) * w, 0u, vec3<f32>(0.0, 1.0 - w, w), 0.0);
    }
    let denom = va + vb + vc;
    if abs(denom) <= 1.17549435e-38f {
        return Closest(a, 0u, vec3<f32>(1.0, 0.0, 0.0), 0.0);
    }
    let v = vb / denom;
    let w = vc / denom;
    return Closest(a + ab * v + ac * w, 0u, vec3<f32>(1.0 - v - w, v, w), 0.0);
}

/// Returns the closest point to `p` on any of the tree's triangles that is
/// nearer than the square root of `limit`. If there is none,
/// `distance_squared` is `limit`. Pass `F32_MAX` to search the whole tree.
fn closest_within(tree: Tree, p: vec3<f32>, limit: f32) -> Closest {
    var best = Closest(vec3<f32>(0.0), 0u, vec3<f32>(1.0, 0.0, 0.0), limit);
    if tree.count == 0u {
        return best;
    }
    var stack: array<vec2<u32>, STACK_SIZE>;
    var top = 1u;
    stack[0] = vec2<u32>(select(0u, LEAF, tree.count == 1u), 0u);
    while top > 0u {
        top -= 1u;
        let entry = stack[top];
        if bitcast<f32>(entry.y) >= best.distance_squared {
            continue;
        }
        if (entry.x & LEAF) != 0u {
            let slot = sorted_slot(tree, entry.x & ~LEAF);
            var found = closest_on_triangle(p, slot_corners(tree, slot));
            let d = length_squared(found.point - p);
            if d < best.distance_squared {
                found.slot = slot;
                found.distance_squared = d;
                best = found;
            }
            continue;
        }
        // Visit the nearer child first, so the far one is more often pruned.
        let at = tree.nodes + NODE_WORDS * entry.x;
        let dl = box_distance_squared(load3(at + 2u), load3(at + 5u), p);
        let dr = box_distance_squared(load3(at + 8u), load3(at + 11u), p);
        var first = vec2<u32>(tree_word(at), bitcast<u32>(dl));
        var second = vec2<u32>(tree_word(at + 1u), bitcast<u32>(dr));
        if dr <= dl {
            let swap = first;
            first = second;
            second = swap;
        }
        if top + 2u <= STACK_SIZE {
            stack[top] = second;
            stack[top + 1u] = first;
            top += 2u;
        }
    }
    return best;
}
