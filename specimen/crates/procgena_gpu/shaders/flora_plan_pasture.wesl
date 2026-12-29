// Places the grasses of pastures and streams: a tuft of leaves, or runners with leaves along
// them, and stems with panicles. After ProcThreeTree 2.31.0, plants/countries/uk-pasture.js. See
// flora/LICENSE-TreeGen.
//
// This draws random numbers in the order of the original.
import package::flora_common::p;
import package::surface::{PI, UP, unit};
import package::flora_plan_data::{rand, vary, around};
import package::flora_plants_plan::{limb, attach, TAU, TURN, STEM, BLADE, FLOWER, FLOWER_STALK};
import package::flora_plan_model as m;
import package::flora_plan_model::{measure, hue, way, rod, blade, strip2, strip3};

// Forms, in the order of plan-pasture.mjs.
const FLOATING=0u;
const REED=1u;
const CREEPING=2u;
const COCKSFOOT=3u;
const FOXTAIL=4u;
const FOG=5u;
const FESCUE=7u;
const BROME=8u;

const TIERS=m::GRASS_OWN;
const RAYS=m::GRASS_OWN+1u;
const WIDTH=m::GRASS_OWN+2u;
const LIFT=m::GRASS_OWN+3u;
const GRAINS=m::GRASS_OWN+4u;
const GRAIN=m::GRASS_OWN+5u;
const SCALES=m::GRASS_OWN+6u;

const STRAW=0u;
const PALE_STALK=1u;
const PALE_TIPS=2u;
const DULL_GREEN=3u;
const SILK=4u;
const PALE_GREEN=5u;
const CREAM=6u;
const PURPLE=7u;

var<private> leaf:vec3f;
var<private> stalk:vec3f;
var<private> tips:vec3f;
var<private> wind:f32;

fn stem(a:vec3f,b:vec3f,r:f32,end:f32) {rod(a,b,r,end,stalk,5u,STEM);}

fn leaf_blade(base:vec3f,a:f32,reach:f32,rise:f32,arch:f32,colour:vec3f) {
    var dir=way(a)*reach;
    dir.x+=wind*rise;
    let width=measure(m::GRASS_SIZE)*vary(1.0);
    let twist=(rand()-0.5)*1.35;
    blade(base,UP,unit(dir),length(dir),width,rise,arch,twist,a,colour,0u,BLADE);
}

// Panicles ---------------------------------------------------------------------------------

// Two ranks of overlapping scales. Those of brome end in a stiff straight awn.
fn spikelet(base:vec3f,axis:vec3f,dir:vec3f,size:f32,colour:vec3f) {
    let scales=measure(SCALES);
    let length=size*0.41;
    for(var j=0u;j<u32(scales);j++) {
        let node=base+axis*((size-length)*f32(j)/(scales-1.0));
        let side=select(1.0,-1.0,j%2u==1u);
        let end=node+axis*length+dir*(-side*0.0019);
        let tint=colour*(0.83+0.35*f32(j)/scales);
        rod(node,end,0.0019,0.00027,tint,4u,FLOWER);
        if m::form()==BROME {rod(end,end+axis*0.007-dir*(side*0.002),0.00042,0.00008,tint,3u,FLOWER);}
    }
}

