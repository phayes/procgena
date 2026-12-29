// Search trees over each request's triangles, built on the GPU, and the ray
// and closest-point queries that use them. There are three meshes to build
// over (`MESH_*`): the input, a layer's simplified working surface, and a
// strict layer's assembled working mesh.
//
// The trees themselves are `package::shared::triangle_tree`. This module
// says where each request's tree is in the batch, and runs its passes over
// every request at once.
//
// Build one mesh's trees, with T triangle slots and `BvhPass.mesh` set:
// 1. `bvh_init` (requests), `bvh_bounds` (T), `bvh_keys` (T + 1).
// 2. Scan the mesh's flags (T + 1), `bvh_list` (T), and sort the list by
//    Morton code then request.
// 3. `bvh_build` (T), then `bvh_refit` (T) once per pass, with
//    `BvhPass.number` counting 1, 2, … up to the batch's refit pass count.

import package::batch::{
    arena, batch, counters, requests, region, item_index, counter,
    request_of_triangle, COUNTER_STRIDE, COUNTER_TRIANGLES, COUNTER_COARSE_TRIANGLES,
    COUNTER_BOUNDS_MIN, COUNTER_BOUNDS_MAX, COUNTER_VERTEX_MIN, COUNTER_VERTEX_MAX,
    REGION_POSITIONS, REGION_CORNERS, REGION_TRI_KEY_MORTON, REGION_TRI_KEY_REQUEST,
    REGION_TRI_FLAGS, REGION_TRI_LIST_A, REGION_TRI_SORTED, REGION_BVH_NODES,
    REGION_BVH_READY, REGION_COARSE_POINTS, REGION_COARSE_TRIS, REGION_COARSE_KEY_MORTON,
    REGION_COARSE_KEY_REQUEST, REGION_COARSE_BVH_FLAGS, REGION_COARSE_LIST_A,
    REGION_COARSE_SORTED, REGION_COARSE_NODES, REGION_COARSE_READY, POINT_WORDS,
    PATCH_TRI_WORDS, WORKGROUP_SIZE, request_of_work_triangle, MODE_EVERYWHERE,
    REGION_WORK_POSITIONS, REGION_WORK_CORNERS, REGION_WORK_KEPT, REGION_WORK_KEY_MORTON,
    REGION_WORK_KEY_REQUEST, REGION_WORK_BVH_FLAGS, REGION_WORK_LIST_A, REGION_WORK_SORTED,
    REGION_WORK_NODES, REGION_WORK_READY,
};
import package::math::F32_MAX;
import package::shared::triangle_tree::{
    Tree, Hit, Closest, NODE_WORDS, order_bits, from_order_bits, slot_corners, centroid,
    morton_code, link_node, fit_node, first_hit, any_hit, closest_within,
};

/// `BvhPass.mesh` values: each request's input, a layer's simplified
/// working surface, or a strict layer's assembled working mesh.
const MESH_INPUT: u32 = 0u;
const MESH_COARSE: u32 = 1u;
const MESH_WORK: u32 = 2u;

/// Where one mesh's triangles and trees live, as word offsets into the arena.
struct MeshSource {
    /// Points, `position_stride` words apart, position first.
    positions: u32,
    position_stride: u32,
    /// Triangles, `corner_stride` words apart: three point numbers first,
    /// counted from the request's first vertex slot.
    corners: u32,
    corner_stride: u32,
    /// The trees' arrays: sort keys, flags (scanned: where each request's
    /// triangles start in the sorted list), list, sorted list, nodes and
    /// refit passes.
    morton: u32,
    request_key: u32,
    flags: u32,
    list: u32,
    sorted: u32,
    nodes: u32,
    ready: u32,
    /// The counter holding each request's triangle count (unused for the
    /// working mesh).
    count: u32,
    /// `MESH_*`: which mesh this is.
    kind: u32,
}

