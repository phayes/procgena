// The plants of the forest floor and of wet ground in `flora_plan_dated_herbs`. After
// ProcThreeTree 2.31.0, plants/herb.js. See flora/LICENSE-TreeGen.
//
// Many of these are drawn by a plan of another kind on the days with leaves or flowers alone,
// see `Recipe::plan` in `procgena_flora`. Here they have only what the other days need.
//
// This draws random numbers in the same order as ProcThreeTree, so that equal seeds give equal
// plants. Lengths are in metres on a plant of catalogue height.
import package::surface::{PI, UP, unit};
import package::flora_plan_data as d;
import package::flora_plan_data::{word, number, colour_at, rand, ray, Piece, Sample};
import package::flora_plan_brush::{begin_stem, tube, bead, blade, count_at, on, power, own, Own, leaf_colour, petal_colour,
    core_colour};
import package::flora_plan_herb::ink;
import package::flora_plan_own::BLOOD_LEAF;
import package::flora_plan_season::{GINGER, PAD, day, is_open, budding, resting, showing, spent, leafless};
import package::flora_plan_herb_heads::{golden, tall, twig, green_twig, ball, beside, is, flower, flower_with};
import package::flora_plan_shade_herbs::{SEAL, BELL, BREECHES, ZIG, BLUE, HEART, fern, pendant, grow_ginger};
import package::flora_plan_values::herbs as n;

// The forest floor -------------------------------------------------------------------------

// Forms that follow those of `flora_plan_shade_herbs`, in the order of plan-herbs.mjs.
const PLUME=6u;
const TROUT=7u;
const HEPATIC=8u;
const BEAUTY=9u;
const FOAM=10u;
const GOLD=11u;
const BIG=12u;
const LADDER=13u;
const WATER=14u;

// The colour in the middle of the flowers, which changes with age on some.
var<private> middle:vec3f;
// The angle of the first stem.
var<private> first_angle:f32;

fn heart_leaf(at:vec3f,a:f32,length:f32,half:f32,rise:f32) {
    let leaf=leaf_colour();
    let joint=beside(at,a,0.73*length,rise+0.033);
    green_twig(at,joint,0.0014);
    for(var side=-1.0;side<=1.0;side+=2.0) {
        blade(joint,UP,ray(a+1.66*side),half,0.76*half,-0.006,0.006,leaf,word(n::SPARE));
    }
    blade(joint,UP,ray(a),length,1.28*half,-rise,0.016,leaf,word(n::LEAF));
}

// The leaf at `at`, in the direction of the angle `a`. Some are cut into lobes, and some have
// spots.
fn dated_lamina(at:vec3f,a:f32,scale:f32,rise:f32,lobes:u32) {
    if leafless() {return;}
    let length=number(n::LEAF_LENGTH)*scale;
    let half=0.5*number(n::LEAF_SPAN)*scale*select(1.0,1.38,is(SEAL));
    if is(HEART) || is(BIG) {
        heart_leaf(at,a,length,half,rise);
        return;
    }
    if is(GOLD) {
        for(var side=-1.0;side<=1.0;side+=2.0) {
            blade(at,UP,ray(a+1.13*side),half,0.66*half,0.5*rise,0.042*length,leaf_colour(),word(n::SPARE));
        }
    }

    let spotted=is(TROUT) || is(HEPATIC) || is(WATER);
    let pigment=select(ink(0x784d32u),ink(0xb0c68eu),is(WATER));
    for(var l=0u;l<lobes;l++) {
        let u=f32(l)-0.5*f32(lobes-1u);
        let angle=a+u*select(0.51,0.93,lobes==3u);
        let extent=length*(1.0-0.14*abs(u));
        blade(at,UP,ray(angle),extent,half*select(1.0,0.51,lobes>1u),rise,0.17*extent,leaf_colour()*(0.84+0.32*rand()),
            word(n::LEAF));
        if !spotted {continue;}
        for(var j=0u;j<select(5u,17u,lobes==1u);j++) {
            let t=0.16+0.66*rand();
            let across=half*(rand()-0.5)*select(1.0,0.42,lobes>1u);
            let mark=beside(at,angle,extent*t,rise*t+0.68*extent*t*(1.0-t))+ray(angle+1.57)*across;
            bead(mark,UP,extent*(0.024+0.047*rand()),0.001,pigment,5u,2u);
        }
    }
}

