// Places mosses and liverworts: bog moss, bryum, cushion moss, haircap moss and marchantia. After
// ProcThreeTree 2.31.0, nature/cushions.js. See flora/LICENSE-TreeGen.
import package::surface::{PI, UP, unit};
import package::flora_plan_data::{number, rand};
import package::flora_plants_plan::{TAU, TURN};
import package::flora_plan_brush::{begin_layout, end_layout, power, count_at};
import package::flora_plan_herb::{ink, polar, either_way, varied, new_limb, BARK, LEAF, PETAL, FRUIT};
import package::flora_plan_growth::{base, accent, golden, beyond, upright, shaped_as, Turn, begin_tube, mark, REACH,
    tilted_hair, bulb, begin_net, knot, Mound, mound, on_mound, begin_cover, covering};
import package::flora_plan_looks::{MOSSY, SWOLLEN, CAPSULE};
import package::flora_plan_values::moss as n;

// Forms, in the order of plan-moss.mjs.
const SPHAGNUM=0u;
const BRYUM=1u;
const CUSHION=2u;
const HAIRCAP=3u;

// The direction of a shoot on the carpet: upright in the middle, and splayed at the rim.
fn splay(a:f32,q:f32,k:f32) -> vec3f {
    let turned=a+0.6*either_way();
    return normalize(polar(turned,k*q*q*q+0.14*either_way(),1.0));
}

// Threadlike branches radiate from every starry head, paler and more upright in its middle.
fn sphagnum(phase:f32) {
    let m=Mound(1.3,0.4,0.05,0.05,phase);
    mound(m,mix(base(),accent(),0.18),9u,30u);
    let heads=15u*count_at(n::COUNT);
    let young=mix(accent(),ink(0xe7c85cu),0.45);
    for(var i=0u;i<heads;i++) {
        let a=phase+golden(i);
        let q=0.99*sqrt((f32(i)+0.4)/f32(heads));
        let at=on_mound(m,a,q);
        let axis=splay(a,q,1.3);
        let size=0.112*(0.8+0.4*rand());
        let chance=rand();
        let ripe=chance*chance;
        let tint=varied(mix(base(),accent(),0.25+0.4*ripe),0.4);
        for(var k=0u;k<17u;k++) {
            let inner=k>10u;
            var lift=1.15;
            if !inner {lift=0.28+0.2*rand();}
            let ring=polar(f32(i)+f32(k)*TURN,1.0,0.0);
            let dir=normalize(unit(ring-axis*dot(ring,axis))+axis*lift);
            let root=at+axis*select(0.036,0.05,inner);
            let long=size*select(1.05,0.62,inner);
            let sag=axis*(long*select(0.35,0.0,inner));
            tilted_hair(root,root+dir*(0.5*long)-sag*0.25,root+dir*long-sag,select(0.036,0.031,inner),
                select(tint,mix(tint,young,0.35+0.4*ripe),inner),2u,0.72,PETAL,0.4*either_way());
        }
    }
}

// Smooth catkin-like shoots pack into a silver cushion.
fn nodding(at:vec3f,a:f32,h:f32,t:f32) -> vec3f {
    return at+polar(a,0.36*power(t-0.55,1.2),h*sin(1.62*min(1.18,1.2*t)));
}
fn bryum(phase:f32) {
    let m=Mound(1.5,0.5,0.07,0.05,phase);
    mound(m,mix(base(),accent(),0.22),9u,28u);
    begin_cover(1.5,0.5);
    let shoots=u32(floor(12.5*f32(count_at(n::COUNT))+0.5));
    for(var i=0u;i<shoots;i++) {
        let a=phase+golden(i);
        let q=0.995*covering(i,shoots);
        let at=on_mound(m,a,q);
        let axis=splay(a,q,1.2);
        let h=0.085+0.035*rand();
        bulb(at+axis*(0.75*h),axis,0.05,h,mix(base(),accent(),0.35+0.4*rand()),4u,6u,LEAF,MOSSY,accent());
    }
    for(var i=0u;i<9u;i++) {
        let a=phase+1.3+f32(i)*TURN;
        let at=on_mound(m,a,0.75*sqrt(f32(i)/9.0));
        let h=0.36+0.14*rand();
        // The red stalk hooks over, and the capsule nods.
        begin_tube(8u,4u,ink(0xa4502fu),BARK);
        for(var j=0u;j<=8u;j++) {
            let t=f32(j)/8.0;
            mark(j,nodding(at,a,h,t),nodding(at,a,h,min(1.0,t+REACH))-nodding(at,a,h,max(0.0,t-REACH)),0.0095);
        }
        let down=polar(a,0.25,-1.0);
        bulb(nodding(at,a,h,1.0)+down*0.05,normalize(down),0.03,0.06,mix(accent(),ink(0x8d8a3eu),0.5+0.2*either_way()),
            4u,6u,FRUIT,SWOLLEN,vec3f(0.0));
    }
}

