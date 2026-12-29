// Places bamboos. After ProcThreeTree 2.31.0, nature/{canopy,paramo}.js. See
// flora/LICENSE-TreeGen.
import package::flora_common::p;
import package::surface::{PI, UP};
import package::flora_plan_data::{number, rand, state};
import package::flora_plants_plan::{TAU, TURN};
import package::flora_plan_brush::{begin_layout, end_layout, power, count_at};
import package::flora_plan_herb::{ink, polar, either_way, varied, new_limb, stem, draw_stalk, Curve, BOW, BARK};
import package::flora_plan_growth::{base, accent, beyond, begin_tube, begin_tube_as, mark, REACH, strap, Sway};
import package::flora_plan_looks::CULM;
import package::flora_plan_values::bamboos as n;

// Forms, in the order of plan-bamboos.mjs.
const MOSO=0u;
const GIANT=3u;
const BELLY=5u;
const STRIPED=6u;
const FOUNTAIN=7u;
const CHUSQUEA=8u;

// The sizes of the culms and where they branch come from random numbers of their own.
var<private> culm_state:u32;
var<private> branch_state:u32;
fn culm_rand() -> f32 {
    let kept=state;
    state=culm_state;
    let value=rand();
    culm_state=state;
    state=kept;
    return value;
}
fn branch_rand() -> f32 {
    let kept=state;
    state=branch_state;
    let value=rand();
    branch_state=state;
    state=kept;
    return value;
}

// `r` is its radius at the foot, and `joints` how many joints it has.
struct Culm {foot:vec3f, a:f32, h:f32, arc:f32, r:f32, joints:f32}
fn culm_at(o:Culm,t:f32) -> vec3f {
    return beyond(o.foot,o.a,o.arc*t*t+0.011*sin(PI*t),o.h*t)+polar(o.a+0.5*PI,0.009*sin(5.0*t),0.0);
}
fn culm_radius(o:Culm,t:f32) -> f32 {return o.r*(1.0-0.91*t*t);}

// A twig from `at` with leaves on both sides. `w` is the usual radius of a culm, and `length` that
// of a leaf.
fn spray(at:vec3f,a:f32,rise:f32,span:f32,w:f32,length:f32) {
    let end=at+polar(a,1.0,rise)*span;
    draw_stalk(Curve(BOW,vec4f(at,0.088*w),vec4f(end-at,0.0),vec4f(0.0),vec4f(0.25,0.0,0.0,0.0)),base(),2u,3u,BARK);
    let blades=count_at(n::BLADES);
    for(var q=0u;q<blades;q++) {
        let t=f32(q+1u)/f32(blades);
        let long=length*(0.72+0.55*rand());
        strap(mix(at,end,t),polar(a+select(1.0,-1.0,q%2u==1u)*(1.0-0.72*t+0.24*either_way()),1.0,0.0),UP,long,
            long*(0.6*rise-0.55*t+0.25*either_way()),0.106*long,varied(accent(),0.28),0.22*long,n::BLADE,
            Sway(0.17*long*either_way(),0.0,vec3f(0.0)));
    }
}

fn bamboo(phase:f32,f:u32) {
    let fountain=f==FOUNTAIN;
    let low=f==GIANT || f==MOSO || f==BELLY;
    let count=count_at(n::COUNT);
    let w=min(0.025,number(n::GIRTH)/(2.0*p.height));
    let length=min(0.06,number(n::LEAF_LENGTH)/p.height);
    let branches=count_at(n::BRANCHES);
    let forks=count_at(n::FORKS);
    culm_state=p.seed+741u;
    for(var j=0u;j<count;j++) {
        let a=phase+f32(j)*TURN;
        let edge=sqrt(f32(j)/f32(count));
        var h=1.0;
        if j>0u {h=0.72+0.31*culm_rand();}
        let r=w*(0.88+0.21*culm_rand());
        let joints=min(76.0,max(12.0,floor(p.height*h/select(0.29,0.46,f==GIANT)+0.5)));
        let arc=select(0.06,0.32,fountain)*edge*(0.5+culm_rand());
        let o=Culm(polar(a,edge*select(0.094,0.11,fountain),0.0),a,h,arc,r,joints);
        let c=varied(base(),0.28);
        new_limb(o.foot,culm_at(o,1.0));

        let rows=5u*u32(joints);
        begin_tube_as(rows,12u,c,BARK,CULM,select(c,accent(),f==STRIPED));
        for(var i=0u;i<=rows;i++) {
            let t=f32(i)/f32(rows);
            var girth=culm_radius(o,t);
            if f==BELLY {
                // The joints swell like bottles, widest just above each node.
                let share=power(fract(f32(i%5u)/5.0+1e-6),0.72);
                girth*=0.85+1.75*power(sin(PI*share),1.2)*(1.0-0.8*t);
            }
            mark(i,culm_at(o,t),culm_at(o,min(1.0,t+REACH))-culm_at(o,max(0.0,t-REACH)),girth);
        }
        for(var k=1u;k<u32(joints);k++) {
            let t=f32(k)/joints;
            let girth=culm_radius(o,t);
            stem(culm_at(o,t-0.035/joints),culm_at(o,t+0.029/joints),1.18*girth,1.07*girth,mix(c,ink(0xe9d69au),0.43),12u);
        }

        branch_state=p.seed+501u+351u*j;
        var first=0.16;
        if !fountain {first=select(0.27,0.44,low)+0.09*(2.0*branch_rand()-1.0);}
        for(var k=0u;k<branches;k++) {
            let t=floor(joints*(first+(0.99-first)*f32(k)/f32(branches))+0.5)/joints;
            let at=culm_at(o,t);
            let d=a+f32(k)*TURN+0.3*(2.0*branch_rand()-1.0);
            let reach=(0.08+0.11*branch_rand())*(1.26-0.95*t);
            let tip=at+polar(d,1.0,0.28+0.62*branch_rand())*reach;
            stem(at,tip,0.27*culm_radius(o,t),0.04*w,c,4u);
            for(var q=0u;q<=forks;q++) {
                let u=f32(q+1u)/f32(forks+1u);
                let angle=d+select(1.0,-1.0,q%2u==1u)*(1.18-u+0.28*either_way());
                let rise=0.55*either_way()+0.27;
                spray(mix(at,tip,u),angle,rise,reach*(0.29+0.38*rand()),w,length);
            }
        }
        spray(culm_at(o,1.0),a,1.5,0.024,w,length);
    }
}

