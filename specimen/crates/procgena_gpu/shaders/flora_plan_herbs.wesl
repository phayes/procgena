// Places meadow, prairie and woodland herbs: shoots with leaves and side branches, and tufts of
// grass-like leaves. `flora_plan_herb_heads` has their flowers, and `flora_plan_shade_herbs` the
// plants of the forest floor. After ProcThreeTree 2.31.0, plants/herb.js. See
// flora/LICENSE-TreeGen.
//
// This draws random numbers in the same order as ProcThreeTree, so that equal seeds give equal
// plants. Lengths are in metres on a plant of catalogue height.
import package::flora_common::p;
import package::surface::{PI, UP, unit};
import package::flora_plan_data as d;
import package::flora_plan_data::{word, number, colour_at, rand, ray};
import package::flora_plants_plan::{FLOWER, FLOWER_STALK};
import package::flora_plan_brush::{begin_layout, end_layout, begin_stem, wind, tube, bead, blade, blade_twisted,
    count_at, on, power, leaf_colour, petal_colour};
import package::flora_plan_grass::{strip2, strip3};
import package::flora_plan_herb_heads::{PHLOX, SENNA, Top, top_at, grow_top, grow_crown, golden,
    tall, twig, green_twig, ball, beside, is};
import package::flora_plan_shade_herbs::{grow_understory, grow_ginger};
import package::flora_plan_values::herbs as n;

// Habits, in the order of plan-herbs.mjs.
const TUFT=1u;
const UNDERSTORY=2u;
const MILKWEED=3u;
const GINGER=4u;

// Leaves -----------------------------------------------------------------------------------

// Kinds of leaves, in the same order.
const STRAP=1u;
const PINNATE=2u;
const FERNY=3u;
const DIVIDED=4u;
const LEAFLETS=5u;
const ARCHED=6u;

// A leaf that starts at `at` in the direction of the angle `a`.
struct Leaf {
    at:vec3f, a:f32,
    length:f32,
    // Half the width.
    width:f32,
    colour:vec3f,
    // Where on the stem it is, and how large it is compared with the first one.
    t:f32, scale:f32,
}
fn plain(at:vec3f,a:f32,length:f32,width:f32,rise:f32,arch:f32,colour:vec3f,shape:u32) {
    blade(at,UP,ray(a),length,width,rise,arch,colour,shape);
}

fn strap_leaf(s:Leaf) {
    let dock=on(n::TALL_LEAF);
    var foot=s.at;
    if dock {
        foot=beside(s.at,s.a,0.08,0.18);
        green_twig(s.at,foot,0.005);
    }
    let length=s.length*(0.27+0.58*rand());
    let rise=s.length*(0.52+0.45*rand());
    plain(foot,s.a,length,s.width,rise,s.length*select(0.25,0.08,dock),s.colour,word(n::LEAF));
}

fn pinnate_leaf(s:Leaf) {
    let tip=beside(s.at,s.a,s.length,0.29*s.length);
    green_twig(s.at,tip,select(0.0006,0.0014,is(SENNA)));
    let pairs=count_at(n::PAIRS);
    for(var k=1u;k<=pairs;k++) {
        for(var side=-1.0;side<=1.0;side+=2.0) {
            plain(mix(s.at,tip,f32(k)/f32(pairs)),s.a+1.06*side,0.29*s.length,s.width,0.08*s.length,0.04*s.length,
                s.colour,word(n::LEAF));
        }
    }
}

// A fern-like leaf that arches above the crown. Its leaflets are toothed.
fn ferny_leaf(s:Leaf) {
    let lift=0.25+0.58*rand();
    let count=count_at(n::PAIRS);
    var last=s.at;
    for(var k=1u;k<=count;k++) {
        let u=f32(k)/f32(count);
        let next=ferny_point(s,lift,u);
        green_twig(last,next,0.001);
        for(var side=-1.0;side<=1.0;side+=2.0) {
            let reach=s.width*(0.43+0.61*sin(2.8*u));
            let rise=reach*(0.14+0.39*rand());
            plain(ferny_point(s,lift,u-0.013*(side+1.0)),s.a+side*(1.34-0.51*u),reach,0.27*reach,rise,0.003,s.colour,
                word(n::LEAF));
        }
        last=next;
    }
}
fn ferny_point(s:Leaf,lift:f32,u:f32) -> vec3f {
    return beside(s.at,s.a,s.length*u*(0.98-0.34*lift),s.length*u*(lift+0.36-0.47*u));
}

