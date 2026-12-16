// Pose one subtree into a private vertex buffer. The shared rest mesh and
// its draw command remain usable by every other instance.
import package::flora_common::{Vertex,Bone,unit};
struct Pose { rotation:vec3f, joint:u32 }
struct Rig { args:vec4u, bones:array<Bone> }
@group(0) @binding(0) var<uniform> pose:Pose;
@group(0) @binding(1) var<storage,read> rig:Rig;
@group(0) @binding(2) var<storage,read> original:array<Vertex>;
@group(0) @binding(3) var<storage,read_write> posed:array<Vertex>;

fn rotate(v:vec3f)->vec3f {
    let angle=length(pose.rotation);
    let axis=unit(pose.rotation);
    let c=cos(angle);
    return v*c + cross(axis,v)*sin(angle) + axis*dot(axis,v)*(1.0-c);
}
@compute @workgroup_size(64)
fn bend(@builtin(global_invocation_id) id:vec3u){
    let i=id.x;
    if i>=rig.args.x {return;}
    var v=original[i];
    let bits=v.padding.y;
    let owner=bits&65535u;
    var joint=owner;
    // Parents precede children. Stop as soon as the selected joint is
    // unreachable, including when it belongs to an unrelated branch.
    while joint>pose.joint {joint=rig.bones[joint].parent;}
    if any(pose.rotation!=vec3f(0)) && joint==pose.joint && joint!=0u && rig.bones[joint].kind>1u {
        let t=select(1.0,f32((bits>>16u)&255u)/255.0,owner==joint);
        let pivot=rig.bones[joint].origin;
        v.position=mix(v.position,pivot+rotate(v.position-pivot),t);
        v.normal=unit(mix(v.normal,rotate(v.normal),t));
    }
    posed[i]=v;
}
