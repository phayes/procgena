// Crocuses, fritillaries, harebells, comfrey and forget-me-nots: thin stems with nodding
// bells, a single goblet or two curling sprays. After ProcThreeTree 2.31.0,
// plants/countries/uk-bells.js. See flora/LICENSE-TreeGen.
import package::flora_common::p;
import package::surface::{PI, UP, unit};
import package::flora_plan_data::{word, number, colour_at, rand, ray, around};
import package::flora_plan_values::bells as n;
import package::flora_plan_brush::{on, count_at, buds, dry, drift, leaf_colour, petal_colour, core_colour, shift, power,
    BALL, RIBBED, tube, bead, bead_as, seed_ring, blade, blade_tipped, blade_with, Whim, begin_layout, begin_stem, end_layout};
import package::flora_plants_plan::{TAU, TURN};

fn girth(j:u32) -> f32 {return number(n::GIRTH)*(1.0-f32(j)/15.0);}
fn petal_way(axis:vec3f,j:u32) -> vec3f {return around(axis,f32(j)*TAU/number(n::COUNT));}

// The narrow sepals below a flower, which grow along `axis`.
fn calyx(base:vec3f,axis:vec3f,r:f32) {
    let leaf=leaf_colour();
    bead(base,axis,0.15*r,0.132*r,leaf,6u,3u);
    let harebell=on(n::HAREBELL);
    for(var j=0u;j<count_at(n::COUNT);j++) {
        blade(base,petal_way(axis,j),axis,select(0.43,0.24,harebell)*r,select(0.13,0.046,harebell)*r,
            select(0.21,0.44,harebell)*r,0.079*r,leaf,word(n::SEPAL));
    }
}

fn bell(base:vec3f,axis:vec3f,r:f32,colour:vec3f) {
    let comfrey=on(n::COMFREY);
    let radius=select(0.476,0.26,comfrey);
    let shoulder=base+axis*(0.26*r);
    let end=base+axis*(0.74*r);
    tube(base,shoulder,0.128*r,0.75*radius*r,colour,15u);
    tube(shoulder,end,0.75*radius*r,radius*r,colour,15u);
    if on(n::HAREBELL) {tube(base,base+axis*(0.94*r),0.036*r,0.024*r,core_colour(),6u);}
    for(var j=0u;j<count_at(n::COUNT);j++) {
        let side=petal_way(axis,j);
        let rim=end-axis*(0.145*r)+side*(radius*r*0.86);
        blade_with(rim,side,axis,r*select(0.425,0.29,comfrey),radius*r*0.76,select(0.269,0.074,comfrey)*r,-0.018*r,
            colour,word(n::PETAL),Whim(0.0,0.0,comfrey,core_colour()));
    }
}

// Half the width of a fritillary's petal.
fn tepal_half(t:f32) -> f32 {return 0.263*(0.022+power(sin(PI*t),0.43));}
// The point `u` along such a petal and `x` across it.
fn on_tepal(base:vec3f,axis:vec3f,side:vec3f,r:f32,u:f32,x:f32) -> vec3f {
    let half=tepal_half(u);
    return base+axis*(r*u)+cross(axis,side)*(x*half*r)
        +side*(r*(0.367*u+0.588*u*(1.0-u)-0.31*half*x*x+0.003));
}
// A petal of a fritillary, with staggered pale checks on it.
fn tepal(base:vec3f,axis:vec3f,side:vec3f,r:f32,colour:vec3f) {
    blade_tipped(base,side,axis,r,0.263*r,0.367*r,0.147*r,colour,word(n::PETAL),1.6*colour);
    let across=cross(axis,side);
    let pink=mix(colour,colour_at(n::CHECK),0.44);
    for(var j=1;j<15;j++) {
        let t=f32(j)/16.0;
        for(var i=-3+j%2;i<=3;i+=2) {
            let x=0.26*f32(i);
            let start=on_tepal(base,axis,side,r,t,x);
            let forward=on_tepal(base,axis,side,r,t+1.0/16.0,x)-start;
            let normal=unit(side+across*(0.62*x));
            let tint=pink*(0.73+0.37*t+0.21*cos(3.0*f32(i)+f32(j)));
            blade(start,normal,forward,1.0,0.136*tepal_half(t)*r,0.0,0.0,tint,word(n::CHECK_BLADE));
        }
    }
}

// What is left when a flower has fallen: a capsule, or four nutlets.
fn fruit(base:vec3f,axis:vec3f,r:f32) {
    let leaf=leaf_colour();
    let centre=base+axis*(0.18*r);
    if on(n::CROCUS) || on(n::FRITILLARY) {
        bead_as(base+axis*(0.28*r),axis,0.158*r,0.3*r,leaf,12u,6u,RIBBED);
    } else if on(n::HAREBELL) {
        bead(centre,axis,0.078*r,0.126*r,leaf,7u,4u);
    } else if on(n::FORGET) {
        seed_ring(centre,axis,4u,0.096*r,0.072*r,0.134*r,colour_at(n::NUTLET),BALL);
    }
}