// Berries of some plants turn as they ripen.
fn berry_colour() -> vec3f {
    if is(SEAL) {return select(ink(0x839644u),ink(0x162039u),day()>213.0);}
    if is(PLUME) {return select(ink(0x99a048u),ink(0xc72d19u),day()>220.0);}
    return petal_colour();
}

// A flower that hangs down, or its berry.
fn dated_pendant(at:vec3f,a:f32,length:f32,r:f32) {
    if spent() {ball(at,UP,0.009,0.011,berry_colour());} else {pendant(at,a,length,r);}
}

// Flowers or berries on thin stalks from one place.
fn grow_dated_spray(at:vec3f,count:u32,reach:f32,rise:f32,size:f32,petals:u32) {
    for(var k=0u;k<count;k++) {
        let a=first_angle+golden(k);
        let t=(f32(k)+rand())/f32(count);
        let tip=beside(at,a,reach*sqrt(t),rise*(1.0-0.34*t+0.25*rand()));
        green_twig(at,tip,0.00065);
        if spent() {
            ball(tip,UP,0.006,0.007,berry_colour());
        } else {
            flower_with(tip,unit(UP+ray(a)*0.65),size,petals,petal_colour(),middle);
        }
    }
}

// Leaflets in pairs along a stalk.
fn ladder_leaf(at:vec3f,a:f32) {
    let end=beside(at,a,number(n::LEAF_LENGTH),0.018);
    green_twig(at,end,0.001);
    for(var j=1u;j<=6u;j++) {
        for(var side=-1.0;side<=1.0;side+=2.0) {
            let b=a+side*(1.0+0.41*rand());
            blade(mix(at,end,f32(j)/7.0),UP,ray(b),0.5*number(n::LEAF_SPAN)*(1.25-0.09*f32(j)),0.007,0.006,0.005,
                leaf_colour(),word(n::LEAF));
        }
    }
}

// A leaf without a stalk, with three pale veins.
fn plume_leaf(at:vec3f,a:f32,t:f32) {
    let length=0.15-0.028*t*t*t;
    let base=at-ray(a)*0.009;
    let tone=leaf_colour()*(0.83+0.29*rand());
    blade(base,UP,ray(a),length,0.052-0.016*t*t*t,0.068,0.021,tone,word(n::LEAF));
    for(var side=-1.0;side<=1.0;side+=1.0) {
        blade(base,UP,ray(a+0.14*side),0.91*length,0.0011,0.069,0.021,1.38*tone,word(n::RIB));
    }
}

// The leaves around the foot of the plant, and those of shoots that never flower.
fn grow_ground_leaves() {
    let spread=number(d::PLANT_SPREAD);
    let trout=is(TROUT);
    let foam=is(FOAM);
    if trout || foam {
        for(var i=0u;i<select(2u,5u,trout);i++) {
            let a=first_angle+golden(i);
            let at=beside(vec3f(0.0),a,spread*(0.22+0.22*rand()),0.002);
            if foam {green_twig(vec3f(0.0),at,0.0012);}
            let b=a+rand();
            dated_lamina(at,b,0.54+0.39*rand(),0.044,select(5u,1u,trout));
        }
    }
    if is(HEART) {
        for(var i=0u;i<8u;i++) {dated_lamina(vec3f(0.0),first_angle+golden(i),1.16,0.04+0.1*rand(),1u);}
    }
    if !on(n::BASAL_ONLY) && !is(LADDER) {return;}

    let most=min(select(0.14,0.07,is(BREECHES)),0.39*tall());
    for(var i=0u;i<select(select(6u,8u,is(BIG)),2u,trout);i++) {
        let a=first_angle+select(golden(i),2.95*f32(i),trout);
        let scale=0.72+0.36*rand();
        var at=beside(vec3f(0.0),a,0.009,0.008);
        if !trout {at=beside(vec3f(0.0),a,0.19*spread*scale,most*(0.5+rand()));}
        green_twig(vec3f(0.0),at,0.0014);
        if is(BREECHES) {
            fern(at,a);
        } else if is(LADDER) {
            ladder_leaf(at,a);
        } else {
            dated_lamina(at,a,scale,select(0.009,0.091,trout),select(select(1u,5u,foam),3u,is(HEPATIC)));
        }
    }
}