// Silky scales along a soft, blunt cylinder. A few anthers hang out of it.
fn foxtail_girth(t:f32) -> f32 {return 0.0052*min(1.0,min(0.62+5.0*t,0.42+4.0*(1.0-t)));}
fn foxtail(base:vec3f,axis:vec3f,length:f32,colour:vec3f) {
    let glume=mix(mix(stalk,hue(DULL_GREEN),0.5),colour,0.14);
    let silk=mix(glume,hue(SILK),0.5);
    for(var j=0u;j<6u;j++) {
        let low=f32(j)/6.0;
        let high=f32(j+1u)/6.0;
        rod(base+axis*(low*length),base+axis*(high*length),foxtail_girth(low),foxtail_girth(high),glume*0.72,7u,FLOWER);
    }
    for(var i=0u;i<170u;i++) {
        let t=f32(i)/170.0;
        let ray=around(axis,TURN*f32(i));
        let across=around(axis,TURN*f32(i)+0.5*PI);
        let node=base+axis*(0.97*t*length)+ray*(foxtail_girth(t)*0.82);
        let dir=axis+ray*0.42;
        let tint=glume*vary(1.0);
        strip3(node,node+dir*0.0034,node+dir*0.0078,0.0007,0.0018,0.0003,across,tint,FLOWER);
        strip2(node+dir*0.004,node+(axis+ray*0.55)*0.0145,0.00042,0.0001,across,silk,FLOWER);
        if m::faded()==0.0 && i%9u==0u {
            strip2(node+ray*0.002,node+ray*0.0052-axis*0.002,0.0003,0.001,axis,colour,FLOWER);
        }
    }
}

// Dense knots of flat spikelets on one side. Each knot has its place on the axis, the length of
// its branch, how far it leans out and its size.
const KNOTS=array<vec4f,6>(vec4f(0.0,0.36,0.95,0.25),vec4f(0.3,0.17,0.8,0.24),vec4f(0.5,0.07,0.6,0.23),
    vec4f(0.62,0.05,-0.5,0.2),vec4f(0.74,0.04,0.45,0.2),vec4f(0.86,0.02,0.1,0.17));
fn cocksfoot(base:vec3f,axis:vec3f,length:f32,a:f32,colour:vec3f) {
    let glume=mix(mix(stalk,hue(PALE_GREEN),0.35),colour,0.3);
    let side=around(axis,a);
    let open=select(1.0,0.7,m::faded()>0.0);
    rod(base,base+axis*(0.96*length),0.0014,0.0007,stalk,5u,FLOWER_STALK);
    var knots=KNOTS;
    for(var k=0u;k<6u;k++) {
        let knot=knots[k];
        let out=unit(axis+side*(knot.z*open));
        let root=base+axis*(knot.x*length);
        let hub=root+out*(length*knot.y*vary(1.0));
        if knot.y>0.05 {rod(root,hub,0.0011,0.0008,stalk,5u,FLOWER_STALK);}
        let size=length*knot.w;
        for(var i=0u;i<26u;i++) {
            let u=f32(i)/26.0;
            let ray=around(out,f32(i)*TURN)+side*0.45;
            let start=hub+out*(size*0.62*u)+ray*(size*0.16*sin(PI*(0.2+0.7*u)));
            let dir=unit(out+ray*(0.55*open*(1.0-0.6*u)));
            let l=size*0.46*vary(1.0);
            let tint=glume*(0.74+0.5*rand());
            rod(start,start+dir*l,0.16*l,0.0192*l,tint,3u,FLOWER);
        }
    }
}

