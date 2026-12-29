// Places plants of wet margins and shallow water: flowering rush, forget-me-not, brooklime,
// spike-rush, water plantain, bogbean, bistort and watercress. After ProcThreeTree 2.31.0,
// plants/countries/uk-margins.js. See flora/LICENSE-TreeGen.
//
// This draws random numbers in the same order as ProcThreeTree, so that equal seeds give equal
// plants.
import package::flora_common::p;
import package::surface::{PI, UP, unit};
import package::flora_plan_data::{word, number, colour_at, rand, vary};
import package::flora_plants_plan::{TAU, TURN};
import package::flora_plan_brush::{begin_layout, begin_stem, end_layout, radial, shift, turned, flattened, tube, bead,
    bead_as, seed_ring, blade, blade_tipped, blade_twisted, blade_with, Whim, CONE, count_at, buds, gone_over, drift, fade, leaf_colour,
    petal_colour, core_colour};
import package::flora_plan_values::margins as n;

// Forms, in the order of plan-uk-margins.mjs.
const RUSH=0u;
const CURLED=1u;
const BROOK=2u;
const SEDGE=3u;
const PLANTAIN=4u;
const BEAN=5u;
const BISTORT=6u;
const CRESS=7u;
fn is(form:u32) -> bool {return count_at(n::FORM)==form;}

fn stem_colour() -> vec3f {return mix(leaf_colour(),colour_at(n::STEM_TINT),number(n::STALK_TINT));}
fn sheath_colour() -> vec3f {return mix(colour_at(n::SHEATH),colour_at(n::OLD_SHEATH),fade());}
fn bud_colour() -> vec3f {
    if is(RUSH) || is(BEAN) || is(CURLED) {return mix(colour_at(n::BUD),colour_at(n::OLD_BUD),fade());}
    if is(BISTORT) {return core_colour();}
    return stem_colour();
}
fn some() -> f32 {return vary(0.55);}
fn at(base:vec3f,a:f32,reach:f32,rise:f32) -> vec3f {return shift(base,radial(a),reach,rise);}

// A stalk, which gets thinner by the factor `taper`. Returns its end.
fn stalk_as(a:vec3f,b:vec3f,r:f32,colour:vec3f,taper:f32) -> vec3f {
    tube(a,b,r,r*taper,colour,select(6u,4u,r<0.003));
    return b;
}
fn stalk(a:vec3f,b:vec3f,r:f32) -> vec3f {return stalk_as(a,b,r,stem_colour(),0.78);}

// Leaves -----------------------------------------------------------------------------------

fn leaflet(base:vec3f,a:f32,long:f32,width:f32,rise:f32) {
    let bistort=is(BISTORT);
    let colour=leaf_colour()*some();
    let torsion=(rand()-0.5)*select(1.08,0.65,bistort);
    blade_with(base,UP,radial(a),long,width,rise,long*select(0.16,0.055,bistort),colour,word(n::LEAF),
        Whim(a,torsion,false,vec3f(0.0)));
}

fn foliage(base:vec3f,a:f32,scale:f32) {
    let long=number(n::BLADE_LENGTH)*scale;
    let width=number(n::BLADE_WIDTH)*scale;
    if !is(CRESS) {
        var petiole=0.035;
        if is(BISTORT) {petiole=0.21;}
        if is(BROOK) {petiole=0.08;}
        let node=stalk(base,at(base,a,petiole*long,0.04*long),select(0.004,0.008,is(BROOK)));
        let r=rand();
        leaflet(node,a,long,width,long*select(0.68*r-0.08,0.13*r,is(BISTORT)));
        return;
    }
    let end=stalk(base,at(base,a,0.62*long,(0.11+rand()*0.49)*long),0.0034);
    for(var i=0u;i<2u;i++) {
        let t=select(0.32,0.76,i==1u);
        let node=mix(base,end,t);
        for(var side=-1.0;side<=1.0;side+=2.0) {
            leaflet(node,a+side*(1.53-0.35*t),0.29*long,0.64*width,long*0.08*some());
        }
    }
    leaflet(end,a,long*0.43,width,0.09*long);
}

