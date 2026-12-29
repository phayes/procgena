// Vetchling and trefoils, with small groups of pea flowers, and rattle, snapdragon and toadflax,
// with a spike of two-lipped ones. After ProcThreeTree 2.31.0, plants/countries/uk-legumes.js.
// See flora/LICENSE-TreeGen.
import package::flora_common::p;
import package::surface::{PI, UP, unit};
import package::flora_plan_data::{word, number, colour_at, rand, vary, around};
import package::flora_plan_values::legumes as n;
import package::flora_plan_brush::{on, count_at, buds, gone_over, fade, drift, leaf_colour, petal_colour, core_colour, radial, beside,
    power, CONE, PEAR, LEMON, tube, bead, bead_as, blade, blade_twisted, blade_tipped, blade_with, Whim, begin_layout,
    begin_stem, end_layout};
import package::flora_plants_plan::{TAU, TURN};

fn stem_colour() -> vec3f {return mix(leaf_colour(),colour_at(n::STEM),number(n::STEM_MIX));}

// A leaf of three leaflets, with two more at its foot. Vetchling has a tendril instead of the
// middle one.
fn compound(node:vec3f,a:f32,scale:f32,colour:vec3f) {
    let vetch=on(n::VETCH);
    let length=number(n::BLADE_LENGTH)*scale;
    let width=number(n::BLADE_WIDTH)*scale;
    let stem=stem_colour();
    let joint=beside(node,a,0.56*length,0.37*length);
    let stalk=0.024*length;
    let tip=1.18*colour;
    tube(node,joint,stalk,0.86*stalk,stem,4u);
    for(var side=-1.0;side<=1.0;side+=2.0) {
        blade_with(node,UP,radial(a+1.42*side),0.62*length,0.82*width,0.24*length,0.08*length,colour,word(n::STIPULE),
            Whim(0.0,0.5*side,true,tip));
        blade_with(joint,UP,radial(a+side*select(1.16,0.69,vetch)),0.93*length,width,length*(0.07+0.52*rand()),0.14*length,
            colour,word(n::LEAF),Whim(0.0,0.57*side,true,tip));
    }
    if vetch {
        var last=joint;
        for(var i=1.0;i<=16.0;i+=1.0) {
            let t=i/16.0;
            let end=beside(joint,a,length*(0.91*t+0.16*sin(9.0*t)),length*(0.48*t+0.19*(1.0-cos(9.0*t))))
                +radial(a+0.5*PI)*(0.22*length*t);
            tube(last,end,0.00084,0.00071,stem,3u);
            last=end;
        }
        return;
    }
    let foot=beside(joint,a,0.07*length,0.04*length);
    tube(joint,foot,0.83*stalk,0.68*stalk,stem,4u);
    blade_tipped(foot,UP,radial(a),length,width,0.34*length*vary(0.46),0.12*length,colour,word(n::LEAF),tip);
}

// A pea flower, its bud, or its pod with `seeded`. `age` is 1 for the oldest of a group.
fn pea(base:vec3f,a:f32,r:f32,closed:bool,seeded:bool,age:f32) {
    let vetch=on(n::VETCH);
    let greater=on(n::GREATER);
    let low=on(n::LOW);
    let stem=stem_colour();
    let tips=petal_colour();
    let core=core_colour();
    let dir=radial(a);
    let cup=beside(base,a,r*select(select(0.32,0.56,low),0.71,greater),r*select(0.28+0.39*(1.0-age),0.18,vetch));
    let axis=unit(cup-base);
    tube(base,cup,0.07*r,0.17*r,stem,5u);
    if seeded {
        let end=beside(cup,a,r*select(1.75,1.65,vetch),r*select(0.57+0.74*sin(3.0*a),-1.4,vetch));
        bead(mix(cup,end,0.48),unit(end-cup),r*select(0.081,0.16,vetch),0.51*distance(cup,end),colour_at(n::POD),7u,6u);
        return;
    }
    if greater || low {
        for(var i=0.0;i<5.0;i+=1.0) {
            blade(cup,axis,around(axis,0.2*TAU*i),r*select(0.17,0.33,greater),0.079*r,r*select(0.24,0.07,greater),0.095*r,
                leaf_colour(),word(n::TOOTH));
        }
    }
    let warm=select(tips,mix(tips,core,0.66*age),low);
    if closed {
        bead_as(cup+axis*(0.24*r),axis,0.21*r,0.39*r,select(mix(stem,tips,0.36),core,low),6u,4u,LEMON);
        return;
    }

    // The upright petal at the back, two folded ones at the sides, and the keel between them.
    blade_tipped(cup,dir,UP,0.91*r,0.48*r,-0.18*r,-0.14*r,mix(warm,core,0.42),word(n::STANDARD),tips);
    for(var side=-1.0;side<=1.0;side+=2.0) {
        blade_with(cup,UP,radial(a+0.24*side),0.78*r,0.23*r,0.11*r,0.08*r,warm,word(n::WING),Whim(0.0,1.36*side,true,tips));
    }
    bead(beside(cup,a,0.43*r,0.018*r),dir,0.163*r,0.465*r,mix(warm,core,0.43),7u,5u);
}

