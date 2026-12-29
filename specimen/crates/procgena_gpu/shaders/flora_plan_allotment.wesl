// Vegetables and flax: asparagus, horseradish, rhubarb, cardoon, artichoke and scorzonera.
// After ProcThreeTree 2.31.0, plants/countries/uk-allotment.js. See flora/LICENSE-TreeGen.
import package::flora_common::p;
import package::surface::{PI, UP, unit};
import package::flora_plan_data::{DATED, word, number, colour_at, rand, vary, around, Piece, Sample};
import package::flora_plan_values::allotment as n;
import package::flora_plan_own::RHUBARB_LEAF;
import package::flora_plan_brush::{on, count_at, flag, buds, ripe, dry, sparse, fade, drift, leaf_colour, petal_colour, core_colour,
    radial, beside, power, CONE, RIBBED, tube, bead, bead_as, blade, blade_tipped, blade_with, Whim, own, Own,
    begin_layout, begin_stem, end_layout};
import package::flora_plants_plan::{js_round, TAU, TURN};

// Whether the plant is still short. Young vegetables are in bud, but on a day of the year,
// those in bud already have their full height.
fn young() -> bool {return buds() && !flag(DATED);}
fn spent() -> bool {return ripe() || dry();}
fn stalk_colour() -> vec3f {return mix(leaf_colour(),colour_at(n::STALK),0.26);}
fn stalk(a:vec3f,b:vec3f,r0:f32,r1:f32) {tube(a,b,r0,r1,stalk_colour(),5u);}

// Stems ------------------------------------------------------------------------------------

// The stem that is growing, as thirteen points.
var<private> path:array<vec3f,13>;
fn on_stem(t:f32) -> vec3f {
    let j=u32(clamp(floor(12.0*t),0.0,11.0));
    return mix(path[j],path[j+1u],12.0*t-f32(j));
}
fn stem_girth() -> f32 {return select(number(n::GIRTH),0.009,on(n::ASPARAGUS) && young());}

// Grows the stem `i` without its leaves.
fn grow_stem(i:u32,a:f32,spread:f32,height:f32,bend:f32) {
    for(var j=0u;j<=12u;j++) {
        let t=f32(j)/12.0;
        var at=beside(vec3f(0.0),a,spread*(number(n::FOOT)+t*number(n::SWEEP)),height*t);
        at+=radial(a+0.5*PI)*(bend*sin(PI*t));
        at.x+=at.y*p.lean+drift()*t*t;
        path[j]=at;
    }
    begin_stem(i,path[0],path[12]);
    let taper=select(number(n::TAPER),0.12,on(n::ASPARAGUS) && young());
    let girth=stem_girth();
    for(var j=0u;j<12u;j++) {
        stalk(path[j],path[j+1u],girth*(1.0-taper*f32(j)/12.0),girth*(1.0-taper*f32(j+1u)/12.0));
    }
}

// Asparagus --------------------------------------------------------------------------------

fn spear(a:f32) {
    let purple=colour_at(n::PURPLE);
    bead_as(on_stem(0.928),UP,0.009,0.03,purple,9u,6u,CONE);
    for(var j=0.0;j<21.0;j+=1.0) {
        let u=j/21.0;
        blade_tipped(on_stem(0.95-0.88*u*u),radial(a+TURN*j),UP,0.023,0.009,0.009,0.004,leaf_colour(),word(n::SCALE),purple);
    }
}

