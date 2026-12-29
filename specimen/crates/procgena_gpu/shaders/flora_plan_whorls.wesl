// Bedstraws, with rings of undivided leaves, and valerians, with pairs of divided ones. All have
// loose clusters of tiny flowers. After ProcThreeTree 2.31.0, plants/countries/uk-whorls.js.
// See flora/LICENSE-TreeGen.
import package::flora_common::p;
import package::surface::{PI, UP, unit};
import package::flora_plan_data::{word, number, colour_at, rand, vary, around};
import package::flora_plan_values::whorls as n;
import package::flora_plan_brush::{on, count_at, buds, gone_over, fade, drift, leaf_colour, petal_colour, core_colour, radial, beside,
    tube, bead, blade, blade_with, Whim, begin_layout, begin_stem, end_layout};
import package::flora_plants_plan::{TAU, TURN};

fn stem_colour() -> vec3f {return mix(leaf_colour(),colour_at(n::STALK),0.37);}
fn bud_colour() -> vec3f {
    return mix(petal_colour(),select(stem_colour(),core_colour(),on(n::VALERIAN)),0.56);
}
fn stalk(a:vec3f,b:vec3f,r0:f32,r1:f32) {
    tube(a,b,r0,r1,stem_colour(),select(4u,6u,on(n::VALERIAN)));
}

// A leaflet. `shape` and `wide_shape` are for narrow and for wide ones.
fn leaflet(base:vec3f,a:f32,length:f32,width:f32,rise:f32,shape:u32,wide_shape:u32) {
    let colour=leaf_colour()*vary(0.84);
    let torsion=1.57*(rand()-0.5);
    blade_with(base,UP,radial(a),length,width,rise,0.14*length,colour,word(select(shape,wide_shape,width>0.008)),
        Whim(a,torsion,false,vec3f(0.0)));
}

// A ring of undivided leaves.
fn ring(base:vec3f,a:f32,scale:f32,lift:f32) {
    var leaves=number(n::RING);
    if on(n::WOODRUFF) && scale<0.94 {leaves=6.0;}
    for(var j=0.0;j<leaves;j+=1.0) {
        let length=number(n::BLADE_LENGTH)*scale*vary(0.55);
        let angle=a+(TAU*j+0.28*rand())/leaves;
        leaflet(base,angle,length,number(n::BLADE_WIDTH)*scale,length*(lift+0.5*rand()-0.3),n::RING_LEAF,n::RING_LEAF_WIDE);
    }
}

// A leaf with pairs of leaflets, and one at its tip.
fn pinnate(base:vec3f,a:f32,scale:f32,lift:f32) {
    let length=number(n::BLADE_LENGTH)*scale*vary(0.55);
    let width=number(n::BLADE_WIDTH)*scale;
    let tip=beside(base,a,0.68*length,length*lift);
    tube(base,tip,0.0019,0.0007,stem_colour(),4u);
    let pairs=number(n::PAIRS);
    for(var j=0.0;j<pairs;j+=1.0) {
        let t=0.24+0.66*j/pairs;
        let size=0.7+0.45*t;
        let joint=mix(base,tip,t);
        for(var side=-1.0;side<=1.0;side+=2.0) {
            let angle=a+side*(1.42-0.54*t)*vary(0.55);
            leaflet(joint,angle,0.31*length*size,width*size*select(1.0,0.4,on(n::DWARF)),length*size*(0.31*rand()-0.21),
                n::PAIR_LEAF,n::PAIR_LEAF_WIDE);
        }
    }
    leaflet(tip,a,0.35*length,width,length*(0.31*rand()-0.23),n::END_LEAF,n::END_LEAF_WIDE);
}