// The leaf at the node `j` of a stem. `side` is 1 or -1, and `b` the way the leaf looks.
fn grow_stem_leaf(at:vec3f,a:f32,b:f32,side:f32,j:u32,t:f32) {
    if t<=select(0.22,0.08,is(HEART)) || on(n::BASAL_ONLY) || is(BEAUTY) {return;}
    if is(PLUME) {
        plume_leaf(at,a+side*(1.58-0.56*t),t);
    } else if is(LADDER) {
        if j%3u==0u {ladder_leaf(at,b);}
    } else if !is(HEART) || t<0.68 {
        let foot=at-ray(b)*select(0.0,0.014,is(BELL));
        dated_lamina(foot,b,1.34-0.47*t,select(0.014,-0.055,is(BELL)),select(1u,5u,is(WATER)));
    }
}

// The flowers or berries at the node `j` of a stem.
fn grow_dated_node(at:vec3f,a:f32,b:f32,j:u32,nodes:u32,t:f32) {
    let tips=petal_colour();
    switch count_at(n::FORM) {
        case SEAL:{
            if t<=0.32 || t>=0.89 {return;}
            for(var side=-1.0;side<=1.0;side+=2.0) {
                let bud=beside(at,b,0.008*side,-0.016);
                green_twig(at,bud,0.0008);
                dated_pendant(bud,b,0.019,0.004);
            }
        }
        case BREECHES:{
            if t<=0.37 {return;}
            let lip=beside(at,b,0.008,-0.018);
            green_twig(at,lip,0.0011);
            if spent() {
                ball(lip,UP,0.004,0.009,tips);
                return;
            }
            for(var side=-1.0;side<=1.0;side+=2.0) {tube(lip,beside(lip,a,0.008*side,0.016),0.005,0.002,tips,7u);}
            ball(lip,UP,0.005,0.005,core_colour());
        }
        case ZIG,BLUE:{
            if t>0.26 {grow_dated_spray(at,10u,0.022,0.019,0.009,6u);}
        }
        case FOAM:{
            if t>0.55 {grow_dated_spray(at,3u,0.028*(1.4-t),0.012,0.005,5u);}
        }
        case WATER:{
            if j+2u==nodes {grow_dated_spray(at,17u,0.035,0.052,0.008,5u);}
        }
        case HEART:{
            if t<=0.54 {return;}
            let branch=beside(at,golden(j)+a,0.27*(1.27-t),0.105);
            green_twig(at,branch,0.0026);
            for(var k=1u;k<=4u;k++) {
                let base=mix(at,branch,f32(k)/4.0);
                let tip=beside(base,b+golden(k),0.048,0.052);
                green_twig(base,tip,0.0013);
                dated_lamina(base,b,0.29,0.006,1u);
                middle=select(colour_at(n::YELLOW),colour_at(n::RUST),rand()<0.38);
                grow_dated_spray(tip,5u,0.043,0.026,0.012,13u);
            }
        }
        default:{}
    }
}

