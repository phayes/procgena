// Places cereals. After `grain` in plants/crop-geometry.js of ProcThreeTree 2.31.0. See
// flora/LICENSE-TreeGen.
import package::surface::{PI, UP, unit};
import package::flora_plan_data::{word, number, rand, vary, around};
import package::flora_plan_brush::{begin_layout, begin_stem, end_layout, count_at, radial, shift, buds, power,
    blade, blade_twisted};
import package::flora_plants_plan::{TAU, TURN};
import package::flora_plan_herb::ink;
import package::flora_plan_growth::golden;
import package::flora_plan_crop_parts::{green, yield_colour, begin_crop, stand, tube, bead, stem, stalk, along, heading,
    produce, CUCUMBER};
import package::flora_plan_values::grains as n;

// Forms, in the order of plan-crops.mjs.
const MILLET=4u;
const SORGHUM=5u;
const MAIZE=7u;

fn head_number(at:u32) -> f32 {return number(n::HEAD+at);}
const HEAD_LENGTH=0u;
const HEAD_REACH=1u;
const HEAD_RISE=2u;
const HEAD_BEND=3u;
const HEAD_GIRTH=4u;
const HEAD_COUNT=5u;
const HEAD_AWN=6u;
const HEAD_LIFT=7u;
const HEAD_BOW=8u;
const HEAD_SEEDS=9u;
const HEAD_TILT=10u;
const HEAD_SIZE=11u;
const HEAD_WIDTH=12u;

// The male flowers of maize: a stiff middle spike above long, arching side branches.
fn tassel(at:vec3f,dir:vec3f,phase:f32) {
    for(var j=0u;j<11u;j++) {
        let t=f32(j)/11.0;
        let foot=at+UP*(0.042*t);
        var tip=foot+dir*0.012+UP*0.14;
        var bow=0.002;
        if j>0u {
            let long=(0.115-0.035*t)*vary(0.6);
            tip=shift(foot,radial(phase+f32(j)*TURN),0.72*long,long*(0.52+0.3*t));
            bow=0.16*long;
        }
        let c=yield_colour*vary(0.6);
        let path=stalk(foot,tip,0.0019,0.0008,c,bow);
        for(var k=0u;k<13u;k++) {
            let s=0.14+0.84*f32(k)/13.0;
            let axis=heading(path,s-0.02,0.04);
            let side=around(axis,f32(k)*TURN);
            bead(along(path,s)+side*0.0022,unit(axis+side*0.4),0.0021,0.0062,c*vary(0.5),4u,3u);
        }
    }
}
// The dense, oval head of sorghum.
fn panicle(at:vec3f,dir:vec3f) {
    let long=0.15*vary(0.32);
    let axis=stalk(at,shift(at,dir,0.012,long),0.0034,0.001,green,0.002);
    for(var j=0u;j<23u;j++) {
        let t=(f32(j)+0.5)/23.0;
        let node=along(axis,0.02+0.9*t);
        let reach=0.034*power(sin(PI*(0.14+0.8*t)),0.7)*vary(0.4);
        let fork=shift(node,radial(f32(j)*TURN),reach,0.022);
        tube(node,fork,0.0013,0.0006,green,3u);
        for(var k=0u;k<12u;k++) {
            let place=mix(node,fork,0.42+0.62*f32(k)/12.0);
            let side=radial(f32(k)*TURN+f32(j));
            let grain=shift(place,side,0.0085*sqrt(f32(k%5u)/4.0),0.005*cos(2.1*f32(k)));
            bead(grain,UP,0.0049,0.0052,yield_colour*vary(0.84),4u,3u);
            // The ones beside the branch have short stalks. The others sit on it.
            if k%5u>0u {tube(place,grain,0.0006,0.0005,green,3u);}
        }
    }
}
// The side branch `j` of a loose head, `t` of the way up, with a few hanging grains. `ahead` is the
// direction of the head there.
fn spray(node:vec3f,ahead:vec3f,j:u32,t:f32,colour:vec3f) {
    let out=around(ahead,f32(j)*TURN);
    let reach=head_number(HEAD_AWN)*(1.0-0.78*t)*vary(0.48);
    let fork=shift(node,out,reach,head_number(HEAD_LIFT)*vary(0.48));
    let path=stem(node,fork,0.0017,0.0007,colour,UP*head_number(HEAD_BOW),3u);
    let seeds=u32(head_number(HEAD_SEEDS));
    let size=head_number(HEAD_SIZE);
    for(var k=0u;k<seeds;k++) {
        let axis=unit(UP+around(ahead,f32(k)*TURN)*head_number(HEAD_TILT));
        bead(along(path,0.43+0.56*f32(k)/f32(seeds))-axis*(0.88*size),axis,head_number(HEAD_WIDTH),size,
            colour*vary(0.42),5u,3u);
    }
}

