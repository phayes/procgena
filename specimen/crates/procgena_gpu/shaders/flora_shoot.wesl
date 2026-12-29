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
    // Spruces and cords already keep inside their picture.
    bounds[tile]=select(limit/max(limit,extent),vec2f(1),p.shoot_type==2u||p.shoot_type>=18u);
}
// Negative radius marks wood. The extra light offset identifies tapered ends.
fn emit(a:vec3f,b:vec3f,r:f32,light:f32,wood:bool,taper:bool){
    if counting||count>=CAPACITY {return;}
    strokes[tile*CAPACITY+count]=Stroke(a,select(r,-r,wood),b,light+select(0.0,4.0,taper));
    count+=1u;
    if !wood || p.shoot_type>2u {extent=max(extent,max(abs(a.xy),abs(b.xy)));}
}
// The light of every stem. It tells green stems from needles, whose light varies.
const STEM_LIGHT=0.38;
fn stem(a:vec3f,b:vec3f,r:f32,green:bool){emit(a,b,r,STEM_LIGHT,!green,false);}
fn bud(b:vec3f,axis:vec3f,r:f32){emit(b,b+axis*2.2*r,r,0.74,true,true);}
// Needles laid out so far, and in the whole shoot once `recount` has run.
var<private> needles:u32;
var<private> total:u32;
// Set while a shoot is only being counted. Nothing is drawn then.
var<private> counting:bool;

// Lay out the shoot once between `count_first` and `recount`, to learn how many needles
// it has, and then again to draw it.
fn count_first(){counting=true;}
fn recount(){
    total=needles;
    needles=0u;
    cursor=0u;
    count=0u;
    counting=false;
}
// Needles that share a socket, and are kept or left out together.
fn bundle_size()->u32 {
    switch p.shoot_type {
        case 1u: {return max(1u,u32(p.tuft));}
        case 16u: {return 3u;}
        case 11u,14u,15u,18u,19u: {return 2u;}
        default: {return 1u;}
    }
}
// The most needles to keep on one shoot. Bent ones cost twice as much.
fn most_needles()->u32 {
    switch p.shoot_type {
        case 1u: {return select(12000u,4200u,p.weep>0.0&&p.blade_length>0.03);}
        case 2u,8u,9u: {return 12000u;}
        case 16u: {return 4299u;}
        case 19u: {return 4000u;}
        default: {return 4300u;}
    }
}
// The place of item `i` among the `most` that are kept of `n`, or -1 if it is left out.
fn thinned(i:u32,n:u32,most:u32)->i32 {
    if n<=most {return i32(i);}
    let place=(i*most+n-1u)/n;
    return select(-1,i32(place),place<most&&(place*n)/most==i);
}
// Share of the needles to keep. A stroke is wider than a real needle, so a shoot with
// all of them would close into one solid blade.
fn sparseness()->f32 {
    let size=p.blade_length;
    switch p.shoot_type {
        case 1u: {return select(max(0.5,0.95-1.4*size/p.shoot_length),0.62,size<=0.03);}
        case 2u: {return clamp(1.75-50.0*size,0.5,1.0);}
        case 3u: {return 0.72;}
        case 8u,12u: {return 0.6;}
        // The tufts of a modelled larch stand apart, so they can be full.
        case 9u: {return select(0.4,0.85,(p.organ_flags&128u)!=0u);}
        default: {return 1.0;}
    }
}
fn needle(a:vec3f,mid:vec3f,b:vec3f,r:f32,light:f32,bent:bool){
    // Leave out whole bundles, spread evenly.
    let index=needles;
    needles+=1u;
    if counting {return;}
    extent=max(extent,max(abs(a.xy),abs(b.xy)));
    if bent {extent=max(extent,abs(mid.xy));}
    let bundle=bundle_size();
    let kept=thinned(index/bundle,total/bundle,most_needles()/bundle);
    if kept<0 {return;}
    let place=select(u32(kept)*bundle+index%bundle,u32(kept),p.shoot_type==1u);
    if fract(f32(place)*0.754877666)>sparseness() {return;}
    if bent {emit(a,mid,r,light-0.09,false,false);}
    emit(select(a,mid,bent),b,r,light,false,(p.traits & 32u)==0u);
}
fn side_of(axis:vec3f)->vec3f {
    return normalize(vec3f(axis.y,-axis.x,0.0)+vec3f(1e-12,0.0,0.0));
}
fn radial(side:vec3f,face:vec3f,a:f32)->vec3f{return side*cos(a)+face*sin(a);}