// Leaflets in pairs along a rising stalk. `breadth` is their width compared with the space that
// each has on the stalk.
fn divided_leaf(s:Leaf,breadth:f32) {
    let tip=beside(s.at,s.a,0.79*s.length,s.length*(0.33+0.45*rand()));
    green_twig(s.at,tip,0.014*s.length);
    let pairs=count_at(n::PAIRS);
    for(var k=1u;k<=pairs;k++) {
        let u=f32(k)/f32(pairs+1u);
        for(var side=-1.0;side<=1.0;side+=2.0) {
            plain(mix(s.at,tip,u),s.a+1.1*side,s.width*sin(2.9*u),breadth*s.length/f32(pairs),0.2*s.width,0.14*s.width,
                s.colour,word(n::LEAF));
        }
    }
}

// Leaflets around the end of a stalk, or three on stalks of their own.
fn fan_of_leaflets(s:Leaf) {
    let count=count_at(n::PAIRS);
    let hub=beside(s.at,s.a,s.length*select(0.96,2.12,count==9u),s.length*select(1.04,0.56,count==3u));
    green_twig(s.at,hub,0.0014);
    for(var k=0u;k<count;k++) {
        let step=select(6.283/f32(count),1.07,count==3u);
        let a=s.a+(f32(k)-0.5*f32(count-1u))*step;
        var foot=hub;
        if count==3u {
            foot=beside(hub,a,0.52*s.length,0.0);
            green_twig(hub,foot,0.001);
        }
        plain(foot,a,s.length,s.width,0.13*s.length,0.12*s.length,s.colour,word(n::LEAF));
    }
}

// A single blade, which can clasp the stem, arch over or have a pale rib.
fn simple_leaf(s:Leaf) {
    let clasp=on(n::CLASP);
    let rise=s.length*(select(0.08,0.46,clasp)+0.28*s.t+0.26*(rand()-0.5));
    if clasp {bead(s.at,UP,0.38*s.width,0.5*s.width,s.colour,5u,2u);}
    if count_at(n::LEAF_KIND)==ARCHED {
        var angle:f32;
        if on(n::JOINTED) {
            ball(s.at,UP,0.007*s.scale,0.008*s.scale,s.colour);
            angle=0.15+0.64*rand();
        } else {
            angle=0.16+1.17*rand();
        }
        blade_twisted(s.at,UP,ray(s.a),s.length*cos(angle),s.width,s.length*sin(angle),
            s.length*select(0.13,0.34,on(n::ARCH)),s.colour,word(n::LEAF),rand());
    } else {
        blade_twisted(s.at,UP,ray(s.a),s.length,s.width,rise,0.11*s.length,s.colour,word(n::LEAF),1.45*(rand()-0.5));
    }
    if on(n::RIBBED) {
        plain(s.at,s.a,0.96*s.length,0.00095,0.96*rise+0.004,0.107*s.length,1.75*s.colour,word(n::RIB));
    }
}

fn grow_leaf(s:Leaf,basal:bool,first:bool) {
    switch count_at(n::LEAF_KIND) {
        case STRAP:{strap_leaf(s);}
        case PINNATE:{pinnate_leaf(s);}
        case FERNY:{ferny_leaf(s);}
        case DIVIDED:{divided_leaf(s,0.7);}
        default:{
            let spare=word(n::SPARE);
            if on(n::FORKED) {
                for(var side=-1.0;side<=1.0;side+=2.0) {
                    plain(s.at,s.a+0.52*side,0.69*s.length,0.77*s.width,0.025,0.01,s.colour,spare);
                }
            }
            if basal && on(n::STALKED_FOOT) {
                let foot=beside(s.at,s.a,0.065,0.04);
                green_twig(s.at,foot,0.0014);
                plain(foot,s.a,0.72*s.length,1.36*s.width,0.042,0.019,s.colour,spare);
                return;
            }
            if on(n::TRILOBE) && s.t<0.55 {
                for(var side=-1.0;side<=1.0;side+=2.0) {
                    plain(beside(s.at,s.a,0.23*s.length,0.0),s.a+0.8*side,0.52*s.length,0.43*s.width,0.09*s.length,
                        0.04*s.length,s.colour,spare);
                }
            }
            // The joined feet of opposite leaves, around the stem.
            if on(n::PERFOLIATE) {
                plain(s.at,s.a,0.48*s.length,s.width,0.002,0.003,s.colour,spare);
                if first {bead(s.at,UP,0.79*s.width,0.002,s.colour,10u,2u);}
            }
            if count_at(n::LEAF_KIND)==LEAFLETS {fan_of_leaflets(s);} else {simple_leaf(s);}
        }
    }
}