fn panicle(base:vec3f,axis:vec3f,length:f32,a:f32) {
    let form=m::form();
    let colour=tips*vary(1.0);
    if form==FOXTAIL {foxtail(base,axis,length,colour); return;}
    if form==COCKSFOOT {cocksfoot(base,axis,length,a,colour); return;}

    // How far the rays spread. Those of creeping bent close again after flowering.
    let fog=form==FOG;
    var open=1.0;
    if fog {open=0.42+0.65*rand();}
    if form==CREEPING && m::faded()>0.0 {open=0.3;}
    var glume=mix(stalk,colour,select(0.33,0.58,fog));
    if fog {glume=mix(glume,hue(CREAM),open*0.39);}
    rod(base,base+axis*(0.93*length),0.0014,0.00044,glume,5u,FLOWER_STALK);

    let tiers=u32(measure(TIERS));
    let rays=u32(measure(RAYS));
    let height=measure(m::GRASS_HEIGHT);
    for(var j=0u;j<tiers;j++) {
        let t=f32(j)/f32(tiers);
        let node=base+axis*(0.93*t*length);
        for(var k=0u;k<rays;k++) {
            // Meadow fescue has one long and one short ray in each tier.
            let short=form==FESCUE && k==1u;
            let angle=a+f32(j)*TURN+f32(k)*TAU/f32(rays)+0.6*rand();
            let ray=around(axis,angle);
            let reach=length*select(1.0,0.46,short)*vary(1.0);
            let tip=node+ray*(measure(WIDTH)*open*(1.0-0.84*t)*reach)+axis*(measure(LIFT)*(1.0-0.64*t)*reach);
            rod(node,tip,0.00077,0.00033,glume,3u,FLOWER_STALK);

            let n=select(u32(measure(GRAINS)),1u+j%2u,short);
            for(var i=1u;i<=n;i++) {
                let last=1.0-f32(i)/f32(n);
                let side=around(axis,angle+f32(i)*TURN);
                let fork=mix(node,tip,1.0-0.75*last);
                let branch=last*reach*open*0.119;
                let start=fork+side*branch+axis*(0.92*branch);
                if i<n {rod(fork,start,0.00053,0.00022,glume,3u,FLOWER_STALK);}
                let dir=unit(axis+ray*(0.21*open)+side*(0.24*open));
                var tint=mix(glume,colour,rand());
                tint*=vary(1.0);
                let l=measure(GRAIN)*vary(1.0)/height;
                if measure(SCALES)>0.0 {
                    spikelet(start,dir,side,l,tint);
                } else {
                    let middle=start+dir*(0.43*l);
                    let w=0.00185/height;
                    rod(start,middle,0.00048,w,tint,3u,FLOWER);
                    rod(middle,start+dir*l,w,0.00019,tint,3u,FLOWER);
                }
            }
        }
    }
}

// The plant --------------------------------------------------------------------------------

// Where new shoots grow along the runners.
const MOST_NODES=160u;
var<private> nodes:array<vec3f,MOST_NODES>;
var<private> node_count:u32;

fn grow_runners(phase:f32,heads:u32) {
    let step=p.spread*select(0.092,0.069,m::variant()==m::WINDSWEPT);
    for(var i=0u;i<(heads+1u)/2u;i++) {
        var node=vec3f(0.0);
        limb=m::stem_count()+min(2u*i,heads-1u);
        for(var j=0u;j<5u;j++) {
            let length=step*vary(1.0);
            var end=node+way(phase+f32(i)*TURN+0.7*rand())*length;
            end.y=0.007+0.014*rand();
            stem(node,end,0.0035,0.0024);
            if node_count<MOST_NODES {
                nodes[node_count]=end;
                node_count++;
            }
            node=end;
        }
    }
}

fn grow_leaves(phase:f32) {
    let count=m::stem_count();
    let lush=m::variant()==m::LUSH;
    let runs=node_count>0u;
    for(var i=0u;i<count;i++) {
        limb=i;
        let a=phase+f32(i)*TURN;
        let outer=sqrt((f32(i)+rand())/f32(count));
        var foot:vec3f;
        if runs {
            foot=nodes[i%node_count];
        } else {
            foot=way(a)*(p.spread*outer*0.19*rand());
        }

        // Some leaves of floating sweet-grass lie on the water.
        let flat=m::form()==FLOATING && i%3u==0u;
        let far=select(0.067+pow(outer,1.37)*select(0.62,0.35,runs),0.36,flat);
        let reach=p.spread*far*vary(1.0);
        var rise=0.006;
        if !flat {rise=measure(m::GRASS_RISE)*(1.0-pow(outer,2.6))*vary(1.0);}
        var gain=vary(1.0);
        gain*=0.75+rand()*0.49;
        var colour=leaf*gain;
        if outer>0.9 && !lush {colour=mix(colour,hue(STRAW),rand()*0.48);}
        let turned=a+rand()-0.5;
        var arch=0.012;
        if !flat {arch=measure(m::GRASS_ARCH)*outer*vary(1.0);}
        attach(foot,foot+way(turned)*reach+UP*(rise+arch));
        leaf_blade(foot,turned,reach,rise,arch,colour);
    }
}