// Arching side shoots with tufts of needles.
fn feathery_shoots(a:f32) {
    let stalk_tint=stalk_colour();
    for(var j=0.0;j<16.0;j+=1.0) {
        let t=0.24+0.049*j;
        let angle=a+TURN*j;
        let base=on_stem(t);
        let length=p.spread*(0.65-0.36*t)*(1.0-power(t,6.0))*vary(0.48);
        let elbow=beside(base,angle,0.51*length,0.16*(1.0-t));
        let end=beside(elbow,angle+0.16,0.49*length,0.012-0.34*length);
        stalk(base,elbow,0.0019,0.0012);
        stalk(elbow,end,0.0012,0.00045);
        for(var k=0u;k<9u;k++) {
            var node=mix(base,elbow,f32(k+1u)/4.0);
            if k>=4u {node=mix(elbow,end,f32(k-3u)/5.0);}
            let b=angle+select(-1.0,1.0,k%2u==1u)*(0.53+0.7*rand());
            let reach=(0.027+0.26*length)*vary(0.48);
            let tip=beside(node,b,reach,(rand()-0.62)*0.089);
            tube(node,tip,0.00093,0.0004,stalk_tint,3u);
            let green=leaf_colour()*vary(1.2);
            for(var m=1.0;m<=5.0;m+=1.0) {
                for(var side=-1.0;side<=1.0;side+=1.0) {
                    let needle=number(n::BLADE_LENGTH)*vary(0.48);
                    blade(mix(node,tip,m/5.0),UP,radial(b+0.61*side),needle,number(n::BLADE_WIDTH),0.014*(rand()-0.86),0.002,
                        green,word(n::LEAF));
                }
            }
            if k!=7u || dry() {continue;}

            // A berry, a bud or a flower.
            let flower=beside(node,b,0.004,-0.012);
            tube(node,flower,0.0006,0.0004,stalk_tint,4u);
            if ripe() || buds() {
                bead(flower,UP,select(0.002,0.005,ripe()),0.005,select(stalk_tint,core_colour(),ripe()),10u,6u);
                continue;
            }
            let petals=number(n::COUNT);
            for(var m=0.0;m<petals;m+=1.0) {
                blade(flower,UP,radial(b+m*PI/3.0),0.003,0.0015,-number(n::SIZE),-0.001,petal_colour(),word(n::PETAL));
            }
        }
    }
}

// Leaves -----------------------------------------------------------------------------------

// A point on the pale rib of an artichoke's leaf.
fn on_rib(node:vec3f,a:f32,reach:f32,rise:f32,length:f32,t:f32) -> vec3f {
    return beside(node,a,reach*t,rise*t+0.72*length*t*(1.0-t));
}

// A leaf. `upright` is 0 for one that lies flat, and `basal` is for those of the rosette.
fn foliage(node:vec3f,a:f32,scale:f32,upright:f32,basal:bool) {
    let stalk_tint=stalk_colour();
    let length=number(n::BLADE_LENGTH)*scale;
    let width=number(n::BLADE_WIDTH)*scale;
    let colour=leaf_colour()*(vary(1.1)*(0.77+0.47*upright));
    if on(n::RHUBARB) {
        let foot=beside(node,a,length*(0.86-0.59*upright),length*(0.56+0.78*upright));
        let pink=mix(colour_at(n::PINK),stalk_tint,fade());
        let middle=mix(node,foot,0.6)+UP*(0.064*length);
        tube(node,middle,0.014*scale,0.012*scale,pink,10u);
        tube(middle,foot,0.012*scale,0.009*scale,mix(pink,stalk_tint,0.31),10u);
        own(RHUBARB_LEAF,10u,72u,false,Own(vec4f(foot,length),vec4f(a,width,length*(0.91*upright-0.5),0.0),vec4f(0.0),
            vec4f(0.0),colour,colour_at(n::VEIN),0.0));
        return;
    }
    let reach=length*sqrt(1.0-upright*upright);
    let rise=length*upright;
    if on(n::CYNARA) {
        // Toothed lobes on both sides of the rib.
        let steps=select(6.0,9.0,basal);
        for(var j=0.0;j<steps;j+=1.0) {
            let t=j/steps;
            let base=on_rib(node,a,reach,rise,length,t);
            tube(base,on_rib(node,a,reach,rise,length,(j+1.0)/steps),0.009*scale*(1.0-t),0.009*scale*(1.0-t-0.8/steps),
                stalk_tint,6u);
            if j==0.0 {continue;}
            let span=width*power(sin(PI*t),0.68);
            for(var side=-1.0;side<=1.0;side+=2.0) {
                blade_with(base,UP,radial(a+side*(1.15-0.53*t)),1.13*span,span*select(0.52,0.39,on(n::CARDOON)),
                    span*(0.13+0.37*upright-0.5*t),0.24*span,colour,word(n::LEAF),Whim(a+j,0.0,false,vec3f(0.0)));
            }
        }
        blade(on_rib(node,a,reach,rise,length,0.81),UP,radial(a),0.26*reach,0.43*width,0.23*rise-0.13*length,0.026*length,
            colour,word(n::END_LOBE));
        return;
    }
    var foot=node;
    if on(n::RADISH) && basal {
        foot=beside(node,a,0.17*reach,0.26*length);
        tube(node,foot,0.005,0.003,stalk_tint,6u);
    }
    blade_with(foot,UP,radial(a),reach,width,rise,length*select(0.14,0.04,on(n::FLAX)),colour,word(n::LEAF),
        Whim(a,rand()-0.5,false,vec3f(0.0)));
}