// What a stem ends in.
fn grow_tip(end:vec3f,a:f32) {
    let tips=petal_colour();
    switch count_at(n::FORM) {
        case BELL:{dated_pendant(end,a,0.062,0.009);}
        case TROUT,HEPATIC:{ball(end,UP,0.006,0.009,tips);}
        case BEAUTY:{grow_dated_spray(end,4u,0.024,0.016,0.009,5u);}
        case GOLD,BIG:{grow_dated_spray(end,15u,0.24*number(d::PLANT_SPREAD),0.044,0.012,11u);}
        case LADDER:{grow_dated_spray(end,5u,0.041,0.032,0.013,5u);}
        case PLUME:{
            var last=end;
            for(var j=0u;j<9u;j++) {
                let at=beside(last,a,0.012,0.011);
                green_twig(last,at,0.0015);
                for(var k=0u;k<3u;k++) {
                    let branch=beside(at,first_angle+golden(3u*j+k),0.044-0.004*f32(j),0.021);
                    twig(at,branch,0.0014,tips);
                    grow_dated_spray(branch,8u,0.021,0.017,0.007,6u);
                    bead(mix(at,branch,0.55),UP,0.004,0.005,tips,5u,3u);
                }
                last=at;
            }
        }
        default:{}
    }
}

fn grow_dated_understory(count:u32,phase:f32) {
    first_angle=phase;
    middle=core_colour();
    let spread=number(d::PLANT_SPREAD);
    grow_ground_leaves();
    if !showing() && on(n::BASAL_ONLY) {return;}

    let arched=on(n::ARCHED);
    let nodes=count_at(n::NODES);
    let stalk=select(leaf_colour(),colour_at(n::STALK),on(n::TINTED));
    for(var i=0u;i<count;i++) {
        let a=phase+golden(i);
        var height=tall();
        if i>0u {
            if is(GOLD) {height*=0.93+0.07*rand();} else {height*=0.64+0.34*rand();}
        }
        var reach=spread*number(n::REACH);
        if !arched {reach=spread*(0.13+0.19*rand());}
        begin_stem(i,vec3f(0.0),beside(vec3f(0.0),a,reach,height*select(1.0,0.87,arched)));

        var last=vec3f(0.0);
        for(var j=1u;j<=nodes;j++) {
            let t=f32(j)/f32(nodes);
            let side=select(-1.0,1.0,j%2u==1u);
            let b=a+1.29*side;
            var at=beside(vec3f(0.0),a,reach*power(t,select(1.72,1.34,arched)),
                height*select(t,2.18*t-1.31*t*t,arched));
            if is(ZIG) {at+=ray(b)*0.024;}
            if is(PLUME) {at+=ray(b)*0.011;}
            if is(BIG) && j%2u==1u && t<0.76 {dated_lamina(at,b,0.48*(1.0-t),0.013,1u);}
            if is(HEPATIC) {
                // Fine hairs.
                for(var k=0u;k<9u;k++) {
                    let root=mix(last,at,f32(k)/9.0);
                    twig(root,beside(root,golden(k),0.0018,0.0009),0.00011,petal_colour());
                }
            }
            twig(last,at,select(select(0.0011,0.0022,tall()>0.4),0.0043-0.0017*t,is(PLUME)),stalk);
            last=at;
            grow_stem_leaf(at,a,b,side,j,t);
            if is(BEAUTY) && j==3u {
                dated_lamina(at,a,1.0,0.043,1u);
                dated_lamina(at,a+PI,1.0,0.035,1u);
            }
            if showing() {grow_dated_node(at,a,b,j,nodes,t);}
        }
        if showing() {grow_tip(last,a);}
    }
}

// One or two leaves on each shoot ----------------------------------------------------------

// Forms of the habit `grove`, in the same order.
const MAYAPPLE=0u;
const JACK=1u;
const BLOODROOT=2u;
const ANEMONE=3u;