/// Returns where the input's triangles and trees are.
fn input_mesh() -> MeshSource {
    return MeshSource(
        region(REGION_POSITIONS), 3u, region(REGION_CORNERS), 3u,
        region(REGION_TRI_KEY_MORTON), region(REGION_TRI_KEY_REQUEST), region(REGION_TRI_FLAGS),
        region(REGION_TRI_LIST_A), region(REGION_TRI_SORTED), region(REGION_BVH_NODES),
        region(REGION_BVH_READY), COUNTER_TRIANGLES, MESH_INPUT,
    );
}

/// Returns where the simplified working surface's triangles and trees are.
fn coarse_mesh() -> MeshSource {
    return MeshSource(
        region(REGION_COARSE_POINTS), POINT_WORDS, region(REGION_COARSE_TRIS), PATCH_TRI_WORDS,
        region(REGION_COARSE_KEY_MORTON), region(REGION_COARSE_KEY_REQUEST),
        region(REGION_COARSE_BVH_FLAGS), region(REGION_COARSE_LIST_A), region(REGION_COARSE_SORTED),
        region(REGION_COARSE_NODES), region(REGION_COARSE_READY), COUNTER_COARSE_TRIANGLES,
        MESH_COARSE,
    );
}

/// Returns where the strict layers' assembled working meshes and their trees
/// are.
fn work_mesh() -> MeshSource {
    return MeshSource(
        region(REGION_WORK_POSITIONS), 3u, region(REGION_WORK_CORNERS), 3u,
        region(REGION_WORK_KEY_MORTON), region(REGION_WORK_KEY_REQUEST),
        region(REGION_WORK_BVH_FLAGS), region(REGION_WORK_LIST_A), region(REGION_WORK_SORTED),
        region(REGION_WORK_NODES), region(REGION_WORK_READY), 0u, MESH_WORK,
    );
}

/// Returns the mesh this build dispatch works on.
fn build_mesh() -> MeshSource {
    if bvh_pass.mesh == MESH_COARSE {
        return coarse_mesh();
    }
    if bvh_pass.mesh == MESH_WORK {
        return work_mesh();
    }
    return input_mesh();
}

/// Returns how many triangle slots mesh `m` has over the whole batch.
fn slot_count(m: MeshSource) -> u32 {
    return select(batch.total_triangles, batch.total_work_triangles, m.kind == MESH_WORK);
}

/// Returns the request owning triangle slot `slot` of mesh `m`.
fn request_in(m: MeshSource, slot: u32) -> u32 {
    if m.kind == MESH_WORK {
        return request_of_work_triangle(slot);
    }
    return request_of_triangle(slot);
}

/// Returns request `r`'s first triangle slot in mesh `m`.
fn first_in(m: MeshSource, r: u32) -> u32 {
    return select(requests[r].triangle_base, requests[r].out_index_base / 3u, m.kind == MESH_WORK);
}

/// Returns request `r`'s triangle slots in mesh `m`.
fn capacity_in(m: MeshSource, r: u32) -> u32 {
    return select(requests[r].triangle_capacity, requests[r].out_index_capacity / 3u, m.kind == MESH_WORK);
}

/// Returns whether triangle slot `slot` of request `r` holds a triangle of
/// mesh `m`, before the mesh's flags are scanned. The working mesh holds
/// only strict layers' kept triangles.
fn used_in(m: MeshSource, r: u32, slot: u32) -> bool {
    if m.kind == MESH_WORK {
        return requests[r].mode == MODE_EVERYWHERE && requests[r].strict != 0u
            && arena[region(REGION_WORK_KEPT) + slot] != 0u;
    }
    return slot - requests[r].triangle_base < count_in(m, r);
}

/// Which mesh (`MESH_*`) a build dispatch works on, and which refit pass it
/// is, counting from 1.
struct BvhPass {
    number: u32,
    mesh: u32,
}

@group(1) @binding(0) var<uniform> bvh_pass: BvhPass;