// Flower heads -----------------------------------------------------------------------------

// Small flowers along a branch, with buds at its tip.
fn spray(base:vec3f,end:vec3f,a:f32) {
    let rhubarb=on(n::RHUBARB);
    let stalk_tint=stalk_colour();
    let r=number(n::SIZE);
    stalk(base,end,select(0.0016,0.003,rhubarb),0.0009);
    let florets=select(1u,5u,rhubarb);
    for(var j=0u;j<14u;j++) {
        let t=f32(j)/13.0;
        let b=a+f32(j)*TURN;
        let node=mix(base,end,t);
        let joint=beside(node,b,select(0.018,0.034,rhubarb)*(1.0-0.81*t),select(0.014,0.024,spent() && !rhubarb));
        tube(node,joint,0.001,0.0006,stalk_tint,4u);
        for(var k=0u;k<florets;k++) {
            let angle=b+f32(k)*TURN;
            var flower=joint;
            if rhubarb {
                flower=beside(joint,angle,0.004,(f32(k)-2.0)*0.003);
                tube(joint,flower,0.0005,0.0003,stalk_tint,3u);
            }
            if spent() && rhubarb {
                bead(flower,radial(angle),1.08*r,0.38*r,colour_at(n::POD),3u,3u);
                continue;
            }
            if spent() || buds() || j>10u {
                bead(flower,radial(angle),0.61*r,r*select(0.54,0.38,spent()),select(stalk_tint,leaf_colour(),buds()),6u,3u);
                continue;
            }
            let axis=unit(radial(angle)+UP*(0.45+t));
            bead(flower,axis,0.28*r,0.26*r,core_colour(),5u,2u);
            let petals=number(n::COUNT);
            for(var m=0.0;m<petals;m+=1.0) {
                blade(flower,axis,around(axis,angle+m*TAU/petals),r,0.46*r,r*select(0.27,0.63,rhubarb),-0.1*r,petal_colour(),
                    word(n::PETAL));
            }
        }
    }
}

// The globe of an artichoke, with a brush of florets on top unless it is a bud.
fn globe(base:vec3f,a:f32,r:f32,bud:bool) {
    let cardoon=on(n::CARDOON);
    let straw=colour_at(n::STRAW);
    let centre=base+UP*(0.78*r);
    let green=mix(leaf_colour(),colour_at(n::BUD),0.62*(1.0-fade()));
    bead(centre,UP,0.85*r,0.94*r,green,14u,9u);
    for(var j=0.0;j<48.0;j+=1.0) {
        // The scales of a cardoon end in spines that point outwards.
        let t=j/47.0;
        let angle=a+j*TURN;
        let foot=beside(base,angle,0.84*sin(0.42+1.78*t)*r,1.28*r*t);
        let reach=select(0.52-t*select(0.56,1.16,bud),1.13-0.88*t,cardoon);
        blade_tipped(foot,radial(angle),UP,r*(0.82-0.15*t),r*select(0.38,0.26,cardoon),reach*r,r*select(0.22,0.045,cardoon),
            green*vary(1.36),word(n::SCALE),select(stalk_colour(),straw,cardoon));
    }
    if bud {return;}

    let brush=centre+UP*(0.72*r);
    let colour=select(petal_colour(),colour_at(n::BRUSH),spent());
    let tip=select(core_colour(),straw,spent());
    bead(brush,UP,0.77*r,0.51*r,colour,14u,6u);
    let count=number(n::COUNT);
    for(var j=0.0;j<count;j+=1.0) {
        let t=sqrt(j/count);
        let angle=a+TURN*j;
        let rise=r*(1.12-0.27*t*t)*vary(0.48);
        blade_tipped(beside(brush,angle,0.71*r*t,0.0),UP,radial(angle+0.35*sin(j)),r*(0.09+0.43*t),0.046*r,rise,0.08*r,
            colour*vary(1.4),word(n::PETAL),tip);
    }
}

