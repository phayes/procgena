// Places the herbs of `flora_plan_herbs`, and some others, as they look on a day of the year:
// first leaves, rosettes, buds, flowers, seed heads and dry stems. `flora_plan_dated_heads` has
// their flowers and fruit, and `flora_plan_dated_woods` the plants of the forest floor and of
// ponds. After ProcThreeTree 2.31.0, plants/herb.js. See flora/LICENSE-TreeGen.
//
// This draws random numbers in the same order as ProcThreeTree, so that equal seeds give equal
// plants. Lengths are in metres on a plant of catalogue height.
import package::flora_common::p;
import package::surface::{PI, UP, unit};
import package::flora_plan_data as d;
import package::flora_plan_data::{word, number, colour_at, rand, ray, Piece, Sample};
import package::flora_plan_brush::{begin_layout, end_layout, begin_stem, wind, tube, bead, blade, blade_twisted, own_in,
    Own, count_at, on, power, leaf_colour, petal_colour};
import package::flora_plan_own::FOLDED_LEAF;
import package::flora_plan_compass::compass_leaf;
import package::flora_plan_season::{MARSH, day, is_open, resting, showing, spent, leafless, metre, grow_remains};
import package::flora_plan_herb_heads::{PHLOX, SMOKE, ONION, AXILLARY, Top, top_at, golden, tall, twig, green_twig, ball,
    beside, is};
import package::flora_plan_herbs::{MOUND, LOW, PANICLE, JUNE, STRAP, DIVIDED, Leaf, grow_leaf, divided_leaf, grow_tuft,
    grow_june_head, grow_fountain};
import package::flora_plan_dated_heads::{begin_heads, grow_dated_top, grow_dated_crown, grow_dated_head};
import package::flora_plan_dated_woods::{grow_dated_understory, grow_dated_grove, grow_marsh};
import package::flora_plan_values::herbs as n;

// Leaves -----------------------------------------------------------------------------------

// Kinds of leaves that only plants with a day have, in the order of plan-herbs.mjs.
const LOBED=7u;
const COMPASS=8u;
const CUP=9u;

fn plain(s:Leaf,length:f32,rise:f32,arch:f32) {
    blade(s.at,UP,ray(s.a),length,s.width,rise,arch,s.colour,word(n::LEAF));
}

// A leaf with a fold along its middle, which shows the picture of a leaf. It grows along `dir`,
// and `side` is square to that.
const FOLDED_ROWS=10u;
const FOLDED_COLUMNS=4u;
fn grow_folded_leaf(foot:vec3f,dir:vec3f,side:vec3f,length:f32,half:f32,colour:vec3f) {
    own_in(FOLDED_LEAF,FOLDED_ROWS,FOLDED_COLUMNS,0u,Own(vec4f(foot,length),vec4f(dir,half),vec4f(side,0.0),
        vec4f(0.0),colour,vec3f(0.0),0.0));
}
fn folded_leaf(q:Piece,row:u32,column:u32) -> Sample {
    let t=f32(row)/f32(FOLDED_ROWS);
    let u=f32(column)/f32(FOLDED_COLUMNS);
    let x=2.0*u-1.0;
    let rise=0.19*q.b.w*abs(x)+0.068*q.a.w*sin(PI*t);
    let pos=q.a.xyz+q.b.xyz*(q.a.w*t)+q.c.xyz*(x*q.b.w)+unit(cross(q.c.xyz,q.b.xyz))*rise;
    return Sample(pos,(vec2f(0.008,0.12)+vec2f(0.984,0.86)*vec2f(u,t)-0.055)/0.89,q.colour);
}

// Lobes that spread from the end of a stalk. In a rosette, the outer leaves are lower.
fn lobed_leaf(s:Leaf,basal:bool) {
    var hub:vec3f;
    if basal {
        let tier=rand();
        hub=beside(s.at,s.a,s.length*(2.7-1.7*tier),tall()*(0.1+0.66*tier));
    } else {
        hub=beside(s.at,s.a,0.96*s.length,s.length*(2.6+1.7*rand()));
    }
    green_twig(s.at,hub,0.0014);
    if on(n::PICTURED) {
        let dir=ray(s.a)+UP*0.14;
        grow_folded_leaf(hub-dir*(0.74*s.length),dir,ray(s.a+0.5*PI),2.0*s.length,1.08*s.length,s.colour);
        return;
    }
    let count=count_at(n::PAIRS);
    for(var k=0u;k<count;k++) {
        let a=s.a+1.05*(f32(k)-0.5*f32(count-1u));
        blade(hub,UP,ray(a),s.length,s.width,0.13*s.length,0.12*s.length,s.colour,word(n::LEAF));
    }
}