// Low domes covered in fine pale needles.
struct Dome {middle:vec3f, r:f32, h:f32}
fn on_dome(d:Dome,a:f32,q:f32) -> vec3f {
    return d.middle+polar(a,d.r*q*(1.0+0.05*sin(3.0*a+5.0*d.middle.x)),0.86*d.h*sqrt(max(0.0,1.0-power(q,2.3))));
}
fn cushion(phase:f32) {
    let pale=mix(accent(),ink(0xdfe8cfu),0.5);
    let deep=mix(base(),accent(),0.35);
    var domes:array<Dome,7>;
    domes[0]=Dome(vec3f(0.0),1.0,1.0);
    for(var i=0u;i<6u;i++) {
        let a=phase+f32(i)*TAU/6.0+0.35*either_way();
        let x=cos(a)*(1.05+0.2*rand());
        let z=sin(a)*(1.05+0.2*rand());
        let r=0.58+0.24*rand();
        domes[i+1u]=Dome(vec3f(x,0.0,z),r,0.6+0.22*rand());
    }
    for(var k=0u;k<7u;k++) {
        let d=domes[k];
        // The first row closes the underside, which shows when the moss grows on a branch.
        begin_net(10u,20u,FRUIT,true);
        for(var j=0u;j<=10u;j++) {
            let c=mix(deep,pale,0.3)*(0.55+0.045*f32(j));
            for(var i=0u;i<20u;i++) {
                var pos=d.middle;
                if j>0u {pos=on_dome(d,TAU*f32(i)/20.0,1.0-f32(j-1u)/9.0);}
                knot(pos,c);
            }
        }

        let needles=u32(floor(105.0*f32(count_at(n::COUNT))*d.r*d.r+0.5));
        for(var i=0u;i<needles;i++) {
            let a=golden(i);
            let q=0.985*sqrt((f32(i)+0.4)/f32(needles));
            let at=on_dome(d,a,q);
            let axis=normalize(polar(a,1.25*power(q,2.2),1.02-0.75*q*q*q*q));
            let dir=normalize(axis+polar(rand()*TAU,0.42,0.0));
            let long=0.1+0.055*rand();
            let tint=mix(deep,pale,0.3+0.7*rand());
            let foot=at-dir*(0.12*long);
            let tip=at+dir*(0.88*long);
            tilted_hair(foot,0.5*(foot+tip),tip,0.03,tint,1u,0.88,PETAL,rand()*PI);
            if i%2u==0u {continue;}
            let end=at+dir*(0.8*long)+polar(f32(i),0.05,0.0);
            tilted_hair(at,0.5*(at+end),end,0.028,0.88*tint,1u,0.88,PETAL,rand()*PI);
        }
    }
}

// Separate wiry stems, whose narrow leaves spread like the needles of a pine seedling.
fn haircap(phase:f32) {
    let stems=13u*count_at(n::COUNT);
    for(var i=0u;i<stems;i++) {
        let a=phase+f32(i)*TURN;
        let q=sqrt((f32(i)+0.4)/f32(stems));
        let h=(0.42+0.22*rand())*(1.0-0.3*q*q*q);
        let foot=polar(a,0.94*q,0.0);
        let lean=polar(a,0.12*q*q+0.05*either_way(),0.0);
        let top=foot+UP*h+lean;
        tilted_hair(foot,foot+UP*(0.5*h)+lean*0.25,top,0.014,mix(base(),ink(0x7a4b2cu),0.6),2u,0.4,BARK,f32(i));
        let tint=varied(mix(base(),accent(),0.15+0.35*rand()),0.5);
        for(var k=0u;k<22u;k++) {
            let t=0.2+0.8*power(f32(k)/21.0,0.72);
            let at=foot+UP*(h*t)+lean*(t*t);
            let long=0.125*(1.0-0.35*power(t,8.0));
            let rise=0.25+0.75*power(t,5.0);
            let sag=0.42*(1.0-power(t,6.0));
            let out=polar(f32(i)+f32(k)*TURN,long,0.0);
            tilted_hair(at,at+out*0.5+UP*(long*(0.5*rise-0.25*sag)),at+out+UP*(long*(rise-sag)),0.0165,
                mix(tint,accent(),0.45*t*t*t),2u,0.9,LEAF,0.0);
        }
        if i%6u>0u {continue;}
        let d=rand()*TAU;
        let tip=beyond(top,d,0.05,0.34+0.16*rand());
        tilted_hair(top,0.5*(top+tip),tip,0.0095,ink(0xa4502cu),1u,0.2,BARK,1.0);
        bulb(tip+UP*0.02,normalize(polar(a,0.4,1.0)),0.019,0.042,ink(0xc79245u),4u,5u,FRUIT,CAPSULE,vec3f(0.0));
    }
}

