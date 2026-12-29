// The carrot family: umbels of smaller umbels on a branching stem, above leaves that are
// divided once or twice, lobed like a hand, or round. After ProcThreeTree 2.31.0,
// plants/countries/uk-parsley.js. See flora/LICENSE-TreeGen.
import package::flora_common::p;
import package::surface::{PI, UP, unit};
import package::flora_plan_data::{word, number, colour_at, rand, vary, around};
import package::flora_plan_values::parsley as n;
import package::flora_plan_brush::{on, count_at, buds, gone_over, fade, drift, leaf_colour, petal_colour, core_colour, radial, beside,
    turned, flattened, RIBBED, tube, bead, bead_as, blade, blade_twisted, begin_layout, begin_stem, end_layout};
import package::flora_plants_plan::{js_round, TAU, TURN};

fn stalk_colour() -> vec3f {return mix(leaf_colour(),colour_at(n::STALK),0.29);}
fn purple_colour() -> vec3f {return mix(colour_at(n::PURPLE),stalk_colour(),fade());}

fn leaflet(base:vec3f,angle:f32,length:f32,rise:f32,width:f32,colour:vec3f) {
    blade_twisted(base,UP,radial(angle),length,width,rise,0.153*length,colour,word(n::LEAFLET),1.52*(rand()-0.5));
}

// A divided leaf has a leaflet at its tip and three pairs below it.
struct Division {base:vec3f, end:vec3f, angle:f32, length:f32, slope:f32}
fn divide(base:vec3f,angle:f32,length:f32,rise:f32) -> Division {
    let end=beside(base,angle,0.61*length,rise);
    tube(base,end,0.012*length,0.004*length,stalk_colour(),4u);
    return Division(base,end,angle,length,rise/length);
}
struct Part {base:vec3f, angle:f32, length:f32, rise:f32}
fn part_of(d:Division,k:u32) -> Part {
    let side=select(select(1.0,-1.0,k%2u==1u),0.0,k==0u);
    let t=f32((k+1u)/2u)/3.0;
    let angle=d.angle+side*(0.68+0.59*t)*vary(0.55);
    let length=d.length*(0.43+0.095*t);
    let rise=length*(0.64*rand()-0.53+0.28*d.slope);
    return Part(mix(d.end,d.base,0.56*t),angle,length,rise);
}
fn end_part(q:Part) {
    let width=min(number(n::BLADE_WIDTH),q.length*number(n::SLIM));
    leaflet(q.base,q.angle,q.length,q.rise,width,leaf_colour()*vary(0.55));
}
fn pinnate(base:vec3f,angle:f32,length:f32,rise:f32,twice:bool) {
    let d=divide(base,angle,length,rise);
    for(var k=0u;k<7u;k++) {
        let q=part_of(d,k);
        if !twice {
            end_part(q);
            continue;
        }
        let inner=divide(q.base,q.angle,q.length,q.rise);
        for(var m=0u;m<7u;m++) {end_part(part_of(inner,m));}
    }
}

// A leaf. Those that are `high` on the plant are simpler.
fn foliage(base:vec3f,angle:f32,length:f32,high:bool) {
    let rise=length*(0.35+0.43*rand()+select(0.0,0.18,high));
    let wide=number(n::BLADE_WIDTH);
    if on(n::WAX) {
        // One round leaf that the stem grows through.
        let start=beside(base,angle,-0.25*length,-0.185*rise+0.0525*length);
        let colour=leaf_colour()*vary(0.55);
        blade_twisted(start,UP,radial(angle),length,length*wide/number(n::BLADE_LENGTH),0.74*rise,-0.07*length,colour,
            word(n::ROUND),rand()-0.5);
        return;
    }
    if on(n::SANICLE) {
        let joint=beside(base,angle,0.51*length,rise);
        tube(base,joint,0.0025,0.0015,stalk_colour(),4u);
        let lobes=select(2,1,high);
        for(var i=-lobes;i<=lobes;i++) {
            let size=length*(0.52-0.065*f32(abs(i)));
            let lift=size*(0.36*rand()-0.57);
            leaflet(joint,angle+0.86*f32(i),size,lift,min(wide,0.61*size),leaf_colour()*vary(0.55));
        }
        return;
    }
    pinnate(base,angle,length,rise,!high);
}

// A flower that looks along `axis`.
fn floret(point:vec3f,axis:vec3f,outward:vec3f,r:f32,closed:bool) {
    if closed {
        bead_as(point,axis,r*number(n::BUD_WIDTH),0.83*r,stalk_colour(),7u,4u,RIBBED);
        return;
    }
    let core=core_colour();
    if gone_over() {
        // A ribbed fruit. That of sanicle is a burr.
        bead_as(point,axis,r*number(n::BUD_WIDTH),r*select(0.83,1.64,on(n::CHERVIL)),core,7u,4u,RIBBED);
        if !on(n::SANICLE) {return;}
        for(var j=0.0;j<8.0;j+=1.0) {
            tube(point,point+around(axis,TURN*j)*(1.13*r)+axis*(r*(0.2*j-0.52)),0.19*r,0.017*r,core,3u);
        }
        return;
    }
    bead(point,axis,0.34*r,0.32*r,core,5u,2u);
    for(var i=-2;i<=2;i++) {
        blade(point,axis,turned(outward,axis,0.2*TAU*f32(i)),r,0.432*r,0.23*r,-0.09*r,
            select(petal_colour(),core,on(n::WAX)),word(n::PETAL));
    }
}