fn compass_plant_leaf(s:Leaf,basal:bool) {
    if basal {
        let size=(0.44+0.16*rand())*min(2.9,metre());
        compass_leaf(s.at,ray(s.a),size,0.23*size,0.24+0.92*rand(),s.colour);
        return;
    }
    let size=s.length*(1.0-0.63*s.t);
    compass_leaf(s.at,ray(s.a),size,0.23*size,1.12,s.colour);
}

// The leaf of a milkweed, which droops and has a pale rib.
fn drooping_leaf(s:Leaf) {
    let rise=s.length*(0.28*s.t-0.22+0.26*(rand()-0.5));
    if on(n::PICTURED) {
        // It is also turned a little around its middle.
        let dir=ray(s.a)+UP*(rise/s.length);
        let flat_side=ray(s.a+0.5*PI);
        let turn=0.42*(rand()-0.5);
        let side=flat_side*cos(turn)+cross(unit(dir),flat_side)*sin(turn);
        green_twig(s.at,s.at+dir*(0.103*s.length),0.0027);
        grow_folded_leaf(s.at,dir,side,s.length,s.width,s.colour);
        return;
    }
    blade_twisted(s.at,UP,ray(s.a),s.length,s.width,rise,0.11*s.length,s.colour,word(n::LEAF),1.45*(rand()-0.5));
    blade(s.at,UP,ray(s.a),0.96*s.length,0.00095,0.96*rise+0.004,0.107*s.length,1.75*s.colour,word(n::RIB));
}

fn grow_dated_leaf(s:Leaf,basal:bool,first:bool) {
    switch count_at(n::LEAF_KIND) {
        case STRAP:{
            let length=s.length*(0.27+0.58*rand());
            let rise=s.length*(0.52+0.45*rand());
            plain(s,length,rise,0.37*s.length);
        }
        case CUP:{
            if first {tube(s.at,s.at+UP*0.036,0.014,0.044,s.colour,10u);}
            plain(s,s.length,s.length*(0.19+0.3*rand()),0.19*s.length);
        }
        case DIVIDED:{divided_leaf(s,select(0.7,0.21,on(n::CONED)));}
        case LOBED:{lobed_leaf(s,basal);}
        case COMPASS:{compass_plant_leaf(s,basal);}
        default:{
            if is(AXILLARY) {drooping_leaf(s);} else {grow_leaf(s,basal,first);}
        }
    }
}

// Leaves at `nodes` places along `stem`, or a rosette at its foot if `basal`.
struct Foliage {stem:Top, nodes:u32, scale:f32, basal:bool}
// A rosette without a stem.
fn rosette(at:vec3f,a:f32,leaves:u32,scale:f32) -> Foliage {return Foliage(Top(at,at,a),leaves,scale,true);}

fn grow_dated_foliage(foliage:Foliage) {
    if leafless() {return;}
    let s=foliage.stem;
    let nodes=foliage.nodes;
    let scale=foliage.scale;
    let basal=foliage.basal;
    let each=select(count_at(n::EACH),1u,basal);
    let milkweed=is(AXILLARY);
    // The leaves of a milkweed unfold ahead of its stem.
    let grown=scale*select(1.0,min(3.0,power(metre(),0.72)),milkweed);
    for(var i=0u;i<nodes;i++) {
        let t=f32(i)/f32(nodes);
        let at=top_at(s,select(mix(number(n::LOW),number(n::HIGH),t),0.02,basal));
        for(var j=0u;j<each;j++) {
            let a=s.a+select(golden(i),0.5*PI*f32(i),each==2u)+f32(j)*2.0*PI/f32(each);
            let size=grown*(0.9+0.17*rand())*(1.0-select(number(n::TAPER)*t*t,0.0,basal));
            let colour=leaf_colour()*(0.76+0.53*rand());
            let leaf=Leaf(at,a,number(n::LEAF_LENGTH)*size,0.5*number(n::LEAF_SPAN)*size,colour,t,scale);
            grow_dated_leaf(leaf,basal,j==0u);
            if milkweed && showing() && j==0u && i+3u>=nodes {
                let end=beside(at,a,0.174,0.065);
                green_twig(at,end,0.0025);
                grow_dated_head(end,number(n::RADIUS));
            }
        }
    }
}

