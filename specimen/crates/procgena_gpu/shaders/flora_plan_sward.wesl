// Places the meadow grasses that share one habit: a tuft of leaves or a stand of leafy shoots,
// and stems with heads of seed. After ProcThreeTree 2.31.0, plants/meadow.js. See
// flora/LICENSE-TreeGen.
//
// This draws random numbers in the order of the original. The limbs are the leaves of the tuft,
// then the leafy shoots, then the flower stems.
import package::flora_common::p;
import package::surface::{PI, UP, unit};
import package::flora_plan_data as d;
import package::flora_plan_data::{word, number, colour_at, rand, vary, ray, around, stems};
import package::flora_plants_plan::{limb, attach, straight as rod, TAU, TURN, FLOWER, FLOWER_STALK};
import package::flora_plan_brush::{begin_layout, end_layout, tube, blade_with, Whim, count_at, on, power,
    leaf_colour, petal_colour, dry};
import package::flora_plan_grass::{head_count, lush};
import package::flora_plan_seeds::{Head, grow_seeds};
import package::flora_plan_values::sward as n;

// Forms, in the order of plan-swards.mjs.
const SILK=1u;
const FORKED=2u;
const BRUSH=3u;
const SPIKE=4u;
const BLUESTEM=5u;
const MAT_RUSH=6u;
fn is(form:u32) -> bool {return count_at(n::FORM)==form;}

var<private> leaf_count:u32;
var<private> shoot_count:u32;
var<private> leaf:vec3f;
var<private> seed:vec3f;
var<private> straw:vec3f;
var<private> spread:f32;
var<private> phase:f32;

// `i` times the golden angle, less all full turns, so that it is exact for any number of leaves.
fn golden(i:u32) -> f32 {return f32(i*1640531527u)*(TAU/4294967296.0);}

// A leaf that rises from `at` and bends over in the direction of the angle `a`.
fn plain_blade(at:vec3f,a:f32,length:f32,width:f32,rise:f32,arch:f32,colour:vec3f,shape:u32,starts:f32,torsion:f32) {
    blade_with(at,UP,ray(a),length,width,rise,arch,colour,shape,Whim(starts,torsion,false,vec3f(0.0)));
}

// The tuft ---------------------------------------------------------------------------------

// The point of a runner that creeps outwards from the middle, at its joint `node`.
fn creeper(bearing:f32,node:f32) -> vec3f {
    return ray(bearing+0.16*sin(1.7*node+bearing))*(0.073*node*spread);
}
// Where a leaf of a mat stands: on the joints of the runners, or anywhere between them.
fn mat_foot(i:u32,a:f32) -> vec3f {
    let bearing=f32(i%9u)*TURN;
    let node=f32((i/27u)%10u)+1.0;
    var foot:vec3f;
    if i%27u<9u {
        foot=creeper(bearing,node);
        if i<270u {tube(creeper(bearing,node-1.0),foot,0.004,0.0035,leaf,4u);}
    } else {
        foot=ray(golden(7u*i))*(0.76*spread*sqrt(rand()));
    }
    foot+=ray(a)*(0.02*spread*rand());
    foot.y=-0.02;
    return foot;
}

fn grow_leaves() {
    let stiff=on(n::STIFF);
    for(var i=0u;i<leaf_count;i++) {
        limb=i;
        let a=golden(i)+phase;
        let outer=sqrt((f32(i)+rand())/f32(leaf_count));
        var foot=ray(a)*(spread*outer*(0.05+0.15*rand())*number(n::ROOT));
        if on(n::CARPET) {foot=mat_foot(i,a);}

        // Low leaves hide the foot of the tuft and trail on the ground.
        let low=i%count_at(n::LOW)==2u;
        var age=power(outer,select(2.36,3.1,stiff));
        if low {age=0.93+0.07*rand();}
        var reach=spread*(0.04+power(outer,1.7)*(0.37+0.42*rand()));
        if low {reach*=0.45+0.55*rand();}
        var direction=ray(a+0.63*(rand()-0.5));
        direction.x+=number(n::PUSH)/max(0.21,reach);
        let rise=number(n::RISE)*(0.72+0.34*rand())*(1.0-age*select(number(n::UPRIGHT),0.96,low));
        var arch=number(n::ARCH)*outer*(0.54+0.74*rand());
        if low {arch*=0.35+0.5*rand();}

        // Old leaves are straw and roll up.
        let old=age>select(0.68,0.92,lush())+0.32*rand();
        var colour:vec3f;
        if old {colour=mix(leaf,straw,0.24+0.5*rand());} else {colour=mix(leaf,seed,0.057*rand());}
        colour*=vary(1.0);
        let half=number(n::SIZE)*(0.54+0.68*rand())*select(1.0,0.6,old);
        let torsion=(rand()-0.5)*select(1.71,0.67,stiff)*select(1.0,1.5,old);
        attach(foot,foot+direction*reach+UP*(rise+arch));
        blade_with(foot,UP,direction,reach,half,rise,arch,colour,word(n::LEAF),
            Whim(a,torsion,on(n::TINTED) && !low,seed));
    }
}

