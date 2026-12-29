// The herbs of the forest floor in the layout of `flora_plan_herbs`. After ProcThreeTree 2.31.0,
// plants/herb.js. See flora/LICENSE-TreeGen.
import package::surface::{PI, UP, unit};
import package::flora_plan_data as d;
import package::flora_plan_data::{word, number, colour_at, rand, ray, around};
import package::flora_plan_brush::{begin_stem, tube, blade, blade_twisted, count_at, on, power, own, Own, leaf_colour,
    petal_colour, core_colour};
import package::flora_plan_own::FAN_LEAF;
import package::flora_plan_herb_heads::{golden, tall, twig, green_twig, ball, beside, is, flower_with};
import package::flora_plan_values::herbs as n;

// Forms, in the order of plan-herbs.mjs.
const SEAL=0u;
const BELL=1u;
const BREECHES=2u;
const ZIG=3u;
const BLUE=4u;
const HEART=5u;

// The colour in the middle of the flowers, which changes with age on some.
var<private> middle:vec3f;
// The angle of the first stem.
var<private> phase:f32;

// The leaf at `at`, in the direction of the angle `a`.
fn lamina(at:vec3f,a:f32,scale:f32,rise:f32) {
    let leaf=leaf_colour();
    let length=number(n::LEAF_LENGTH)*scale;
    let half=0.5*number(n::LEAF_SPAN)*scale;
    if is(HEART) {
        // A heart on a stalk: a blade with a lobe at each side of its foot.
        let joint=beside(at,a,0.73*length,rise+0.033);
        green_twig(at,joint,0.0014);
        for(var side=-1.0;side<=1.0;side+=2.0) {
            blade(joint,UP,ray(a+1.66*side),half,0.76*half,-0.006,0.006,leaf,word(n::SPARE));
        }
        blade(joint,UP,ray(a),length,1.28*half,-rise,0.016,leaf,word(n::LEAF));
        return;
    }
    let width=half*select(1.0,1.38,is(SEAL));
    blade(at,UP,ray(a),length,width,rise,0.17*length,leaf*(0.84+0.32*rand()),word(n::LEAF));
}

// A flower that hangs down.
fn pendant(at:vec3f,a:f32,length:f32,r:f32) {
    let tips=petal_colour();
    tube(at,beside(at,a,0.28*length,-length),0.42*r,r,tips,7u);
    for(var j=0u;j<6u;j++) {
        blade_twisted(at,-UP,ray(a+1.047*f32(j)),1.28*r,0.55*r,1.1*length,-0.003,tips,word(n::FLOWER),1.45);
    }
}

// Flowers on thin stalks from one place.
fn grow_spray(at:vec3f,count:u32,reach:f32,rise:f32,size:f32,petals:u32) {
    for(var k=0u;k<count;k++) {
        let a=phase+golden(k);
        let t=(f32(k)+rand())/f32(count);
        let tip=beside(at,a,reach*sqrt(t),rise*(1.0-0.34*t+0.25*rand()));
        green_twig(at,tip,0.00065);
        flower_with(tip,unit(UP+ray(a)*0.65),size,petals,petal_colour(),middle);
    }
}

// A leaf that is divided twice.
fn fern(at:vec3f,a:f32) {
    let leaf=leaf_colour();
    let end=beside(at,a,number(n::LEAF_LENGTH),0.07*(rand()-0.5));
    green_twig(at,end,0.001);
    for(var j=1u;j<=6u;j++) {
        let joint=mix(at,end,f32(j)/7.0);
        for(var side=-1.0;side<=1.0;side+=2.0) {
            let b=a+side*(1.0+0.41*rand());
            let tip=beside(joint,b,0.5*number(n::LEAF_SPAN)*(1.25-0.09*f32(j)),0.01);
            green_twig(joint,tip,0.0006);
            for(var k=1u;k<=6u;k++) {
                blade(mix(joint,tip,f32(k)/6.0),UP,ray(b+select(-0.86,0.86,k%2u==1u)),0.015,0.004,0.006,0.003,leaf,
                    word(n::LEAF));
            }
        }
    }
}