// The large leaves of a prairie dock, which are out before its stems.
fn grow_dock_leaves(phase:f32) {
    let size=min(1.12,p.height/0.59)*metre();
    let leaf=leaf_colour();
    for(var j=0u;j<11u;j++) {
        let a=phase+golden(j);
        let tier=f32(j)/11.0;
        let foot=beside(vec3f(0.0),a,0.08+0.17*tier,0.29-0.07*tier)*size;
        tube(vec3f(0.0),foot,0.007*size,0.004*size,leaf,5u);
        blade(foot,UP,ray(a),(0.08+0.28*tier)*size,(0.162+0.019*sin(f32(j)))*size,(0.56-0.09*tier)*size,0.046*size,
            leaf*(0.84+0.32*tier),word(n::BASAL));
    }
}

// Shoots -----------------------------------------------------------------------------------

// Draws a stem or a side branch, and returns the leaves it has.
fn grow_dated_shoot(s:Top,side:bool) -> Foliage {
    let bare=Foliage(s,0u,1.0,false);
    let r=number(n::GIRTH)*select(1.0,number(n::SIDE_GIRTH),side);
    twig(s.start,s.end,r,select(leaf_colour(),colour_at(n::STALK),on(n::TINTED)));
    if on(n::CAPPED) && showing() {ball(s.end,UP,0.011,0.009,leaf_colour());}
    if on(n::SPOTTED) {
        for(var k=0u;k<90u;k++) {
            let t=f32(k)/90.0;
            bead(top_at(s,t)+ray(golden(k))*(r*(1.0-0.26*t)),UP,0.46*r,0.85*r,colour_at(n::SPOT),4u,2u);
        }
    }

    let kind=count_at(n::LEAF_KIND);
    if kind==CUP {
        // Pairs of leaves that hold water where they meet. They fall in October.
        if side || resting() || day()>=289.0 {return bare;}
        for(var i=1u;i<=count_at(n::NODES);i++) {
            for(var j=-1.0;j<=1.0;j+=2.0) {
                blade(top_at(s,0.11*f32(i)),UP,ray(s.a+1.571*(f32(i)+j)),0.34,0.113,0.085,-0.034,leaf_colour(),word(n::SPARE));
            }
        }
        return bare;
    }
    let basal=on(n::BASAL_ONLY);
    if on(n::TALL_LEAF) || (side && basal) {return bare;}
    let leafy=Top(s.start,top_at(s,1.0-number(n::SPIKE)),s.a);
    var nodes=count_at(select(n::NODES,n::SIDE_NODES,side));
    if is(AXILLARY) {nodes=select(select(9u,5u,p.height<0.7),3u,p.height<0.26);}
    return Foliage(leafy,nodes,select(1.0,number(n::SIDE_SCALE),side),basal);
}

// The parts of a plant with leafy shoots, in the order they are drawn. Each has at most one set
// of leaves and one crown of flowers, so that the long code for these is needed only once: the
// Metal compiler repeats it for every call.
const RUNNER=0u;
const GROUND=1u;
const STEM=2u;
const MIDDLE=3u;
const FOOT=4u;
const HEAD=5u;
// Side branches, and after the last one the crown of the stem.
const BRANCHES=6u;

// Whether spring has only brought leaves on the ground, and which.
struct Sprout {alone:bool, leaves:Foliage}
fn sprout(base:vec3f,a:f32) -> Sprout {
    if on(n::ROSETTED) {return Sprout(true,rosette(base,a,10u,select(4.2,1.0,is(SMOKE))));}
    if !showing() && is(ONION) {return Sprout(true,rosette(base,a,count_at(n::NODES),1.0));}
    if !showing() && on(n::CONED) && !resting() && day()<139.0 {return Sprout(true,rosette(base,a,9u,3.4));}
    return Sprout(false,rosette(base,a,select(0u,18u,on(n::WAND) && !resting()),1.25));
}