struct Cane {foot:vec3f, a:f32, h:f32, reach:f32}
fn cane_at(o:Cane,t:f32) -> vec3f {
    return beyond(o.foot,o.a,o.reach*power(t,1.32),o.h*t)+polar(o.a+1.57,0.024*sin(6.0*t),0.0);
}
// Fine canes with bare lower joints, and short stiff leaves in fans at the upper ones.
fn chusquea(phase:f32) {
    let straw=ink(0x9b774cu);
    let count=count_at(n::COUNT);
    for(var i=0u;i<count;i++) {
        let edge=sqrt(f32(i)/f32(count));
        let a=phase+f32(i)*TURN;
        let h=0.96+0.14*either_way()-0.317*edge;
        let o=Cane(polar(a,0.191*edge,0.0),a,h,(0.07+0.12*rand())*edge);
        let tint=varied(mix(straw,base(),0.1+0.52*rand()),0.28);
        let width=number(n::WIDTH)*(0.88+0.34*rand());
        new_limb(o.foot,cane_at(o,1.0));
        begin_tube(20u,8u,tint,BARK);
        for(var j=0u;j<=20u;j++) {
            let t=f32(j)/20.0;
            mark(j,cane_at(o,t),cane_at(o,min(1.0,t+REACH))-cane_at(o,max(0.0,t-REACH)),width*(1.0-0.52*t));
        }
        for(var j=1u;j<=10u;j++) {
            let t=0.1*f32(j);
            let at=cane_at(o,t);
            if j<10u {stem(at,cane_at(o,t+0.009),width*(1.37-0.6*t),width,1.24*straw,5u);}
            if j<2u {continue;}
            if j<5u {
                if rand()<0.18 {continue;}
            }
            let d=a+f32(j)*TURN+0.26*either_way();
            let rise=0.063+0.088*rand();
            let end=beyond(at,d,0.022+0.04*rand(),rise);
            stem(at,end,0.65*width,0.0016,tint,4u);
            let green=varied(mix(mix(base(),ink(0x5f8a3au),0.55),accent(),0.4*rand()),0.28);
            for(var k=0u;k<8u;k++) {
                let side=d+select(-1.0,1.0,k%2u==1u)*(0.3+0.8*rand());
                let reach=0.016+0.026*rand();
                let old=rand()<select(0.06,0.45,k<2u);
                strap(mix(at,end,0.16+0.114*f32(k)),polar(side,1.0,0.0),UP,reach,select(0.112,0.03,old)+0.05*rand(),
                    0.0036+0.0028*rand(),select(green,straw,old),0.011,n::BLADE,
                    Sway(0.014*either_way(),0.28*either_way(),vec3f(0.0)));
            }
        }
        if i%5u!=2u {continue;}

        // A few canes end in a narrow dark panicle.
        let tip=cane_at(o,1.0);
        let spike=ink(0x553a28u);
        let axis=polar(a,0.028+0.061*edge,0.155);
        stem(tip,tip+axis,0.0025,0.0004,spike,7u);
        for(var k=0u;k<23u;k++) {
            let t=0.17+0.035*f32(k);
            let long=0.018*(1.0-t);
            strap(tip+axis*t,polar(a+f32(k)*TURN,1.0,0.0),UP,long,0.022,0.0029,varied(spike,0.28),0.1*long,n::HUSK,
                Sway(0.0,0.0,vec3f(0.0)));
        }
    }
}

fn grow_bamboos() {
    if begin_layout()==0u {return;}
    let phase=TAU*rand();
    let f=count_at(n::FORM);
    if f==CHUSQUEA {chusquea(phase);} else {bamboo(phase,f);}
    end_layout();
}
