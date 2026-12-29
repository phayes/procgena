// Places the ground ferns of New Zealand: fronds with two ranks of divisions along an arching
// midrib, and croziers. After ProcThreeTree 2.31.0, nature/new-zealand-ferns.js. See
// flora/LICENSE-TreeGen.
import package::flora_common::p;
import package::surface::{PI, UP, unit};
import package::flora_plan_data::{number, rand, around, Piece, Sample};
import package::flora_plants_plan::{TAU, TURN};
import package::flora_plan_brush::{begin_layout, end_layout, flattened, power, count_at};
import package::flora_plan_herb::{ink, polar, either_way, varied, new_limb, herb, closed_herb, Herb, Spot, spot,
    next_hoop, on_hoop, Curve, LEAN, QUAD, draw_stalk, ball, ball_as, BARK, LEAF, PETAL, FRUIT};
import package::flora_plan_herb_shapes::KNOBBLY;
import package::flora_plan_values::fronds as n;

// Forms, in the order of plan-nz-fronds.mjs.
const CROWN=0u;
const KIOKIO=1u;
const HEN=2u;
const SHINING=3u;
const PLUME=4u;
const KIDNEY=5u;
const KING=6u;
const BUTTON=7u;
const UMBRELLA=8u;

fn base() -> vec3f {return p.leaf_colour;}
fn accent() -> vec3f {return p.tip_colour;}
fn count() -> u32 {return count_at(n::COUNT);}

// The numbers of these surfaces in `flora_plan_own`.
const LEAFLET=178u;
const RIB=179u;
const CROZIER=180u;
const STUMP=181u;
const KIDNEY_BLADE=182u;

fn frond_sample(q:Piece,row:u32,column:u32) -> Sample {
    let at=spot(q,row,column);
    switch q.data>>24u {
        case LEAFLET:{return leaflet_sample(q,at);}
        case RIB,CROZIER:{return rib_sample(q,at);}
        case STUMP:{return stump_sample(q,at);}
        default:{return kidney_sample(q,at);}
    }
}

// Midribs -----------------------------------------------------------------------------------

// A midrib in the upright plane of the azimuth `a`. Its slope runs from `start` to `end` with
// the power `bend` of the distance. `quick` is above 1 if it gets there before the tip. The
// midrib drifts to the side by `sway`, and rests on the ground at the height `ground`.
struct Spine {root:vec3f, a:f32, long:f32, start:f32, end:f32, bend:f32, quick:f32, sway:f32, ground:f32}
fn arch(root:vec3f,a:f32,long:f32,start:f32,end:f32,bend:f32,sway:f32) -> Spine {
    return Spine(root,a,long,start,end,bend,1.0,sway,0.04);
}
// A crozier. It stands at the slope `lean` up to `height`, and then winds up `turns` times around
// a coil of the radius `coil`.
struct Koru {root:vec3f, a:f32, height:f32, coil:f32, lean:f32, turns:f32}
fn koru_length(k:Koru) -> f32 {return k.height+k.coil*k.turns*PI;}

const MOST_STEPS=90u;
const KORU_STEPS=90u;
const SPINE_STEPS=28u;

// The midrib that `grow_spine` or `grow_koru` has made last. x and y are the distance from its
// foot and the height above it at each step, and z the slope before the step.
var<private> steps:u32;
var<private> path:array<vec3f,MOST_STEPS+1u>;
var<private> path_root:vec3f;
var<private> path_a:f32;
var<private> path_drift:f32;

fn begin_path(root:vec3f,a:f32,drift:f32,n:u32) {
    steps=n;
    path_root=root;
    path_a=a;
    path_drift=drift;
    path[0]=vec3f(0.0);
}
fn next_step(i:u32,slope:f32,long:f32,ground:f32) {
    var q=slope;
    // A frond that reaches the ground levels out and rests on it.
    if q<0.0 && q>-1.6 {q=max(q,min(0.06,-6.0*(path_root.y+path[i-1u].y-ground)/long));}
    path[i]=vec3f(path[i-1u].xy+vec2f(cos(q),sin(q))*long/f32(steps),q);
    if i==1u {path[0].z=q;}
}
fn grow_spine(s:Spine) {
    begin_path(s.root,s.a,s.sway*s.long,SPINE_STEPS);
    for(var i=1u;i<=steps;i++) {
        let t=min(1.0,(f32(i)-0.5)/f32(steps)*s.quick);
        next_step(i,s.start+(s.end-s.start)*power(t,s.bend),s.long,s.ground);
    }
}
fn grow_koru(k:Koru) {
    begin_path(k.root,k.a,0.0,KORU_STEPS);
    let long=koru_length(k);
    let split=k.height/long;
    for(var i=1u;i<=steps;i++) {
        let s=(f32(i)-0.5)/f32(steps);
        var q=k.lean+0.12*s/split;
        if s>=split {q=k.lean+0.12+k.turns*TAU*(1.0-sqrt(max(0.0,1.0-(s-split)/(1.0-split))));}
        next_step(i,q,long,0.04);
    }
}

fn path_point(s:f32) -> vec3f {
    let at=saturate(s)*f32(steps);
    let i=min(steps-1u,u32(at));
    let q=mix(path[i].xy,path[i+1u].xy,at-f32(i));
    return path_root+polar(path_a,q.x,q.y)+path_side()*(path_drift*s*s);
}
fn path_slope(s:f32) -> f32 {
    let at=saturate(s)*f32(steps)+0.5;
    let i=min(steps-1u,u32(at));
    return mix(path[i].z,path[i+1u].z,min(1.0,at-f32(i)));
}
fn path_side() -> vec3f {return vec3f(-sin(path_a),0.0,cos(path_a));}
fn path_ahead(s:f32) -> vec3f {let q=path_slope(s); return polar(path_a,cos(q),sin(q));}
// The way that the upper face of an arching frond looks.
fn path_over(s:f32) -> vec3f {let q=path_slope(s); return polar(path_a,-sin(q),cos(q));}