// The side branch `j` of the stem `s`.
fn side_branch(s:Top,j:u32,branches:u32) -> Top {
    let t=f32(j)/f32(branches);
    let a=s.a+golden(j);
    let drop=number(n::SAG)+number(n::SAG_MORE)*rand();
    let tip=beside(s.end,a,number(n::REACH)*(1.0-0.52*t),-tall()*(1.0-t)*drop);
    return Top(top_at(s,select(0.49+0.4*t,0.31+0.58*t,on(n::BUSHY))),tip,a);
}

// The stem `i` of a plant with leafy shoots.
fn grow_stem_on_day(i:u32,base:vec3f,end:vec3f,a:f32,phase:f32) {
    let branches=count_at(n::BRANCHES);
    var stem=Top(base,end,a);
    for(var step=0u;step<=BRANCHES+branches;step++) {
        var leaves=Foliage(stem,0u,1.0,false);
        var crowned=stem;
        var crown=false;
        var last=false;
        switch step {
            case RUNNER:{
                if is(PHLOX) {
                    // A runner without flowers.
                    let tip=beside(base,a,0.12+0.07*rand(),0.026);
                    green_twig(base,tip,0.0016);
                    leaves=Foliage(Top(base,tip,a),5u,0.89,false);
                    last=on(n::RUNNERS);
                }
            }
            case GROUND:{
                if is(PHLOX) {stem.end+=ray(a+1.57)*(0.11*(rand()-0.5));}
                let ground=sprout(base,a);
                leaves=ground.leaves;
                last=ground.alone;
                if on(n::TALL_LEAF) && !on(n::ROSETTED) && !resting() {
                    if i==0u {grow_dock_leaves(phase);}
                    let bolt=saturate((day()-157.0)/52.0);
                    if bolt==0.0 {return;}
                    stem.end.y*=bolt;
                }
                if on(n::SLIM) {stem.end.y*=1.09;}
            }
            case STEM:{leaves=grow_dated_shoot(stem,false);}
            case MIDDLE:{
                if count_at(n::LEAF_KIND)==LOBED {
                    leaves=Foliage(Top(top_at(stem,0.38),top_at(stem,0.6),a),2u,0.58,false);
                }
            }
            case FOOT:{
                let early=on(n::EARLY_FOOT) && day()<180.0;
                leaves=Foliage(stem,count_at(n::FOOT),number(select(n::FOOT_SCALE,n::EARLY_FOOT,early)),true);
            }
            case HEAD:{
                // Stems that still stand in winter keep their branches.
                if !showing() && !(resting() && branches>0u) && !on(n::CAPPED) {return;}
                last=grow_dated_top(stem);
            }
            default:{
                let j=step-BRANCHES;
                crown=showing();
                if j<branches {
                    crowned=side_branch(stem,j,branches);
                    leaves=grow_dated_shoot(crowned,true);
                }
            }
        }
        grow_dated_foliage(leaves);
        if crown {grow_dated_crown(crowned);}
        if last {return;}
    }
}

// Tufts ------------------------------------------------------------------------------------

// The crown that old sheaths have raised, with leaves that bend back to the ground.
fn grow_dated_mound(i:u32,phase:f32) {
    let straw=colour_at(n::STRAW);
    let a=phase+golden(i);
    let out=ray(a);
    let layer=sqrt(rand());
    let foot=out*((0.095+0.06*rand())*layer);
    let crown=foot+UP*(0.22-0.09*layer+0.07*rand())+out*(0.03*layer);
    if layer>0.78 {
        let length=0.06+0.12*rand();
        blade(crown,UP,out,length,0.005,-crown.y,0.04,straw*(0.6+rand()),word(n::SPARE));
    }
    tube(foot,crown,0.013,0.008,straw*(0.45+0.65*rand()),4u);

    let reach=0.055+layer*(0.19+0.17*rand());
    let turned=a+0.42*rand();
    let rise=0.49-0.59*layer*layer+0.12*(rand()-0.5);
    begin_stem(i,foot,crown+ray(turned)*reach+UP*(rise+0.1));
    blade(crown,UP,ray(turned),reach,0.003,rise,0.12+0.21*layer,leaf_colour()*(0.68+0.75*rand()),word(n::LEAF));

    if !showing() || i%select(29u,87u,on(n::SPENT_STEMS))!=0u {return;}
    var tip=crown+out*(0.19*rand());
    tip.y=tall()-0.115*rand();
    green_twig(crown,tip,0.0016);
    for(var k=0u;k<3u;k++) {
        let below=select(select(0.092,0.056,k==1u),0.0,k==0u);
        bead(mix(tip,crown,below/(tip.y-crown.y)),UP,0.004,0.019,0.56*petal_colour(),6u,4u);
    }
}

