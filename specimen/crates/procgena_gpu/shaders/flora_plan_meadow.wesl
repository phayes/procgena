// Places meadow grasses: a tuft of leaves, and stems with spikes, plumes or panicles. After
// ProcThreeTree 2.31.0, plants/countries/cz-grasses.js. See flora/LICENSE-TreeGen.
//
// This draws random numbers in the order of the original.
import package::flora_common::p;
import package::surface::{PI, UP, unit};
import package::flora_plan_data::{word, number, colour_at, rand, vary, around};
import package::flora_plants_plan::{limb, attach, straight as rod, TAU, TURN, STEM, BLADE, FLOWER, FLOWER_STALK};
import package::flora_plan_brush::{begin_layout, end_layout, radial, bead, blade_with, Whim, count_at, drift, fade,
    buds, leaf_colour, petal_colour};
import package::flora_plan_grass::{head_count, lush, in_flower};
import package::flora_plan_values::meadow as n;

// Forms, in the order of plan-cz-grasses.mjs.
const CLOUD=0u;
const BRUSH=1u;
const PENDANT=2u;
const FEATHER=3u;
const TOR=4u;
const RYE=5u;
const COMB=6u;
const FINE=7u;
const FAN=8u;
const SILK=9u;

var<private> leaf_count:u32;
var<private> leaf:vec3f;
var<private> stem:vec3f;
var<private> ivory:vec3f;
var<private> wind:f32;
var<private> phase:f32;

fn stalk(a:vec3f,b:vec3f,width:f32,colour:vec3f,sides:u32,class_of:u32) {
    rod(a,b,width,0.69*width,colour,sides,class_of);
}
fn is(form:u32) -> bool {return count_at(n::FORM)==form;}
fn is_rolled() -> bool {return is(COMB) || is(FINE) || is(FEATHER);}

fn leaf_blade(base:vec3f,angle:f32,reach:f32,rise:f32,arch:f32,colour:vec3f) {
    var dir=radial(angle)*reach;
    dir.x+=wind*rise;
    let half=number(n::SIZE)*vary(0.75);
    let twist=(rand()-0.5)*select(1.74,0.48,is_rolled());
    blade_with(base,UP,unit(dir),length(dir),half,rise,arch,colour,word(n::LEAF),Whim(angle,twist,false,vec3f(0.0)));
}

// Flower heads -----------------------------------------------------------------------------

// Two ranks of overlapping florets along a shared short axis.
fn scales(root:vec3f,axis:vec3f,side:vec3f,long:f32,count:u32,colour:vec3f) {
    let height=number(n::TALL);
    let width=select(select(0.00165,0.00112,is(FINE)),0.0021,is(TOR))/height;
    let step=long/f32(count+2u);
    stalk(root,root+axis*(f32(count-1u)*step),0.49*width,colour,3u,FLOWER);
    for(var j=0u;j<count;j++) {
        let start=root+axis*(f32(j)*step);
        let sign=select(-1.0,1.0,j%2u==1u);
        let end=start+axis*(3.0*step)+side*(select(1.24,0.63,buds())*sign*width);
        let shade=colour*(0.74+0.46*f32(j)/f32(count)+0.14*sign);
        rod(start,end,width,0.19*width,shade,4u,FLOWER);
        if !is(RYE) {
            rod(end,end+axis*step+side*(0.41*sign*width),0.19*width,0.00008,shade,3u,FLOWER);
        }
        if (is(RYE) || is(TOR)) && in_flower() && j%4u==1u {
            rod(end,end+side*(0.76*width)-UP*(0.0026/height),0.00032,0.00085,ivory,3u,FLOWER);
        }
    }
}

