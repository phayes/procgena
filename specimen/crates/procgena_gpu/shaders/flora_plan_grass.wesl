// What the layouts of tufted grasses share, on top of `flora_plan_brush`: how many flower
// stems a tuft has, and flat ribbons for scales, hairs and awns.
//
// The leaves of a tuft are the limbs from 0 on, and its flower stems follow them.
import package::flora_plan_data as d;
import package::flora_plan_data::{word, Piece, Sample};
import package::flora_plan_brush::{flag, fade, buds};
import package::flora_plants_plan::{put, limb};

// The number of this surface in `flora_plan_own`.
const STRIP=128u;

fn head_count() -> u32 {return word(d::PLANT_HEADS);}
// Whether this is the variant with more leaves and fewer flowers.
fn lush() -> bool {return flag(d::LUSH);}
// Whether the flowers are open, so that their anthers hang out.
fn in_flower() -> bool {return fade()==0.0 && !buds();}

// A flat ribbon through two points, each with half the width there. `across` is the direction
// of its width, and `class_of` a class of `flora_rig`.
fn strip2(a:vec3f,b:vec3f,wa:f32,wb:f32,across:vec3f,colour:vec3f,class_of:u32) {
    strip(vec4f(a,wa),vec4f(b,wb),vec4f(0.0),1u,across,colour,class_of);
}
// The same through three points.
fn strip3(a:vec3f,b:vec3f,c:vec3f,wa:f32,wb:f32,wc:f32,across:vec3f,colour:vec3f,class_of:u32) {
    strip(vec4f(a,wa),vec4f(b,wb),vec4f(c,wc),2u,across,colour,class_of);
}
fn strip(a:vec4f,b:vec4f,c:vec4f,rows:u32,across:vec3f,colour:vec3f,class_of:u32) {
    strip4(a,b,c,vec4f(0.0),rows,across,colour,class_of);
}
// The same through up to four points, each with half the width as its fourth number. `rows` is
// one less than the number of points.
fn strip4(a:vec4f,b:vec4f,c:vec4f,e:vec4f,rows:u32,across:vec3f,colour:vec3f,class_of:u32) {
    // 3 is the plain material without a picture.
    let data=rows|(1u<<8u)|(3u<<16u)|(STRIP<<24u);
    put(Piece(a,b,c,vec4f(across,0.0),colour,data,d::OWN,limb,class_of,0u,e.xyz,e.w));
}
fn strip_sample(q:Piece,row:u32,column:u32) -> Sample {
    var points=array<vec4f,4>(q.a,q.b,q.c,vec4f(q.tip,q.extra));
    let point=points[row];
    let u=f32(column);
    let t=f32(row)/f32(q.data&255u);
    return Sample(point.xyz+q.d.xyz*((2.0*u-1.0)*point.w),vec2f(u,t),q.colour*(0.94+0.12*t));
}