// The leaves from the root: swords for flowering rush, single leaves on long stalks for water
// plantain, and leaves in three parts for bogbean.
fn basal(base:vec3f,angle:f32) {
    let rush=is(RUSH);
    let count=select(select(4u,7u,is(PLANTAIN)),12u,rush);
    for(var j=0u;j<count;j++) {
        let a=angle+f32(j)*select(TURN,PI,rush)+0.78*rand();
        let size=number(n::BLADE_LENGTH)*(0.63+0.37*rand());
        if rush {
            let reach=min((0.14+0.73*rand())*p.spread,size*0.91);
            let colour=leaf_colour()*some();
            blade_twisted(base,UP,radial(a),reach,number(n::BLADE_WIDTH),size-0.5*reach,0.45*reach,colour,word(n::SWORD),
                2.6*rand());
            continue;
        }
        let petiole=stalk(base,at(base,a,0.32*p.spread*vary(0.94),0.12+rand()*0.23),0.007);
        let sides=select(0.0,1.0,is(BEAN));
        for(var side=-sides;side<=sides;side+=1.0) {
            leaflet(petiole,a+side*1.02,size*select(0.84,1.0,side==0.0),number(n::BLADE_WIDTH)*some(),size*(0.19+rand()*0.72));
        }
    }
}

// Flowers ----------------------------------------------------------------------------------

// The white hairs on the inner face of a petal of bogbean.
fn whiskers(base:vec3f,axis:vec3f,dir:vec3f,r:f32,a:f32) {
    for(var k=1u;k<15u;k++) {
        let t=0.12+f32(k)*0.051;
        let hair=base+dir*(r*t)+axis*(r*(0.21*t-0.288*t*(1.0-t)));
        let side=cross(dir,axis)*select(-1.0,1.0,k%2u==1u);
        let curl=0.21+0.064*sin(7.0*f32(k)+a);
        blade(hair,axis,side,curl*r,0.017*r,(0.44-curl)*r,0.072*r,petal_colour(),word(n::HAIR));
    }
}

// What is left of a flower: a ring of small fruits, a pod or a dry husk.
fn fruit(base:vec3f,axis:vec3f,r:f32) {
    let rush=is(RUSH);
    if is(CRESS) {
        stalk(base,base+axis*(r*3.8),0.0026);
        return;
    }
    if !rush && !is(PLANTAIN) {
        bead_as(base+axis*(r*0.36),axis,0.39*r,0.6*r,stem_colour(),6u,4u,CONE);
        return;
    }
    bead(base,axis,0.34*r,0.12*r,stem_colour(),7u,4u);
    seed_ring(base+axis*(r*0.16),axis,select(12u,6u,rush),0.29*r,select(0.091,0.145,rush)*r,select(0.126,0.31,rush)*r,
        sheath_colour(),CONE);
}

fn floret(base:vec3f,a:f32,r:f32,tilt:f32,closed:bool) {
    let axis=unit(radial(a)*tilt+UP);
    if gone_over() {
        fruit(base,axis,r);
        return;
    }
    if closed || buds() {
        bead_as(base+axis*(r*0.36),axis,0.39*r,0.6*r,bud_colour(),6u,4u,CONE);
        return;
    }
    let rush=is(RUSH);
    let brook=is(BROOK);
    let bean=is(BEAN);
    let plantain=is(PLANTAIN);
    let tips=petal_colour();
    let core=core_colour();
    var colour=tips;
    if rush {colour=mix(tips,core,0.52);}
    if brook {colour=mix(tips,core,0.68);}

    let outward=flattened(radial(a),axis);
    var opening=base;
    if bean {opening=stalk_as(base,base+axis*(r*0.46),r*0.16,tips,1.51);}
    bead(select(base+axis*(r*0.1),opening,bean),axis,r*select(0.21,0.29,is(CURLED)),r*0.18,core,7u,3u);
    if is(CURLED) {bead(base+axis*(r*0.246),axis,r*0.09,r*0.04,sheath_colour(),6u,3u);}

    let petals=count_at(n::PETALS);
    for(var j=0u;j<petals;j++) {
        let odd=j%2u==1u;
        let dir=turned(outward,axis,f32(j)*TAU/f32(petals));
        let small=(rush && odd) || (brook && j==0u);
        var width=0.394;
        if small {width=0.28;}
        if plantain {width=0.51;}
        if bean {width=0.218;}
        blade_with(opening,axis,dir,r*select(1.0,0.76,small),r*width,r*select(0.21,0.48,rush),r*-0.072,colour,
            word(n::PETAL),Whim(0.0,0.0,rush || brook,tips));
        if bean {whiskers(opening,axis,dir,r,a);}
        if plantain {
            for(var side=-1.0;side<=1.0;side+=2.0) {
                let anther=base+axis*(r*0.22)+dir*(r*0.21)+cross(dir,axis)*(side*r*0.128);
                tube(opening,anther,r*0.029,r*0.017,core,3u);
                bead(anther,axis,r*0.072,r*0.13,core,5u,3u);
            }
        }
        if rush || bean || (brook && odd) {
            let tip=opening+dir*(r*0.27)+axis*(r*0.46);
            tube(opening,tip,r*0.024,r*0.014,select(tips,core,rush),3u);
            bead(tip,axis,r*0.052,r*0.092,select(core,tips,brook),4u,3u);
        }
    }
}