// Leafy shoots -----------------------------------------------------------------------------

const RUNNERS=7u;
// A point of the runner `k`, from 0 at its foot to 1 at its tip.
fn runner_at(k:f32,t:f32) -> vec3f {
    let a=phase+(k+0.32*sin(5.1*k))*TAU/f32(RUNNERS);
    let drift=0.2*sin(2.6*t+2.1*k)+0.05*sin(9.0*t+3.7*k);
    let start=sin(3.3*k);
    return ray(a+1.3)*(0.16*spread*(0.4+0.6*start*start))
        +ray(a)*((0.1+0.9*t)*spread*number(n::RUNNER)*(0.76+0.24*sin(7.3*k)))
        +ray(a+0.5*PI)*(drift*spread*t);
}
fn grow_runners(cane:vec3f) {
    let width=number(n::ROPES);
    for(var k=0u;k<RUNNERS;k++) {
        limb=leaf_count+k%shoot_count;
        // It lies on the ground, and dips under it here and there.
        var last:vec3f;
        for(var j=0u;j<=9u;j++) {
            let t=f32(j)/9.0;
            let at=runner_at(f32(k),t)+UP*(width*(0.35+0.6*sin(8.0*t+2.0*f32(k))));
            if j>0u {tube(last,at,width*(1.0-0.05*f32(j-1u)),width*(0.95-0.05*f32(j-1u)),0.9*cane,4u);}
            last=at;
        }
    }
}

// The curve of one shoot. It can leave its runner along the ground before it turns up, and
// always leans out at first.
struct Shoot {
    foot:vec3f, run:vec3f, out:vec3f,
    length:f32, tilt:f32,
    creeps:bool,
}
fn shoot_at(s:Shoot,t:f32) -> vec3f {
    let bend=select(0.0,1.0-exp(-7.0*t),s.creeps);
    let rise=t*(cos(s.tilt)+(1.0-cos(s.tilt))*0.6*t);
    return s.foot+s.run*(0.13*s.length*bend)-UP*(0.11*s.length*bend)
        +s.out*(s.length*sin(s.tilt)*t*(1.3-0.45*t))+UP*(s.length*rise);
}

// The shoot `i`, which leans towards the angle `heading`.
fn new_shoot(i:u32,heading:ptr<function,f32>) -> Shoot {
    let runs=on(n::RUNNER);
    let group=count_at(n::GROUP);
    let k=f32(i);
    var row=k/f32(shoot_count);
    if runs {row=f32(i/RUNNERS)/ceil(f32(shoot_count)/f32(RUNNERS));}

    // Several shoots share a joint where a runner carries tufts.
    var node=i;
    var place:f32;
    if group>0u {
        node=i/group;
        let wave=sin(4.3*f32(node));
        place=0.12+0.88*fract(0.618*f32(node)+0.13*wave*wave);
    } else {
        place=0.08+0.92*(1.0-row)*(0.8+0.2*rand());
    }

    var s:Shoot;
    s.creeps=runs && group==0u;
    *heading=phase+k*TURN;
    if runs {
        let runner=f32(node%RUNNERS);
        s.foot=runner_at(runner,place);
        s.run=unit(runner_at(runner,place+0.02)-s.foot);
        if group>0u {s.foot+=ray(k*TURN)*(0.035*spread*rand());}
        *heading+=2.4*rand();
    } else {
        let ring=number(n::SHOOT_ROOT)*sqrt((k+0.4)/f32(shoot_count));
        s.foot=ray(*heading)*(spread*ring*(0.7+0.3*rand()));
        *heading+=0.7*(rand()-0.5);
    }
    s.out=ray(*heading);
    s.length=mix(number(n::SHORTEST),number(n::LONGEST),rand());
    s.tilt=number(n::TILT)*(0.35+0.95*rand());
    return s;
}