// The green cup of bracts below a small umbel.
fn bracts(base:vec3f,axis:vec3f,r:f32,phase:f32) {
    for(var j=0.0;j<5.0;j+=1.0) {
        let size=r*(1.0+0.084*sin(TURN*j+phase));
        blade(base,axis,around(axis,phase+0.2*TAU*j),size*select(1.0,0.33,buds()),0.43*size,
            size*select(0.23+0.19*(j%2.0),0.83,buds()),-0.12*size,select(petal_colour(),stalk_colour(),buds()),word(n::BRACT));
    }
}

fn head(base:vec3f,angle:f32,r:f32) {
    let axis=unit(radial(angle)*(0.21*vary(0.55))+UP);
    let sanicle=on(n::SANICLE);
    let wax=on(n::WAX);
    let stalk=stalk_colour();
    let flowers=number(n::FLOWERS);
    let radius=r*number(n::UMBELLET);
    let rays=js_round(number(n::COUNT)*sqrt(r/number(n::SIZE)));
    let outer=ceil(0.64*rays);
    for(var j=0.0;j<rays;j+=1.0) {
        // An outer ring of rays, and a spiral of shorter ones inside it.
        let ring=j<outer;
        let a=angle+select(TURN*j,TAU*j/outer,ring);
        let out=around(axis,a);
        var t=1.0;
        if !ring {t=0.54*sqrt((j-outer+0.3)/(rays-outer));}
        let reach=r*t*select(select(0.82,0.67,wax),0.39,buds())*vary(0.31);
        let joint=base+out*reach+axis*(r*(0.81-0.27*t*t)*vary(0.28));
        tube(base,joint,0.021*r,0.011*r,stalk,4u);
        let normal=unit(axis+out*(0.27*t));
        if wax {bracts(joint,normal,0.46*r,a);}

        let outward=flattened(out,normal);
        for(var k=0.0;k<flowers;k+=1.0) {
            let f=sqrt((k+0.26)/flowers);
            let dir=turned(outward,normal,TURN*k+a);
            let point=joint+dir*(radius*f*select(1.0,0.55,buds()))
                +normal*(radius*(1.24-select(0.59,1.58,sanicle)*f*f));
            let size=radius*0.401*vary(0.55);
            tube(joint,point,0.17*size,0.11*size,stalk,3u);
            let tilt=unit(normal+dir*(f*select(0.53,2.0,sanicle)));
            floret(point,tilt,flattened(dir,tilt),size,buds() || (!gone_over() && k==0.0));
        }
    }
}

struct Stalk {angle:f32, reach:f32, height:f32, bow:f32}
fn along(s:Stalk,t:f32) -> vec3f {
    var at=beside(radial(s.angle+0.5*PI)*(s.bow*sin(PI*t)),s.angle,s.reach*(0.18+0.82*t),s.height*t);
    at.x+=p.lean*s.height*t+drift()*t*t;
    return at;
}
fn girth(t:f32) -> f32 {return number(n::GIRTH)*(1.0-0.67*t);}

fn grow_parsley() {
    let count=begin_layout();
    if count==0u {return;}
    let long=number(n::BLADE_LENGTH);
    let sanicle=on(n::SANICLE);
    let chervil=on(n::CHERVIL);
    let stalk=stalk_colour();
    let stem=mix(stalk,purple_colour(),select(0.0,0.41,chervil));
    let phase=TAU*rand();
    for(var i=0u;i<count;i++) {
        let a=phase+TURN*f32(i)+0.31*rand();
        var height=number(n::STATURE);
        if i>0u {height*=0.67+0.29*rand();}
        let reach=p.spread*sqrt((f32(i)+0.18)/f32(count))*0.52;
        let s=Stalk(a,reach,height,0.12*(rand()-0.5));
        begin_stem(i,along(s,0.0),along(s,1.0));
        let first=along(s,0.04);
        tube(along(s,0.0),first,girth(0.0),girth(0.04),stem,6u);
        if sanicle || chervil {foliage(first,a-TURN,0.86*long,false);}

        for(var j=0u;j<10u;j++) {
            let t=select(f32(j)/10.0,0.04,j==0u);
            let next=f32(j+1u)/10.0;
            let joint=along(s,t);
            let angle=a+TURN*f32(j);
            tube(joint,along(s,next),girth(t),girth(next),stem,5u);
            if chervil && j>0u {
                // Swollen joints, and purple specks below them.
                bead(joint,UP,1.48*girth(t),0.012,purple_colour(),6u,4u);
                for(var m=1.0;m<=5.0;m+=1.0) {
                    bead(beside(along(s,t-0.016*m),angle+TURN*m,girth(t),0.0),UP,0.0012,0.0026,purple_colour(),4u,2u);
                }
            }
            if j<8u && (!sanicle || j<2u || j==6u) {
                let length=long*(1.0-t*select(0.92,0.59,on(n::WAX)))*vary(0.35);
                foliage(joint,angle,length,j>=count_at(n::HIGH));
            }
            if j+count_at(n::BRANCHES)<8u || j>=8u {continue;}

            var tall=height*(1.0-t);
            if chervil {tall*=0.92+0.14*rand();} else {tall*=0.54+0.36*rand();}
            let elbow=beside(joint,angle,0.21*p.spread*vary(0.55),0.39*tall);
            var tip=beside(elbow,angle+0.17,0.104*p.spread*vary(0.55),0.61*tall);
            tip.x+=0.6*drift()*(1.0-t);
            tube(joint,elbow,0.88*girth(t),0.81*girth(0.8),stem,5u);
            tube(elbow,tip,0.81*girth(0.8),0.74*girth(1.0),stalk,5u);
            if !sanicle {foliage(elbow,angle,0.38*long,true);}
            head(tip,angle,0.754*number(n::SIZE)*vary(0.29));
        }
        head(along(s,1.0),a,number(n::SIZE));
    }
    end_layout();
}