// The leaf `i` of a tuft, and on some also a flower stem. `f` is 0 in the middle and grows
// outwards, and `bend` is how far this stem has fallen over.
fn grow_dated_tuft(i:u32,base:vec3f,end:vec3f,a:f32,f:f32,spread:f32,bend:f32) {
    let leaf=leaf_colour();
    let tips=petal_colour();
    let height=tall();
    let shape=word(n::LEAF);
    let flowers=showing() && i%count_at(n::NTH)==0u;
    switch count_at(n::FORM) {
        case JUNE:{
            // The leaves are blue with wax until winter.
            var colour=leaf*(0.85+0.28*rand());
            if !resting() {colour.z+=0.29*colour.y;}
            blade(base,UP,ray(a),0.26*spread,0.0018,height*(0.31-0.17*f),0.055*height,colour,shape);
            if flowers {
                green_twig(base,end,0.0012);
                grow_june_head(base,end,0.827,mix(tips,colour,select(0.24,0.13,spent())));
            }
        }
        case PANICLE:{grow_tuft(i,base,end,a,f,spread,flowers);}
        case LOW:{
            if is_open() && i%count_at(n::NTH)==0u {
                green_twig(base,end,0.0008);
                ball(end,UP,0.0034,0.013,tips);
            }
            let reach=height*p.spread*(0.12+0.4*rand());
            let rise=height*(0.2+0.42*rand()-0.3*f);
            let arch=height*(0.2+0.3*rand());
            let colour=select(tips,leaf,i%5u!=0u)*(0.62+0.89*rand());
            blade(base,UP,ray(a),reach,0.5*number(n::LEAF_SPAN),rise,arch,colour,shape);
        }
        default:{
            let long=height*(0.78+0.21*rand());
            let rise=long*(1.0-0.76*bend)*(0.5-0.45*f*f+0.09*rand());
            let colour=select(tips,leaf,i%12u!=0u)*(0.65+0.72*rand());
            blade_twisted(base,UP,ray(a),0.47*spread,0.5*number(n::LEAF_SPAN),rise,long*(1.0-0.74*bend)*(0.22+0.21*f),colour,
                shape,2.0*rand());
            let step=u32(ceil(0.56*number(n::PANICLE_STEP)));
            if showing() && i%max(18u,step)==0u {grow_fountain(base,a,spread,height*(1.0-0.65*bend));}
        }
    }
}

// The plant --------------------------------------------------------------------------------

// Leaves in whorls all the way up, and flat heads of small flowers on short stalks.
fn grow_dated_milkweed(i:u32,count:u32,phase:f32) {
    let a=phase+golden(i);
    let root=ray(a)*(0.36*number(d::PLANT_SPREAD)*sqrt(f32(i)/f32(count)));
    var top=root+ray(a)*(0.11*rand());
    top.y=tall();
    if i>0u {top.y*=0.56+0.48*rand();}
    begin_stem(i,root,top);
    green_twig(root,top,number(n::GIRTH));

    let each=count_at(n::EACH);
    let nodes=select(count_at(n::NODES),0u,resting());
    for(var j=0u;j<nodes;j++) {
        let t=(f32(j)+0.5)/f32(nodes);
        for(var k=0u;k<each;k++) {
            let length=number(n::LEAF_LENGTH)*(0.6+0.5*rand())*(1.0-0.46*t*t*t*t);
            let rise=length*(t-0.5+0.42*rand());
            blade(mix(root,top,t),UP,ray(a+golden(j)+f32(k)*6.28/f32(each)),length,0.5*number(n::LEAF_SPAN),rise,0.012,
                leaf_colour()*(0.74+0.55*rand()),word(n::LEAF));
        }
    }
    if !showing() {return;}

    let florets=count_at(n::FLORETS);
    for(var j=0u;j<select(3u,2u,i>0u);j++) {
        let at=mix(root,top,1.0-0.115*f32(j));
        let hub=beside(at,a+golden(j),select(0.006,0.043,j>0u),0.018);
        green_twig(at,hub,0.001);
        if !is_open() {
            grow_dated_head(hub,number(n::RADIUS));
            continue;
        }
        for(var k=0u;k<florets;k++) {
            let r=sqrt(f32(k)/f32(florets));
            let floret=beside(hub,golden(k),1.4*number(n::RADIUS)*r,0.019-0.011*r*r);
            green_twig(hub,floret,0.00036);
            bead(floret,UP,0.007,0.0039,select(colour_at(n::GREEN),petal_colour(),k%4u!=0u),5u,3u);
        }
    }
}