const UPRIGHT_JOINTS=array<f32,6>(0.0,0.25,0.5,0.75,1.0,1.0);
const CREEPING_JOINTS=array<f32,6>(0.0,0.08,0.18,0.34,0.6,1.0);
fn grow_shoot(i:u32,cane:vec3f) {
    var heading:f32;
    let s=new_shoot(i,&heading);
    limb=leaf_count+i;
    attach(s.foot,shoot_at(s,1.0));

    // The stem.
    let girth=number(n::SHOOT_GIRTH);
    let shade=cane*vary(1.0);
    var upright=UPRIGHT_JOINTS;
    var creeping=CREEPING_JOINTS;
    for(var j=1u;j<=select(4u,5u,s.creeps);j++) {
        let a=select(upright[j-1u],creeping[j-1u],s.creeps);
        let b=select(upright[j],creeping[j],s.creeps);
        tube(shoot_at(s,a),shoot_at(s,b),girth*(1.0-0.52*a),girth*(1.0-0.52*b),shade,select(5u,4u,on(n::RUNNER)));
    }

    // Leaves in two ranks, or crowded at the tip in a fan.
    let fan=on(n::FANNED);
    let count=count_at(n::SHOOT_LEAVES);
    let first=number(n::LEAF_FROM);
    let side=heading+(rand()-0.5)*2.2+0.5*PI;
    for(var j=0u;j<count;j++) {
        var step=1.0;
        if !fan {step=0.5+0.4*rand();}
        let t=first+(1.0-first)*(f32(j)+step)/f32(count);
        let bearing=side+f32(j%2u)*PI+(rand()-0.5)*select(0.8,1.9,fan);
        let long=number(n::LEAF_LENGTH)*(0.72+0.4*rand())*(1.0-0.35*abs(2.0*t-1.1));
        let angle=number(n::LEAF_ANGLE)*(1.2-0.45*t)*(0.8+0.4*rand());

        var old=false;
        if t<0.34 {old=rand()<number(n::WITHERED) && !lush();}
        var colour:vec3f;
        if old {colour=mix(leaf,straw,0.6);} else {colour=mix(leaf,straw,0.06*rand());}
        colour*=vary(1.0)*number(n::LIGHT);
        let sink=number(n::LEAF_DROOP)*(0.7+0.6*rand());
        let half=number(n::LEAF_WIDTH)*(0.8+0.3*rand());
        let torsion=1.1*(rand()-0.5);
        plain_blade(shoot_at(s,t),bearing,long*sin(angle),half,long*(cos(angle)-0.62*sink),0.27*long*sink,colour,
            word(n::SHOOT_LEAF),bearing,torsion);
    }

    // The flower stems go on from the tip.
    let tip=shoot_at(s,1.0);
    stems.list[i].root=tip;
    stems.list[i].out=unit(tip-shoot_at(s,0.9));
}

fn grow_shoots() {
    if shoot_count==0u {return;}
    let cane=mix(leaf,straw,0.28);
    if on(n::RUNNER) {grow_runners(cane);}
    for(var i=0u;i<shoot_count;i++) {grow_shoot(i,cane);}
}

// Heads of seed ----------------------------------------------------------------------------