// Leaves at `nodes` places along `s`, or a rosette at its foot.
fn grow_foliage(s:Top,nodes:u32,scale:f32,basal:bool) {
    let each=select(count_at(n::EACH),1u,basal);
    for(var i=0u;i<nodes;i++) {
        let t=f32(i)/f32(nodes);
        let at=top_at(s,select(mix(number(n::LOW),number(n::HIGH),t),0.02,basal));
        for(var j=0u;j<each;j++) {
            let a=s.a+select(golden(i),0.5*PI*f32(i),each==2u)+f32(j)*2.0*PI/f32(each);
            let size=scale*(0.9+0.17*rand())*(1.0-select(number(n::TAPER)*t*t,0.0,basal));
            let colour=leaf_colour()*(0.76+0.53*rand());
            grow_leaf(Leaf(at,a,number(n::LEAF_LENGTH)*size,0.5*number(n::LEAF_SPAN)*size,colour,t,scale),basal,j==0u);
        }
    }
}

// Shoots -----------------------------------------------------------------------------------

// A stem or a side branch with its leaves.
fn grow_shoot(s:Top,side:bool) {
    let r=number(n::GIRTH)*select(1.0,number(n::SIDE_GIRTH),side);
    twig(s.start,s.end,r,select(leaf_colour(),colour_at(n::STALK),on(n::TINTED)));
    if on(n::SPOTTED) {
        for(var k=0u;k<90u;k++) {
            let t=f32(k)/90.0;
            bead(top_at(s,t)+ray(golden(k))*(r*(1.0-0.26*t)),UP,0.46*r,0.85*r,colour_at(n::SPOT),4u,2u);
        }
    }
    let basal=on(n::BASAL_ONLY);
    if side && basal {return;}
    let leafy=Top(s.start,top_at(s,1.0-number(n::SPIKE)),s.a);
    grow_foliage(leafy,count_at(select(n::NODES,n::SIDE_NODES,side)),select(1.0,number(n::SIDE_SCALE),side),basal);
}

fn grow_herb(base:vec3f,end:vec3f,a:f32) {
    let s=Top(base,end,a);
    grow_shoot(s,false);
    if on(n::FOOT) {grow_foliage(s,count_at(n::FOOT),number(n::FOOT_SCALE),true);}
    if grow_top(s) {return;}

    let branches=count_at(n::BRANCHES);
    let bushy=on(n::BUSHY);
    for(var j=0u;j<branches;j++) {
        let t=f32(j)/f32(branches);
        let b=a+golden(j);
        var drop:f32;
        if on(n::PERFOLIATE) {drop=0.012+0.025*rand();} else {drop=0.04+0.19*rand();}
        let tip=beside(end,b,number(n::REACH)*(1.0-0.52*t),-tall()*(1.0-t)*drop);
        let branch=Top(top_at(s,select(0.49+0.4*t,0.31+0.58*t,bushy)),tip,b);
        grow_shoot(branch,true);
        grow_crown(branch);
    }
    grow_crown(s);
}

// Tufts ------------------------------------------------------------------------------------

const MOUND=0u;
const FOUNTAIN=1u;
const LOW=2u;
const PANICLE=3u;
const JUNE=4u;

// The crown that old sheaths have raised, with leaves that bend back to the ground.
fn grow_mound(i:u32,phase:f32) {
    let leaf=leaf_colour();
    let straw=colour_at(n::STRAW);
    let a=phase+golden(i);
    let out=ray(a);
    let layer=sqrt(rand());
    let foot=out*((0.095+0.06*rand())*layer);
    let crown=foot+UP*(0.22-0.09*layer+0.07*rand())+out*(0.03*layer);
    if layer>0.78 {
        let length=0.06+0.12*rand();
        plain(crown,a,length,0.005,-crown.y,0.04,straw*(0.6+rand()),word(n::SPARE));
    }
    tube(foot,crown,0.013,0.008,straw*(0.45+0.65*rand()),4u);

    let reach=0.055+layer*(0.19+0.17*rand());
    let turned=a+0.42*rand();
    let rise=0.49-0.59*layer*layer+0.12*(rand()-0.5);
    begin_stem(i,foot,crown+ray(turned)*reach+UP*(rise+0.1));
    plain(crown,turned,reach,0.003,rise,0.12+0.21*layer,leaf*(0.68+0.75*rand()),word(n::LEAF));

    if i%count_at(n::NTH)!=0u {return;}
    var tip=crown+out*(0.19*rand());
    tip.y=tall()-0.115*rand();
    green_twig(crown,tip,0.0016);
    for(var k=0u;k<3u;k++) {
        let below=select(select(0.092,0.056,k==1u),0.0,k==0u);
        bead(tip-UP*below,UP,0.0026,0.019,0.56*petal_colour(),6u,4u);
    }
}