// Spikelets along the stem, on one side of it or in two rows.
fn spike(base:vec3f,axis:vec3f,side:vec3f,long:f32,colour:vec3f) {
    let mat=is(COMB);
    let tor=is(TOR);
    let rye=is(RYE);
    let count=select(select(17u,16u,mat),9u,tor);
    var size=select(select(0.014,0.009,mat),0.035,tor)/number(n::TALL);
    var spread=select(select(0.39,1.39,tor),0.64,mat);
    if buds() {
        size*=0.54;
        spread=0.09;
    }
    var last=base;
    for(var i=0u;i<count;i++) {
        let t=f32(i)/f32(count-1u);
        let sign=select(-1.0,1.0,mat || i%2u==1u);
        var node=base+axis*(t*(long-size));
        if rye {node+=side*(0.0019*sign);}
        if i>0u {stalk(last,node,select(0.0018,0.003,mat),stem,4u,FLOWER_STALK);}
        let angle=spread*(1.0-0.86*t*t*t)*vary(0.75);
        let dir=unit(axis+side*(sign*angle));
        let shade=colour*vary(0.75);
        let reach=size*vary(0.75);
        if mat {
            let end=node+dir*reach;
            rod(node,end,0.0051,0.0008,shade,4u,FLOWER);
            rod(end,end+dir*0.009,0.0008,0.0001,mix(shade,ivory,0.4),3u,FLOWER);
        } else {
            scales(node,dir,select(side,cross(side,axis),rye),reach,select(6u,10u,tor),shade);
        }
        last=node;
    }
}

// A tightly packed cylinder. Each spikelet ends in two short points.
fn cylinder(base:vec3f,axis:vec3f,long:f32,colour:vec3f) {
    let radius=select(0.0046,0.0032,buds());
    let end=base+axis*long;
    rod(base,end,radius,0.92*radius,0.78*colour,7u,FLOWER);
    rod(end,end+axis*0.004,0.92*radius,0.0003,colour,7u,FLOWER);
    let pale=mix(colour,ivory,0.45);
    for(var i=0u;i<82u;i++) {
        let turned=f32(i)*TURN;
        let side=around(axis,turned);
        let node=mix(base,end,f32(i)/82.0);
        let edge=node+side*(1.19*radius)+axis*0.005;
        rod(node,edge,0.0027,0.00186,colour*vary(1.11),4u,FLOWER);
        for(var sign=-1.0;sign<=1.0;sign+=2.0) {
            rod(edge,edge+axis*0.0027+around(axis,turned+0.62*sign)*0.0022,0.00085,0.00009,pale,3u,FLOWER);
        }
        if in_flower() && i%4u==1u {
            rod(edge,edge+side*0.0036-axis*0.002,0.00043,0.00096,ivory,3u,FLOWER);
        }
    }
}

// A row of spikelets that hang from an arching tip. In bud they still point upwards.
fn nodding(base:vec3f,axis:vec3f,side:vec3f,long:f32,colour:vec3f) {
    let open=select(1.0,0.21,buds())*vary(1.24);
    let count=7u+u32(4.0*rand());
    var pale=mix(ivory,stem,0.36);
    if buds() {pale=stem;}
    let across=cross(side,axis);
    var last=base;
    for(var j=1u;j<=count;j++) {
        let t=f32(j)/f32(count);
        let node=base+axis*(long*t*(1.0-0.62*t*open))+side*(long*t*(0.16+0.58*t*open));
        stalk(last,node,0.0016,stem,4u,FLOWER_STALK);
        let hook=node+side*(0.014*vary(0.75))-axis*(0.009*open);
        stalk(node,hook,0.00095,stem,3u,FLOWER_STALK);
        var droop=0.72+0.59*t;
        if buds() {droop=-2.0;}
        let dir=unit(side-axis*droop+across*select(-0.36,0.36,j%2u==1u));
        let radius=0.0054*vary(0.75);
        let middle=hook+dir*0.011;
        bead(middle,dir,radius,0.012,colour*vary(0.75),6u,4u);
        for(var sign=-1.0;sign<=1.0;sign+=2.0) {
            bead(middle+across*(0.61*sign*radius)+dir*0.0029,dir,0.53*radius,0.01,pale,5u,3u);
        }
        last=node;
    }
}