// A stem that curves into a head of `flora_plan_seeds`, the number `i` of `count`.
fn grow_head(i:u32,count:u32,a:f32) {
    let side=ray(a);
    var h:Head;
    h.side=side;
    h.length=number(n::HEAD_LENGTH)*(0.82+0.32*rand());
    let ring=0.1+0.9*sqrt((f32(i)+0.2)/f32(count));
    let lean=0.5*spread*number(n::LEAN)*ring*(0.8+0.4*rand());
    let sweep=number(n::SWEEP);
    h.axis=UP+side*(1.15*lean);
    h.axis.x+=3.0*sweep;
    h.axis=unit(h.axis);

    // The highest point of the bent head is at the height of the stem.
    let nod=number(n::NOD);
    var rise=0.0;
    for(var j=0u;j<=8u;j++) {
        let t=f32(j)/8.0;
        var branch=0.0;
        if t<=number(n::LAST) {
            branch=0.85*number(n::REACH)*(1.0-number(n::TAPER)*t)*max(0.0,cos(number(n::OPEN)));
        }
        rise=max(rise,h.axis.y*t*(1.0-0.3*nod*t)-0.62*nod*t*t*t+branch);
    }
    var tall=number(n::HIGHEST);
    if i>0u {tall=mix(number(n::LOWEST),tall,rand());}
    let crest=min(tall,1.0)-h.length*rise;

    // A stem on a leafy shoot goes on in the direction of the shoot.
    var foot:vec3f;
    var bend:vec3f;
    if shoot_count>0u {
        let top=stems.list[(2u*i+1u)*shoot_count/(2u*count)];
        foot=top.root;
        h.axis=unit(mix(h.axis,top.out,0.5));
        let half=max(0.03,crest-foot.y)/(top.out.y+h.axis.y);
        bend=foot+top.out*half;
        h.base=bend+h.axis*half;
    } else {
        foot=side*(0.15*spread*rand());
        h.base=foot+side*(0.6*lean);
        h.base.x+=sweep;
        h.base.y=max(foot.y+0.03,crest);
        bend=h.base-h.axis*(0.42*distance(foot,h.base));
    }
    attach(foot,h.base+h.axis*h.length);

    // The stem with its leaves.
    h.colour=mix(seed,leaf,number(n::GREEN))*vary(1.0);
    h.stem=mix(leaf,h.colour,0.4);
    let girth=min(0.0024,0.0016/sqrt(number(n::TALL)));
    var last=foot;
    for(var j=0u;j<3u;j++) {
        let at=curve(foot,bend,h.base,f32(j+1u)/3.0);
        tube(last,at,girth*(1.25-0.1*f32(j)),girth*(1.15-0.1*f32(j)),h.stem,3u);
        last=at;
    }
    let leaves=count_at(n::STEM_LEAVES);
    for(var j=0u;j<leaves;j++) {
        let t=0.3+0.4*(f32(j)+0.5*rand())/f32(leaves);
        let bearing=a+1.4+f32(j)*PI+rand();
        let long=0.13+0.1*rand();
        let colour=leaf*vary(1.0);
        plain_blade(curve(foot,bend,h.base,t),bearing,0.75*long,number(n::STEM_LEAF_WIDTH),0.35*long,0.3*long,colour,
            word(n::STEM_LEAF),0.0,rand()-0.5);
    }
    grow_seeds(h);
}
fn curve(a:vec3f,b:vec3f,c:vec3f,t:f32) -> vec3f {
    return a*((1.0-t)*(1.0-t))+b*(2.0*t*(1.0-t))+c*(t*t);
}

// The simpler heads. Each is on a straight axis from `base`.
struct Spike {base:vec3f, axis:vec3f, side:vec3f, length:f32, colour:vec3f, stem:vec3f, a:f32}

fn grow_simple_head(i:u32,count:u32,a:f32) {
    let push=number(n::PUSH);
    var h:Spike;
    h.a=a;
    h.side=ray(a);
    let foot=h.side*(0.19*spread*rand());
    h.length=number(n::PANICLE)*(0.81+0.31*rand());
    let lean=select(0.58,0.34,on(n::STIFF))*spread*(0.1+0.9*sqrt((f32(i)+0.2)/f32(count)));
    var tall:f32;
    if is(MAT_RUSH) {
        tall=0.48+0.345*rand();
    } else if is(SILK) {
        tall=0.61+0.39*rand()-0.37*lean;
    } else {
        tall=0.77+0.211*rand();
    }
    h.colour=seed*vary(1.0);
    h.stem=mix(leaf,h.colour,0.41);

    h.base=foot+h.side*(0.74*lean)+vec3f(push,tall-h.length,0.0);
    h.axis=UP+h.side*(1.6*lean);
    h.axis.x+=select(push,2.5*push+0.61*lean,is(SILK));
    h.axis=unit(h.axis);
    let top=h.base+h.axis*h.length;
    attach(foot,top);

    let girth=select(0.0023,0.0011,is(SILK));
    tube(foot,h.base,1.2*girth,girth,h.stem,4u);
    switch count_at(n::FORM) {
        case MAT_RUSH:{
            rod(h.base,top,0.0034,0.0012,h.stem,5u,FLOWER_STALK);
            grow_clusters(h);
        }
        case BLUESTEM:{
            rod(h.base,top,0.0019,0.00067,h.colour,4u,FLOWER_STALK);
            grow_racemes(h);
        }
        default:{
            rod(h.base,top,girth,0.36*girth,h.colour,4u,FLOWER_STALK);
            switch count_at(n::FORM) {
                case BRUSH,SPIKE:{grow_spike(h);}
                case FORKED:{grow_forks(h);}
                default:{grow_plume(h);}
            }
        }
    }
}

// Small clusters at spaced nodes, each with a pointed bract below it.
fn grow_clusters(h:Spike) {
    for(var j=0u;j<7u;j++) {
        let node=h.base+h.axis*(h.length*f32(j)/7.0);
        let bearing=f32(j)*TURN+h.a;
        rod(node,node+around(h.axis,bearing)*0.023+h.axis*0.058,0.0047,0.00025,h.stem,4u,FLOWER);
        for(var k=0u;k<8u;k++) {
            let out=0.009+0.009*rand();
            let up=0.009+0.017*rand();
            let end=node+around(h.axis,bearing+f32(k)*TURN)*out+h.axis*up;
            rod(node,end,0.0042,0.0029,h.colour,5u,FLOWER);
        }
    }
}

