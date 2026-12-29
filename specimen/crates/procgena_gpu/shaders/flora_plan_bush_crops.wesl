// Places nightshades and pulses, whose stems branch near the ground. After `branch` in
// plants/crop-geometry.js of ProcThreeTree 2.31.0. See flora/LICENSE-TreeGen.
import package::surface::{PI, UP, unit};
import package::flora_plan_data::{word, number, rand, vary, around};
import package::flora_plan_brush::{begin_layout, begin_stem, end_layout, on, count_at, radial, shift, buds, ripe, blade};
import package::flora_plants_plan::{TAU, TURN};
import package::flora_plan_herb::ink;
import package::flora_plan_crop_parts::{green, yield_colour, begin_crop, stand, tube, bead, stem, stalk, along, tendril,
    Coil, produce, broad, pod, blossom, TOMATO, EGGPLANT, PEPPER, ZERO};
import package::flora_plan_values::bush_crops as n;

// Forms, in the order of plan-crops.mjs.
const TOMATOES=0u;
const EGGPLANTS=1u;
const PEPPERS=2u;
const POTATO=3u;
const PEANUT=4u;
const SOY=5u;
const BEAN=6u;
const PEA=7u;
const LENTIL=8u;
const CHICKPEA=9u;

// A leaf with pairs of leaflets, and one at the end if `TERMINAL` is set. Returns its tip.
fn leaf(at:vec3f,a:f32,length:f32,f:u32) -> vec3f {
    let r=stand()*number(n::LEAFLET_SIZE);
    let pairs=count_at(n::PAIRS);
    let nightshade=f==TOMATOES || f==POTATO;
    let tip=shift(at,radial(a),length,0.029*vary(0.48));
    let path=stalk(at,tip,0.004,0.0018,green,0.038);
    for(var j=0u;j<pairs;j++) {
        let k=f32(j)/f32(pairs);
        let node=along(path,0.29+0.62*k);
        for(var s=-1.0;s<=1.0;s+=2.0) {
            let dir=radial(a+s*(select(1.36,1.02,f==PEANUT)-0.41*k));
            let size=r*select(1.0,0.72+0.36*k,nightshade);
            let long=2.3*size*vary(0.48);
            broad(node+dir*(0.1*r),dir,long,size,r*(0.55-1.1*rand()),0.24*r,n::LEAF);
            // Nightshades have small leaflets between the pairs.
            if nightshade && j>0u {
                broad(along(path,0.29+0.62*(f32(j)-0.5)/f32(pairs)),dir,0.62*r,0.3*r,0.0,0.06*r,n::LEAFLET);
            }
        }
    }
    if on(n::TERMINAL) {broad(tip,radial(a),2.7*r,1.2*r,-0.5*r,0.3*r,n::LEAF);}
    return tip;
}

// Hanging fruit, each with a green star on top. `i` decides which ones are still unripe.
fn truss(node:vec3f,a:f32,i:u32,f:u32) {
    let tomato=f==TOMATOES;
    let pepper=f==PEPPERS;
    let path=stalk(node,shift(node,radial(a),select(0.167,0.18,tomato),-0.022),0.008,0.004,green,0.061);
    // For each kind: its radius, its half height, how far the stalk reaches into it, and the length,
    // width and droop of the star's rays.
    var size=vec3f(0.061,1.94,0.97);
    var ray=vec3f(0.76,0.263,0.24);
    var style=EGGPLANT;
    if tomato {
        size=vec3f(0.036,0.89,0.84);
        ray=vec3f(0.76,0.103,0.24);
        style=TOMATO;
    } else if pepper {
        size=vec3f(0.066,1.13,0.88);
        ray=vec3f(0.48,0.263,0.12);
        style=PEPPER;
    }

    let count=select(1u,4u,tomato);
    for(var k=0u;k<count;k++) {
        let fork=along(path,f32(k+1u)/f32(count));
        let side=radial(a+select(1.12,-1.12,k%2u==1u));
        let r=size.x*vary(0.372)*(1.0-0.075*f32(k));
        let h=r*size.y;
        let tip=shift(fork,side,select(0.023,0.049,tomato),-0.038-0.018*f32(k));
        let axis=unit(UP+side*(0.14*vary(0.48)));
        var unripe=0.008;
        if tomato {unripe=select(0.013,0.78,i%3u==1u)*f32(k)/3.0;} else if pepper && i%3u==0u {unripe=0.98;}
        if ripe() {unripe=0.0;}
        stalk(fork,tip,0.005,0.004,green,0.013);
        produce(tip-axis*(h*size.z),axis,r,h,mix(yield_colour,green*1.26,unripe),style);
        for(var j=0u;j<6u;j++) {
            blade(tip,axis,around(axis,f32(j)*PI/3.0),r*ray.x,r*ray.y,-h*ray.z,0.105*r,green*0.86,word(n::CALYX));
        }
    }
}