// The colours of stalks, by number.
const EVEN=0u;
const DARK_FOOT=1u;
const GREEN_TIP=2u;
const BARKY=3u;

// Draws a stalk along the midrib, which is `r` thick at the foot and `s` at the tip.
fn stalk(o:Spine,r:f32,s:f32,colour:vec3f,rows:u32,cols:u32) {stalk_as(o,r,s,colour,rows,cols,EVEN,vec3f(0.0));}
fn stalk_as(o:Spine,r:f32,s:f32,colour:vec3f,rows:u32,cols:u32,paint:u32,mark:vec3f) {
    closed_herb(RIB,rows,cols,BARK,Herb(vec4f(o.root,r),vec4f(o.a,o.long,o.start,o.end),
        vec4f(o.bend,o.quick,o.sway,o.ground),vec4f(s,0.0,0.0,0.0),colour,mark,f32(paint)));
}
fn rib_sample(q:Piece,at:Spot) -> Sample {
    let coiled=(q.data>>24u)==CROZIER;
    if at.row==0u && at.column==0u {
        if coiled {grow_koru(Koru(q.a.xyz,q.b.x,q.b.y,q.b.z,q.b.w,q.c.x));}
        else {grow_spine(Spine(q.a.xyz,q.b.x,q.b.y,q.b.z,q.b.w,q.c.x,q.c.y,q.c.z,q.c.w));}
    }
    let t=at.t;
    if at.column==0u {next_hoop(at.row,path_point(t),path_point(min(1.0,t+0.001))-path_point(max(0.0,t-0.001)));}

    var r=mix(q.a.w,q.d.x,t);
    var c=q.colour*(0.78+0.26*t);
    if coiled {
        let split=q.b.y/koru_length(Koru(q.a.xyz,q.b.x,q.b.y,q.b.z,q.b.w,q.c.x));
        r=q.a.w;
        if t>=split {r=q.a.w*(1.0-0.62*(t-split)/(1.0-split));}
        c=q.colour*(0.82+0.22*t);
    }
    switch u32(q.extra) {
        case DARK_FOOT:{c=mix(q.tip,q.colour,min(1.0,5.0*t))*(0.9+0.2*t);}
        case GREEN_TIP:{c=mix(q.colour,q.tip,0.55*t*t);}
        case BARKY:{c=mix(mix(ink(0x2c2018u),q.colour,min(1.0,6.0*t)),q.tip,max(0.0,1.3*t-0.4))*0.95;}
        default:{}
    }
    return Sample(on_hoop(TAU*at.u,r),vec2f(at.u,t),c);
}

// Divisions ---------------------------------------------------------------------------------

// Outlines of a flat division, with their markings.
const BLUNT=0u;
const ATTACHED=1u;
const SICKLE=2u;
const SICKLE_YOUNG=3u;
const CUT=4u;
const PLANTLET=5u;
const SAW_LEFT=6u;
const SAW_RIGHT=7u;
const TAPERED=8u;
const PINNULE=9u;
const DISC=10u;
const SPIKED=11u;
const SPORE_CUP=12u;

fn outline(shape:u32,t:f32,x:f32) -> f32 {
    switch shape {
        case BLUNT:{return sqrt(max(0.0,1.0-t*t*t*t))*min(1.0,0.5+4.0*t);}
        case ATTACHED:{return power(1.0-t*t*t,0.8)*(1.0+0.35*power(1.0-t,6.0));}
        case SICKLE,SICKLE_YOUNG:{return (1.0-power(t,2.2))*min(1.0,0.72+3.0*t)*1.08;}
        case CUT:{
            var wide=array<f32,4>(0.3,1.0,0.62,0.42);
            return wide[u32(t*3.0+0.5)];
        }
        case PLANTLET:{
            var wide=array<f32,3>(0.2,1.0,0.55);
            return wide[u32(t*2.0+0.5)];
        }
        // The base is cut away below and swells above. The teeth are shallow.
        case SAW_LEFT,SAW_RIGHT:{
            let below=select(x>0.0,x<0.0,shape==SAW_RIGHT);
            return (1.0-power(t,2.1))*min(1.0,select(0.3,0.62,below)+5.5*t)*select(1.02,1.085,u32(t*9.0+0.5)%2u==1u);
        }
        case TAPERED:{return select(1.0,0.3,t>0.0);}
        case PINNULE:{return power(1.0-power(t,5.0),0.7)*min(1.0,0.62+4.0*t);}
        case DISC:{return sqrt(max(0.0,1.0-(2.0*t-1.0)*(2.0*t-1.0)))*1.02+0.03;}
        case SPIKED:{return 1.0-0.55*t;}
        default:{return 0.75+0.35*t;}
    }
}
// How high the margin ripples, and how often.
fn ripple(shape:u32) -> vec2f {
    switch shape {
        case SICKLE,SICKLE_YOUNG:{return vec2f(0.2,3.2);}
        case PINNULE:{return vec2f(0.13,1.5);}
        default:{return vec2f(0.0);}
    }
}
fn marked(shape:u32,t:f32,x:f32,c:vec3f,mark:vec3f) -> vec3f {
    let middle=x==0.0;
    switch shape {
        case SICKLE:{return mix(c,mark,select(0.0,0.45,middle));}
        case SICKLE_YOUNG:{return mix(c,mark,0.5*power(t,0.8));}
        case SAW_LEFT,SAW_RIGHT:{
            if middle {return mix(c,mark,0.3);}
            return c*select(1.0,1.05,abs(x)<0.6);
        }
        case PINNULE:{return mix(c,mark,select(0.0,0.35,middle));}
        case DISC:{return c*(1.0+0.06*(1.0-abs(x)));}
        default:{return c;}
    }
}