/// Returns how many triangles request `r` has in mesh `m`. For the working
/// mesh, only once its flags are scanned.
fn count_in(m: MeshSource, r: u32) -> u32 {
    if m.kind == MESH_WORK {
        let first = first_in(m, r);
        return arena[m.flags + first + capacity_in(m, r)] - arena[m.flags + first];
    }
    return min(counter(r, m.count), requests[r].triangle_capacity);
}

/// Returns request `r`'s tree over its triangles in mesh `m`, whose slots
/// are the batch's triangle slots. Its count and sorted list are only right
/// once the mesh's flags are scanned.
fn tree_in(m: MeshSource, r: u32) -> Tree {
    let first = first_in(m, r);
    // The working mesh's corners are already global vertex slots.
    let base = select(requests[r].vertex_base, 0u, m.kind == MESH_WORK);
    return Tree(
        count_in(m, r),
        m.positions + m.position_stride * base, m.position_stride,
        m.corners, m.corner_stride,
        m.morton, m.sorted + arena[m.flags + first],
        m.nodes + NODE_WORDS * first, m.ready + first,
    );
}

/// Returns the corners of mesh `m`'s triangle slot `slot`, which belongs to
/// request `r`.
fn corners_in(m: MeshSource, r: u32, slot: u32) -> array<vec3<f32>, 3> {
    return slot_corners(tree_in(m, r), slot);
}

/// Returns the corners of the input's triangle slot `slot`, which belongs
/// to request `r`.
fn triangle_corners(r: u32, slot: u32) -> array<vec3<f32>, 3> {
    return corners_in(input_mesh(), r, slot);
}

/// Sets up each request's bounds counters. One item per request.
@compute @workgroup_size(WORKGROUP_SIZE)
fn bvh_init(
    @builtin(global_invocation_id) global_id: vec3<u32>,
    @builtin(num_workgroups) num_workgroups: vec3<u32>,
) {
    let r = item_index(global_id, num_workgroups);
    if r >= batch.request_count {
        return;
    }
    // Empty centroid bounds, ready to grow; with the input, empty vertex
    // bounds for measuring too.
    for (var k = 0u; k < 3u; k++) {
        atomicStore(&counters[r * COUNTER_STRIDE + COUNTER_BOUNDS_MIN + k], 0xffffffffu);
        atomicStore(&counters[r * COUNTER_STRIDE + COUNTER_BOUNDS_MAX + k], 0u);
        if bvh_pass.mesh == MESH_INPUT {
            atomicStore(&counters[r * COUNTER_STRIDE + COUNTER_VERTEX_MIN + k], 0xffffffffu);
            atomicStore(&counters[r * COUNTER_STRIDE + COUNTER_VERTEX_MAX + k], 0u);
        }
    }
}

/// Grows each request's bounds to hold its triangles' centroids.
@compute @workgroup_size(WORKGROUP_SIZE)
fn bvh_bounds(
    @builtin(global_invocation_id) global_id: vec3<u32>,
    @builtin(num_workgroups) num_workgroups: vec3<u32>,
) {
    let slot = item_index(global_id, num_workgroups);
    let m = build_mesh();
    if slot >= slot_count(m) {
        return;
    }
    let r = request_in(m, slot);
    if !used_in(m, r, slot) {
        return;
    }
    let c = centroid(corners_in(m, r, slot));
    for (var k = 0u; k < 3u; k++) {
        atomicMin(&counters[r * COUNTER_STRIDE + COUNTER_BOUNDS_MIN + k], order_bits(c[k]));
        atomicMax(&counters[r * COUNTER_STRIDE + COUNTER_BOUNDS_MAX + k], order_bits(c[k]));
    }
}