// A group of pea flowers at `top`, on a stalk from `node`.
fn cluster(node:vec3f,a:f32,top:vec3f,older:bool) {
    let vetch=on(n::VETCH);
    let low=on(n::LOW);
    let r=number(n::SIZE);
    let stem=stem_colour();
    let elbow=mix(node,top,0.49)+radial(a)*(0.027*vary(0.46));
    let width=0.59*number(n::GIRTH);
    tube(node,elbow,width,width,stem,5u);
    tube(elbow,top,width,0.91*width,stem,5u);
    let rise=r*select(0.16,3.24,vetch);
    tube(top,top+UP*rise,0.16*r,0.07*r,stem,5u);

    let total=count_at(n::COUNT)-u32(rand()*select(2.0,3.0,on(n::GREATER)));
    for(var i=0u;i<total;i++) {
        // Two loose ranks for vetchling, and a ring for the others.
        let t=f32(i)/f32(total);
        let offset=select(TAU*t,select(-0.89,0.89,i%2u==1u)+0.41*t,vetch);
        let angle=a+offset+0.18*rand();
        let seeded=gone_over() || (!buds() && older && fade()>0.0);
        pea(top+UP*(rise*t),angle,r*vary(0.46),buds() || (i+1u==total && !low),seeded,1.0-t);
    }
}

// A two-lipped flower at `t` of the way up the spike.
fn lip(node:vec3f,a:f32,t:f32) {
    let rattle=on(n::RATTLE);
    let flax=on(n::FLAX);
    let snap=on(n::SNAP);
    let leaf=leaf_colour();
    let tips=petal_colour();
    let core=core_colour();
    let stem=stem_colour();
    let r=number(n::SIZE)*(1.0-0.35*power(t,4.0))*vary(0.28);
    let dir=radial(a);
    let closed=buds() || t>0.75;
    let seeded=gone_over() || (fade()>0.0 && t<0.53);
    let base=beside(node,a,r*select(0.29,0.51,flax),0.29*r);
    tube(node,base,0.075*r,0.105*r,stem,5u);

    // The calyx, which is inflated on rattle.
    let calyx=select(leaf,mix(leaf,colour_at(n::HUSK),select(0.3,0.68,seeded)),rattle);
    blade(node,UP,dir,r*select(0.51,0.86,rattle),r*select(0.13,0.41,rattle),r*select(0.36,0.9,rattle),-0.17*r,calyx,
        word(n::CALYX));
    bead_as(base,UP,r*select(0.17,0.32,rattle),r*select(0.21,0.45,rattle),calyx,10u,7u,CONE);
    if rattle {
        for(var i=0.0;i<4.0;i+=1.0) {
            blade_tipped(base,UP,radial(a+0.5*PI*i),0.21*r,0.15*r,0.63*r,-0.22*r,calyx,word(n::TOOTH),stem);
        }
    }
    let mouth=beside(base,a,r*select(0.57,0.35,rattle),r*select(0.35,0.69,rattle));
    if seeded || closed {
        let axis=unit(dir*0.47+UP);
        let colour=select(mix(leaf,tips,0.54*(1.0-t)),colour_at(n::SEED),seeded);
        bead_as(base+axis*(0.31*r),axis,0.218*r,0.36*r,colour,7u,5u,LEMON);
        return;
    }

    let colour=select(tips,mix(tips,colour_at(n::BLUSH),0.91-t),snap);
    let axis=unit(mouth-base);
    tube(base,mouth,0.14*r,0.24*r,colour,8u);
    if flax {
        let heel=beside(base,a,-0.08*r,-0.68*r);
        tube(base,heel,0.139*r,0.071*r,colour,6u);
        tube(heel,beside(heel,a,-0.18*r,-0.57*r),0.071*r,0.014*r,colour,6u);
    }
    if rattle {
        // A hood with two dark teeth.
        blade(mouth,UP,dir,0.54*r,0.21*r,0.07*r,0.24*r,colour,word(n::STANDARD));
        for(var side=-1.0;side<=1.0;side+=2.0) {
            bead(beside(mouth,a+0.21*side,0.47*r,0.128*r),UP,0.047*r,0.068*r,core,5u,3u);
        }
    } else {
        bead_as(mix(mouth,base,0.32),axis,0.305*r,0.414*r,colour,12u,8u,PEAR);
        for(var side=-1.0;side<=1.0;side+=2.0) {
            blade_with(mouth,UP,radial(a+0.48*side),0.48*r,0.28*r,0.49*r,0.185*r,colour,word(n::STANDARD),
                Whim(0.0,0.63*side,true,1.14*colour));
            // One of the two ridges that close the throat.
            bead(beside(mouth,a+0.42*side,0.23*r,-0.019*r),dir,0.132*r,0.2*r,select(core,mix(colour,core,0.5),snap),9u,6u);
        }
    }
    for(var side=-1.0;side<=1.0;side+=1.0) {
        blade_with(mouth,UP,radial(a+0.66*side),r*select(0.56,0.39,rattle),r*select(0.22,0.18,rattle),
            r*select(-0.14,-0.33,side==0.0),-0.038*r,colour,word(n::WING),Whim(0.0,0.61*side,true,1.16*colour));
    }
}