// How a division hangs, bends to the side and folds along its middle, and how bright its foot is.
struct Hang {droop:f32, curve:f32, fold:f32, light:f32}
fn plain() -> Hang {return Hang(0.1,0.0,0.2,0.86);}

// A flat division at `at` that grows along `dir` with its upper side towards `over`. `half` is
// half its width.
fn leaflet(at:vec3f,dir:vec3f,over:vec3f,long:f32,half:f32,colour:vec3f,shape:u32,h:Hang,rows:u32,cols:u32,material:u32) {
    leaflet_marked(at,dir,over,long,half,colour,shape,h,rows,cols,material,vec3f(0.0));
}
fn leaflet_marked(at:vec3f,dir:vec3f,over:vec3f,long:f32,half:f32,colour:vec3f,shape:u32,h:Hang,rows:u32,cols:u32,
    material:u32,mark:vec3f) {
    herb(LEAFLET,rows,cols,material,Herb(vec4f(at,long),vec4f(dir,half),vec4f(over,0.0),
        vec4f(h.droop,h.curve,h.fold,h.light),colour,mark,f32(shape)));
}
fn leaflet_sample(q:Piece,at:Spot) -> Sample {
    let shape=u32(q.extra);
    let t=at.t;
    let x=2.0*at.u-1.0;
    let w=q.b.w*max(0.03,outline(shape,t,x));
    let wave=ripple(shape);
    let across=x*w+q.d.y*q.a.w*t*t;
    let lift=q.d.z*abs(x)*w-q.d.x*q.a.w*t*t+wave.x*q.b.w*x*sin(wave.y*TAU*t+q.a.x*90.0);
    var pos=q.a.xyz+q.b.xyz*(q.a.w*t)+cross(q.b.xyz,q.c.xyz)*across+q.c.xyz*lift;
    pos.y=max(0.002,pos.y);
    let c=q.colour*(q.d.w+(1.12-q.d.w)*t-0.07*abs(x));
    return Sample(pos,vec2f(at.u,t),marked(shape,t,x,c,q.tip));
}

// The place of a division in two ranks along the midrib. `u` runs from 0 to 1 along the ranks,
// and `side` is -1 or 1.
struct Seat {u:f32, side:f32, at:vec3f, over:vec3f, s:f32}
fn seat(i:u32,pairs:u32,start:f32,end:f32,stagger:f32) -> Seat {
    let side=select(-1.0,1.0,i%2u==1u);
    let u=(f32(i/2u)+0.5+stagger*side)/f32(pairs);
    let s=start+(end-start)*u;
    return Seat(u,side,path_point(s),path_over(s),s);
}
// The way a division grows that points forward by the angle `pitch`.
fn outwards(o:Seat,pitch:f32) -> vec3f {return path_side()*(o.side*cos(pitch))+path_ahead(o.s)*sin(pitch);}

// Draws a crozier with `scales` scales, and leaves its midrib in `path`.
fn koru(k:Koru,thick:f32,colour:vec3f,scales:u32,scale:vec3f) {
    new_limb(k.root,k.root+polar(k.a,cos(k.lean)*k.height,sin(k.lean)*k.height));
    closed_herb(CROZIER,44u,6u,BARK,Herb(vec4f(k.root,thick),vec4f(k.a,k.height,k.coil,k.lean),vec4f(k.turns,0.0,0.0,0.0),
        vec4f(0.0),colour,vec3f(0.0),0.0));
    grow_koru(k);
    let split=k.height/koru_length(k);
    for(var i=0u;i<scales;i++) {
        let s=0.04+0.9*power(f32(i)/f32(scales),0.8);
        let q=f32(i)*TURN;
        let over=path_over(s);
        var dir=path_side()*cos(q)+over*sin(q);
        // On the coil the scales point away from its middle.
        if s>split && sin(q)>0.0 {dir-=over*(1.4*sin(q));}
        dir=normalize(dir+path_ahead(s)*0.7);
        var face=cross(path_side(),dir);
        if dot(face,face)<0.02 {face=over;}
        leaflet(path_point(s),dir,normalize(face),thick*(2.0+rand()),thick*0.3,scale,BLUNT,plain(),1u,1u,BARK);
    }
}

// An upright stock that is `r` thick at the foot and `s` at the top. Its knobs, which stand out by
// the fraction `knobs`, change places from row to row.
fn stump(high:f32,r:f32,s:f32,knobs:f32,rows:u32,colour:vec3f) {
    closed_herb(STUMP,rows,12u,BARK,Herb(vec4f(0.0,high,0.0,r),vec4f(0.0),vec4f(0.0),vec4f(knobs,s,0.0,0.0),
        colour,vec3f(0.0),0.0));
}
fn stump_sample(q:Piece,at:Spot) -> Sample {
    let a=(at.u%1.0)*TAU;
    let r=mix(q.a.w,q.d.y,at.t)*(1.0+q.d.x*cos(5.0*a+f32(at.row)*PI));
    return Sample(UP*(q.a.y*at.t)+around(UP,a)*r,vec2f(at.u,at.t),q.colour*(0.78+0.26*at.t));
}

// Crown fern --------------------------------------------------------------------------------

// How far through the crown a frond is, from 1 for the outermost to 0.
fn outermost(i:u32) -> f32 {return 1.0-(f32(i)+0.5)/f32(count());}

