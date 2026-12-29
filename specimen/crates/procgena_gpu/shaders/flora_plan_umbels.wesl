// Tall herbs whose stem ends in three flower heads: umbels, or the spikes of marjoram and
// cress. The leaves may be divided once or twice. After ProcThreeTree 2.31.0,
// plants/countries/uk-umbels.js. See flora/LICENSE-TreeGen.
import package::flora_common::p;
import package::surface::{PI, UP, unit};
import package::flora_plan_data::{word, number, colour_at, rand, vary};
import package::flora_plan_values::umbels as n;
import package::flora_plan_brush::{on, count_at, buds, ripe, dry, drift, leaf_colour, petal_colour, core_colour, radial,
    beside, turned, flattened, CONE, tube, bead, bead_as, blade, blade_tipped, blade_twisted, begin_layout, begin_stem,
    end_layout};
import package::flora_plants_plan::{js_round, TAU, TURN};

fn stalk_colour() -> vec3f {return mix(leaf_colour(),colour_at(n::STALK),number(n::STALK_MIX));}

// One undivided leaf or leaflet.
fn leaflet(base:vec3f,angle:f32,length:f32,rise:f32) {
    let divided=on(n::RANK);
    var width=number(n::BLADE_WIDTH);
    if !on(n::FENNEL) {width*=min(1.0,length/select(0.81*number(n::BLADE_LENGTH),0.052,divided));}
    let colour=leaf_colour()*vary(0.57);
    let shape=select(n::CLASPING,n::LEAF,base.y<0.18);
    blade_twisted(base,UP,radial(angle),length,width,rise,0.15*length,colour,word(shape),1.4*(rand()-0.5));
}

// The side branches of a divided leaf are pairs along its stalk, with one more at the tip.
struct Division {base:vec3f, end:vec3f, angle:f32, length:f32, pairs:u32}
fn divide(base:vec3f,angle:f32,length:f32,rise:f32,divisions:u32) -> Division {
    let end=beside(base,angle,0.76*length,rise);
    let whole=divisions==count_at(n::RANK);
    tube(base,end,select(0.0013,0.0026,whole),0.0006,stalk_colour(),4u);
    return Division(base,end,angle,length,select(3u,4u,on(n::FENNEL) || divisions==2u));
}
struct Part {base:vec3f, angle:f32, length:f32, rise:f32}
// The part `k` of a division: first the one at the tip, then the pairs downwards.
fn part_of(d:Division,k:u32) -> Part {
    let j=(k+1u)/2u;
    let side=select(select(1.0,-1.0,k%2u==1u),0.0,k==0u);
    let t=1.0-0.76*f32(j)/f32(d.pairs);
    let length=d.length*(0.27+select(0.16,0.34,count_at(n::RANK)==2u)*(1.0-t));
    let angle=d.angle+side*(1.4-0.62*t)*vary(0.57);
    let rise=length*(select(0.36,0.9,on(n::FENNEL))+rand()-0.5);
    return Part(mix(d.base,d.end,t),angle,length,rise);
}
fn foliage(base:vec3f,angle:f32,length:f32,rise:f32,divisions:u32) {
    if divisions==0u {
        leaflet(base,angle,length,rise);
        return;
    }
    let d=divide(base,angle,length,rise,divisions);
    for(var k=0u;k<=2u*d.pairs;k++) {
        let q=part_of(d,k);
        if divisions==1u {
            leaflet(q.base,q.angle,q.length,q.rise);
            continue;
        }
        let inner=divide(q.base,q.angle,q.length,q.rise,1u);
        for(var m=0u;m<=2u*inner.pairs;m++) {
            let r=part_of(inner,m);
            leaflet(r.base,r.angle,r.length,r.rise);
        }
    }
}

