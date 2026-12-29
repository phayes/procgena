// A leaf cut into lobes that sweep towards its tip, on both sides of a narrow rib. Several
// layouts have it. After ProcThreeTree 2.31.0, plants/surfaces.js. See flora/LICENSE-TreeGen.
import package::surface::{PI, UP, unit};
import package::flora_plan_data::{Piece, Sample};
import package::flora_plan_own::COMPASS_LEAF;
import package::flora_plan_brush::{own, Own};

// Half the width of the leaf at each of its rows, compared with that of the widest lobe.
const PROFILE=array<f32,21>(0.04,0.07,0.12,0.58,0.69,0.15,0.88,0.97,0.17,1.0,0.94,0.15,0.86,0.76,0.13,0.61,0.49,0.12,
    0.32,0.24,0.01);

// The leaf grows from `base` towards the level direction `dir`. `incline` is the angle between
// the upright and the leaf, and `width` half the width of the leaf.
fn compass_leaf(base:vec3f,dir:vec3f,length:f32,width:f32,incline:f32,colour:vec3f) {
    let spine=dir*sin(incline)+UP*cos(incline);
    own(COMPASS_LEAF,20u,4u,false,Own(vec4f(base,length),vec4f(spine,width),vec4f(unit(cross(dir,UP)),0.0),vec4f(0.0),
        colour,vec3f(0.0),0.0));
}

fn compass_sample(q:Piece,row:u32,column:u32) -> Sample {
    let profile=PROFILE;
    let t=f32(row)/20.0;
    let y=q.b.w*profile[row]*(0.5*f32(column)-1.0);
    let normal=unit(cross(q.c.xyz,q.b.xyz));
    let pos=q.a.xyz+q.b.xyz*(q.a.w*t+0.31*abs(y))+q.c.xyz*y+normal*(0.17*abs(y)+0.04*q.a.w*sin(PI*t));
    return Sample(pos,vec2f(0.25*f32(column),t),q.colour*select(0.88+0.18*t,1.19,column==2u));
}