fn grow_lobes(at:vec3f,a:f32,count:u32,length:f32,width:f32,rise:f32) {
    for(var k=0u;k<count;k++) {
        let long=length*(0.88+0.2*rand());
        blade(at,UP,ray(a+f32(k)*6.283/f32(count)),long,width,rise,0.24*length,leaf_colour()*(0.84+0.32*rand()),word(n::LEAF));
    }
}

// Two leaves on a forked stem. The fruit hangs below the fork, or stands on it as a club of
// berries.
fn grow_forked(base:vec3f,end:vec3f,a:f32,jack:bool) {
    let out=ray(0.15*sin(a)-0.3);
    let fork=mix(base,end,select(0.68,0.39,jack));
    green_twig(base,fork,0.006);
    for(var side=-1.0;side<=1.0;side+=2.0) {
        let at=mix(base,end,select(0.89,0.99,side>0.0))+out*(side*select(0.125,0.102,jack));
        green_twig(fork,at,0.0038);
        if !jack {
            grow_lobes(at,a,8u,0.152,0.059,-0.063);
            continue;
        }
        for(var k=-1.0;k<=1.0;k+=1.0) {
            blade(at,UP,ray(1.1*k-0.3+select(0.0,PI,side<0.0)),0.161,0.051,-0.076,0.052,leaf_colour(),word(n::LEAF));
        }
    }
    if !spent() {return;}
    if !jack {
        let at=beside(fork,1.2,0.036,-0.022);
        green_twig(fork,at,0.002);
        ball(at,UP,0.024,0.03,select(ink(0x82a14au),ink(0xe4bf51u),day()>189.0));
        return;
    }
    let at=mix(base,end,0.56);
    green_twig(fork,at,0.004);
    for(var j=0u;j<52u;j++) {
        ball(beside(at,golden(j),0.014,0.0016*f32(j)),UP,0.008,0.009,select(ink(0x799440u),ink(0xce2716u),day()>223.0));
    }
}

// The mesh of a bloodroot leaf has this many columns. Two pieces draw one half each.
const HALF_COLUMNS=56u;

fn grow_bloodroot(base:vec3f,end:vec3f,a:f32,axis:vec3f) {
    let out=ray(a);
    if showing() {green_twig(base,end,0.002);}
    let at=mix(base,end,0.31)-out*0.017;
    green_twig(base,at,0.003);
    for(var half=0.0;half<=1.0;half+=1.0) {
        own(BLOOD_LEAF,8u,HALF_COLUMNS,false,Own(vec4f(at,half),vec4f(out,0.0),vec4f(0.0),vec4f(0.0),leaf_colour(),
            vec3f(0.0),0.0));
    }
    if spent() {ball(end,axis,0.007,0.021,petal_colour());}
}
fn blood_leaf(q:Piece,row:u32,column:u32) -> Sample {
    let t=f32(row)/8.0;
    let u=f32(column)/f32(HALF_COLUMNS)-1.0+q.a.w;
    let a=2.48*u;
    let lobe=cos(7.0*PI*u);
    let r=t*0.091*(1.0-0.32*u*u)*(0.98-0.37*power(0.5-0.5*lobe,3.0)+0.043*cos(35.0*PI*u));
    let pos=q.a.xyz+cross(q.b.xyz,UP)*(0.84*r*sin(a))+q.b.xyz*(r*(0.26*cos(a)+0.72*sin(a)*sin(a)))
        +UP*(r*(0.29+0.68*cos(a)+0.035*lobe));
    return Sample(pos,vec2f(0.5+0.085*t*sin(a),0.5+0.085*t*cos(a)),q.colour*(0.8+0.11*lobe));
}