// The seed of a flower that is over.
fn seed(base:vec3f,axis:vec3f,r:f32) {
    let core=core_colour();
    if on(n::VALERIAN) {
        bead(base,axis,0.29*r,0.77*r,core,5u,3u);
        for(var j=0.0;j<5.0;j+=1.0) {
            blade(base+axis*(0.63*r),axis,around(axis,TURN*j),0.8*r,0.09*r,r,-0.21*r,petal_colour(),word(n::AWN));
        }
        return;
    }
    for(var side=1.0;side>=-1.0;side-=2.0) {
        bead(base+around(axis,0.0)*(0.28*r*side),axis,0.32*r,0.35*r,core,5u,3u);
    }
}

fn floret(base:vec3f,a:f32,tilt:f32,r:f32) {
    let axis=unit(radial(a)*tilt+UP);
    let closed=rand()<0.18;
    if gone_over() || (fade()>0.0 && closed) {
        seed(base,axis,r);
        return;
    }
    if buds() || closed {
        bead(base,axis,0.47*r,0.66*r,bud_colour(),6u,3u);
        return;
    }
    let valerian=on(n::VALERIAN);
    let woodruff=on(n::WOODRUFF);
    let tips=petal_colour();
    let core=core_colour();
    let face=base+axis*(r*select(select(0.09,0.65,woodruff),1.23,valerian));
    if valerian || woodruff {tube(base,face,0.17*r,0.32*r,select(tips,bud_colour(),valerian),5u);}
    bead(face,axis,0.26*r,0.24*r,core,5u,2u);
    let petals=number(n::COUNT);
    for(var j=0.0;j<petals;j+=1.0) {
        blade(face,axis,around(axis,a+TAU*j/petals),r,r*select(0.38,0.43,valerian),0.22*r,-0.09*r,tips,word(n::PETAL));
    }
    let stamens=number(n::STAMENS);
    for(var j=0.0;j<stamens;j+=1.0) {
        let rise=select(0.35,0.94+0.36*sin(a+TURN*j),valerian);
        let end=face+around(axis,a+(j+0.5)*TAU/stamens)*(0.44*r)+axis*(r*rise);
        tube(face,end,0.045*r,0.031*r,tips,3u);
        bead(end,axis,0.095*r,0.086*r,select(core,tips,valerian),3u,2u);
    }
}

// Forks with a few flowers each.
fn cluster(base:vec3f,a:f32,radius:f32,forks:f32,flowers:f32) {
    let spread=radius*select(1.0,0.66,buds());
    let reach=spread/sqrt(forks);
    let colour=stem_colour();
    for(var j=0.0;j<forks;j+=1.0) {
        let angle=a+TURN*j;
        let t=sqrt(j/forks);
        let fork=beside(base,angle,spread*t,spread*(0.84-0.44*t*t)*vary(0.68));
        tube(base,fork,0.0012,0.00062,colour,4u);
        for(var k=0.0;k<flowers;k+=1.0) {
            let b=angle+TURN*k;
            let d=sqrt(k/flowers);
            let point=beside(fork,b,reach*d,reach*(1.1-0.39*d*d)*vary(0.55));
            tube(fork,point,0.00071,0.0004,colour,3u);
            floret(point,b,0.13+0.95*d,number(n::SIZE)*vary(0.55));
        }
    }
}

struct Stalk {angle:f32, radius:f32, height:f32, bend:f32, sweep:f32}
fn along(s:Stalk,t:f32) -> vec3f {
    var reach=0.15+0.39*t;
    if on(n::WOODRUFF) {reach=0.56+0.08*t;}
    if on(n::DWARF) {reach=0.39+0.19*t;}
    var at=beside(radial(s.angle)*(s.radius*reach+s.sweep*sin(TAU*t)),s.angle+0.5*PI,s.bend*sin(PI*t),s.height*t);
    at.x+=s.height*t*p.lean+drift()*t*t;
    return at;
}

