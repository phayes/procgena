// A shoot owns its random stream. All emitted strokes stay in device memory.
// The vertex stage projects their bounds. Only covered fragments resolve
// the nearest stroke (conifer.js) and feed the shared normal/ORM pass.
import package::flora_paint_common::{p, rand};
const CAPACITY=32768u;
struct Stroke {
    origin:vec3f, radius:f32,
    tip:vec3f, light:f32,
}
@group(0) @binding(0) var<storage,read_write> strokes:array<Stroke>;
@group(0) @binding(1) var<storage,read_write> draws:array<vec4u>;
@group(0) @binding(2) var<storage,read_write> bounds:array<vec2f>;
var<private> cursor:u32;
var<private> seed:u32;
var<private> tile:u32;
var<private> count:u32;
var<private> extent:vec2f;

fn rnd()->f32 {
    let x=rand(seed,cursor);
    cursor+=1u;
    return x;
}
fn jitter()->f32 {return rnd()*2.0-1.0;}
fn begin(index:u32){
    tile=index;
    seed=p.seed+9901u+7297u*tile;
    if p.shoot_type==1u {seed=p.seed+5197u+31583u*tile;}
    if p.shoot_type==2u {seed=p.seed+7381u+7607u*tile;}
}
fn finish(){
    draws[tile]=vec4u(6u*count,1u,tile*CAPACITY*6u,0u);
    let pine=p.shoot_type==1u;
    let limit=vec2f(p.span,p.shoot_length)*select(vec2f(0.953,0.98),vec2f(0.96,0.99),pine);
    bounds[tile]=select(limit/max(limit,extent),vec2f(1),p.shoot_type==2u);
}
// Negative radius marks wood. The extra light offset identifies tapered ends.
fn emit(a:vec3f,b:vec3f,r:f32,light:f32,wood:bool,taper:bool){
    if count>=CAPACITY {return;}
    strokes[tile*CAPACITY+count]=Stroke(a,select(r,-r,wood),b,light+select(0.0,4.0,taper));
    count+=1u;
    if !wood || p.shoot_type>2u {extent=max(extent,max(abs(a.xy),abs(b.xy)));}
}
// The light of every stem. It tells green stems from needles, whose light varies.
const STEM_LIGHT=0.38;
fn stem(a:vec3f,b:vec3f,r:f32,green:bool){emit(a,b,r,STEM_LIGHT,!green,false);}
fn bud(b:vec3f,axis:vec3f,r:f32){emit(b,b+axis*2.2*r,r,0.74,true,true);}
fn needle(a:vec3f,mid:vec3f,b:vec3f,r:f32,light:f32,bent:bool){
    if bent {emit(a,mid,r,light-0.09,false,false);}
    emit(select(a,mid,bent),b,r,light,false,(p.traits & 32u)==0u);
}
fn side_of(axis:vec3f)->vec3f {
    return normalize(vec3f(axis.y,-axis.x,0.0)+vec3f(1e-12,0.0,0.0));
}
fn radial(side:vec3f,face:vec3f,a:f32)->vec3f{return side*cos(a)+face*sin(a);}