// A flower of flax, or the head of a scorzonera.
fn small_head(base:vec3f,a:f32,r:f32,bud:bool) {
    let flax=on(n::FLAX);
    let stalk_tint=stalk_colour();
    let tips=petal_colour();
    let core=core_colour();
    let axis=unit(radial(a)+UP*(select(1.94,0.81,flax)+rand()));
    let depth=select(1.03,0.36,flax);
    let face=base+axis*(depth*r);
    let capsule=flax && spent();
    bead(mix(base,face,0.54),axis,0.31*r,0.59*r*depth,select(leaf_colour(),core,capsule),8u,5u);
    let bracts=select(13.0,5.0,flax);
    for(var j=0.0;j<bracts;j+=1.0) {
        blade(base,around(axis,a+j*TURN),axis,r*depth*vary(0.48),0.16*r,0.27*r,0.17*r,stalk_tint,word(n::BRACT));
    }
    if bud || capsule {
        bead_as(face,axis,r*select(0.22,0.31,capsule),r*select(0.53,0.33,capsule),select(stalk_tint,colour_at(n::POD),capsule),
            15u,7u,select(CONE,RIBBED,capsule));
        return;
    }

    bead(face,axis,0.22*r,0.19*r,core,12u,5u);
    let count=number(n::COUNT);
    if flax {
        for(var j=0.0;j<count;j+=1.0) {
            let dir=around(axis,a+0.2*TAU*j);
            let stamen=face+dir*(0.16*r)+axis*(0.27*r);
            tube(face,stamen,0.00038,0.00022,core,4u);
            bead(stamen,axis,0.00064,0.0009,tips,5u,3u);
            blade_with(face,axis,dir,r*vary(0.29),0.445*r,0.24*r,-0.1*r,colour_at(n::PALE),word(n::PETAL),
                Whim(0.0,0.21,true,tips));
        }
        return;
    }
    // Rays, or the silky plumes of the seeds.
    let seeds=spent();
    let rays=count*select(1.0,3.0,seeds);
    for(var j=0.0;j<rays;j+=1.0) {
        let tier=j/rays;
        blade_with(face,axis,around(axis,a+j*TURN),r*(1.0-0.79*tier*tier)*vary(0.29),r*select(0.076,0.012,seeds),
            r*select(0.24+0.47*tier,0.26+tier,seeds),-0.1*r,core,word(select(n::PETAL,n::SILK,seeds)),
            Whim(0.0,0.21,true,select(tips,colour_at(n::STRAW),seeds)));
    }
}

// The flower heads at the top of a stem and on its side branches.
fn grow_branches(a:f32,density:f32) {
    let flax=on(n::FLAX);
    let rhubarb=on(n::RHUBARB);
    let cynara=on(n::CYNARA);
    let sprays=rhubarb || on(n::RADISH);
    let girth=stem_girth();
    let level=number(n::LEVEL);
    let forks=max(1u,u32(js_round(number(n::FORKS)*min(1.0,density))));
    let top=on_stem(1.0);
    for(var j=0u;j<=forks;j++) {
        let t=f32(j)/f32(forks+1u);
        let angle=a+f32(j)*TURN;
        let node=on_stem(level+(0.95-level)*t);
        let width=p.spread*number(n::REACH)*(1.0-0.72*t)*vary(0.48);
        var end=top;
        var joint=on_stem(0.89);
        if j>0u {
            end=beside(node,angle,width,(top.y-node.y)*(0.27+0.59*rand()));
            joint=mix(node,end,select(0.54,0.26,rhubarb))+radial(angle)*(0.26*width);
            let branch=girth*select(1.0,0.45,rhubarb);
            stalk(node,joint,0.61*branch,0.44*branch);
            if !sprays {
                stalk(joint,end,0.44*girth,0.34*girth);
                foliage(joint,angle,select(select(0.22,0.33,cynara),0.48,flax),0.42,false);
            }
        }
        let bud=buds() ||(!spent() && j==forks);
        let r=number(n::SIZE)*select(0.8,1.0,j==0u);
        if sprays {spray(joint,end,angle);} else if cynara {globe(end,angle,r,bud);} else {small_head(end,angle,r,bud);}
    }
}

