// conifer.js paintConifer. One GPU invocation lays out each seeded shoot
// in order. Each stroke is then a rectangle with analytically clipped ends.
// Depth testing resolves overlap without iterating every needle per texel.
import package::flora_paint_common::p;
import package::flora_shoot::{CAPACITY,Stroke,begin,count_first,recount,finish};
import package::flora_pine::{pine,spruce};
import package::flora_cords::{whipcord,fern_spray};
import package::flora_branchlet::branchlet;

@compute @workgroup_size(1)
fn grow_shoot(@builtin(global_invocation_id) gid:vec3u) {
    begin(gid.x);
    if (p.blooms!=0u && gid.x>=2u)||(p.close!=0u && gid.x==3u) {finish();return;}
    count_first();
    grow(gid.x);
    recount();
    grow(gid.x);
    finish();
}
fn grow(tile:u32){
    switch p.shoot_type {
        case 1u: {pine(tile);}
        case 2u: {spruce(tile);}
        case 18u: {whipcord(tile);}
        case 19u: {fern_spray(tile);}
        default: {branchlet(tile);}
    }
}
@group(0) @binding(3) var<storage,read> lines:array<Stroke>;
@group(0) @binding(4) var<storage,read> fit:array<vec2f>;

struct Varying {
    @builtin(position) position:vec4f,
    @location(0) @interpolate(flat) origin:vec3f,
    @location(1) @interpolate(flat) delta:vec3f,
    @location(2) @interpolate(flat) params:vec4f,
}

@vertex
fn project(@builtin(vertex_index) i:u32)->Varying{
    let index=i/6u;
    let tile=index/CAPACITY;
    let segment=lines[index];
    let k=p.shoot_type;
    let side=f32(p.size/2u);
    let wood=segment.radius<0.0;
    var width=0.0025;
    if k==16u {width=0.007;}
    else if k==4u {width=select(0.0052,0.0068,p.blade_length<0.00699);}
    else if (k>=13u && k<=15u)||k>=18u {width=0.0048;}
    else if k==11u || k==12u {width=0.00148;}
    let sy=side*0.99/p.shoot_length;
    let size=max(max(select(0.78,1.26,wood),abs(segment.radius)*sy),side*select(width,0.0037,wood));
    let origin=vec2f(f32(tile%2u)+0.5,f32(tile/2u)+0.005)*side;
    let scale=vec2f(side*0.495/p.span,sy)*fit[tile];
    var a=segment.origin.xy*scale;
    var b=segment.tip.xy*scale;
    if k>2u {
        if any(segment.origin!=vec3f(0)){a.y=max(a.y,0.002*sy*p.shoot_length);}
        b.y=max(b.y,0.002*sy*p.shoot_length);
    }
    let q=array<vec2f,6>(vec2f(0),vec2f(1,0),vec2f(0,1),vec2f(0,1),vec2f(1,0),vec2f(1));
    let pos=origin+mix(min(a,b)-size,max(a,b)+size,q[i%6u]);
    let clip=(pos/side-1.0)*vec2f(1,-1);
    let params=vec4f(size,segment.light,segment.radius,side);
    return Varying(vec4f(clip,0.5,1.0),vec3f(origin+a,segment.origin.z),
        vec3f(b-a,segment.tip.z-segment.origin.z),params);
}
struct Pixel {
    @location(0) colour:vec4f,
    @location(1) field:vec4f,
    @builtin(frag_depth) depth:f32,
}
@fragment
fn frond(in:Varying)->Pixel {
    let offset=in.position.xy-in.origin.xy;
    let run=in.delta.xy;
    let t=clamp(dot(offset,run)/max(0.00001,dot(run,run)),0.0,1.0);
    let taper=in.params.y>2.0;
    let wood=in.params.z<0.0;
    // Keep bud tips blunt like other wood, even when marked for tapering.
    let width=in.params.x*select(1.0-0.16*t,1.0-0.62*t*t*t*t,taper && !wood);
    let gap=offset-run*t;
    let ridge=1.0-dot(gap,gap)/(width*width);
    if ridge<0.0 {discard;}
    let light=in.params.y-select(0.0,4.0,taper);
    let side=in.params.w;
    let place=fract(floor(in.position.xy)/side);
    let exposure=clamp(place.y+0.8*abs(place.x-0.5),0.0,1.0);
    // Needles shade each other inside a shoot, so darken their bases more than their tips.
    let shade=select(select(0.16,0.3,p.shoot_type<=2u),0.0,wood);
    let value=select(0.62,0.57,wood)-shade+(0.32+shade)*light+0.13*ridge*p.veins
        +(0.18+0.9*shade)*t+0.22*exposure-0.12*p.spots*(1.0-light);
    let colour=select(mix(p.leaf,p.tips,clamp(light*0.59,0.0,0.78)),vec3f(0.46,0.3,0.18),wood)*value;
    let ao=min(1.0,0.67+0.21*light+0.18*exposure);
    let rough=select(sqrt(p.leaf_roughness)+0.06-0.08*ridge,0.84,wood);
    let depth=0.5+(in.origin.z+in.delta.z*t)*0.25/p.shoot_length;
    return Pixel(vec4f(colour,1),vec4f(ao,rough,0.0,0.05+0.086*ridge+0.058*light),depth);
}
