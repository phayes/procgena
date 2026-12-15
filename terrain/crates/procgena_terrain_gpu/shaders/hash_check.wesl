//! Test entry point. No shader or pipeline for this is loaded by Studio.
import package::procgena_gradient::terrain_hash;

@group(0) @binding(0) var<storage,read_write> cells: array<vec2i>;

@compute @workgroup_size(1)
fn hash_check(@builtin(global_invocation_id) id: vec3u) {
    cells[id.x].x = bitcast<i32>(terrain_hash(cells[id.x],2718u));
}