// An open flower, whose lower lip faces away from the stalk.
fn floret(point:vec3f,angle:f32,r:f32,tilt:f32) {
    let axis=unit(radial(angle)*tilt+UP);
    let outward=flattened(radial(angle),axis);
    let marjoram=on(n::MARJORAM);
    let tips=petal_colour();
    bead(point,axis,0.25*r,0.27*r,core_colour(),5u,select(3u,2u,on(n::RANK)));
    let petals=select(5u,4u,on(n::CRESS));
    for(var j=0u;j<petals;j++) {
        let dir=turned(outward,axis,TAU*f32(j)/f32(petals));
        let upper=marjoram && (j==2u || j==3u);
        let rise=select(select(0.2,0.54,on(n::FENNEL)),0.95,upper);
        blade(point,axis,dir,select(r,0.54*r,upper),r*select(0.35,0.45,marjoram),r*rise,-0.08*r,tips,word(n::PETAL));
        if upper {
            let anther=point+dir*(0.42*r)+axis*(1.46*r);
            tube(point,anther,0.00046,0.00029,tips,3u);
            bead(anther,UP,0.00094,0.00063,tips,5u,3u);
        }
    }
}

fn spike(base:vec3f,angle:f32,r:f32) {
    let core=core_colour();
    let tip=mix(petal_colour(),core,select(0.79,1.0,dry()));
    bead_as(base,UP,0.52*r,0.68*r,core,9u,5u,CONE);
    for(var j=0u;j<4u;j++) {
        let bud=beside(base,angle+TURN*f32(j),0.21*r,r*(0.62+0.06*f32(j)));
        bead(bud,UP,0.19*r,0.33*r,tip,6u,4u);
    }
    let count=number(n::COUNT);
    for(var j=0.0;j<count;j+=1.0) {
        let a=angle+TURN*j;
        let bract=beside(base,a,0.42*r,r*(j/count-0.52));
        bead(bract,UP,0.29*r,0.39*r,core,6u,3u);
        blade_tipped(beside(bract,a,-0.15*r,-0.32*r),UP,radial(a),0.54*r,0.37*r,0.77*r,-0.14*r,core,word(n::BRACT),tip);
        let lip=beside(bract,a,0.34*r,0.65*r*vary(0.57));
        if buds() || dry() {continue;}
        tube(bract,lip,0.15*r,0.19*r,petal_colour(),6u);
        floret(lip,a,0.39*r,0.82-0.59*j/count);
    }
}

fn raceme(base:vec3f,angle:f32,r:f32) {
    let stalk=stalk_colour();
    tube(base,base+UP*(8.0*r),0.0021,0.0007,stalk,4u);
    for(var k=0u;k<count_at(n::COUNT);k++) {
        let j=f32(k);
        let a=angle+TURN*j;
        let pod=dry() || (!buds() && k<3u);
        let joint=base+UP*(0.8*r*j);
        let end=beside(joint,a,r*(3.0-0.22*j),select(r*(2.0+0.53*(9.0-j)),-0.45*r,pod));
        tube(joint,end,0.0011,0.0007,stalk,3u);
        if pod {bead(end,radial(a),0.87*r,0.16*r,stalk,9u,3u);}
        else if buds() || k>7u {bead(end,UP,0.41*r,0.55*r,stalk,5u,3u);}
        else {floret(end,a,r,1.13-0.1*j);}
    }
}