fn grow_branch(node:vec3f,t:f32,angle:f32,top:f32) {
    let lady=on(n::LADY);
    let girth=number(n::GIRTH);
    let b=angle+0.56*(rand()-0.5);
    let reach=(1.0-t)*select(0.29,0.15,lady)*vary(1.12);
    let rise=(top-node.y)*select(0.62,0.88,on(n::VALERIAN))*vary(0.74);
    let elbow=beside(node,b,0.65*reach,0.42*rise);
    let tip=beside(node,b+0.35*(rand()-0.5),reach,rise);
    stalk(node,elbow,0.69*girth,0.54*girth);
    stalk(elbow,tip,0.54*girth,0.0011);
    if lady {
        ring(elbow,b,0.63,0.48);
        if reach>0.061 {
            let fork=beside(elbow,b+1.2,0.041,0.32*rise);
            stalk(elbow,fork,0.0013,0.0008);
            cluster(fork,b,0.014,2.0,3.0);
        }
    }
    cluster(tip,b,number(n::CLUSTER_SIZE),number(n::CLUSTER_FORKS),number(n::CLUSTER_FLOWERS));
}

fn grow_whorls() {
    let count=begin_layout();
    if count==0u {return;}
    let valerian=on(n::VALERIAN);
    let crosswort=on(n::CROSSWORT);
    let woodruff=on(n::WOODRUFF);
    let nodes=count_at(n::NODES);
    let girth=number(n::GIRTH);
    let phase=TAU*rand();
    for(var i=0u;i<count;i++) {
        let a=phase+TURN*f32(i)+0.36*rand();
        var height=number(n::STATURE);
        if i>0u {height*=0.61+0.36*rand();}
        let radius=p.spread*sqrt((f32(i)+0.22)/f32(count))*vary(0.32);
        let bend=0.21*(rand()-0.5);
        let s=Stalk(a,radius,height,bend,0.066*(rand()-0.5));
        begin_stem(i,along(s,0.0),along(s,1.0));
        var base=along(s,0.0);
        if on(n::DWARF) {
            for(var j=0.0;j<5.0;j+=1.0) {
                let length=0.163*vary(0.55);
                leaflet(base,a+TURN*j,length,0.043,0.017+0.076*rand(),n::BASAL_LEAF,n::BASAL_LEAF);
            }
        }

        for(var j=1u;j<=nodes;j++) {
            // The nodes are close together at the foot of the stem and below the flowers.
            var u=1.0;
            if j<nodes {u=(f32(j)+0.45*(rand()-0.5))/f32(nodes);}
            let t=u-number(n::CROWDING)*sin(TAU*u);
            let node=along(s,t);
            let angle=a+0.5*PI*f32(j)+0.35*rand();
            stalk(base,node,girth*(1.04-0.38*t),girth*(1.0-0.38*t));
            base=node;
            if valerian {
                if t<0.85 {
                    let lift=0.36*t+0.29*rand();
                    pinnate(node,angle,1.11-0.95*t*t,lift);
                    pinnate(node,angle+PI,1.11-0.95*t*t,lift);
                }
            } else if crosswort || j<nodes {
                ring(node,angle,1.14-select(0.65,0.34,woodruff)*t*t*t,0.43*t);
            }
            if j==nodes {continue;}
            if crosswort {
                if t<=0.42 {continue;}
                for(var k=0u;k<2u;k++) {
                    let b=angle+f32(k)*PI;
                    let axil=beside(node,b,0.023,select(0.015,-0.015,gone_over()));
                    tube(node,axil,0.0013,0.001,stem_colour(),4u);
                    cluster(axil,b,0.013,2.0,4.0);
                }
                continue;
            }
            if woodruff || t<number(n::BRANCHING) {continue;}
            grow_branch(node,t,angle,height);
            grow_branch(node,t,angle+PI,height);
        }
        if !crosswort {cluster(base,a,number(n::TOP_SIZE),number(n::TOP_FORKS),number(n::TOP_FLOWERS));}
    }
    end_layout();
}