// Marchantia --------------------------------------------------------------------------------

// One piece of the flat, forking body. Returns where its forks start, and how far it bends.
fn lobe(at:vec3f,a:f32,length:f32,w:f32,tint:vec3f,last:bool) -> vec4f {
    let foot=0.5*PI-(0.07+0.1*either_way());
    let bend=0.25*either_way();
    shaped_as(at,polar(a,1.0,0.0),UP,length,w,tint,foot,foot+0.1,select(n::LOBE,n::LAST_LOBE,last),
        Turn(0.0,bend,accent()));
    // The middle of the sheet at 0.8 of its rows.
    let t=1.0-pow(0.2,1.4);
    let angle=foot+0.1*t;
    let run=(cos(foot)-cos(angle))/0.1;
    let rise=(sin(angle)-sin(foot))/0.1;
    let end=at+polar(a,length*run,length*rise)+polar(a+0.5*PI,bend*length*t*t,0.0);
    return vec4f(end-polar(a,0.1*length,0.0),bend);
}
fn thallus(at:vec3f,a:f32,length:f32,tint:vec3f) {
    let first=lobe(at,a,length,0.125,tint,false);
    for(var s=-1.0;s<=1.0;s+=2.0) {
        let b=a+first.w+s*(0.42+0.22*rand());
        let long=length*(0.78+0.2*rand());
        let second=lobe(first.xyz,b,long,0.125*0.88,tint,false);
        for(var r=-1.0;r<=1.0;r+=2.0) {
            let c=b+second.w+r*(0.42+0.22*rand());
            lobe(second.xyz,c,long*(0.78+0.2*rand()),0.125*0.88*0.88,tint,true);
        }
    }
}
fn marchantia(phase:f32) {
    let count=count_at(n::COUNT);
    for(var i=0u;i<count;i++) {
        let a=phase+f32(i)*TURN;
        let foot=polar(a,0.55*sqrt((f32(i)+0.05)/f32(count)),0.015+0.03*rand());
        let d=a+0.5*either_way();
        thallus(foot,d,0.33,varied(base(),0.4));
        if i%2u==0u {
            // A round splash cup on the upper surface.
            let at=beyond(foot,a+0.2,0.2,0.045);
            begin_net(3u,10u,FRUIT,true);
            for(var j=0u;j<=3u;j++) {
                let t=f32(j)/3.0;
                for(var k=0u;k<10u;k++) {
                    knot(beyond(at,TAU*f32(k)/10.0,0.045*(0.25+0.75*t),0.045*t*t),mix(base(),accent(),0.6)*(0.6+0.5*t));
                }
            }
        }
        if i%3u!=1u {continue;}

        // Nine drooping fingers form a little palm on a stalk.
        let top=beyond(foot,a+0.6,0.12,0.62+0.35*rand());
        begin_tube(5u,5u,mix(accent(),base(),0.35),BARK);
        for(var j=0u;j<=5u;j++) {
            let t=f32(j)/5.0;
            let ahead=min(1.0,t+REACH);
            let behind=max(0.0,t-REACH);
            mark(j,mix(foot,top,t)+polar(a,0.05*sin(PI*t),0.0),
                (top-foot)*(ahead-behind)+polar(a,0.05*(sin(PI*ahead)-sin(PI*behind)),0.0),0.016);
        }
        for(var k=0u;k<9u;k++) {
            upright(top,a+f32(k)*TAU/9.0,0.17,0.028,mix(accent(),base(),0.25),1.1,2.25,n::FINGER);
        }
    }
}

fn grow_mosses() {
    if begin_layout()==0u {return;}
    let phase=TAU*rand();
    // The whole carpet is one part, which hardly moves.
    new_limb(vec3f(0.0),UP*0.5);
    switch count_at(n::FORM) {
        case SPHAGNUM:{sphagnum(phase);}
        case BRYUM:{bryum(phase);}
        case CUSHION:{cushion(phase);}
        case HAIRCAP:{haircap(phase);}
        default:{marchantia(phase);}
    }
    end_layout();
}