fn grow_allotment() {
    let count=begin_layout();
    if count==0u {return;}
    let asparagus=on(n::ASPARAGUS);
    let flax=on(n::FLAX);
    let cynara=on(n::CYNARA);
    let density=p.density*select(1.0,0.5,sparse());
    let phase=TAU*rand();

    // The rosette moves with the first stem.
    begin_stem(0u,vec3f(0.0),UP*number(n::STATURE));
    if number(n::BASAL)>0.0 {
        let leaves=max(5.0,js_round(number(n::BASAL)*min(1.3,density)));
        for(var i=0.0;i<leaves;i+=1.0) {
            let t=i/leaves;
            let a=phase+i*TURN;
            foliage(beside(vec3f(0.0),a,0.027*(1.0-t),0.0),a,(1.0-0.19*t)*vary(0.32),0.16+0.76*t+0.06*sin(3.0*a),true);
        }
    }

    for(var i=0u;i<count;i++) {
        let a=phase+TURN*f32(i);
        var height=number(n::STATURE);
        if i>0u {height*=0.74+0.24*rand();}
        if young() {height*=select(0.68,0.32,asparagus);}
        let bend=select(0.11,0.29,asparagus && !young())*(rand()-0.5)*p.variation;
        grow_stem(i,a,p.spread*sqrt(f32(i)/f32(count)),height,bend);
        if asparagus {
            if young() {spear(a);} else {feathery_shoots(a);}
            continue;
        }
        let nodes=number(n::NODES);
        for(var j=0.0;j<nodes;j+=1.0) {
            let t=j/nodes;
            let scale=select(select(0.63,0.97,cynara)*(1.0-0.77*t),1.0-0.43*t,flax)*vary(0.48);
            foliage(on_stem(0.09+t*select(0.71,0.82,flax)),a+j*TURN,scale,0.24+0.66*rand(),false);
        }
        grow_branches(a,density);
    }
    end_layout();
}

// Surfaces ---------------------------------------------------------------------------------

// A puckered leaf with seven ridges, a sheet around the end of its stalk. a: that end, and the
// length of the leaf. b: its angle, half its width, and how far its tip rises. `tip` is the
// colour of the veins.
fn rhubarb_leaf(q:Piece,row:u32,column:u32) -> Sample {
    let t=(f32(row)+0.01)/10.01;
    let u=f32(column)/36.0-1.0;
    let angle=2.76*u;
    let vein=cos(3.0*PI*u);
    let scallop=0.044*cos(14.0*PI*u)+0.026*sin(33.0*PI*u);
    let r=t*(1.0-0.78*power(abs(u),8.0))*(0.96+0.04*vein+scallop);
    let x=r*sin(angle);
    let y=r*cos(angle);
    let length=q.a.w;
    let rise=q.b.z*y+length*(0.16*x*x+0.46*t*(1.0-t)+0.046*t*vein+t*t*(0.056*sin(34.0*u+q.b.x)+scallop));
    let pos=beside(q.a.xyz,q.b.x,length*(y+0.32*x*x),rise)+radial(q.b.x+0.5*PI)*(q.b.y*x);
    var tint=q.colour*(0.83+0.14*vein+0.15*t);
    if column%12u==0u {tint=mix(tint,q.tip,0.51*(1.0-t));}
    return Sample(pos,0.5+vec2f(x,y)*(0.105/0.2225),tint);
}