// Short, separate racemes with pale hairs.
fn grow_racemes(h:Spike) {
    let pale=mix(h.colour,colour_at(n::BLOOM),0.62);
    for(var j=0u;j<6u;j++) {
        let node=h.base+h.axis*(h.length*0.156*f32(j));
        let tip=node+around(h.axis,TURN*f32(j))*0.023+h.axis*0.081;
        rod(node,tip,0.0022,0.00042,h.colour,4u,FLOWER);
        for(var k=0u;k<9u;k++) {
            let root=mix(node,tip,f32(k)/10.0);
            let end=root+around(h.axis,f32(k)*TURN)*0.0073+h.axis*0.023;
            rod(root,end,0.00116,0.00027,pale,3u,FLOWER);
        }
    }
}

// Bristles close to the axis, all around it. They are longer and end in a hair on a plume.
fn grow_spike(h:Spike) {
    let plume=is(BRUSH);
    let count=select(39u,112u,plume);
    for(var j=0u;j<count;j++) {
        let t=f32(j)/f32(count);
        let start=h.base+h.axis*(h.length*t);
        let width=select(0.008,0.023,plume)*(0.56+0.45*sin(PI*t))*(1.0-0.62*power(t,5.0));
        let out=width*vary(1.0);
        let end=start+around(h.axis,f32(j)*TURN)*out+h.axis*(0.026*vary(1.0));
        rod(start,end,select(0.003,0.0036,plume),0.00049,h.colour,3u,FLOWER);
        if plume {rod(end,end+0.47*(end-start),0.00093,0.00016,h.colour,3u,FLOWER);}
    }
}

// Sheaths on bent stalks at spaced nodes, with dark awns that bend too.
fn grow_forks(h:Spike) {
    let black=0.26*h.colour;
    for(var k=0u;k<6u;k++) {
        let node=h.base+h.axis*(h.length*f32(k)/6.0);
        let dir=around(h.axis,f32(k)*TURN);
        let elbow=node+dir*(0.044*vary(1.0))+h.axis*0.035;
        rod(node,elbow,0.003,0.0015,h.stem,3u,FLOWER_STALK);
        for(var b=0u;b<5u;b++) {
            let out=0.022*vary(1.0);
            let tip=elbow+around(h.axis,f32(b)*TURN)*out+h.axis*(0.049*vary(1.0));
            rod(elbow,tip,0.0064,0.0009,h.colour,4u,FLOWER);
            let knee=tip+dir*0.016+h.axis*0.017;
            rod(tip,knee,0.0012,0.00061,black,3u,FLOWER);
            rod(knee,knee+h.axis*0.032,0.00062,0.00018,black,3u,FLOWER);
        }
    }
}

// Thin branches with a few fine hairs.
fn grow_plume(h:Spike) {
    let silk=is(SILK);
    let count=select(9u,14u,silk);
    for(var j=0u;j<count;j++) {
        let t=f32(j)/f32(count);
        let start=h.base+h.axis*(0.89*h.length*t);
        let width=h.length*select(0.124,0.156,silk)*(1.0-0.72*t)*vary(1.0);
        let branch=around(h.axis,TURN*f32(j))*width+h.axis*(h.length*(1.0-t)*select(0.41,0.91,silk));
        let colour=h.colour*vary(1.0);
        rod(start,start+branch,0.00119,0.00054,colour,3u,FLOWER);
        for(var k=0u;k<5u;k++) {
            let node=start+branch*(0.18+0.79*rand());
            let out=0.011*vary(1.0);
            let up=select(0.024,0.072,silk)*vary(1.0);
            rod(node,node+around(h.axis,TURN*f32(k))*out+h.axis*up,0.00196,0.00022,colour,3u,FLOWER);
        }
    }
}

fn grow_sward() {
    leaf_count=begin_layout();
    shoot_count=word(d::PLANT_SHOOTS);
    if leaf_count+shoot_count==0u {return;}
    straw=colour_at(n::STRAW);
    leaf=mix(leaf_colour(),straw,select(0.0,0.84,dry()));
    seed=mix(petal_colour(),straw,select(0.0,0.62,dry()));
    spread=number(d::PLANT_SPREAD);
    phase=TAU*rand();

    grow_leaves();
    grow_shoots();
    let count=head_count();
    for(var i=0u;i<count;i++) {
        limb=leaf_count+shoot_count+i;
        let a=phase+TURN*f32(i);
        if on(n::HEAD) {grow_head(i,count,a);} else {grow_simple_head(i,count,a);}
    }
    end_layout();
}