fn umbel(top:vec3f,angle:f32) {
    let sheath=sheath_colour();
    for(var k=0u;k<3u;k++) {
        blade(top,UP,radial(angle+f32(k)*TAU/3.0),0.026,0.005,0.009,0.007,sheath,word(n::BRACT));
    }
    let count=count_at(n::COUNT);
    for(var j=0u;j<count;j++) {
        let a=angle+TURN*f32(j);
        let t=sqrt(f32(j)/f32(count));
        let end=at(top,a,t*select(0.112,0.043,buds()),(0.139-0.108*t*t)*vary(0.25));
        let ray=stalk_as(top,end,0.0014,sheath,0.78);
        floret(ray,a,number(n::SIZE)*some(),0.13+2.0*t,j%4u==3u);
    }
}

// Three branches around a stem of water plantain.
fn whorl(base:vec3f,angle:f32,span:f32) {
    for(var j=0u;j<3u;j++) {
        let a=angle+f32(j)*TAU/3.0;
        let branch=stalk(base,at(base,a,span*some(),span*0.48*some()),0.0025);
        for(var k=0u;k<6u;k++) {
            let b=a+f32(k)*TURN;
            let end=stalk(branch,at(branch,b,0.042*some(),0.068*vary(0.85)),0.0011);
            floret(end,b,number(n::SIZE)*some(),0.77,k>3u);
        }
    }
}

fn spikelet(base:vec3f,a:f32) {
    let r=number(n::SIZE)*some();
    let scales=select(petal_colour(),stem_colour(),buds());
    let rim=select(core_colour()*0.64,leaf_colour(),buds());
    bead_as(at(base,a,0.0,0.011),UP,0.84*r,0.014,scales,7u,5u,CONE);
    let count=count_at(n::COUNT);
    for(var j=0u;j<count;j++) {
        let t=f32(j)/f32(count);
        let angle=a+TURN*f32(j);
        let glume=at(base,angle,r*(0.39+0.34*sin(PI*t)),t*0.021);
        blade_tipped(glume,UP,radial(angle),r*0.37,r*0.54,0.006,-0.001,scales,word(n::GLUME),rim);
    }
}

// A row of flowers along a stalk. That of forget-me-not is curled at its end, and that of
// watercress has pods at its foot.
fn raceme(base:vec3f,angle:f32) {
    let long=number(n::RACEME);
    let count=count_at(n::COUNT);
    let curled=is(CURLED);
    let bean=is(BEAN);
    let bistort=is(BISTORT);
    let cress=is(CRESS);
    var node=base;
    for(var j=0u;j<count;j++) {
        let t=f32(j+1u)/f32(count);
        let a=angle+f32(j)*TURN;
        let hook=select(0.0,max(0.0,t-0.57)*6.0,curled);
        var reach=select(0.011*t,0.111*t,is(BROOK));
        var height=long*t;
        if curled {
            reach=0.032*(1.0-cos(hook));
            height=min(0.57,t)*long+0.026*sin(hook);
        }
        node=stalk(node,at(base,angle,reach,height),select(0.0028,0.006,bean || bistort));

        let pod=cress && j<3u;
        var width=0.041;
        if bistort {width=0.017;}
        if bean {width=0.042;}
        if curled {width=0.023;}
        var rise=0.026;
        if pod {rise=0.018;}
        else if cress {rise=0.109*(1.0-t)+0.009;}
        else if bistort {rise=0.004;}
        let depth=width*(1.0-0.56*t*t*t)*some();
        let end=stalk(node,at(node,a,depth,rise*vary(0.33)*cos(hook)),0.0018);
        let r=number(n::SIZE)*some();
        if pod && !buds() {stalk(end,at(end,a,0.031,0.037),0.0025);}
        else {floret(end,a,r,0.34+select(1.0,2.0,bean || bistort)*(1.0-t),t>select(0.78,0.91,bistort));}
    }
}