// A pointed scale that is turned at random around its axis.
fn grow_glume(at:vec3f,dir:vec3f,length:f32,half:f32,colour:vec3f) {
    let across=unit(cross(ray(6.28*rand()),dir));
    strip3(at,at+dir*(0.42*length),at+dir*length,0.3*half,half,0.12*half,across,colour,FLOWER);
}

// Shining scales on short branches, in loose lobes that narrow to the tip. They cover the stem
// from the fraction `first` of its length on.
fn grow_june_head(base:vec3f,end:vec3f,first:f32,tips:vec3f) {
    for(var j=0u;j<130u;j++) {
        let t=f32(j)/130.0;
        let out=ray(golden(j));
        let lobe=(0.0026+0.0062*power(sin(PI*(0.1+0.84*t)),0.8))*(0.82+0.3*sin(38.0*t+golden(j)));
        let at=mix(base,end,first+(0.99-first)*t)+out*(lobe*(0.2+0.6*rand()));
        // The shade is chosen before the turn of the scale.
        let colour=tips*(1.0+0.5*rand());
        grow_glume(at,unit(UP+out*0.62),0.0088,0.0017,colour);
    }
}

// A dense, narrow plume.
fn grow_panicle(base:vec3f,end:vec3f,a:f32) {
    green_twig(base,end,0.003);
    for(var k=1u;k<=3u;k++) {
        plain(mix(base,end,0.18*f32(k)),a+golden(k),0.24,0.008,0.31,0.08,leaf_colour(),word(n::FLOWER));
    }
    let tips=petal_colour();
    for(var j=0u;j<44u;j++) {
        let u=f32(j)/44.0;
        let at=mix(base,end,0.82+0.18*u);
        let dir=unit(UP+ray(golden(j))*(0.34+0.2*rand()));
        let tip=at+dir*((0.085+0.035*rand())*(1.0-0.72*u));
        strip2(at,tip,0.0006,0.0004,ray(golden(j)+1.57),tips,FLOWER_STALK);
        for(var k=0u;k<6u;k++) {
            let out=unit(dir+ray(golden(k)+f32(j))*0.3);
            let colour=tips*(0.8+0.5*rand());
            grow_glume(mix(at,tip,0.2+0.16*f32(k)),out,0.0155,0.0022,colour);
        }
    }
}

// An open panicle on a stem that bends over. `height` is the one of the tallest stems.
fn grow_fountain(base:vec3f,a:f32,spread:f32,height:f32) {
    let rise=height*(0.66+0.34*rand());
    let reach=spread*(0.24+0.36*rand());
    var last=base;
    for(var k=1u;k<=9u;k++) {
        let next=culm(base,a,rise,reach,f32(k)/9.0);
        green_twig(last,next,0.0011);
        last=next;
    }
    let tips=petal_colour();
    for(var j=0u;j<14u;j++) {
        let t=f32(j)/14.0;
        let at=culm(base,a,rise,reach,0.72+0.27*t);
        let out=(0.042+0.042*rand())*(1.0-t);
        let tip=beside(at,a+golden(j),out,0.013+0.053*rand())+ray(a)*0.026;
        twig(at,tip,0.00048,tips);
        bead(tip,UP,0.0016,0.0031,tips,4u,2u);
    }
}
fn culm(base:vec3f,a:f32,rise:f32,reach:f32,t:f32) -> vec3f {
    return beside(base,a,reach*t*t,rise*t*(1.28-0.28*t));
}

