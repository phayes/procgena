// Places woody climbers and pothos. After `vines` in nature/bower.js of ProcThreeTree 2.31.0. See
// flora/LICENSE-TreeGen. The leaves of the grapevine are our own.
import package::surface::{PI, UP};
import package::flora_plan_data::{number, rand};
import package::flora_plants_plan::{TAU, TURN};
import package::flora_plan_brush::{begin_layout, end_layout, count_at};
import package::flora_plan_herb::{ink, polar, either_way, varied, new_limb, stem, next_hoop, on_hoop, BARK, PETAL, FRUIT};
import package::flora_plan_growth::{base, accent, beyond, begin_tube, mark, REACH, begin_net, knot, needle, bulb, pinnate,
    Pinnate, corolla, Corolla, own_leaf};
import package::flora_plan_flesh::lamina;
import package::flora_plan_looks::FROSTED;
import package::flora_plan_values::climbers as n;

// Forms, in the order of plan-climbers.mjs.
const IVY=0u;
const WISTERIA=1u;
const GRAPE=2u;
const LIANA=3u;
const POTHOS=4u;
const ROSE=5u;

const WHITE=vec3f(1.0);

// The vines climb side by side. `x` is how far this one is from the middle.
struct Vine {a:f32, x:f32, h:f32, liana:bool}
fn vine_at(o:Vine,t:f32) -> vec3f {
    let bends=select(vec3f(9.0,16.0,23.0),vec3f(6.0,11.0,12.0),o.liana);
    return vec3f(o.x+0.077*sin(bends.x*t+o.a)+0.035*cos(bends.y*t+3.0*o.a),t*o.h,
        0.077*cos(7.0*t+o.a)+0.021*sin(bends.z*t-o.a));
}
fn draw_vine(o:Vine,r:f32,wood:vec3f) {
    if o.liana {begin_net(38u,8u,BARK,true);} else {begin_tube(38u,6u,wood,BARK);}
    for(var j=0u;j<=38u;j++) {
        let t=f32(j)/38.0;
        let ahead=vine_at(o,min(1.0,t+REACH))-vine_at(o,max(0.0,t-REACH));
        if !o.liana {
            mark(j,vine_at(o,t),ahead,r*(1.0-0.73*t));
            continue;
        }
        // Old lianas are flattened and twisted like a rope.
        next_hoop(j,vine_at(o,t),ahead);
        for(var k=0u;k<8u;k++) {
            let q=TAU*f32(k)/8.0;
            let twist=cos(2.0*q+34.0*t);
            knot(on_hoop(q,r*(1.0-0.6*t)*(1.0+0.3*twist+0.08*cos(5.0*q))),wood*(0.95+0.2*twist));
        }
    }
}

// Leaves with faces that turn outwards and hang from their stalks.
fn hanging_leaf(at:vec3f,d:f32,length:f32,f:u32,wood:vec3f) {
    let hand=at+normalize(polar(d,1.0,0.55))*(length*select(0.6,0.55,f==POTHOS));
    stem(at,hand,0.0021,0.0016,select(mix(base(),ink(0xa0604au),0.35),wood,f==POTHOS),3u);
    let down=normalize(polar(d+0.3*either_way(),0.75,-0.95));
    let size=select(select(1.75,2.1,f==GRAPE),2.35,f==POTHOS)*number(n::WIDTH)*(0.8+0.4*rand());
    if f==POTHOS {
        // Yellow marbling is stronger on some leaves. Every leaf has 84 random numbers for its patches.
        let gold=0.2+0.8*rand();
        for(var i=0u;i<84u;i++) {rand();}
        lamina(hand,down,size,varied(mix(base(),ink(0x4f9c35u),0.6),0.4),vec3f(gold,0.0,0.0),n::LEAF);
        return;
    }
    let c=varied(base(),0.4);
    if f==IVY {
        lamina(hand,down,size,c,mix(base(),ink(0xcfdc9au),0.28),n::LEAF);
        return;
    }
    let tint=varied(c,0.22);
    rand();
    own_leaf(hand,down,size,0.24,0.0,tint,n::LOBED);
}