// Long feathery awns that bend at the knee. In bud they are short and have no hairs yet.
fn awns(base:vec3f,axis:vec3f,side:vec3f,long:f32,colour:vec3f) {
    stalk(base,base+axis*(0.8*long),0.0021,stem,4u,FLOWER_STALK);
    for(var i=0u;i<5u;i++) {
        let ray=around(axis,f32(i)*TURN);
        let node=base+axis*(long*f32(i)/5.0);
        let knee=node+axis*0.091+ray*0.018;
        rod(node,knee,0.0032,0.0007,stem,4u,FLOWER_STALK);
        let reach=select(0.252,0.044,buds())*vary(0.75);
        let lift=select(0.193,0.063,buds())*vary(1.12);
        var last=knee;
        for(var j=1u;j<=14u;j++) {
            let t=f32(j)/14.0;
            let end=knee+axis*(lift*t*(2.32-1.39*t))+side*(reach*t)+ray*(0.041*t*t+0.009*sin(6.0*t));
            let width=0.00174*(1.0-0.72*t);
            rod(last,end,width,0.87*width,colour,3u,FLOWER);
            for(var sign=-1.0;sign<=1.0 && !buds();sign+=2.0) {
                rod(last,end+ray*(0.008*sign*sin(PI*t)),0.00091,0.00006,ivory,3u,FLOWER);
            }
            last=end;
        }
    }
}

fn panicle(base:vec3f,axis:vec3f,long:f32,colour:vec3f) {
    let height=number(n::TALL);
    let tiers=number(n::TIERS);
    let branches=count_at(n::BRANCHES);
    let grains=count_at(n::GRAINS);
    var open=select(1.0,0.41,is(SILK) && fade()>0.0);
    if buds() {open=0.13;}
    stalk(base,base+axis*(0.93*long*(tiers-1.0)/tiers),0.00119,stem,4u,FLOWER_STALK);
    for(var j=0u;j<u32(tiers);j++) {
        let t=f32(j)/tiers;
        let node=base+axis*(0.93*t*long);
        for(var k=0u;k<branches;k++) {
            let angle=phase+f32(j)*TURN+f32(k)*TAU/f32(branches)+1.31*rand();
            let ray=around(axis,angle);
            let up=number(n::LIFT)*long*(1.0-0.59*t)*vary(1.19);
            let out=number(n::WIDTH)*long*open*(1.0-0.85*t)*vary(1.36);
            let end=node+axis*up+ray*out;
            rod(node,end,0.00091,0.00041,stem,3u,FLOWER_STALK);

            for(var i=1u;i<=grains;i++) {
                let share=f32(i)/f32(grains);
                let side=around(axis,angle+f32(i)*TURN);
                let fork=mix(node,end,0.37+0.63*share);
                let reach=0.128*(1.0-share)*long;
                let root=fork+axis*(0.64*reach)+side*(open*reach);
                if i<grains {rod(fork,root,0.00051,0.00028,stem,3u,FLOWER_STALK);}
                let dir=unit(axis+ray*(open*select(0.32,0.81,is(FAN)))+side*(0.31*open));
                let size=number(n::GRAIN)*vary(0.75)/height;
                let shade=colour*vary(1.0);
                if is(FINE) {
                    scales(root,dir,side,size,4u,shade);
                    continue;
                }
                let middle=root+dir*(0.37*size);
                let w=0.00165/height;
                rod(root,middle,0.00048,w,shade,3u,FLOWER);
                rod(middle,root+dir*size,w,0.00019,shade,3u,FLOWER);
                if !is(CLOUD) {
                    let bend=middle+side*(0.42*size)+axis*(0.25*size);
                    rod(middle,bend,0.00051,0.00031,shade,3u,FLOWER);
                    rod(bend,bend+axis*size,0.00031,0.00008,ivory,3u,FLOWER);
                }
            }
        }
    }
}

// The plant --------------------------------------------------------------------------------