// The leaf `i` of a tuft, and also a flower stem if `flowers`. `f` is 0 in the middle and grows
// outwards.
fn grow_tuft(i:u32,base:vec3f,end:vec3f,a:f32,f:f32,spread:f32,flowers:bool) {
    let leaf=leaf_colour();
    let tips=petal_colour();
    let shape=word(n::LEAF);
    let half=number(n::LEAF_SPAN);
    let height=tall();
    switch count_at(n::FORM) {
        case JUNE:{
            let reach=spread*(0.21+0.29*rand());
            let rise=height*(0.45-0.28*f+0.12*rand());
            plain(base,a,reach,0.64*half,rise,0.08*height,leaf*(0.7+0.68*rand()),shape);
            if flowers {
                green_twig(base,end,0.001);
                grow_june_head(base,end,0.77,tips);
            }
        }
        case PANICLE:{
            let long=0.5+0.5*rand();
            let colour=leaf*(0.76+0.56*rand());
            blade_twisted(base,UP,ray(a),(0.12+0.42*f)*long,0.36*half,0.98*long*(1.0-0.62*f*f),0.1+0.24*f*long,colour,
                shape,rand()-0.5);
            if flowers {grow_panicle(base,end,a);}
        }
        case LOW:{
            let reach=height*p.spread*(0.12+0.4*rand());
            let rise=height*(0.2+0.42*rand()-0.3*f);
            let arch=height*(0.2+0.3*rand());
            let colour=select(tips,leaf,i%19u!=0u)*(0.62+0.89*rand());
            plain(base,a,reach,0.5*half,rise,arch,colour,shape);
        }
        default:{
            let long=height*(0.78+0.21*rand());
            let rise=long*(0.5-0.45*f*f+0.09*rand());
            let colour=select(tips,leaf,i%12u!=0u)*(0.65+0.72*rand());
            blade_twisted(base,UP,ray(a),0.47*spread,0.5*half,rise,long*(0.22+0.21*f),colour,shape,2.0*rand());
            if flowers {grow_fountain(base,a,spread,height);}
        }
    }
}

// The plant --------------------------------------------------------------------------------

// Leaves in whorls all the way up, and flat heads of small flowers on short stalks.
fn grow_milkweed(i:u32,count:u32,phase:f32) {
    let a=phase+golden(i);
    let root=ray(a)*(0.36*number(d::PLANT_SPREAD)*sqrt(f32(i)/f32(count)));
    var top=root+ray(a)*(0.11*rand());
    top.y=tall();
    if i>0u {top.y*=0.56+0.48*rand();}
    begin_stem(i,root,top);
    green_twig(root,top,number(n::GIRTH));

    let nodes=count_at(n::NODES);
    let each=count_at(n::EACH);
    for(var j=0u;j<nodes;j++) {
        let t=(f32(j)+0.5)/f32(nodes);
        for(var k=0u;k<each;k++) {
            let length=number(n::LEAF_LENGTH)*(0.6+0.5*rand())*(1.0-0.46*t*t*t*t);
            let rise=length*(t-0.5+0.42*rand());
            plain(mix(root,top,t),a+golden(j)+f32(k)*6.28/f32(each),length,0.5*number(n::LEAF_SPAN),rise,0.012,
                leaf_colour()*(0.74+0.55*rand()),word(n::LEAF));
        }
    }

    let florets=count_at(n::FLORETS);
    for(var j=0u;j<select(3u,2u,i>0u);j++) {
        let at=mix(root,top,1.0-0.115*f32(j));
        let hub=beside(at,a+golden(j),select(0.006,0.043,j>0u),0.018);
        green_twig(at,hub,0.001);
        for(var k=0u;k<florets;k++) {
            let r=sqrt(f32(k)/f32(florets));
            let floret=beside(hub,golden(k),number(n::RADIUS)*r,0.019-0.011*r*r);
            green_twig(hub,floret,0.00036);
            bead(floret,UP,0.0048,0.0039,select(colour_at(n::GREEN),petal_colour(),k%4u!=0u),5u,3u);
        }
    }
}

fn grow_herbs() {
    let count=begin_layout();
    let habit=count_at(n::HABIT);
    let phase=6.28*rand();
    if habit==UNDERSTORY {
        grow_understory(count,phase);
        end_layout();
        return;
    }
    for(var i=0u;i<count;i++) {
        if habit==MILKWEED {
            grow_milkweed(i,count,phase);
            continue;
        }
        if habit==TUFT && is(MOUND) {
            grow_mound(i,phase);
            continue;
        }

        // Where the stem starts and ends.
        let a=golden(i)+phase+0.24*rand();
        let f=sqrt(f32(i)/f32(count));
        let spread=tall()*p.spread*f;
        let base=ray(a)*(spread*number(n::ROOT));
        var end=beside(base,a,spread*number(n::SPLAY),tall()*(0.96-f*number(n::UNEVEN)*rand()));
        end.x+=tall()*(p.lean+wind());
        begin_stem(i,base,end);

        switch habit {
            case TUFT:{grow_tuft(i,base,end,a,f,spread,i%count_at(n::NTH)==0u);}
            case GINGER:{grow_ginger(i,base,end,a,true);}
            default:{
                if is(PHLOX) {
                    // A runner without flowers.
                    let tip=beside(base,a,0.12+0.07*rand(),0.026);
                    green_twig(base,tip,0.0016);
                    grow_foliage(Top(base,tip,a),5u,0.89,false);
                    end+=ray(a+1.57)*(0.11*(rand()-0.5));
                }
                grow_herb(base,end,a);
            }
        }
    }
    end_layout();
}