fn grow_anemone(base:vec3f,end:vec3f,a:f32,axis:vec3f) {
    green_twig(base,end,0.002);
    for(var j=0u;j<3u;j++) {
        let at=mix(base,end,0.35+0.18*rand())+ray(a+golden(j))*0.094;
        green_twig(base,at,0.002);
        grow_lobes(at,a,5u,0.074,0.019,0.026);
    }
    grow_lobes(mix(base,end,0.69),a,6u,0.069,0.016,0.021);
    if spent() {ball(end,axis,0.007,0.009,petal_colour());}
}

// Low leaves of three leaflets. Reddish runners join the plants of a patch.
fn grow_strawberry(i:u32,base:vec3f,end:vec3f,a:f32,axis:vec3f) {
    if i>0u {
        let red=ink(0x994f37u);
        var joint=0.5*base+ray(a+1.57)*0.021;
        joint.y=0.013;
        twig(vec3f(0.0),joint,0.0018,red);
        twig(joint,base,0.0017,red);
    }
    for(var side=-1.0;side<=1.0;side+=2.0) {
        let b=a+1.39*side;
        let at=mix(base,end,0.55+0.2*rand())+ray(b)*0.054;
        green_twig(base,at,0.0017);
        for(var k=-1.0;k<=1.0;k+=1.0) {
            blade(at,UP,ray(b+1.12*k),0.049,0.016,0.012,0.007,leaf_colour(),word(n::LEAF));
        }
    }
    // Drawn for every plant, so that the others stay the same as this one starts to flower.
    let at=mix(base,end,0.89+0.09*rand());
    if !showing() {return;}
    green_twig(base,at,0.0012);
    if spent() {
        ball(at,UP,0.011,0.014,ink(0xd8261au));
    } else {
        flower(at,axis,0.016,5u,petal_colour());
    }
}

// The shoot `i` of a plant with few leaves.
fn grow_dated_grove(i:u32,base:vec3f,end:vec3f,a:f32) {
    if count_at(n::HABIT)==GINGER {
        grow_ginger(i,base,end,a,showing() && !spent());
        return;
    }
    let axis=unit(ray(a)*0.36+UP);
    switch count_at(n::FORM) {
        case MAYAPPLE:{grow_forked(base,end,a,false);}
        case JACK:{grow_forked(base,end,a,true);}
        case BLOODROOT:{grow_bloodroot(base,end,a,axis);}
        case ANEMONE:{grow_anemone(base,end,a,axis);}
        default:{grow_strawberry(i,base,end,a,axis);}
    }
}

// Ponds and wet ground ---------------------------------------------------------------------

// Forms of the habit `marsh`, in the same order. `PAD` is the first.
const IRIS=1u;
const ARROW=2u;
const LILY=4u;

fn grow_pads(phase:f32) {
    let pads=6u+u32(3.0*rand());
    for(var j=0u;j<pads;j++) {
        let a=phase+golden(j)+0.14*rand();
        let r=0.087+0.036*rand();
        let at=beside(vec3f(0.0),a,0.155+0.024*f32(j),0.004+0.001*f32(j));
        let tone=leaf_colour()*(0.74+0.48*rand());
        for(var k=0u;k<32u;k++) {
            blade(at,UP,ray(a-2.91+0.187*f32(k)),r,0.119*r,0.002,-0.002,tone,word(n::LEAF));
        }
    }
    if budding() {ball(beside(vec3f(0.0),phase,0.025,0.012),UP,0.023,0.032,leaf_colour());}
}