/// Flags each used triangle slot and writes its sort keys: the 30-bit
/// Morton code of its centroid within its request's bounds, and its
/// request. Dispatch T + 1 items.
@compute @workgroup_size(WORKGROUP_SIZE)
fn bvh_keys(
    @builtin(global_invocation_id) global_id: vec3<u32>,
    @builtin(num_workgroups) num_workgroups: vec3<u32>,
) {
    let slot = item_index(global_id, num_workgroups);
    let m = build_mesh();
    if slot >= slot_count(m) {
        if slot == slot_count(m) {
            arena[m.flags + slot] = 0u;
        }
        return;
    }
    let r = request_in(m, slot);
    let used = used_in(m, r, slot);
    arena[m.flags + slot] = select(0u, 1u, used);
    arena[m.request_key + slot] = r;
    if !used {
        return;
    }

    // The centroid's place in the request's bounds.
    var lo: vec3<f32>;
    var hi: vec3<f32>;
    for (var k = 0u; k < 3u; k++) {
        lo[k] = from_order_bits(counter(r, COUNTER_BOUNDS_MIN + k));
        hi[k] = from_order_bits(counter(r, COUNTER_BOUNDS_MAX + k));
    }
    arena[m.morton + slot] = morton_code(centroid(corners_in(m, r, slot)), lo, hi);
}

/// Lists the used triangle slots in order, after the flags are scanned.
@compute @workgroup_size(WORKGROUP_SIZE)
fn bvh_list(
    @builtin(global_invocation_id) global_id: vec3<u32>,
    @builtin(num_workgroups) num_workgroups: vec3<u32>,
) {
    let slot = item_index(global_id, num_workgroups);
    let m = build_mesh();
    if slot >= slot_count(m) {
        return;
    }
    if arena[m.flags + slot + 1u] != arena[m.flags + slot] {
        arena[m.list + arena[m.flags + slot]] = slot;
    }
}

/// Finds each inner node's children. One item per triangle slot; slot `i` of
/// a request is its inner node `i`.
@compute @workgroup_size(WORKGROUP_SIZE)
fn bvh_build(
    @builtin(global_invocation_id) global_id: vec3<u32>,
    @builtin(num_workgroups) num_workgroups: vec3<u32>,
) {
    let slot = item_index(global_id, num_workgroups);
    let m = build_mesh();
    if slot >= slot_count(m) {
        return;
    }
    let r = request_in(m, slot);
    link_node(tree_in(m, r), slot - first_in(m, r));
}

/// Stores each inner node's children's bounds once both are known. Run once
/// per pass, counting passes from 1; after enough passes every node is done.
@compute @workgroup_size(WORKGROUP_SIZE)
fn bvh_refit(
    @builtin(global_invocation_id) global_id: vec3<u32>,
    @builtin(num_workgroups) num_workgroups: vec3<u32>,
) {
    let slot = item_index(global_id, num_workgroups);
    let m = build_mesh();
    if slot >= slot_count(m) {
        return;
    }
    let r = request_in(m, slot);
    fit_node(tree_in(m, r), slot - first_in(m, r), bvh_pass.number);
}

// Queries. Each takes a request and searches only its triangles.

/// Returns request `r`'s first input triangle hit before `t_max` by the ray
/// from `origin` along unit direction `dir`, from either side.
fn ray_hit(r: u32, origin: vec3<f32>, dir: vec3<f32>, t_max: f32) -> Hit {
    return first_hit(tree_in(input_mesh(), r), origin, dir, t_max);
}

/// Returns whether the ray from `origin` along unit direction `dir` hits any
/// of request `r`'s input triangles before `t_max`.
fn ray_blocked(r: u32, origin: vec3<f32>, dir: vec3<f32>, t_max: f32) -> bool {
    return any_hit(tree_in(input_mesh(), r), origin, dir, t_max);
}

/// Returns the closest point to `p` on any of request `r`'s input
/// triangles. With no triangles, `distance_squared` is `F32_MAX`.
fn closest_point(r: u32, p: vec3<f32>) -> Closest {
    return closest_point_in(input_mesh(), r, p);
}

/// Returns the closest point to `p` on any of request `r`'s triangles in
/// mesh `m`. With no triangles, `distance_squared` is `F32_MAX`.
fn closest_point_in(m: MeshSource, r: u32, p: vec3<f32>) -> Closest {
    return closest_within(tree_in(m, r), p, F32_MAX);
}