fn crown(phase:f32) {
    let wood=ink(0x4a3626u);
    let rib=mix(base(),ink(0xc3c47cu),0.6);
    new_limb(vec3f(0.0),vec3f(0.0,0.13,0.0));
    stump(1.05*0.13,0.05,0.042,0.16,10u,wood);
    for(var i=0u;i<40u;i++) {
        let a=f32(i)*TURN;
        leaflet(polar(a,0.042,0.02+0.115*f32(i)/40.0),polar(a,0.65,0.75),polar(a,-0.75,0.65),0.035,0.005,varied(wood,0.6),
            BLUNT,plain(),1u,2u,BARK);
    }

    for(var i=0u;i<count();i++) {
        let outer=outermost(i);
        let a=phase+f32(i)*TURN;
        let long=(0.88+0.1*either_way())*(0.9+0.14*outer);
        let start=1.42-0.38*outer;
        let end=0.72-1.02*outer+0.12*either_way();
        let line=arch(polar(a,0.03,0.12),a,long,start,end,1.5,0.05*either_way());
        let green=varied(mix(base(),accent(),0.45*(1.0-outer)+0.1*rand()),0.4);
        begin_frond(line);
        stalk(line,0.0048,0.001,rib,12u,5u);
        for(var k=0u;k<88u;k++) {
            let o=seat(k,44u,0.05,0.995,0.22);
            let size=0.092*min(1.0,0.13+1.55*o.u)*power(1.0-power(o.u,3.4),0.85)+0.006;
            leaflet(o.at,outwards(o,0.16+0.55*o.u*o.u),o.over,size,0.0112*(1.0-0.3*o.u),green,ATTACHED,
                Hang(0.07,-0.09*o.side,0.12,0.88),4u,2u,LEAF);
        }
    }

    // Young fronds stand upright in the middle. Their tips are still rolled.
    for(var i=0u;i<8u;i++) {
        let a=phase+0.4+f32(i)*TAU/8.0;
        let h=0.56+0.17*rand();
        let k=Koru(polar(a,0.025,0.12),a,h,0.029,1.27+0.05*either_way(),1.7);
        koru(k,0.0085,mix(accent(),ink(0xd2d97eu),0.35),14u,ink(0xb98d55u));
        let reach=h/koru_length(k);
        for(var j=0u;j<52u;j++) {
            let o=seat(j,26u,0.08,reach*0.98,0.22);
            leaflet(o.at,normalize(outwards(o,0.5)+o.over*0.55),o.over,0.012+0.026*sin(PI*min(1.0,0.12+o.u*0.8)),0.0075,accent(),
                ATTACHED,Hang(-0.2,-0.2*o.side,0.2,0.86),2u,2u,LEAF);
        }
    }

    // Fertile fronds are taller and narrower, with thin brown divisions.
    let spore=ink(0x5b3a22u);
    for(var i=0u;i<3u;i++) {
        let a=phase+1.1+f32(i)*2.2;
        let line=arch(polar(a,0.02,0.12),a,0.93,1.45,1.1,1.0,0.0);
        begin_frond(line);
        stalk(line,0.004,0.0012,rib,12u,5u);
        for(var k=0u;k<60u;k++) {
            let o=seat(k,30u,0.12,0.99,0.22);
            let dir=outwards(o,0.25);
            leaflet(o.at,dir,o.over,0.012,0.009,accent(),ATTACHED,plain(),2u,2u,LEAF);
            leaflet(o.at,dir,o.over,0.062*power(sin(PI*(0.1+0.84*o.u)),0.7),0.0028,spore,BLUNT,
                Hang(0.12,-0.25*o.side,0.2,0.95),3u,2u,BARK);
        }
    }
}

// Starts a frond along `line`, which stays in `path`.
fn begin_frond(line:Spine) {
    grow_spine(line);
    new_limb(line.root,path_point(1.0));
}

// Kiokio ------------------------------------------------------------------------------------

fn kiokio(phase:f32) {
    let rib=mix(base(),ink(0xb7ae62u),0.55);
    let blush=ink(0xc9584eu);
    new_limb(vec3f(0.0),vec3f(0.0,0.05,0.0));
    for(var i=0u;i<26u;i++) {
        let a=f32(i)*TURN;
        leaflet(polar(a,0.03*sqrt(f32(i)/26.0),0.0),polar(a,0.5,0.85),polar(a,-0.85,0.5),0.055,0.008,varied(ink(0x5b4029u),0.6),
            BLUNT,plain(),2u,2u,BARK);
    }

    for(var i=0u;i<count();i++) {
        let outer=outermost(i);
        let a=phase+f32(i)*TURN;
        let long=1.28*(0.8+0.25*rand())*(0.8+0.25*outer);
        let start=1.32-0.3*outer;
        let end=-0.62-0.62*outer+0.25*either_way();
        let line=arch(polar(a,0.03,0.0),a,long,start,end,1.12,0.12*either_way());
        let young=i+2u>=count();
        var green=mix(mix(base(),accent(),0.5),blush,0.2);
        if !young {green=mix(base(),accent(),0.35*rand());}
        green=varied(green,0.35);
        begin_frond(line);
        stalk(line,0.0062,0.0014,rib,14u,5u);
        for(var k=0u;k<34u;k++) {
            let o=seat(k,17u,0.2,0.99,0.22);
            let size=0.235*(0.42+0.95*o.u)*sqrt(1.0-power(o.u,2.6))*(0.95+0.1*rand())+0.02;
            leaflet_marked(o.at,outwards(o,0.1+0.75*power(o.u,2.2)),o.over,size,0.026*(1.0-0.35*o.u),green,
                select(SICKLE,SICKLE_YOUNG,young),Hang(0.24,-0.17*o.side,0.16,0.86),8u,2u,LEAF,select(rib,blush,young));
        }

        // Fertile fronds are nothing but dark threads along a green rib.
        if i%7u!=2u {continue;}
        let fertile=arch(polar(a+1.0,0.03,0.0),a+1.2,0.95,1.4,0.5,2.0,0.0);
        begin_frond(fertile);
        stalk(fertile,0.005,0.0015,rib,12u,5u);
        for(var k=0u;k<48u;k++) {
            let o=seat(k,24u,0.35,0.99,0.22);
            leaflet(o.at,outwards(o,0.35),o.over,0.17*sqrt(1.0-power(o.u,2.2))+0.01,0.0026,ink(0x4a3222u),BLUNT,
                Hang(0.12,-0.3*o.side,0.2,0.95),5u,2u,BARK);
        }
    }
}