// Dense trusses of small, soft rosettes with many petals.
fn roses(at:vec3f,d:f32,count:u32) {
    for(var k=0u;k<count;k++) {
        let q=d+0.9+f32(k)*TURN;
        let middle=at+polar(q,0.022+0.017*sqrt(f32(k)),0.035+0.012*either_way());
        stem(at,middle,0.0012,0.0012,base(),3u);
        let r=0.027*(0.85+0.3*rand());
        let c=mix(mix(accent(),ink(0xffd93fu),0.45),ink(0xfff3b8u),0.35*rand());
        corolla(middle,normalize(polar(q,0.75,0.7)),r,c,Corolla(6.0,2u,0.25,0.55,0.12,0.88*accent(),f32(k)),n::PETAL);
    }
}

// Separate round berries with a pale bloom, fewer towards the tip. Each hangs from the main stalk,
// which goes straight down from `top`, on a short one of its own.
fn grapes(top:vec3f,long:f32,stalk:vec3f) {
    for(var k=0u;k<38u;k++) {
        let s=(f32(k)+0.5)/38.0;
        let r=0.0098*(0.9+0.2*rand());
        let reach=0.031*(1.0-0.82*s)+0.004;
        let low=long*(0.12+0.88*s);
        let at=beyond(top,f32(k)*TURN,reach,-low);
        let node=top-UP*max(0.0,low-0.6*reach);
        stem(node,mix(at,node,0.8*r/distance(at,node)),0.0011,0.0009,stalk,3u);
        bulb(at,UP,r,r,varied(mix(accent(),ink(0x7f7faeu),0.12+0.2*rand()),0.5),5u,6u,FRUIT,FROSTED,ink(0x9a9bc4u));
    }
}
// Flowers like those of a pea: a pale upright petal behind a violet keel.
fn wisteria_flowers(top:vec3f,long:f32) {
    let pale=mix(accent(),WHITE,0.3);
    let deep=mix(accent(),ink(0x5b3fa6u),0.55);
    var standard=array<f32,3>(0.25,0.85,0.5);
    var keel=array<f32,3>(0.15,0.42,0.08);
    for(var k=0u;k<52u;k++) {
        let s=(f32(k)+0.5)/52.0;
        let q=f32(k)*TURN;
        let reach=0.03*(1.0-0.78*s)+0.005;
        let size=0.0215*(1.0-0.6*s);
        let node=top-UP*(long*(0.04+0.96*s));
        let at=node+polar(q,1.0,0.25)*reach;
        needle(node,normalize(polar(q,1.0,0.25)),reach,0.0016,base());
        let out=polar(q,1.0,0.0);
        let side=polar(q+0.5*PI,1.0,0.0);
        begin_net(2u,2u,PETAL,false);
        for(var j=0u;j<3u;j++) {
            let y=0.5*f32(j);
            for(var i=0u;i<3u;i++) {
                let x=f32(i)-1.0;
                knot(at+(UP*(1.1*y-0.1)+side*(x*standard[j])+out*(0.25*y-0.25*x*x))*size,mix(pale,WHITE,0.3*y));
            }
        }
        begin_net(2u,2u,PETAL,false);
        for(var j=0u;j<3u;j++) {
            let y=0.5*f32(j);
            for(var i=0u;i<3u;i++) {
                let x=f32(i)-1.0;
                knot(at+(out*(0.95*y)+side*(x*keel[j])+UP*(0.1-0.35*y-0.35*x*x))*size,deep*(0.95+0.25*y));
            }
        }
    }
}