struct Stalk {angle:f32, spread:f32, height:f32, bend:f32, extension:f32}
fn along(s:Stalk,t:f32) -> vec3f {
    let low=on(n::LOW);
    var reach=0.23+0.32*t;
    if low {reach=0.04+0.53*s.extension*sin(1.86*t)+0.05*sin(8.0*t+s.angle);}
    var at=radial(s.angle)*(s.spread*reach)+radial(s.angle+0.5*PI)*(s.bend*sin(PI*t*select(1.0,3.0,on(n::VETCH))));
    at.y=s.height*t;
    if low {at.y=s.height*(0.17*t+0.83*power(t,1.3+0.84*s.extension));}
    at.x+=p.lean*at.y+drift()*t*t;
    return at;
}

// The leaves at a node, and at some a stalk with flowers.
fn grow_node(node:vec3f,j:u32,angle:f32,scale:f32,colour:vec3f) {
    compound(node,angle,scale,colour);
    let lateral=j!=count_at(n::NODES);
    if lateral && j!=7u && j!=4u {return;}
    var fork=node;
    if lateral {
        let reach=0.16*p.spread*vary(0.46);
        fork=beside(node,angle,reach,0.12*vary(0.46));
        let girth=number(n::GIRTH);
        tube(node,fork,girth,0.71*girth,stem_colour(),5u);
        compound(fork,angle+1.14,0.82*scale,colour);
    }
    var rise=1.0-number(n::STATURE)-number(n::SIZE)*select(1.12,4.1,on(n::VETCH));
    let reach=0.121*p.spread*vary(0.46);
    if lateral {rise*=vary(0.46);}
    cluster(fork,angle,beside(fork,angle,reach,rise),j==4u);
}

fn grow_legumes() {
    let count=begin_layout();
    if count==0u {return;}
    let vetch=on(n::VETCH);
    let rattle=on(n::RATTLE);
    let stem=stem_colour();
    let girth=number(n::GIRTH);
    let nodes=count_at(n::NODES);
    let crown=number(n::CROWN);
    let phase=TAU*rand();
    for(var i=0u;i<count;i++) {
        let a=phase+TURN*f32(i)+0.34*rand();
        let spread=p.spread*sqrt((f32(i)+0.08)/f32(count))*select(1.0,0.8,drift()>0.0);
        var height=number(n::STATURE);
        if i>0u {height*=0.61+0.37*rand();}
        let bend=p.spread*(rand()-0.5)*select(0.24,0.39,vetch);
        let s=Stalk(a,spread,height,bend,vary(0.61));
        begin_stem(i,along(s,0.0),along(s,1.0));
        var last=along(s,0.0);
        for(var j=1u;j<=nodes;j++) {
            let t=f32(j)/f32(nodes);
            let node=along(s,t*crown);
            let paired=rattle || (on(n::SNAP) && t<0.54);
            let angle=a+f32(j)*select(TURN,0.5*PI,paired)+0.32*rand();
            let scale=(1.07-0.38*t*t)*vary(0.46);
            let colour=leaf_colour()*vary(0.75);
            tube(last,node,girth,girth,stem,select(6u,4u,rattle));
            last=node;
            if on(n::PEA) {
                grow_node(node,j,angle,scale,colour);
                continue;
            }
            let length=number(n::BLADE_LENGTH)*scale;
            for(var k=0u;k<select(1u,2u,paired);k++) {
                let rise=length*(0.04+0.73*t+0.25*(rand()-0.5));
                blade_twisted(node,UP,radial(angle+PI*f32(k)),length*(1.0-0.36*t),number(n::BLADE_WIDTH)*scale,rise,
                    0.14*length,colour,word(n::LEAF),rand()-0.5);
            }
        }
        if on(n::PEA) {continue;}

        let flowers=number(n::COUNT);
        for(var j=0.0;j<flowers;j+=1.0) {
            let t=j/(flowers-1.0);
            let node=along(s,crown+t*(1.0-crown));
            if j>0.0 {tube(last,node,girth*(1.0-0.55*t),girth*(1.0-0.55*t),stem,5u);}
            last=node;
            let angle=a+j*select(TURN,0.21,rattle)+0.26*rand();
            lip(node,angle,t);
            if rattle {lip(node,angle+PI,t);}
        }
    }
    end_layout();
}