// An ear with awns, the solid spike of millet, or the loose head of oats and rice.
fn ear(at:vec3f,dir:vec3f,f:u32) {
    let long=head_number(HEAD_LENGTH)*vary(0.308);
    let tip=shift(at,dir,long*head_number(HEAD_REACH),long*head_number(HEAD_RISE));
    let axis=stem(at,tip,head_number(HEAD_GIRTH),0.001,yield_colour,UP*head_number(HEAD_BEND),9u);
    let count=u32(head_number(HEAD_COUNT));
    for(var j=0u;j<count;j++) {
        let t=f32(j)/f32(count);
        let node=along(axis,t);
        let ahead=heading(axis,t,0.015);
        let c=yield_colour*vary(0.76);
        if head_number(HEAD_SEEDS)>0.0 {
            spray(node,ahead,j,t,c);
            continue;
        }

        let millet=f==MILLET;
        let side=around(ahead,select(f32(j)*(PI+0.134),golden(j),millet));
        let centre=node+side*(select(0.0047,0.009,millet)*(0.61+0.39*sin(PI*t)));
        bead(centre,unit(ahead+side*0.28),select(0.0057,0.006,millet),select(0.012,0.008,millet),c,6u,4u);
        if millet {continue;}
        let awn=head_number(HEAD_AWN)*vary(0.48);
        for(var s=-1.0;s<=1.0;s+=2.0) {
            tube(centre,centre+ahead*awn+side*(0.18*awn)+vec3f(0.087*awn*s,0.0,0.0),0.00084,0.00012,c,3u);
        }
    }
}

// A cob in its husks, with silk at the end.
fn cob(node:vec3f,phase:f32) {
    let axis=unit(UP+radial(phase+1.56)*0.42);
    let centre=node+axis*0.068;
    let husk=mix(green*1.75,ink(0xd9dc9cu),0.25);
    produce(centre,axis,0.026,0.078,husk,CUCUMBER);
    for(var j=0u;j<8u;j++) {
        let side=around(axis,f32(j)*TURN);
        let flag=f32(j%3u);
        blade(node+side*0.012,axis,side,0.012+0.012*flag,0.024,0.145+0.016*flag,0.0145,husk*(0.86+0.045*f32(j)),word(n::HUSK));
    }
    let silk=centre+axis*0.086;
    for(var j=0u;j<30u;j++) {
        let end=shift(silk+axis*0.014,radial(f32(j)*TURN),0.034*sqrt((f32(j)+6.0)/36.0),-0.04*vary(0.48));
        stem(silk,end,0.001,0.0005,select(ink(0xb4683au),ink(0xe0b86cu),j%3u==0u),UP*0.018,4u);
    }
}

fn grow_grains() {
    let count=begin_layout();
    let phase=TAU*rand();
    begin_crop();
    let f=count_at(n::FORM);
    let w=stand();
    let hanging=number(n::HANGING);
    let blades=count_at(n::BLADES);
    for(var i=0u;i<count;i++) {
        let a=phase+f32(i)*TURN;
        let out=radial(a);
        let r=w*sqrt(f32(i)/f32(count));
        let foot=out*(0.33*r);
        let axis=radial(a+0.48*sin(f32(i)));
        var height=0.788;
        if i>0u {height=0.72*vary(0.28);}
        let top=shift(foot,out,r*(0.19+0.08*hanging),height+0.076*hanging);
        begin_stem(i,foot,top);

        // The stem, which turns yellow from the top down, and its leaves.
        let straw=mix(green,yield_colour,select(number(n::STRAW),0.0,buds()));
        let girth=number(n::GIRTH);
        let path=stem(foot,top,girth,0.63*girth,straw,out*(-0.052*w),12u);
        for(var j=0u;j<blades;j++) {
            let t=(f32(j)+0.48+(rand()-0.5)*0.56)/f32(blades);
            let node=along(path,0.042+0.84*t);
            let turn=select(a,phase+1.21,f==MAIZE)+PI*f32(j)+0.48*sin(3.0*f32(i)+1.45*f32(j));
            let side=radial(turn+rand()*0.79);
            let long=w*number(n::REACH)*vary(0.98)*(1.0-0.41*t*t);
            let width=number(n::BREADTH)*(1.0-0.39*t)*vary(0.54);
            // Leaves that hang down stop just above the soil.
            let rise=max(0.006-node.y,number(n::SLOPE)*t-0.088+(rand()-0.5)*0.169);
            let arch=0.127*vary(0.78);
            let torsion=(rand()-0.5)*3.6;
            blade_twisted(node,UP,side,long,width,rise,arch,mix(green,straw,1.0-t)*vary(0.72),word(n::STRAP),torsion);
        }
        if buds() {continue;}
        if f==MAIZE {cob(along(path,0.475),phase);}
        switch f {
            case MAIZE:{tassel(top,axis,phase);}
            case SORGHUM:{panicle(top,axis);}
            default:{ear(top,axis,f);}
        }
    }
    end_layout();
}