// A giant woody pod that twists as it hangs, pinched between its seeds.
fn pod(top:vec3f,a:f32,wood:vec3f) {
    let hub=beyond(top,a,0.05,0.0);
    stem(top,hub,0.004,0.004,wood,7u);
    let brown=ink(0x6b4528u);
    begin_net(27u,6u,FRUIT,false);
    for(var j=0u;j<=27u;j++) {
        let t=f32(j)/27.0;
        let q=a+2.6*t;
        let seed=abs(sin(9.0*PI*t));
        let half=0.0215*(0.62+0.38*seed)*min(1.0,9.0*t+0.2)*min(1.0,9.0*(1.0-t)+0.15);
        for(var i=0u;i<=6u;i++) {
            let x=f32(i)/3.0-1.0;
            knot(hub-UP*(0.25*t)+polar(q,x*half,0.0)+polar(q+0.5*PI,0.0065*seed*(1.0-x*x)+0.012*sin(5.0*t),0.0),
                brown*(0.72+0.45*seed*(1.0-0.4*x*x)));
        }
    }
}

fn grow_climbers() {
    if begin_layout()==0u {return;}
    let phase=TAU*rand();
    let f=count_at(n::FORM);
    let w=number(n::WIDTH);
    let liana=f==LIANA;
    var wood=ink(0x7a6350u);
    switch f {
        case POTHOS:{wood=ink(0x6f9a45u);}
        case GRAPE:{wood=ink(0x7a5c42u);}
        case LIANA:{wood=ink(0x6e5540u);}
        case ROSE:{wood=ink(0x6d6a45u);}
        default:{}
    }
    let count=count_at(n::COUNT);
    let nodes=select(select(24u,25u,f==ROSE),15u,liana);
    for(var i=0u;i<count;i++) {
        let a=phase+f32(i)*TURN;
        var h=1.0;
        if i>0u {h=0.68+0.32*rand();}
        let o=Vine(a,(f32(i)-0.5*f32(count-1u))*0.068,h,liana);
        new_limb(vine_at(o,0.0),vine_at(o,1.0));
        draw_vine(o,select(select(0.0065,0.0062,f==POTHOS),0.0155,liana),wood);

        for(var j=1u;j<nodes;j++) {
            let t=select(f32(j)/f32(nodes),0.56+0.44*f32(j)/f32(nodes),liana);
            let at=vine_at(o,t);
            let d=a+2.93*f32(j);
            let length=w*(1.27+rand());
            switch f {
                case WISTERIA:{
                    let c=mix(base(),ink(0x7fae4eu),0.35);
                    pinnate(at,d,0.14*(0.8+0.4*rand()),0.25,0.05,0.0105,c,n::LEAFLET,Pinnate(5u,0.4,1.05,c));
                }
                // Two forked stalks with a few broad leaflets each.
                case LIANA:{
                    let tip=beyond(at,d,0.5*length,0.24*length);
                    stem(at,tip,0.0022,0.0018,base(),3u);
                    for(var s=-1.0;s<=1.0;s+=2.0) {
                        pinnate(tip,d+0.7*s,0.1,0.05,0.047,0.0135,base(),n::LEAFLET,Pinnate(4u,0.3,1.05,base()));
                    }
                }
                case ROSE:{
                    pinnate(at,d,0.075*(0.8+0.5*rand()),0.35,0.055,0.0115,base(),n::LEAFLET,Pinnate(1u+j%2u,0.12,0.85,base()));
                    if t>0.24 {
                        var trusses=array<u32,3>(3u,2u,0u);
                        roses(at,d,trusses[j%3u]);
                    }
                }
                default:{hanging_leaf(at,d,length,f,wood);}
            }
            if t<0.42 || (f!=GRAPE && f!=WISTERIA) || j%6u!=0u {continue;}

            // Fruit and flowers hang clear of the leaves on the open side.
            var long=0.135;
            if f==WISTERIA {long=0.3+0.1*rand();}
            let top=beyond(at,d,0.03,0.0)+vec3f(0.0,0.0,select(0.05,0.075,f==GRAPE));
            stem(at,top,0.0022,0.002,base(),4u);
            let stalk=mix(base(),ink(0xa9b36au),0.4);
            stem(top,top-UP*long,0.0021,0.001,stalk,4u);
            if f==GRAPE {grapes(top,long,stalk);} else {wisteria_flowers(top,long);}
        }
        if liana && i<3u {pod(vine_at(o,0.74-0.08*f32(i)),a+1.2,wood);}
    }
    end_layout();
}