// A flower with its foot at `base`, which opens along `axis`.
fn flower(base:vec3f,axis:vec3f,r:f32,closed:bool) {
    var colour=petal_colour()*(1.0+(rand()-0.5)*p.variation);
    let crocus=on(n::CROCUS);
    let forget=on(n::FORGET);
    let comfrey=on(n::COMFREY);
    let harebell=on(n::HAREBELL);
    var opening=0.0;
    if crocus {opening=0.66+0.46*rand();}
    let centre=base+axis*(0.47*r);
    let core=core_colour();
    let petals=count_at(n::COUNT);
    if comfrey || harebell || (forget && (buds() || closed || dry())) {calyx(base,axis,r);}
    if dry() {
        fruit(base,axis,r);
        return;
    }

    if buds() || closed {
        if forget || closed {colour=mix(colour,colour_at(n::BLUSH),0.71);}
        if forget || comfrey {
            let length=select(0.207,0.33,comfrey);
            bead(base+axis*(length*r),axis,0.185*r,length*r,colour,8u,5u);
            return;
        }
        let width=select(0.197,0.113,crocus);
        for(var j=0u;j<petals;j++) {
            blade_tipped(base,petal_way(axis,j),axis,r*(0.87+0.039*f32(j%2u)),r*width,0.018*r,r*width,
                mix(leaf_colour(),colour,0.37),word(n::BUD),colour);
        }
        return;
    }
    if comfrey || harebell {
        bell(base,axis,r,colour);
        return;
    }
    for(var j=0u;j<petals;j++) {
        let side=petal_way(axis,j);
        let odd=j%2u==1u;
        if crocus {
            blade_tipped(base,axis,side,opening*r,0.367*r,select(0.86,1.02,odd)*r,-0.16*r,colour_at(n::FOOT),
                word(n::PETAL),colour);
            if odd {
                let tip=centre+side*(0.19*r);
                tube(base,tip,0.026*r,0.022*r,core,6u);
                bead(tip,axis,0.047*r,0.22*r,colour_at(n::POLLEN),7u,4u);
                tube(centre,centre+axis*(0.49*r)+side*(0.081*r),0.018*r,0.044*r,core,6u);
            }
        } else if forget {
            blade(base,axis,side,r,0.393*r,0.15*r,0.044*r,colour,word(n::PETAL));
            blade(base,axis,side,0.422*r,0.095*r,0.16*r,0.053*r,colour_at(n::EYE_COLOUR),word(n::EYE));
        } else {
            tepal(base,axis,side,r*select(0.95,1.0,odd),colour);
            let tip=centre+side*(0.14*r);
            tube(base,tip,0.012*r,0.009*r,core,4u);
            bead(tip,axis,0.033*r,0.14*r,core,7u,4u);
        }
    }
    if crocus {tube(base,centre,0.035*r,0.033*r,core,6u);}
    if forget {
        bead(base+axis*(0.12*r),axis,0.28*r,0.098*r,core,7u,4u);
        bead(base+axis*(0.19*r),axis,0.093*r,0.054*r,colour_at(n::EYELET),7u,4u);
    }
}

// A stem. `slant` is how far that of a crocus leans out, as a fraction of a living one.
struct Stalk {angle:f32, spread:f32, height:f32, slant:f32}
fn along(s:Stalk,t:f32) -> vec3f {
    var reach=0.15+0.41*t;
    if on(n::CROCUS) {reach=0.31+0.25*(t*s.slant);}
    var at=ray(s.angle)*(s.spread*reach)+ray(s.angle+0.5*PI)*(0.12*p.variation*s.spread*sin(PI*t));
    if drift()>0.0 {at.x=at.x*(1.0-0.27*t)+drift()*t*t;}
    at.y=s.height*t;
    at.x+=p.lean*at.y;
    return at;
}

fn grow_leaves(s:Stalk,i:u32) {
    let crocus=on(n::CROCUS);
    let comfrey=on(n::COMFREY);
    let long=number(n::BLADE_LENGTH);
    let wide=number(n::BLADE_WIDTH);
    for(var k=0u;k<count_at(n::LEAVES);k++) {
        let j=f32(k);
        if on(n::FORGET) {
            let a=TURN*f32(i)+TURN*j;
            let length=long*(0.84+0.3*rand())*(1.0-0.045*j);
            let tint=leaf_colour()*(0.72+0.51*rand());
            blade_with(along(s,0.06+0.109*j),UP,ray(a),length,wide,0.31*length,0.23*length,tint,word(n::LEAF),
                Whim(a,0.0,false,vec3f(0.0)));
            continue;
        }
        let side=ray(s.angle+TURN*j);
        var t=0.08+0.14*j;
        if crocus {t=0.018;}
        if comfrey {t=max(0.02,0.13*(j-2.0));}
        let length=long*(0.76+0.24*rand())*(1.0-0.58*t);
        let tint=leaf_colour()*(0.79+0.47*rand());
        let foot=along(s,t);
        if crocus {
            let reach=length*(0.18+0.49*rand());
            blade(foot,UP,side,reach,wide,length,0.07,tint,word(n::LEAF));
            blade(foot,UP,side,reach,0.0022,length,0.071,colour_at(select(n::STRIPE_COLOUR,n::DRY_STRIPE,dry())),word(n::STRIPE));
            continue;
        }
        if on(n::HAREBELL) && k<2u {
            blade(along(s,0.016),UP,side,0.086,0.035,0.023,0.018,tint,word(n::BASAL));
        }
        blade_with(foot,UP,side,length,wide*(1.0-0.67*t),length*select(0.71,0.17,comfrey),0.27*length,tint,
            word(n::LEAF),Whim(s.angle+j,0.0,false,vec3f(0.0)));
    }
}

