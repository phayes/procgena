// Places vegetables whose leaves all grow from a crown at the ground. After `rosette` in
// plants/crop-geometry.js of ProcThreeTree 2.31.0. See flora/LICENSE-TreeGen.
import package::surface::{PI, UP};
import package::flora_plan_data::{word, rand, vary};
import package::flora_plan_brush::{begin_layout, begin_stem, end_layout, count_at, radial, shift, blade};
import package::flora_plants_plan::{TAU, TURN};
import package::flora_plan_crop_parts::{green, yield_colour, begin_crop, stand, tube, stem, stalk, along, produce, broad,
    broad_in, head_leaf, CABBAGE_HEAD, ONION, ROOT, HEAD_RISE, ZERO};
import package::flora_plan_values::vegetables as n;

// Forms, in the order of plan-crops.mjs.
const CABBAGE=0u;
const LETTUCE=1u;
const ALLIUM=2u;
const LEEK=3u;
const CARROT=4u;
const BEET=5u;

// The head, the bulb or the root in the middle of the plant.
fn crown(f:u32) {
    switch f {
        case CABBAGE:{
            tube(ZERO,UP*0.19,0.082,0.134,green*0.81,12u);
            produce(UP*HEAD_RISE,UP,0.406,0.414,yield_colour*0.98,CABBAGE_HEAD);
        }
        case LETTUCE:{tube(ZERO,UP*0.049,0.04,0.064,green,10u);}
        case ALLIUM:{
            produce(UP*0.019,UP,0.099,0.108,yield_colour,ONION);
            tube(UP*0.098,UP*0.137,0.037,0.033,green*1.34,12u);
        }
        case LEEK:{tube(UP*-0.022,UP*0.19,0.041,0.033,mix(green,yield_colour,0.43),12u);}
        case CARROT:{produce(UP*-0.044,UP,0.045,0.078,yield_colour,ROOT);}
        default:{produce(UP*-0.05,UP,0.143,0.137,yield_colour,ROOT);}
    }
}

// The outer leaves of a cabbage are open bowls, and the inner ones fold over its head.
fn cabbage_leaf(i:u32,count:u32,a:f32,out:vec3f,t:f32) {
    if i<u32(ceil(0.55*f32(count))) {
        let v=t/0.55;
        let foot=shift(ZERO,out,0.079,0.135);
        begin_stem(i,foot,shift(foot,out,0.8-0.4*v,0.025+0.602*v));
        broad_in(foot,out,0.8-0.4*v,0.35+0.05*v,0.025+0.602*v,-0.055,n::LEAF,mix(green,yield_colour,0.26*v));
        return;
    }
    let v=(t-0.55)/0.45;
    begin_stem(i,ZERO,UP*0.9);
    head_leaf(a,0.41+0.045*v,0.52-0.5*v,mix(yield_colour,green,0.12+0.42*v));
}
// The flat leaves of a leek stand in two ranks, and those of an onion are round.
fn allium_leaf(i:u32,out:vec3f,t:f32,phase:f32,leek:bool) {
    let neck=UP*select(0.137,0.19,leek);
    var side=out;
    if leek {side=radial(1.43+PI*f32(i)+0.23*sin(f32(i))+0.19*cos(phase));}
    let foot=shift(neck,side,0.019,select(0.076,0.156,leek)*(1.0-t));
    let reach=stand()*t*0.92*vary(0.5);
    let rise=select(0.742,0.628,leek)*vary(0.56)-0.571*t*t;
    let tip=shift(foot,side,reach,rise);
    begin_stem(i,ZERO,tip);

    tube(neck,foot,select(0.012,0.013,leek),0.013,green*1.22,6u);
    if leek {
        blade(foot,UP,side,reach,0.047,rise,0.246*t,green*vary(0.72),word(n::STRAP));
    } else {
        stem(foot,tip,0.018,0.001,green*vary(0.38),UP*(0.176*t),13u);
    }
}