// Hen and chickens --------------------------------------------------------------------------

fn hen(phase:f32) {
    let rib=mix(base(),ink(0x9fb35eu),0.45);
    let dark=ink(0x4c3a26u);
    let sag=0.16;
    for(var i=0u;i<count();i++) {
        let outer=outermost(i);
        let a=phase+f32(i)*TURN;
        let long=0.92*(0.82+0.22*rand())*(0.82+0.22*outer);
        let start=1.42-0.36*outer;
        let end=0.2-0.95*outer+0.2*either_way();
        let line=arch(polar(a,0.022,0.0),a,long,start,end,1.15,0.08*either_way());
        let green=varied(mix(base(),accent(),0.25*rand()+0.2*(1.0-outer)),0.4);
        begin_frond(line);
        stalk_as(line,0.0052,0.0011,rib,12u,5u,DARK_FOOT,dark);
        for(var k=0u;k<30u;k++) {
            let o=seat(k,15u,0.26,0.985,0.22);
            let dir=outwards(o,0.2+0.6*power(o.u,1.6));
            let across=cross(dir,o.over);
            let reach=0.17*(1.0-power(o.u,1.5))*(0.9+0.18*rand())+0.014;
            leaflet(o.at,dir,o.over,reach,0.0016+0.0016*(1.0-o.u),mix(green,rib,0.5),BLUNT,Hang(sag,0.0,0.0,0.86),3u,1u,LEAF);

            // Pairs of cut segments, and one at the end.
            let parts=max(3u,u32(8.0*(1.0-0.7*power(o.u,1.4))+0.5));
            for(var j=0u;j<=2u*parts;j++) {
                let last=j==2u*parts;
                let w=select(select(-1.0,1.0,j%2u==1u),0.0,last);
                let q=select(0.09+0.86*(f32(j/2u)+0.22*w)/f32(parts),0.93,last);
                let at=o.at+dir*(reach*q)-o.over*(sag*reach*q*q);
                let size=(0.026*(1.0-0.5*q)+0.006)*(0.55+0.5*(1.0-o.u));
                leaflet(at,normalize(across*(0.8*w)+dir*select(0.72,1.0,last)),o.over,size,size*0.27,green,CUT,
                    Hang(0.12,0.0,0.2,0.9),3u,2u,LEAF);
            }

            // Plantlets sit on the upper face, each with a few tiny fronds.
            if outer<0.25 || (i32(k/2u)*7+i32(o.side)+i32(i)*5)%6>0 || o.u>0.93 {continue;}
            plantlet(o,dir,reach,sag,dark,phase*7.0+f32(k/2u));
        }
    }
}
fn plantlet(o:Seat,dir:vec3f,reach:f32,sag:f32,dark:vec3f,turn:f32) {
    let q=0.35+0.45*rand();
    let foot=o.at+dir*(reach*q)-o.over*(sag*reach*q*q);
    let lime=varied(ink(0xa9cf4cu),0.3);
    ball(foot,UP,0.0036,0.0036,dark,2u,4u,FRUIT);
    for(var m=0u;m<3u;m++) {
        let g=turn+f32(m)*2.2;
        let high=0.012+0.009*rand();
        let up=normalize(polar(g,0.5,0.85));
        leaflet(foot,up,polar(g,-0.85,0.5),high,0.0011,lime,BLUNT,Hang(0.0,0.0,0.0,0.86),1u,1u,LEAF);
        for(var k=0u;k<3u;k++) {
            leaflet(foot+up*high,normalize(polar(g+0.75*(f32(k)-1.0),0.9,0.4)),polar(g,-0.4,0.9),0.021,0.0075,lime,PLANTLET,
                Hang(0.25,0.0,0.2,0.95),2u,2u,LEAF);
        }
    }
}

// Shining spleenwort ------------------------------------------------------------------------

fn shining(phase:f32) {
    let rib=ink(0x3a2a1cu);
    for(var i=0u;i<count();i++) {
        let outer=outermost(i);
        let a=phase+f32(i)*TURN;
        let long=0.98*(0.75+0.3*rand())*(0.85+0.18*outer);
        let start=1.4-0.36*outer;
        let end=0.45-1.05*outer+0.22*either_way();
        let line=arch(polar(a,0.025,0.0),a,long,start,end,1.2,0.1*either_way());
        var fresh=0.75;
        if i+4u<=count() {fresh=0.22*rand();}
        let green=varied(mix(base(),accent(),fresh),0.35);
        begin_frond(line);
        stalk_as(line,0.0056,0.0018,rib,12u,5u,GREEN_TIP,green);
        for(var k=0u;k<20u;k++) {
            let o=seat(k,10u,0.27,0.95,0.25);
            let dir=normalize(outwards(o,0.12+0.5*o.u*o.u)+o.over*(0.12*either_way()));
            let size=0.195*(1.0-0.55*power(o.u,1.8))*(0.93+0.12*rand());
            saw_blade(o.at,dir,o.over,size,0.028*(1.0-0.32*o.u*o.u),green,o.side);
        }
        saw_blade(path_point(1.0),path_ahead(1.0),path_over(1.0),0.12,0.021,green,1.0);
    }
    let young=mix(accent(),rib,0.3);
    koru(Koru(polar(phase+2.0,0.02,0.0),phase+2.0,0.34,0.03,1.35,1.6),0.006,young,20u,ink(0x5a4630u));
    koru(Koru(polar(phase+4.4,0.02,0.0),phase+4.4,0.22,0.026,1.3,1.8),0.0055,young,16u,ink(0x5a4630u));
}
fn saw_blade(at:vec3f,dir:vec3f,over:vec3f,size:f32,half:f32,green:vec3f,side:f32) {
    leaflet_marked(at,dir,over,size,half,green,select(SAW_LEFT,SAW_RIGHT,side>0.0),Hang(0.2,-0.12*side,0.1,0.86),9u,4u,LEAF,
        accent());
}