fn grow_leaves() {
    let mat=is(COMB);
    for(var i=0u;i<leaf_count;i++) {
        limb=i;
        let a=phase+f32(i)*TURN;
        let outer=sqrt((f32(i)+rand())/f32(leaf_count));
        let foot=radial(a)*(number(n::ROOT)*p.spread*outer*rand());
        let reach=p.spread*(0.054+pow(outer,select(1.69,1.37,mat))*0.54)*vary(1.13);
        let rise=number(n::RISE)*(1.0-pow(outer,select(2.35,3.6,is_rolled())))*vary(1.23);
        let arch=number(n::ARCH)*(0.32+0.82*outer)*vary(1.44);
        var colour=leaf*vary(1.21);
        if outer>0.93 && !lush() {colour=mix(colour,colour_at(n::STRAW),select(0.4,0.76,mat));}
        let turned=a+rand()-0.5;
        attach(foot,foot+radial(turned)*reach+UP*(rise+arch));
        leaf_blade(foot,turned,reach,rise,arch,colour);
    }
}

fn grow_heads() {
    let count=head_count();
    let extent=p.spread*select(1.0,0.68,drift()>0.0);
    let girth=number(n::GIRTH);
    let foot_colour=select(stem,mix(colour_at(n::RED_FOOT),stem,fade()),is(RYE));
    for(var i=0u;i<count;i++) {
        limb=leaf_count+i;
        let a=phase+f32(i)*TURN+0.59*(rand()-0.5);
        let side=radial(a);
        let foot=side*(number(n::ROOT)*extent*rand());
        var long=number(n::PANICLE)*(0.83+0.21*rand());
        var top=0.986;
        if i>0u {top=0.71+0.26*rand();}
        if is(FEATHER) {top*=0.69;}
        if buds() {
            long*=0.58;
            top*=0.81;
        }

        // The stem bends near its foot.
        let lean=extent*number(n::SPLAY)*sqrt(f32(i)/f32(count))*vary(0.75);
        var neck=foot+side*lean;
        neck.y=top-long;
        neck.x+=wind*neck.y;
        let joint=mix(foot,neck,0.22)+radial(a+1.0)*(0.052*p.spread);
        stalk(foot,joint,1.44*girth,foot_colour,5u,STEM);
        stalk(joint,neck,girth,stem,5u,STEM);

        // Leaves with sheaths around the stem. The last one of wood meadow-grass is level.
        let leaves=count_at(n::LEAVES);
        for(var j=0u;j<leaves;j++) {
            let t=0.12+0.73*(f32(j)+0.43*rand())/f32(leaves);
            let node=mix(joint,neck,t);
            stalk(mix(joint,neck,t-0.1),node,1.56*girth,0.84*stem,5u,STEM);
            let scale=(1.0-0.62*t)*vary(1.28);
            var rise=scale*number(n::LEAF_RISE)*vary(1.42);
            var arch=number(n::ARCH)*scale*vary(1.4)*number(n::LEAF_ARCH);
            if is(CLOUD) && j+1u==leaves {
                rise=0.006;
                arch=0.009;
            }
            let turned=a+PI*f32(j)+0.53*rand();
            leaf_blade(node,turned,extent*scale*number(n::LEAF_REACH),rise,arch,leaf*vary(0.75));
        }

        var axis=UP+side*(1.27*lean);
        axis.x+=wind;
        axis=unit(axis);
        attach(foot,neck+axis*long);
        let colour=select(petal_colour(),stem,buds())*vary(0.75);
        switch count_at(n::FORM) {
            case COMB,TOR,RYE:{spike(neck,axis,side,long,colour);}
            case BRUSH:{cylinder(neck,axis,long,colour);}
            case PENDANT:{nodding(neck,axis,side,long,colour);}
            case FEATHER:{awns(neck,axis,radial(phase+0.65*sin(f32(i))),long,colour);}
            default:{panicle(neck,axis,long,colour);}
        }
    }
}

fn grow_meadow_grass() {
    leaf_count=begin_layout();
    if leaf_count==0u {return;}
    leaf=leaf_colour();
    stem=mix(leaf,colour_at(n::PALE_STALK),0.36);
    ivory=mix(colour_at(n::IVORY),colour_at(n::STRAW),fade());
    wind=p.lean+drift();
    phase=rand()*TAU;
    grow_leaves();
    grow_heads();
    end_layout();
}
