//! Test entry point. No shader or pipeline for this is loaded by Studio.
import package::probe_math::{probe_flip, residual, compare_errors};
import pecania::workgroup::grid::delaunay_grid;
import pecania::workgroup::height::{height_error_grid, height_error_cmp};
import package::procgena_gradient::terrain_hash;

@group(0) @binding(0) var<storage,read_write> cells: array<vec2i>;

@compute @workgroup_size(1)
fn hash_check(@builtin(global_invocation_id) id: vec3u) {
    cells[id.x].x = bitcast<i32>(terrain_hash(cells[id.x],2718u));
}

// Compare the production fast path to the unrestricted wide arithmetic.
// Use a separate input point for the flip and for the covered height site.
@compute @workgroup_size(1)
fn probe_check(@builtin(global_invocation_id) id:vec3u) {
    let i=id.x*6u;
    let a=cells[i];
    let b=cells[i+1u];
    let c=cells[i+2u];
    let d=cells[i+3u];
    let fast=probe_flip(a,b,c,d);
    let general=delaunay_grid(a,b,c,d);
    let heights=vec3i(cells[i+4u],cells[i+5u].x);
    let value=cells[i+5u].y;
    let x=i32(id.x%64u);
    let y=i32((id.x/64u)%64u);
    let p=vec2i(min(x,y),64-max(x,y));
    let e=residual(vec3i(4096-64*(p.x+p.y),64*p.x,64*p.y),heights,value,4096);
    let f=residual(vec3i(63,1953,1953),heights,-1,3969);
    let r=height_error_grid(vec3i(0,0,heights.x),vec3i(64,0,heights.y),
        vec3i(0,64,heights.z),vec3i(p,value));
    let t=height_error_grid(vec3i(0,0,heights.x),vec3i(63,0,heights.y),
        vec3i(0,63,heights.z),vec3i(31,31,-1));
    cells[i]=vec2i(i32(fast.status==general.status && fast.wanted==general.wanted),
        i32(all(e.words==r.numerator.words.xy) && all(f.words==t.numerator.words.xy)
            && compare_errors(e,4096,f,3969)==height_error_cmp(r,t)));
}