// Prince of Wales feathers ------------------------------------------------------------------

fn plume(phase:f32) {
    let rib=ink(0x6d6a35u);
    let top=0.14;
    new_limb(vec3f(0.0),vec3f(0.0,top,0.0));
    stump(1.06*top,0.055,0.045,0.18,8u,ink(0x33241au));
    for(var i=0u;i<count();i++) {
        let outer=outermost(i);
        let a=phase+f32(i)*TURN;
        let long=1.02*(0.88+0.16*rand())*(0.8+0.22*outer);
        let start=1.3-0.42*outer;
        let end=-0.35-1.0*outer+0.2*either_way();
        let line=arch(polar(a,0.028,top),a,long,start,end,1.25,0.12*either_way());
        let green=varied(mix(base(),accent(),0.3*rand()+0.3*(1.0-outer)),0.35);
        begin_frond(line);
        stalk(line,0.0046,0.001,mix(rib,green,0.35),12u,5u);

        // The frond is widest above the middle and narrows to tiny divisions at the foot.
        for(var k=0u;k<50u;k++) {
            let o=seat(k,25u,0.06,0.995,0.22);
            let dir=outwards(o,0.16+0.62*power(o.u,1.6));
            let across=cross(dir,o.over);
            let wide=power(sin(PI*power(min(1.0,0.03+0.97*o.u),0.86)),0.85);
            let reach=0.168*wide*(0.86+0.28*rand())+0.008;
            leaflet(o.at,dir,o.over,reach,0.007,green*0.6,BLUNT,Hang(0.09,0.0,0.0,0.8),3u,1u,LEAF);
            let segments=max(3u,u32(14.0*reach/0.168+0.5));
            for(var j=0u;j<4u*segments;j++) {
                let w=j%4u;
                let tall=w>1u;
                let q=(f32(j/4u)+0.5+0.3*either_way())/f32(segments);
                var lift=0.7;
                if tall {lift+=0.5*rand();} else {lift=0.1+0.25*rand();}
                let sideways=select(-1.0,1.0,w%2u==1u)*select(1.0,0.5,tall);
                let out=normalize(across*sideways+dir*0.75+o.over*lift);

                // The broad side of an upright segment is turned along the division.
                let face=flattened(o.over-dir*0.4,out);
                let size=(0.019+0.012*rand())*(0.45+0.55*min(1.0,reach/0.09))*(1.25-0.5*q);
                leaflet(o.at+dir*(reach*q)-o.over*(0.09*reach*q*q),out,face,size,0.0047,select(mix(green,green*0.55,0.55),green,tall),
                    TAPERED,Hang(0.1,0.0,0.0,0.72),1u,1u,LEAF);
            }
        }
    }
    for(var i=0u;i<2u;i++) {
        let a=phase+1.7*f32(i);
        koru(Koru(polar(a,0.015,top),a,0.16+0.1*f32(i),0.024,1.4,1.9),0.006,ink(0x8a7440u),26u,ink(0xa98a55u));
    }
}

// Kidney fern -------------------------------------------------------------------------------

const MOST_FEET=128u;
var<private> feet:array<vec3f,MOST_FEET>;

// A round blade with a notch. Two lobes meet behind it.
struct Blade {at:vec3f, size:f32, face:f32, tilt:f32, cup:f32, wave:f32, spin:f32}
fn blade_over(b:Blade) -> vec3f {return polar(b.face,-sin(b.tilt),cos(b.tilt));}
// Its point at the angle `f` from the middle, at the distance `t` between the stalk and the margin.
fn blade_point(b:Blade,f:f32,t:f32) -> vec3f {
    let q=abs(f);
    let behind=max(0.0,q-1.9);
    let e=b.size*t*(1.0+0.16*sin(q)*sin(q)-0.42*behind*behind);
    let z=b.size*t*t*(b.cup*(0.6+0.4*sin(f)*sin(f))+b.wave*sin(4.0*f+b.spin));
    return b.at+polar(b.face,cos(b.tilt),sin(b.tilt))*(e*cos(f))+polar(b.face+0.5*PI,1.0,0.0)*(e*sin(f))+blade_over(b)*z;
}
fn kidney_sample(q:Piece,at:Spot) -> Sample {
    let b=Blade(q.a.xyz,q.a.w,q.b.x,q.b.y,q.b.z,q.b.w,q.c.x);
    let pos=blade_point(b,(2.0*at.u-1.0)*2.52,select(at.t,0.02,at.row==0u));
    // Thin tissue glows towards the margin. Pale veins fan out from the stalk.
    let c=mix(q.colour,q.tip,at.t*at.t)*select(0.95,1.05,at.column%2u==1u)*(0.66+0.36*at.t);
    return Sample(pos,vec2f(at.u,at.t),c);
}