fn grow_irises(phase:f32) {
    let southern=on(n::SOUTHERN);
    let tips=petal_colour();
    for(var j=0u;j<12u;j++) {
        // Blades in several planes, so that the fan is never seen edge-on.
        let k=f32(j);
        let a=phase+f32(j%2u)*PI+(f32(j%3u)-1.0)*0.52;
        blade(vec3f(0.0),UP,ray(a),(0.04+0.024*k)*select(1.0,1.48,southern),0.026,
            tall()*select(0.82,0.85,southern)*(1.0-0.0045*k*k),select(0.055,0.16,southern),leaf_colour(),word(n::LEAF));
    }
    if !showing() {return;}
    for(var j=0u;j<2u;j++) {
        let at=beside(vec3f(0.0),phase+f32(j)*PI,0.086,tall()*select(1.0,1.09,southern)-0.06-0.12*f32(j));
        green_twig(vec3f(0.0),at,0.005);
        for(var k=0u;k<3u;k++) {
            let a=phase+2.094*f32(k);
            if !is_open() {
                bead(beside(at,a,0.014,0.029),UP,0.018,0.034,tips*(0.8+0.2*f32(k)),8u,8u);
                continue;
            }
            blade(at,UP,ray(a),0.063,0.024,-0.033,0.033,tips,word(n::FLOWER));
            blade(at,UP,ray(a),0.039,0.007,0.002,0.016,core_colour(),word(n::BASIC));
            blade(at,UP,ray(a+1.0),0.026,0.014,0.052,0.012,tips,word(n::BASIC));
        }
    }
}

fn grow_arrowhead(phase:f32) {
    let leaf=leaf_colour();
    for(var j=0u;j<6u;j++) {
        let a=phase+golden(j);
        let rise=0.28+0.32*rand();
        let at=beside(vec3f(0.0),a,0.19+0.08*rand(),0.74*rise);
        green_twig(vec3f(0.0),at,0.004);
        blade(at,UP,ray(a),0.085,0.085,0.214,0.0,leaf,word(n::LEAF));
        for(var side=-1.0;side<=1.0;side+=2.0) {
            blade(at+UP*0.055,UP,ray(a+1.83*side),0.099,0.039,-0.178,0.0,leaf,word(n::SPARE));
        }
    }
    if !showing() {return;}
    for(var j=0u;j<2u;j++) {
        let at=beside(vec3f(0.0),phase+f32(j)*PI,0.086,tall()-0.06-0.12*f32(j));
        green_twig(vec3f(0.0),at,0.005);
        for(var k=0u;k<12u;k++) {
            let level=f32(k%4u);
            let base=at*(1.0-0.042*level/at.y);
            let tip=beside(base,phase+2.094*f32(k/4u)+level,0.04,0.033);
            green_twig(base,tip,0.0015);
            ball(tip,UP,0.011,0.011,petal_colour());
        }
    }
}

// Stems with leaves in pairs or rings, and capsules at the top.
fn grow_wet_stems(phase:f32,lily:bool) {
    for(var i=0u;i<select(3u,1u,lily);i++) {
        let tip=beside(vec3f(0.0),phase+golden(i),select(0.091,0.04,lily),tall()-0.05-0.064*f32(i));
        green_twig(vec3f(0.0),tip,0.005);
        let ring=select(2u,6u,lily);
        for(var j=1u;j<=select(10u,0u,resting());j++) {
            for(var k=0u;k<ring;k++) {
                blade(tip*(0.08*f32(j)),UP,ray(phase+1.57*f32(j)+f32(k)*6.283/f32(ring)),0.153-0.005*f32(j),
                    select(0.019,0.011,lily),0.025,0.032,leaf_colour(),word(n::LEAF));
            }
        }
        if !showing() {continue;}
        for(var j=0u;j<select(10u,5u,lily);j++) {
            let drop=f32(j)*select(0.012,0.049,lily);
            let base=tip*(1.0-drop/tip.y);
            let at=beside(base,phase+golden(j),select(0.018,0.142,lily),select(0.016,0.017,lily));
            green_twig(base,at,0.0027);
            ball(at,UP,select(0.007,0.013,lily),select(0.011,0.026,lily),petal_colour());
        }
    }
}

fn grow_marsh(phase:f32) {
    switch count_at(n::FORM) {
        case PAD:{grow_pads(phase);}
        case IRIS:{grow_irises(phase);}
        case ARROW:{grow_arrowhead(phase);}
        default:{grow_wet_stems(phase,is(LILY));}
    }
}
