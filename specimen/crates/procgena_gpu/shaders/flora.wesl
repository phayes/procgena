import package::flora_common::{p, axes, vertices, draw, density, voxel};
import package::flora_crown::crown;
import package::flora_basal::trunk;
import package::flora_buds::prepare_leaves;
import package::flora_leaves::leaves;
import package::flora_wood::{wood,prepare_trunk};
import package::flora_regrow::{grow_buds,regrow};
import package::flora_saw::{saw_stems,CUT_WOOD};
import package::flora_socket::plan_trunk_rows;
import package::flora_fern::fern;
import package::flora_sprigs::{gather_cards,grow_organ_model,grow_petal_model,grow_sprig,grow_twiglets,pack_sprig,place_sprigs,settle_sprig};
import package::flora_sprig_blooms::grow_bloom;
import package::flora_blooms::place_blooms;
import package::flora_sprig_heads::grow_heads;
import package::flora_shrub_heads::place_heads;
import package::flora_sprig_harvest::grow_harvest;
import package::flora_harvest::place_harvest;
import package::flora_sprig_needles::grow_needles;
import package::flora_trim::thin_crown;

@compute @workgroup_size(1)
fn start_tree() { draw.instances=1u; trunk(); plan_trunk_rows(); }

// Runs after `trunk_cache`, and only for a plant that is cut or pruned, or whose leaves keep
// between two heights.
@compute @workgroup_size(1)
fn trim_stems() { grow_buds(); saw_stems(); regrow(); thin_crown(); }

@compute @workgroup_size(1)
fn grow_crown(@builtin(workgroup_id) group:vec3u) { crown(group.x); }

@compute @workgroup_size(1)
fn count_sprays(){prepare_leaves();}

@compute @workgroup_size(32)
fn unfold(@builtin(global_invocation_id) id:vec3u) {
    if id.x < p.axis_count && axes[id.x].spray > 0.0 { leaves(id.x); }
}

@compute @workgroup_size(32)
fn rings(@builtin(workgroup_id) group:vec3u,@builtin(local_invocation_index) lane:u32){
    wood(group.x,lane);
}

@compute @workgroup_size(1)
fn grow_fern(@builtin(workgroup_id) group:vec3u){
    if group.x==0u {draw.instances=1u;}
    fern(group.x);
}

// One workgroup sweeps the 48^3 density volume from top to bottom.
// Each layer depends only on the previous one.
@compute @workgroup_size(128)
fn integrate(@builtin(local_invocation_index) lane:u32) {
    let scale = p.leaf_size*p.leaf_size*0.48;
    for(var y=48u;y>0u;y--){
        for(var xz=lane;xz<2304u;xz+=128u){
            let i=(y-1u)*2304u+xz;
            var d=f32(atomicLoad(&density[i]))*scale;
            let x=xz%48u;
            let z=xz/48u;
            if y<48u && x>0u && x<47u && z>0u && z<47u {
                let a=i+2304u;
                let sides=bitcast<f32>(atomicLoad(&density[a-1u]))+bitcast<f32>(atomicLoad(&density[a+1u]))
                    +bitcast<f32>(atomicLoad(&density[a-48u]))+bitcast<f32>(atomicLoad(&density[a+48u]));
                d+=0.86*(0.4*bitcast<f32>(atomicLoad(&density[a]))+0.15*sides);
            }
            atomicStore(&density[i],bitcast<u32>(d));
        }
        storageBarrier();
    }
}

@compute @workgroup_size(64)
fn shade_canopy(@builtin(global_invocation_id) id:vec3u){
    let count=atomicLoad(&draw.count);
    if count>arrayLength(&vertices) {
        atomicStore(&draw.count,0u);
        return;
    }
    if id.x>=count || p.fern!=0u {return;}
    let cell=select(voxel(vertices[id.x].position),vertices[id.x].padding.x,vertices[id.x].part==2u);
    let d=bitcast<f32>(atomicLoad(&density[cell]));
    vertices[id.x].colour *= 0.18+0.82*exp(-1.28*d);
    if vertices[id.x].part==1u && vertices[id.x].material==CUT_WOOD {
        // Cut wood is bright, and only darkens about half as much.
        vertices[id.x].colour=0.45+0.55*vertices[id.x].colour;
        return;
    }
    if vertices[id.x].part==2u {vertices[id.x].padding.x=vertices[id.x].instance;}
    // Heartwood is exposed after canopy shading.
    if vertices[id.x].part==1u && vertices[id.x].padding.x==0xffffffffu {
        vertices[id.x].padding.x=(vertices[id.x].padding.y&65535u)-1u;
        vertices[id.x].colour=mix(vertices[id.x].colour,vec3f(1.35,1.05,0.72),0.58);
    }
}

// Each column of workgroups takes one model, and each invocation one twig or leaf of it.
@compute @workgroup_size(32)
fn model_sprigs(@builtin(workgroup_id) group:vec3u,@builtin(local_invocation_index) lane:u32){
    grow_sprig(group.x,32u*group.y+lane);
}

// Each workgroup moves one twig or leaf.
@compute @workgroup_size(64)
fn pack_sprigs(@builtin(workgroup_id) group:vec3u,@builtin(local_invocation_index) lane:u32){
    pack_sprig(group.x,group.y,lane,64u);
}

@compute @workgroup_size(1)
fn model_twiglets(@builtin(workgroup_id) group:vec3u){grow_twiglets(group.x);}

@compute @workgroup_size(1)
fn model_organs(@builtin(workgroup_id) group:vec3u){grow_organ_model(group.x);}

@compute @workgroup_size(1)
fn model_petals(@builtin(workgroup_id) group:vec3u){grow_petal_model(group.x);}

@compute @workgroup_size(1)
fn model_blooms(@builtin(workgroup_id) group:vec3u){grow_bloom(group.x);}

@compute @workgroup_size(1)
fn arrange_blooms(){place_blooms();}

@compute @workgroup_size(1)
fn model_heads(@builtin(workgroup_id) group:vec3u){grow_heads(group.x);}

@compute @workgroup_size(1)
fn arrange_heads(){place_heads();}

@compute @workgroup_size(1)
fn model_harvest(@builtin(workgroup_id) group:vec3u){grow_harvest(group.x);}

@compute @workgroup_size(1)
fn arrange_harvest(){place_harvest();}

@compute @workgroup_size(1)
fn model_needles(@builtin(workgroup_id) group:vec3u){grow_needles(group.x);}

@compute @workgroup_size(1)
fn arrange_sprigs(){place_sprigs();}

@compute @workgroup_size(1)
fn arrange_cards(@builtin(workgroup_id) group:vec3u){gather_cards(group.x);}

@compute @workgroup_size(32)
fn settle_sprigs(@builtin(global_invocation_id) id:vec3u){settle_sprig(id.x);}

@compute @workgroup_size(32)
fn trunk_cache(@builtin(local_invocation_index) lane:u32){prepare_trunk(lane);}