fn kidney(phase:f32) {
    let wire=ink(0x2f2418u);
    var fronds=0u;
    // Fronds rise one by one from creeping stems. The patch frays out along an uneven edge.
    for(var tries=0u;tries<14u*count() && fronds<count();tries++) {
        let a=TAU*rand();
        let q=power(rand(),0.62);
        let foot=polar(a,q*0.29*(1.0+0.2*sin(2.0*a+phase)+0.16*sin(5.0*a-2.0*phase)),0.0);
        var near=foot;
        var best=9.0;
        for(var k=0u;k<fronds;k++) {
            let d=distance(feet[k],foot);
            if d<best {best=d; near=feet[k];}
        }
        if best<0.031*(1.0+0.75*q*q) {continue;}
        let joined=fronds>0u;
        feet[fronds]=foot;
        fronds++;
        new_limb(foot,foot+UP*0.05);
        if joined {
            let bend=0.5*(near+foot)+polar(a+1.5,0.12*best*either_way(),0.0);
            draw_stalk(Curve(QUAD,vec4f(near+UP*0.0006,0.0008),vec4f(bend-near,0.0),vec4f(foot-near,0.0),vec4f(1.0,0.0,0.0,0.0)),
                ink(0x8a7a58u),4u,3u,BARK);
        }
        kidney_frond(foot,a,q,wire);
    }
}
fn kidney_frond(foot:vec3f,a:f32,q:f32,wire:vec3f) {
    let face=a+PI+0.75*either_way();
    let h=0.036+0.044*rand()*(1.0-0.4*q);
    let line=arch(foot,face+PI,h,1.45,1.25,1.0,0.0);
    grow_spine(line);
    stalk(line,0.0011,0.0011,wire,3u,4u);
    let size=0.0345*(0.72+0.42*rand());
    let old=rand()<0.1;
    var tone=mix(base(),ink(0x6b5a2cu),0.4);
    if !old {tone=mix(base(),accent(),0.5*rand());}
    tone=varied(tone,0.25);

    // The blade stands on its stalk and looks up and outwards.
    let tilt=0.8+0.5*rand();
    let cup=0.3+0.45*rand();
    let wave=0.035+0.05*rand();
    let b=Blade(path_point(1.0),size,face,tilt,cup,wave,TAU*rand());
    herb(KIDNEY_BLADE,5u,24u,PETAL,Herb(vec4f(b.at,size),vec4f(face,tilt,cup,wave),vec4f(b.spin,0.0,0.0,0.0),vec4f(0.0),
        tone,mix(tone,accent(),0.75),0.0));
    if old {return;}
    if rand()>0.5 {return;}

    // Dark spore cups stand side by side along the margin.
    for(var k=0u;k<25u;k++) {
        let f=(f32(k)/24.0-0.5)*4.7;
        let at=blade_point(b,f,0.985);
        leaflet(at,normalize(blade_point(b,f,1.1)-at),blade_over(b),0.0038,0.0017,
            select(ink(0x54491fu),ink(0x38401cu),k%3u!=0u),SPORE_CUP,Hang(0.0,0.0,0.0,0.9),1u,1u,BARK);
    }
}

// King fern ---------------------------------------------------------------------------------

fn king(phase:f32) {
    let flesh=ink(0x3c4a26u);
    let bark=ink(0x2c2018u);
    // The swollen stock keeps the ear-shaped feet of old fronds.
    new_limb(vec3f(0.0),vec3f(0.0,0.2,0.0));
    ball_as(vec3f(0.0,0.12,0.0),UP,0.17,0.13,bark,8u,14u,BARK,KNOBBLY,vec3f(0.0));
    for(var i=0u;i<12u;i++) {
        ball(polar(f32(i)*TURN,0.13,0.05+0.012*f32(i)),UP,0.045,0.06,varied(bark,0.7),4u,6u,BARK);
    }

    for(var i=0u;i<count();i++) {
        let outer=outermost(i);
        let a=phase+f32(i)*TURN;
        let long=2.6*(0.86+0.16*rand())*(0.86+0.16*outer);
        let start=1.48-0.2*outer;
        let end=0.1-0.75*outer+0.12*either_way();
        let line=arch(polar(a,0.08,0.12),a,long,start,end,1.9,0.05*either_way());
        let green=varied(mix(base(),accent(),0.3*rand()),0.3);
        let rib=mix(green,ink(0x8a9a55u),0.4);
        begin_frond(line);
        stalk_as(line,0.024,0.005,flesh,18u,8u,BARKY,rib);
        for(var k=0u;k<16u;k++) {
            let o=seat(k,8u,0.36,0.95,0.12);
            let reach=0.72*(1.0-0.6*power(o.u,1.7))*(0.94+0.1*rand());
            let dir=normalize(outwards(o,0.22+0.5*o.u*o.u)+o.over*(0.1*either_way()));
            feather(o.at,dir,flattened(o.over,dir),reach,green,rib);
        }
        feather(path_point(1.0),path_ahead(1.0),path_over(1.0),0.4,green,rib);
    }
    koru(Koru(polar(phase+2.2,0.05,0.12),phase+2.2,0.95,0.085,1.45,2.0),0.02,mix(flesh,accent(),0.25),40u,ink(0x4d3a22u));
}
// One division of a frond, which is divided again.
fn feather(foot:vec3f,dir:vec3f,over:vec3f,reach:f32,green:vec3f,rib:vec3f) {
    let sag=0.24;
    let across=cross(dir,over);
    let pairs=max(6u,u32(reach/0.066+0.5));
    draw_stalk(Curve(LEAN,vec4f(foot,0.0062),vec4f(dir*reach,0.0),vec4f(-over*(sag*reach),0.0),
        vec4f(0.0017/0.0062,0.0,0.0,0.0)),rib,5u,4u,BARK);
    for(var j=0u;j<=2u*pairs;j++) {
        let last=j==2u*pairs;
        let w=select(select(-1.0,1.0,j%2u==1u),0.0,last);
        let q=select(0.07+0.92*(f32(j/2u)+0.5+0.15*w)/f32(pairs),0.99,last);
        let out=normalize(across*w+dir*select(0.42+0.3*q,1.0,last)-over*(0.5*q*sag));
        leaflet_marked(foot+dir*(reach*q)-over*(sag*reach*q*q),out,over,(0.172-0.055*q*q)*(0.94+0.1*rand()),0.0195,green,
            PINNULE,Hang(0.17,-0.05*w,0.16,0.86),5u,2u,LEAF,rib);
    }
}

// Button fern -------------------------------------------------------------------------------

