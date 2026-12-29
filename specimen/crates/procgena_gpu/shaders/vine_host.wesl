// Builds the search tree over the host's triangles. Sort the list by the Morton codes between
// `code` and `link`.

import package::shared::triangle_tree::{centroid, slot_corners, morton_code, link_node, fit_node};
import package::vine_common::{turn, setup, arena, host, region, MORTON, TREE_LIST};

@compute @workgroup_size(64)
fn code(@builtin(global_invocation_id) id: vec3u, @builtin(num_workgroups) groups: vec3u) {
    let slot = id.x + id.y * groups.x * 64u;
    if slot >= setup.triangles { return; }
    let middle = centroid(slot_corners(host(), slot));
    arena[region(MORTON) + slot] = morton_code(middle, setup.low, setup.high);
    arena[region(TREE_LIST) + slot] = slot;
}

@compute @workgroup_size(64)
fn link(@builtin(global_invocation_id) id: vec3u, @builtin(num_workgroups) groups: vec3u) {
    let node = id.x + id.y * groups.x * 64u;
    if node >= setup.triangles { return; }
    link_node(host(), node);
}

// `turn.a` counts the passes from 1.
@compute @workgroup_size(64)
fn fit(@builtin(global_invocation_id) id: vec3u, @builtin(num_workgroups) groups: vec3u) {
    let node = id.x + id.y * groups.x * 64u;
    if node >= setup.triangles { return; }
    fit_node(host(), node, turn.a);
}