// One side of a carrot's leaf, with fine segments that are divided three times.
fn feather(root:vec3f,a:f32,length:f32) {
    let end=shift(root,radial(a),length,0.068);
    tube(root,end,0.003,0.001,green,4u);
    for(var k=0u;k<7u;k++) {
        let at=mix(root,end,0.12+f32(k)/7.6);
        for(var s=-1.0;s<=1.0;s+=2.0) {
            let long=0.232*length*(1.0-0.55*f32(k)/7.0)*vary(0.8);
            let turn=a+s*(0.85+0.2*rand());
            // How far each of the three segments turns, how long it is and how far it rises.
            var segments=array<vec3f,3>(vec3f(0.0,1.0,0.5),vec3f(0.75,0.66,0.9),vec3f(-0.7,0.62,0.15));
            for(var m=0u;m<3u;m++) {
                let o=segments[m];
                let rise=long*(o.z-0.35*rand());
                blade(at,UP,radial(turn+o.x),long*o.y,0.0027,rise,0.006,green*vary(0.72),word(n::STRAP));
            }
        }
    }
}
fn carrot_leaf(i:u32,a:f32,out:vec3f,t:f32) {
    let foot=UP*0.021;
    let tip=shift(foot,out,1.02*t*stand(),(0.86-0.44*t*t)*vary(0.4));
    begin_stem(i,foot,tip);
    let path=stem(foot,tip,0.0062,0.001,green,UP*0.17,8u);
    for(var j=0u;j<8u;j++) {
        let root=along(path,0.31+0.66*f32(j)/8.0);
        for(var s=-1.0;s<=1.0;s+=2.0) {feather(root,a+1.17*s,0.215*(1.0-f32(j)/10.0)*vary(0.56));}
    }
}
// Beets have red veins, and radishes two pairs of small lobes below the leaf.
fn root_leaf(i:u32,a:f32,out:vec3f,t:f32,beet:bool) {
    let foot=UP*0.068;
    let node=shift(foot,out,0.412*stand()*t,(0.333-0.204*t)*vary(0.48));
    let length=stand()*(0.13+0.449*t);
    let rise=0.53-0.564*t*t;
    begin_stem(i,foot,shift(node,out,length,rise));
    let vein=select(green,yield_colour,beet);
    stalk(foot,node,0.016,0.008,vein,0.062);
    broad(node,out,length,select(0.139,0.145,beet),rise,0.128,n::LEAF);
    if beet {
        stalk(node,shift(node,out,0.86*length,0.86*rise+0.059),0.008,0.001,vein,0.091);
        return;
    }
    for(var j=0u;j<2u;j++) {
        let u=0.19*f32(j)+0.05;
        let root=shift(node,out,length*u,rise*u+0.51*u*(1.0-u));
        for(var s=-1.0;s<=1.0;s+=2.0) {broad(root,radial(a+1.26*s),0.095,0.051,0.022,0.02,n::LEAF);}
    }
}

fn grow_vegetables() {
    let count=begin_layout();
    let phase=TAU*rand();
    begin_crop();
    let f=count_at(n::FORM);
    if count>0u {crown(f);}
    for(var i=0u;i<count;i++) {
        let a=phase+f32(i)*TURN;
        let out=radial(a);
        let t=(f32(i)+0.5)/f32(count);
        switch f {
            case CABBAGE:{cabbage_leaf(i,count,a,out,t);}
            case LETTUCE:{
                let foot=shift(ZERO,out,0.043,0.019);
                let length=(0.77-0.6*t)*vary(0.24);
                let rise=(0.24+0.63*sqrt(t))*vary(0.23);
                begin_stem(i,foot,shift(foot,out,length,rise));
                broad_in(foot,out,length,0.13+0.17*(1.0-t),rise,-0.043,n::LEAF,mix(green,yield_colour,0.74*t));
            }
            case ALLIUM,LEEK:{allium_leaf(i,out,t,phase,f==LEEK);}
            case CARROT:{carrot_leaf(i,a,out,t);}
            default:{root_leaf(i,a,out,t,f==BEET);}
        }
    }
    end_layout();
}