fn grow_heads(phase:f32) {
    let form=m::form();
    let count=m::head_count();
    let runs=node_count>0u;
    let reed=form==REED;
    let windswept=m::variant()==m::WINDSWEPT;
    for(var i=0u;i<count;i++) {
        limb=m::stem_count()+i;
        let a=phase+f32(i)*TURN;
        var foot:vec3f;
        if runs {
            foot=nodes[(i*3u)%node_count];
        } else {
            foot=way(a)*(p.spread*rand()*select(0.13,0.35,reed));
        }
        let length=measure(m::GRASS_PANICLE)*(0.82+0.22*rand());
        var top=0.98;
        if i>0u {top=0.72+0.24*rand();}
        let splay=select(select(0.5,0.31,runs),0.27,reed || form==BROME);
        let lean=p.spread*splay*sqrt(f32(i)/f32(count))*vary(1.0)*select(1.0,0.72,windswept);
        var neck=foot+way(a)*lean;
        neck.y=top-length;
        neck.x+=wind*neck.y;

        // A low bend brings the shoots up off their runners.
        let girth=select(0.0023,0.0048,reed);
        var joint=mix(foot,neck,0.23);
        joint+=way(a+0.77)*(p.spread*select(0.045,0.13,runs)*vary(1.0));
        if form==FLOATING {joint.y*=0.54;}
        stem(foot,joint,1.4*girth,1.16*girth);
        stem(joint,neck,1.16*girth,0.71*girth);

        // Leaves with sheaths around the stem.
        let leaves=select(3u,5u,reed);
        for(var j=0u;j<leaves;j++) {
            let t=0.08+0.77*(f32(j)+0.49*rand())/f32(leaves);
            let node=mix(joint,neck,t);
            let scale=(1.0-0.61*t)*vary(1.0);
            let start=mix(joint,neck,t-0.08);
            stem(start,node,1.6*girth,1.45*girth);
            if form==FOG && j==0u {
                let stripe=mix(hue(PURPLE),stalk,m::faded());
                for(var k=0u;k<5u;k++) {
                    let d=around(unit(neck-joint),TAU*f32(k)/5.0);
                    rod(start+d*(1.55*girth),node+d*(1.41*girth),0.00071,0.0004,stripe,3u,STEM);
                }
            }
            let turned=a+PI*f32(j)+0.78*rand();
            let reach=p.spread*scale*select(0.59,0.4,runs);
            let rise=select(0.15,0.24,reed)*scale*vary(1.0);
            let arch=measure(m::GRASS_ARCH)*scale*vary(1.0);
            leaf_blade(node,turned,reach,rise,arch,leaf*vary(1.0));
        }

        var axis=way(a)*(lean*select(1.25,2.3,form==FLOATING))+UP;
        axis.x+=wind;
        axis=unit(axis);
        attach(foot,neck+axis*length);
        panicle(neck,axis,length,a);
    }
}

fn grow_pasture() {
    m::begin_model();
    if m::stem_count()==0u {return;}
    let fade=m::faded();
    leaf=mix(m::leaf_colour(),hue(STRAW),fade);
    stalk=mix(leaf,hue(PALE_STALK),0.32);
    tips=mix(m::tip_colour(),hue(PALE_TIPS),fade);
    wind=p.lean+select(0.0,0.39*p.spread,m::variant()==m::WINDSWEPT);
    let phase=rand()*TAU;

    let form=m::form();
    if form==CREEPING || form==FLOATING {grow_runners(phase,m::head_count());}
    grow_leaves(phase);
    grow_heads(phase);
    m::end_model();
}