// The plant's stems ------------------------------------------------------------------------

struct Stem {angle:f32, spread:f32, height:f32, bend:f32}
fn point(s:Stem,t:f32) -> vec3f {
    let creeping=is(BROOK) || is(CRESS) || is(BISTORT);
    var reach=0.14+0.32*t;
    if creeping {reach=0.09+0.48*(1.0-(1.0-t)*(1.0-t));}
    if is(SEDGE) {reach=0.55+0.19*t;}
    var v=at(vec3f(0.0),s.angle,s.spread*reach,s.height*select(t,t*t,creeping));
    v+=radial(s.angle+0.5*PI)*(s.bend*(sin(PI*t)+t));
    v.x+=p.lean*v.y+drift()*t*t;
    return v;
}

// The flowering branches at a node: a pair for brooklime, else one with two leaves.
fn branches(node:vec3f,angle:f32,top:vec3f) {
    let brook=is(BROOK);
    for(var side=0u;side<select(1u,2u,brook);side++) {
        let b=angle+f32(side)*PI;
        let branch=at(node,b,0.124*some(),(top.y-node.y)*0.75);
        let elbow=stalk(node,mix(node,branch,0.42)+radial(b)*0.031,0.0047);
        stalk(elbow,branch,0.0037);
        if !brook {
            foliage(elbow,b+0.82,0.62);
            foliage(mix(elbow,branch,0.51),b-0.92,0.51);
        }
        raceme(branch,b);
    }
}

fn leafy_node(s:Stem,j:u32,node:vec3f,angle:f32) {
    let t=f32(j)/10.0;
    let brook=is(BROOK);
    if is(BISTORT) {stalk_as(node,point(s,t+0.054),0.012,sheath_colour(),0.78);}
    let size=(1.0-select(0.53,0.33,brook)*t*t)*vary(0.74);
    foliage(node,angle,size);
    if brook {foliage(node,angle+PI,size);}
    if (brook && j==8u) || ((is(CRESS) || is(CURLED)) && (j==5u || j==7u)) {branches(node,angle,point(s,1.0));}
}

fn grow_margins() {
    let count=begin_layout();
    if count==0u {return;}
    let rush=is(RUSH);
    let brook=is(BROOK);
    let sedge=is(SEDGE);
    let plantain=is(PLANTAIN);
    let bean=is(BEAN);
    let phase=rand()*TAU;
    for(var i=0u;i<count;i++) {
        var s:Stem;
        s.angle=phase+f32(i)*TURN+0.33*rand();
        s.spread=p.spread*sqrt((f32(i)+0.06)/f32(count));
        s.height=number(n::STATURE);
        if i>0u {s.height*=0.55+0.442*rand();}
        s.bend=select(0.137,0.096,sedge)*(rand()-0.5);
        let base=point(s,0.0);
        let top=point(s,1.0);
        begin_stem(i,base,top);

        if rush || plantain || bean {basal(base,s.angle);}
        if sedge {stalk_as(base,point(s,number(n::BLADE_LENGTH)*vary(1.42)),number(n::BLADE_WIDTH),sheath_colour(),0.89);}
        for(var j=1u;j<=10u;j++) {
            let t=f32(j)/10.0;
            let node=point(s,t);
            let angle=s.angle+f32(j)*select(TURN,0.5*PI,brook);
            stalk_as(point(s,f32(j-1u)/10.0),node,number(n::GIRTH)*(1.04-0.39*t),stem_colour(),0.95);
            if plantain && j+count_at(n::COUNT)>10u {whorl(node,angle,0.046+0.041*f32(10u-j));}
            if sedge || rush || plantain || bean || (is(BISTORT) && j>5u) || (!brook && j>8u) {continue;}
            leafy_node(s,j,node,angle);
        }
        if rush {umbel(top,s.angle);}
        else if sedge {spikelet(top,s.angle);}
        else if !brook && !plantain {raceme(top,s.angle);}
    }
    end_layout();
}