fn umbel(base:vec3f,angle:f32,r:f32) {
    let rays=js_round(number(n::COUNT)*r/number(n::SIZE));
    let stalk=stalk_colour();
    var centre=petal_colour();
    if ripe() {centre=colour_at(n::SEED);} else if dry() {centre=core_colour();} else if buds() {centre=stalk;}
    let fruit=r*select(0.08,0.18,dry() && on(n::CICELY));
    for(var j=0.0;j<rays;j+=1.0) {
        let a=angle+TURN*j;
        let t=sqrt((j+0.5)/rays);
        let ray=beside(base,a,r*t*select(1.0,0.45,buds()),r*(1.0-0.34*t*t)*vary(0.57));
        tube(base,ray,0.0011,0.0007,stalk,3u);
        if count_at(n::RANK)==1u {blade(base,UP,radial(a),0.32*r,0.0015,-0.004,0.002,leaf_colour(),word(n::RAY));}
        for(var k=0u;k<7u;k++) {
            let b=a+TURN*f32(k);
            let end=beside(ray,b,0.08*r*sqrt(f32(k)),r*(0.24-0.018*f32(k)));
            tube(ray,end,0.00055,0.00035,stalk,3u);
            if ripe() || dry() || buds() || k<2u {bead(end,UP,0.056*r,fruit,centre,5u,3u);}
            else {floret(end,b,r*select(0.105,0.082,on(n::FENNEL)),0.1*f32(k));}
        }
    }
}

fn head(base:vec3f,angle:f32,r:f32) {
    if on(n::MARJORAM) {spike(base,angle,r);}
    else if on(n::CRESS) {raceme(base,angle,r);}
    else {umbel(base,angle,r);}
}

struct Stalk {angle:f32, spread:f32, height:f32, bend:f32}
fn along(s:Stalk,t:f32) -> vec3f {
    let bow=sin(PI*t);
    var at=radial(s.angle)*(s.spread*(0.12+0.43*t+0.09*bow))+radial(s.angle+0.5*PI)*(s.bend*bow);
    at.y=s.height*t;
    at.x+=p.lean*s.height*t+drift()*t*t;
    return at;
}

fn grow_umbels() {
    let count=begin_layout();
    if count==0u {return;}
    let marjoram=on(n::MARJORAM);
    let long=number(n::BLADE_LENGTH);
    let rank=count_at(n::RANK);
    let nodes=count_at(n::NODES);
    let stalk=stalk_colour();
    let phase=TAU*rand();
    for(var i=0u;i<count;i++) {
        let a=phase+TURN*f32(i)+0.34*rand();
        let spread=p.spread*sqrt((f32(i)+0.1)/f32(count))*vary(0.28);
        var height=number(n::STATURE);
        if i>0u {height*=0.67+0.31*rand();}
        let s=Stalk(a,spread,height,0.085*(rand()-0.5));
        begin_stem(i,along(s,0.0),along(s,1.0));
        for(var j=0u;j<nodes;j++) {
            let t=f32(j)/f32(nodes);
            let next=f32(j+1u)/f32(nodes);
            tube(along(s,t),along(s,next),0.0055-0.003*t,0.0055-0.003*next,stalk,select(6u,4u,marjoram));
            if j+2u>=nodes {continue;}
            let length=long*(1.0-select(0.87,0.53,marjoram)*t)*vary(0.22);
            let angle=a+f32(j)*select(TURN,0.5*PI,marjoram);
            let node=along(s,0.036+t);
            let rise=length*(0.04+0.44*t+0.42*rand());
            foliage(node,angle,length,rise,select(rank,min(rank,1u),j>4u));
            if marjoram {foliage(node,angle+PI,length,rise,rank);}
        }

        let top=along(s,1.0);
        head(top,a,number(n::SIZE));
        for(var side=-1.0;side<=1.0;side+=2.0) {
            let joint=along(s,select(0.6+0.09*side,0.7,marjoram));
            let direction=a+side*1.36*vary(0.57);
            let reach=0.27*p.spread*vary(0.32);
            let branch=beside(joint,direction,reach,(top.y-joint.y)*(0.64+0.3*rand()));
            let elbow=mix(joint,branch,0.64)+radial(direction)*0.026;
            tube(joint,elbow,0.003,0.0024,stalk,5u);
            tube(elbow,branch,0.0024,0.0017,stalk,5u);
            foliage(elbow,direction,0.36*long,0.037,min(1u,rank));
            if marjoram {foliage(elbow,direction+PI,0.034,0.026,rank);}
            head(branch,a+side,0.79*number(n::SIZE));
        }
    }
    end_layout();
}