// What the stem has at its node `at`, besides a leaf. `t` is how far up it is, and `b` the way
// the leaf looks.
fn grow_node(at:vec3f,a:f32,b:f32,j:u32,t:f32) {
    let tips=petal_colour();
    switch count_at(n::FORM) {
        case SEAL:{
            if t<=0.32 || t>=0.89 {return;}
            for(var side=-1.0;side<=1.0;side+=2.0) {
                let bud=beside(at,b,0.008*side,-0.016);
                green_twig(at,bud,0.0008);
                pendant(bud,b,0.019,0.004);
            }
        }
        case BREECHES:{
            if t<=0.37 {return;}
            let lip=beside(at,b,0.008,-0.018);
            green_twig(at,lip,0.0011);
            for(var side=-1.0;side<=1.0;side+=2.0) {tube(lip,beside(lip,a,0.008*side,0.016),0.005,0.002,tips,7u);}
            ball(lip,UP,0.005,0.005,core_colour());
        }
        case ZIG,BLUE:{
            if t>0.26 {grow_spray(at,10u,0.022,0.019,0.005,6u);}
        }
        case HEART:{
            if t<=0.54 {return;}
            let branch=beside(at,golden(j)+a,0.27*(1.27-t),0.105);
            green_twig(at,branch,0.0026);
            for(var k=1u;k<=4u;k++) {
                let base=mix(at,branch,f32(k)/4.0);
                let tip=beside(base,b+golden(k),0.048,0.052);
                green_twig(base,tip,0.0013);
                lamina(base,b,0.29,0.006);
                middle=select(colour_at(n::YELLOW),colour_at(n::RUST),rand()<0.38);
                grow_spray(tip,5u,0.043,0.026,0.012,13u);
            }
        }
        default:{}
    }
}

fn grow_understory(count:u32,start:f32) {
    phase=start;
    middle=core_colour();
    let spread=number(d::PLANT_SPREAD);

    // Leaves from the ground, which bend with the first stem.
    if is(HEART) {
        for(var i=0u;i<8u;i++) {lamina(vec3f(0.0),phase+golden(i),1.16,0.04+0.1*rand());}
    }
    if on(n::BASAL_ONLY) {
        for(var i=0u;i<6u;i++) {
            let a=phase+golden(i);
            let scale=0.72+0.36*rand();
            let at=beside(vec3f(0.0),a,0.19*spread*scale,min(0.07,0.39*tall())*(0.5+rand()));
            green_twig(vec3f(0.0),at,0.0014);
            fern(at,a);
        }
    }

    let arched=on(n::ARCHED);
    let nodes=count_at(n::NODES);
    let stalk=select(leaf_colour(),colour_at(n::STALK),on(n::TINTED));
    for(var i=0u;i<count;i++) {
        let a=phase+golden(i);
        var height=tall();
        if i>0u {height*=0.64+0.34*rand();}
        var reach=spread*number(n::REACH);
        if !arched {reach=spread*(0.13+0.19*rand());}
        begin_stem(i,vec3f(0.0),beside(vec3f(0.0),a,reach,height*select(1.0,0.87,arched)));

        var last=vec3f(0.0);
        for(var j=1u;j<=nodes;j++) {
            let t=f32(j)/f32(nodes);
            let b=a+select(-1.29,1.29,j%2u==1u);
            var at=beside(vec3f(0.0),a,reach*power(t,select(1.72,1.34,arched)),
                height*select(t,2.18*t-1.31*t*t,arched));
            if is(ZIG) {at+=ray(b)*0.024;}
            twig(last,at,select(0.0011,0.0022,tall()>0.4),stalk);
            last=at;
            if t>select(0.22,0.08,is(HEART)) && !on(n::BASAL_ONLY) && (!is(HEART) || t<0.68) {
                let foot=at-ray(b)*select(0.0,0.014,is(BELL));
                lamina(foot,b,1.34-0.47*t,select(0.014,-0.055,is(BELL)));
            }
            grow_node(at,a,b,j,t);
        }
        if is(BELL) {pendant(last,a,0.062,0.009);}
    }
}

// Two round leaves on bent stalks and, if `flowering`, a flower between them on the ground.
fn grow_ginger(i:u32,base:vec3f,end:vec3f,a:f32,flowering:bool) {
    let leaf=leaf_colour();
    let tips=petal_colour();
    if i>0u {green_twig(vec3f(0.0),base,0.0013);}
    for(var side=-1.0;side<=1.0;side+=2.0) {
        let out=ray(a+1.39*side);
        let rise=0.157-0.012*f32(i)-0.006*rand();
        var last=base;
        for(var k=1u;k<=10u;k++) {
            let t=f32(k)/10.0;
            let next=base+out*(0.047*t*t)+UP*(rise*t*(1.58-0.58*t));
            tube(last,next,0.0018,0.0018,leaf,6u);
            last=next;
        }
        own(FAN_LEAF,8u,64u,false,Own(vec4f(last,0.0),vec4f(out,0.0),vec4f(0.0),vec4f(0.0),leaf*(0.82+0.26*rand()),
            vec3f(0.0),0.0));
    }
    if !flowering {return;}

    let axis=unit(ray(a)*0.36+UP);
    let at=mix(base,end,0.07);
    green_twig(base,at,0.0012);
    ball(at,axis,0.009,0.01,tips);
    for(var k=0u;k<3u;k++) {
        blade(at+axis*0.008,axis,around(axis,2.094*f32(k)),0.014,0.006,0.004,0.004,tips,word(n::SPARE));
    }
}