fn button(phase:f32) {
    let rib=ink(0x5b3320u);
    let young=mix(accent(),ink(0x8fb04cu),0.45);
    for(var i=0u;i<count();i++) {
        let outer=outermost(i);
        let a=phase+f32(i)*TURN;
        let long=0.36*(0.75+0.35*rand())*(0.75+0.3*outer);
        let start=1.25-0.62*outer;
        let end=0.05-0.6*outer+0.3*either_way();
        let line=Spine(polar(a,0.018,0.0),a,long,start,end,0.8,1.25,0.22*either_way(),0.012);
        let old=varied(mix(base(),accent(),0.25*rand()),0.35);
        begin_frond(line);
        stalk(line,0.0016,0.0008,rib,12u,5u);

        // The rib is rough with short rusty hairs.
        for(var k=0u;k<16u;k++) {
            let g=f32(k)*TURN;
            leaflet(path_point(0.04+0.056*f32(k)),polar(g,0.8,0.5),polar(g,-0.5,0.8),0.0048,0.0005,ink(0x93603au),BLUNT,
                plain(),1u,1u,BARK);
        }
        let fresh=i+5u>count();
        let pairs=u32(20.0*long/0.36+0.5);
        for(var k=0u;k<2u*pairs;k++) {
            let o=seat(k,pairs,0.16,0.985,0.24);
            let cube=o.u*o.u*o.u;
            let size=0.0198*(1.0-0.45*cube)*(0.92+0.14*rand());
            let dir=normalize(outwards(o,0.12+0.35*cube)+o.over*(0.12+0.22*either_way()));
            leaflet(o.at+dir*0.0014,dir,o.over,size,size*0.41,varied(select(mix(old,young,0.35*o.u*o.u),young,fresh),0.25),DISC,
                Hang(0.12,0.0,-0.12,0.9),6u,4u,LEAF);
        }
    }
}

// Umbrella fern -----------------------------------------------------------------------------

fn umbrella(phase:f32) {
    let rib=mix(base(),ink(0xa58a45u),0.5);
    for(var i=0u;i<count();i++) {
        let a=phase+f32(i)*TURN;
        let two=20u*i<9u*count();
        var low=vec3f(0.0);
        if i>0u {low=polar(a,0.44*sqrt((f32(i)+0.2)/f32(count())),0.0);}
        let h=select(0.28,0.37,two)+0.16*rand();

        // Older stalks grow on and open a second parasol above the first.
        for(var tier=0u;tier<select(1u,2u,two);tier++) {
            let turn=a+0.6*either_way();
            let lean=polar(turn,0.05+0.03*rand(),0.0);
            var rise=h;
            if tier>0u {rise=0.2+0.05*rand();}
            let high=low+lean+UP*rise;
            let thin=select(1.0,0.75,tier>0u);
            new_limb(low,high);
            draw_stalk(Curve(QUAD,vec4f(low,0.0034*thin),vec4f(0.5*(high-low)+0.25*lean,0.0),vec4f(high-low,0.0),
                vec4f(0.0026/0.0034,0.0,0.0,0.0)),rib,5u,5u,BARK);
            var fresh=0.0;
            if tier>0u || !two {fresh=0.4+0.4*rand();} else {fresh=0.15*rand();}
            let green=varied(mix(base(),accent(),fresh),0.35);
            parasol(high,a,tier>0u,green,rib);
            ball(high,UP,0.0045,0.008,ink(0x8a5f35u),3u,5u,FRUIT);
            low=high;
        }
    }
}
// Two main arms fork twice, and always turn a little further around.
fn parasol(high:vec3f,a:f32,upper:bool,green:vec3f,rib:vec3f) {
    let spin=a+1.1*either_way();
    let size=0.33*(0.85+0.22*rand())*select(1.0,0.82,upper);
    for(var i=0u;i<4u;i++) {
        let q=spin+select(-0.5,0.5,i>1u)*PI+select(-0.62,0.62,i%2u==1u);
        let short_arm=arch(high,q,0.035*size/0.33,0.35,0.35,1.0,0.0);
        grow_spine(short_arm);
        stalk(short_arm,0.002,0.0016,rib,2u,4u);
        let fork=path_point(1.0);
        for(var k=0u;k<3u;k++) {
            let g=f32(k)-1.0;
            let turn=q+g*0.52+0.08*either_way();
            let long=size*(1.0-0.1*abs(g))*(0.93+0.12*rand());
            let end=-0.95+0.16*either_way();
            arm(fork,turn,long,0.42-0.06*abs(g),end,green,rib);
        }
    }
}
fn arm(at:vec3f,a:f32,long:f32,start:f32,end:f32,green:vec3f,rib:vec3f) {
    let line=arch(at,a,long,start,end,1.0,0.05*either_way());
    grow_spine(line);
    stalk(line,0.0017,0.0007,rib,6u,4u);
    let pairs=u32(33.0*0.97*long/0.36+0.5);
    for(var k=0u;k<2u*pairs;k++) {
        let o=seat(k,pairs,0.03,0.995,0.1);
        let size=0.0285*min(1.0,0.55+2.6*o.u)*power(1.0-power(o.u,4.5),0.8)+0.002;
        leaflet(o.at,outwards(o,0.32+0.4*o.u*o.u*o.u),o.over,size,0.0043,green,SPIKED,Hang(0.06,-0.06*o.side,0.0,0.9),2u,1u,LEAF);
    }
}

fn grow_fronds() {
    begin_layout();
    let phase=rand()*TAU;
    switch count_at(n::FORM) {
        case CROWN:{crown(phase);}
        case KIOKIO:{kiokio(phase);}
        case HEN:{hen(phase);}
        case SHINING:{shining(phase);}
        case PLUME:{plume(phase);}
        case KIDNEY:{kidney(phase);}
        case KING:{king(phase);}
        case BUTTON:{button(phase);}
        default:{umbrella(phase);}
    }
    end_layout();
}