// Draws what is left of last year. Returns the number of this year's stems.
fn begin_day() -> u32 {
    let count=begin_layout();
    if count==0u {return 0u;}
    begin_stem(0u,vec3f(0.0),UP*tall());
    return select(count,0u,grow_remains());
}

// Where the stem `i` of `count` starts and ends. `f` is 0 in the middle and grows outwards.
struct Place {base:vec3f, end:vec3f, a:f32, f:f32, spread:f32}
fn place_stem(i:u32,count:u32,phase:f32) -> Place {
    let a=golden(i)+phase+0.24*rand();
    let f=sqrt(f32(i)/f32(count));
    let spread=tall()*p.spread*f;
    let base=ray(a)*(spread*number(n::ROOT));
    var end=beside(base,a,spread*number(n::SPLAY),tall()*(0.96-f*number(n::UNEVEN)*rand()));
    end.x+=tall()*(p.lean+wind());
    begin_stem(i,base,end);
    return Place(base,end,a,f,spread);
}

// Each of the functions below places the plants of some habits. They are separate because one
// for all takes the Metal compiler many minutes. `plans.rs` picks one by the habit.

fn grow_dated_herbs() {
    let count=begin_day();
    if count>0u {
        let phase=6.28*rand();
        begin_heads(phase);
        for(var i=0u;i<count;i++) {
            let s=place_stem(i,count,phase);
            grow_stem_on_day(i,s.base,s.end,s.a,phase);
        }
    }
    end_layout();
}

fn grow_dated_milkweeds() {
    let count=begin_day();
    if count>0u {
        let phase=6.28*rand();
        begin_heads(phase);
        for(var i=0u;i<count;i++) {grow_dated_milkweed(i,count,phase);}
    }
    end_layout();
}

fn grow_dated_tufts() {
    let count=begin_day();
    if count>0u {
        let phase=6.28*rand();
        for(var i=0u;i<count;i++) {
            if is(MOUND) {
                grow_dated_mound(i,phase);
                continue;
            }
            // The outer blades fall over first, and each by another distance.
            let s=place_stem(i,count,phase);
            let lodging=number(n::LODGING);
            // The steps are of 31 less five whole turns, because large angles lose digits.
            let step=-0.415926536;
            let bend=min(1.28,lodging)*(0.5+0.28*sin(f32(i)*step+phase)+0.22*cos(s.a));
            var end=s.end;
            end.y*=1.0-bend*(0.17+0.39*s.f);
            if lodging>0.0 {end+=ray(s.a)*(0.13*tall()*bend);}
            grow_dated_tuft(i,s.base,end,s.a,s.f,s.spread,bend);
        }
    }
    end_layout();
}

fn grow_dated_understories() {
    let count=begin_day();
    if count>0u {grow_dated_understory(count,6.28*rand());}
    end_layout();
}

fn grow_dated_groves() {
    let count=begin_day();
    if count>0u {
        let phase=6.28*rand();
        if count_at(n::HABIT)==MARSH {
            grow_marsh(phase);
        } else {
            for(var i=0u;i<count;i++) {
                let s=place_stem(i,count,phase);
                grow_dated_grove(i,s.base,s.end,s.a);
            }
        }
    }
    end_layout();
}