// Flowers that nod on curved stalks near the tip.
fn grow_nodding(s:Stalk,i:u32) {
    let harebell=on(n::HAREBELL);
    let flowers=select(1u,2u+i%2u,harebell);
    for(var k=0u;k<flowers;k++) {
        let root=along(s,1.0-0.134*f32(k));
        let side=ray(s.angle+TURN*f32(k));
        var last=root;
        for(var j=1u;j<=7u;j++) {
            let t=f32(j)/7.0;
            let next=shift(root,side,0.095*t,0.21*t*(1.0-t)+select(0.0,0.083*t,k>0u));
            tube(last,next,girth(7u),girth(7u),leaf_colour(),5u);
            last=next;
        }
        var hang=-5.0;
        if harebell {hang=-0.84-rand();}
        let axis=unit(side+UP*hang);
        flower(last,axis,number(n::SIZE)*(0.89+0.11*rand()),false);
    }
}

// Two sprays that uncurl as their flowers open one after the other.
fn grow_sprays(s:Stalk) {
    let comfrey=on(n::COMFREY);
    let size=number(n::SIZE);
    let leaf=leaf_colour();
    for(var k=0u;k<2u;k++) {
        let root=along(s,1.0-0.126*f32(k));
        let side=ray(s.angle+TURN*f32(k));
        var last=root;
        if comfrey {blade(root,UP,side,0.085,0.019,0.028,0.034,leaf,word(n::BRACT));}
        let flowers=select(8u,9u,comfrey);
        for(var j=0u;j<flowers;j++) {
            let t=f32(j+1u)/f32(flowers);
            let reach=select(0.11,0.082,comfrey)*sin(1.91*t);
            let joint=shift(root,side,reach,0.33*t-0.24*t*t);
            tube(last,joint,girth(7u),girth(7u),leaf,5u);
            last=joint;
            var axis:vec3f;
            if comfrey {axis=unit(cross(side,UP)*select(-1.0,1.0,j%2u==1u)-1.79*UP);}
            else {axis=unit(ray(s.angle+TURN*f32(j))+UP*(0.59+rand()));}
            let base=joint+axis*(size*select(select(1.12,1.65,dry()),0.7,comfrey));
            tube(joint,base,0.0019,0.0014,leaf,4u);
            flower(base,axis,size*(1.0-0.24*t),j+2u>=flowers);
        }
        bead(last,UP,girth(7u),girth(7u),leaf,5u,3u);
    }
}

fn grow_bells() {
    let count=begin_layout();
    if count==0u {return;}
    let crocus=on(n::CROCUS);
    var stalk=leaf_colour();
    if crocus && !dry() {stalk=mix(stalk,colour_at(n::STALK),0.75);}
    let phase=TAU*rand();
    for(var i=0u;i<count;i++) {
        let angle=phase+TURN*f32(i)+0.24*rand();
        let spread=p.spread*sqrt((f32(i)+0.24)/f32(count));
        var stature=number(n::STATURE);
        if dry() {stature=number(n::DRY_STATURE);}
        let height=stature*(0.78+0.22*rand())*select(1.0,0.81,buds());
        let s=Stalk(angle,spread,height,select(1.0,0.16,dry()));
        begin_stem(i,along(s,0.0),along(s,1.0));
        for(var j=0u;j<7u;j++) {
            tube(along(s,f32(j)/7.0),along(s,f32(j+1u)/7.0),girth(j),girth(j+1u),stalk,6u);
        }
        grow_leaves(s,i);

        if crocus {flower(along(s,1.0),unit(UP+ray(angle)*(0.31*rand())),number(n::SIZE),false);}
        // A fritillary holds its capsule upright.
        else if on(n::FRITILLARY) && dry() {flower(along(s,1.0),UP,number(n::SIZE)*(0.89+0.11*rand()),false);}
        else if on(n::FRITILLARY) || on(n::HAREBELL) {grow_nodding(s,i);}
        else {grow_sprays(s);}
    }
    end_layout();
}