// The flower of a pulse: a banner, two wings and a keel.
fn pea_flower(at:vec3f,dir:vec3f,size:f32,colour:vec3f) {
    let side=cross(dir,UP);
    blade(at,dir,unit(UP+dir*0.9),size,0.62*size,-0.12*size,0.1*size,colour,word(n::BANNER));
    for(var s=-1.0;s<=1.0;s+=2.0) {
        blade(at,UP,unit(dir+side*(0.35*s)),0.7*size,0.26*size,0.1*size,0.12*size,colour*1.08,word(n::WING));
    }
    bead(at+dir*(0.3*size),dir,0.12*size,0.28*size,mix(colour*0.95,ink(0xf6f0b8u),0.4),5u,3u);
}
// Pods that stand close to the stem on soy, and hang from short stalks on the others.
fn pods(node:vec3f,a:f32,j:u32,f:u32) {
    let soy=f==SOY;
    let fine=f==LENTIL || f==CHICKPEA;
    let count=count_at(n::PODS);
    for(var k=0u;k<count;k++) {
        let side=radial(a+f32(k)*select(0.8,1.9,soy)-0.92+0.752*f32(j));
        var top=shift(node,side,stand()*(0.15+0.071*f32(k)),0.018);
        if soy {top=shift(node,side,0.016,0.006*f32(k));}
        stem(node,top,select(0.0032,0.0026,soy),0.0016,green,UP*select(0.025,0.002,soy),3u);

        let r=number(n::POD_GIRTH);
        let long=min(number(n::POD_LENGTH)*vary(0.48),max(0.02,top.y-0.012));
        let fall=unit(side*select(0.3,0.62,soy)-UP);
        var skin=yield_colour*(select(1.1,1.15,soy)*vary(select(0.4,0.6,soy)));
        skin=mix(skin,green,select(select(0.0,0.35,fine),0.3,soy));
        pod(top,fall,side,long,r,skin,n::POD);
        bead(top,fall,0.62*r,0.5*r,green*0.95,5u,3u);
        if k==0u && j+3u>count_at(n::NODES) && !soy {
            let bloom=shift(top,side,0.012,0.03);
            stem(top,bloom,0.0016,0.0012,green,ZERO,3u);
            pea_flower(bloom,side,select(select(0.026,0.017,fine),0.034,f==PEA),
                select(ink(0xf7f3eeu),ink(0xe2b4dcu),f==CHICKPEA));
        }
    }
}
// The flowers of peanuts and potatoes, on a stalk of their own.
fn ground_flowers(node:vec3f,dir:vec3f,f:u32) {
    let hand=shift(node,dir,0.07,0.055);
    tube(node,hand,0.004,0.002,green,6u);
    for(var k=0u;k<select(4u,1u,f==PEANUT);k++) {
        let side=radial(f32(k)*TURN);
        let at=shift(hand,side,0.04,0.018*f32(k));
        tube(hand,at,0.002,0.001,green,6u);
        if f==PEANUT {
            pea_flower(at,dir,0.034,yield_colour);
            continue;
        }
        let axis=unit(UP+side*0.93);
        blossom(at,axis,0.03,yield_colour,word(n::PETAL));
        bead(at+axis*0.008,axis,0.0042,0.012,ink(0xf0b323u),5u,3u);
    }
}

fn grow_bush_crops() {
    let count=begin_layout();
    let phase=TAU*rand();
    begin_crop();
    let f=count_at(n::FORM);
    let w=stand();
    let fruiting=f<=PEPPERS;
    let low=f>=POTATO && f<=BEAN;
    let fine=f==LENTIL || f==CHICKPEA;
    let nodes=count_at(n::NODES);
    for(var i=0u;i<count;i++) {
        let a=phase+f32(i)*TURN;
        let out=radial(a);
        let t=(f32(i)+0.41)/f32(count);

        // The branches of plants with large fruit leave one stem in the middle, one above the other.
        var root=out*0.014;
        var fork=shift(root,out,0.079*w*t,0.038);
        if fruiting {
            root=ZERO;
            fork=UP*(0.09+0.24*t);
        }
        let end=shift(fork,out,w*select(0.451,0.524,low)*sqrt(t),
            (0.87-fork.y-select(0.226,0.315,low)*t)*vary(0.272));
        begin_stem(i,root,end);
        if !fruiting {stem(root,fork,select(0.013,0.007,fine),select(0.009,0.005,fine),green,ZERO,5u);}
        else if i==0u {stem(ZERO,UP*0.34,0.014,0.01,green,ZERO,5u);}
        let path=stem(fork,end,select(select(0.0068,0.0042,fine),0.0088,fruiting),select(0.0034,0.002,fine),green,
            out*(w*select(0.054,0.104,low)),11u);

        for(var j=0u;j<nodes;j++) {
            let turn=a+f32(j)*TURN+rand()*0.97;
            let dir=radial(turn);
            let node=along(path,f32(j+1u)/f32(nodes));
            if count_at(n::PAIRS)>0u {
                let tip=leaf(node,turn,w*select(0.279,0.39,f==TOMATOES || f==POTATO),f);
                if f==PEA {
                    broad(node,radial(turn-0.75),0.081,0.048,0.054,0.023,n::LEAF);
                    tendril(tip,Coil(dir*0.004+UP*0.004,out*0.023,0.022,0.66,0.002,0.00004),19u);
                }
            } else {
                let foot=shift(node,dir,0.136*w,0.045);
                tube(node,foot,0.006,0.003,green,6u);
                let long=0.431*w*vary(0.48);
                broad(foot,dir,long,w*number(n::LEAFLET_SIZE),0.069-0.128*rand(),0.075,n::LEAF);
            }
            if buds() {continue;}

            // Fruit and flowers.
            let last=j+1u==nodes;
            if fruiting {
                if j==2u || (j==4u && i%2u==0u) {truss(node,turn+1.24,i+j,f);}
                if last && i%2u==0u {
                    blossom(end,dir,0.017,select(ink(0xfff6efu),ink(0xffcd21u),f==TOMATOES),word(n::PETAL));
                }
            } else if f==PEANUT {
                if j<3u {ground_flowers(node,dir,f);}
            } else if f==POTATO {
                if last || j==2u {ground_flowers(node,dir,f);}
            } else if select(j%2u==1u || (f==PEA && j==4u),j>0u && j<7u,f==SOY) {
                pods(node,a,j,f);
            }
        }
    }
    end_layout();
}
