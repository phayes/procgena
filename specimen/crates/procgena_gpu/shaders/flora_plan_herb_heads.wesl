// The flower heads of the meadow and prairie herbs of `flora_plan_herbs`, and what all plants of
// that layout share. After ProcThreeTree 2.31.0, plants/herb.js. See flora/LICENSE-TreeGen.
//
// This draws random numbers in the same order as ProcThreeTree, so that equal seeds give equal
// plants. Lengths are in metres.
import package::flora_common::p;
import package::surface::{PI, UP, unit};
import package::flora_plan_data as d;
import package::flora_plan_data::{word, number, colour_at, rand, ray, around};
import package::flora_plants_plan::TURN;
import package::flora_plan_brush::{tube, bead, blade, blade_twisted, count_at, on, power, buds, leaf_colour,
    petal_colour, core_colour};
import package::flora_plan_values::herbs as n;

// Heads, in the order of plan-herbs.mjs. Those before `RAY` take the place of side branches.
const BRUSH=0u;
const PEA=1u;
const LIP=2u;
const BUTTON=3u;
const SPIRE=4u;
const ONION=5u;
const THIMBLE=6u;
const BEARD=7u;
const SENNA=8u;
const BELLS=9u;
const PHLOX=10u;
const VERVAIN=11u;
const OBEDIENT=12u;
const TRUMPET=13u;
const CLUB=14u;
const PLUME=15u;
const BUTTONS=16u;
const AXILLARY=17u;
const RAY=18u;
const DAISY=19u;
const SMOKE=20u;
const FLAT=21u;
const GLOBE=22u;
const CYME=23u;
const CORYMB=24u;
const FUZZ=25u;
const FROST=26u;
const COMPOUND=27u;
const BERGAMOT=28u;
fn is(form:u32) -> bool {return count_at(n::FORM)==form;}

// What all plants share --------------------------------------------------------------------

// `i` times the golden angle, less all full turns, so that it is exact for any number of leaves.
fn golden(i:u32) -> f32 {return f32(i*1640531527u)*(6.28318530717959/4294967296.0);}
// The height of the species.
fn tall() -> f32 {return number(d::PLANT_HEIGHT);}
fn twig(a:vec3f,b:vec3f,r:f32,colour:vec3f) {tube(a,b,r,0.74*r,colour,4u);}
fn green_twig(a:vec3f,b:vec3f,r:f32) {twig(a,b,r,leaf_colour());}
fn ball(at:vec3f,axis:vec3f,width:f32,height:f32,colour:vec3f) {bead(at,axis,width,height,colour,7u,4u);}
// The place `out` from `at` in the direction of the angle `a`, and `up` higher.
fn beside(at:vec3f,a:f32,out:f32,up:f32) -> vec3f {return at+ray(a)*out+UP*up;}

// A small open flower that faces along `axis`.
fn flower(at:vec3f,axis:vec3f,r:f32,petals:u32,colour:vec3f) {flower_with(at,axis,r,petals,colour,core_colour());}
fn flower_with(at:vec3f,axis:vec3f,r:f32,petals:u32,colour:vec3f,middle:vec3f) {
    for(var k=0u;k<petals;k++) {
        blade(at,axis,around(axis,f32(k)*2.0*PI/f32(petals)),r,0.43*r,0.22*r,0.08*r,colour,word(n::FLOWER));
    }
    ball(at,axis,0.24*r,0.26*r,middle);
}

// Heads at the tip of a stem ---------------------------------------------------------------

fn grow_smoke(at:vec3f,r:f32,colour:vec3f) {
    let c=mix(colour,colour_at(n::BLOSSOM),0.65);
    let start=6.28*rand();
    for(var j=0u;j<3u;j++) {
        let out=ray(start+2.0944*f32(j));
        let reach=0.034+0.021*rand();
        var last=at;
        for(var k=1u;k<=8u;k++) {
            let t=f32(k)/8.0;
            let next=at+out*(reach*sin(1.57*t))+UP*(reach*t*(2.0-1.7*t));
            twig(last,next,0.00095,c);
            last=next;
        }
        let axis=unit(out*0.34-UP);
        bead(last+axis*r,axis,0.72*r,r,c,8u,5u);
        ball(last+axis*(1.95*r),axis,0.37*r,0.24*r,core_colour());
        for(var k=0u;k<5u;k++) {
            blade(last,axis,around(axis,1.257*f32(k)),0.56*r,0.22*r,2.0*r,0.21*r,c,word(n::FLOWER));
        }
    }
}

fn grow_globe(at:vec3f,r:f32,colour:vec3f) {
    ball(at,UP,0.72*r,0.78*r,colour);
    for(var i=0u;i<64u;i++) {
        let y=1.0-f32(i)/32.0;
        let axis=ray(golden(i))*sqrt(1.0-y*y)+UP*y;
        bead(at+axis*(0.76*r),axis,0.15*r,0.28*r,colour*(0.8+0.45*rand()),4u,2u);
    }
}

fn grow_daisy(at:vec3f,r:f32,colour:vec3f) {
    let side=ray(6.28*rand());
    let rays=count_at(n::RAYS);
    let drop=number(n::DROP);
    var rise=4.0;
    if drop==0.0 {
        if rays==24u {rise=0.35+0.32*rand();} else {rise=0.5+rand();}
    }
    let axis=unit(side+UP*rise);

    if on(n::CONED) {
        bead(at+axis*(0.39*r),axis,0.28*r,0.54*r,core_colour(),12u,5u);
    } else {
        bead(at,axis,0.32*r,r*select(0.2,0.56,drop!=0.0),core_colour(),12u,5u);
    }
    let length=r*select(select(0.8,0.5,drop!=0.0),0.29,on(n::CONED));
    for(var k=0u;k<rays;k++) {
        let dir=around(axis,f32(k)*2.0*PI/f32(rays));
        var tip=drop;
        if drop==0.0 {tip=0.32*(rand()-0.7);}
        blade(at+dir*(0.2*r),axis,dir,length,r*select(0.2,0.1,rays>15u),r*tip,0.11*r,colour,word(n::FLOWER));
    }
}

fn grow_flat(at:vec3f,r:f32,colour:vec3f) {
    let side=ray(6.28*rand());
    let axis=unit(side*(0.38+rand())+UP);
    for(var k=0u;k<count_at(n::PETALS);k++) {
        blade(at,axis,around(axis,2.094*f32(k)),r,0.62*r,0.1*r,0.04*r,colour,word(n::FLOWER));
    }
    ball(at,axis,0.17*r,0.1*r,core_colour());
}

// An aster with many narrow rays.
fn grow_rays(at:vec3f,r:f32,colour:vec3f) {
    let side=ray(6.28*rand());
    let axis=unit(side+UP*(0.55+rand()));
    if on(n::RAISED) {
        bead(at+axis*(0.15*r),axis,number(n::DISC)*r,0.22*r,core_colour(),10u,4u);
    } else {
        ball(at,axis,number(n::DISC)*r,0.17*r,core_colour());
    }
    for(var i=0u;i<count_at(n::RAY_COUNT);i++) {
        let length=r*(0.83+0.21*rand());
        let rise=0.45*r*(rand()-0.5);
        blade(at,axis,around(axis,golden(i)),length,r*number(n::RAY_WIDTH),rise,0.13*r,colour,word(n::FLOWER));
    }
}

// A flat or domed head of many small flowers on their own stalks.
fn grow_florets(at:vec3f,r:f32,colour:vec3f,count:u32) {
    let leaf=leaf_colour();
    let flat=is(CORYMB) || is(FUZZ);
    let frost=is(FROST);
    if frost {bead(at,UP,0.95*r,0.57*r,colour_at(n::INVOLUCRE),9u,4u);}
    let w=r*select(0.87,0.84,frost)/sqrt(f32(count));
    for(var j=0u;j<count;j++) {
        let t=(f32(j)+0.5)/f32(count);
        let dir=around(UP,golden(j)+0.18*rand());
        let z=select(number(n::DOME)*(1.0-t),0.55-0.3*t,frost);
        let end=at+dir*(r*sqrt(t))+UP*(r*(z+0.1*rand()));
        let c=colour*(0.75+0.52*rand());
        let joint=mix(at,end,0.55)-UP*select(0.0,0.25*r,flat);
        twig(at,joint,0.11*w,leaf);
        twig(joint,end,0.09*w,leaf);
        grow_floret(end,w,j,c);
    }
}
fn grow_floret(at:vec3f,w:f32,j:u32,colour:vec3f) {
    let petal=word(n::FLOWER);
    let core=core_colour();
    switch count_at(n::FORM) {
        case CORYMB:{
            bead(at,UP,w,0.77*w,colour,5u,2u);
            for(var k=0u;k<7u;k++) {
                blade(at,UP,ray(golden(k)),1.18*w,0.32*w,0.88*w,0.22*w,colour,petal);
            }
        }
        case CYME:{
            bead(at,UP,w,0.77*w,colour,5u,2u);
            if j%6u!=0u {bead(at+UP*(0.7*w),UP,0.53*w,0.53*w,core,5u,2u);}
            for(var k=0u;k<5u;k++) {
                let side=around(UP,1.257*f32(k));
                blade(at,UP,side,1.21*w,0.42*w,-0.85*w,0.46*w,colour,petal);
                bead(at+UP*(0.74*w)+side*(0.42*w),UP,0.25*w,0.4*w,core,4u,2u);
            }
        }
        case FUZZ,FROST:{
            let frost=is(FROST);
            bead(at,UP,w,0.77*w,colour,5u,2u);
            for(var k=0u;k<5u;k++) {
                let side=ray(golden(k)+f32(j));
                let rise=w*(0.52+rand());
                blade(at+side*(0.4*w),UP,side,0.7*w,w*select(0.063,0.19,frost),rise,0.0,
                    select(colour,core,k==0u && frost),petal);
            }
        }
        default:{
            for(var k=0u;k<15u;k++) {
                let bud=beside(at,golden(k),0.008*sqrt(f32(k)/15.0),0.007-0.00033*f32(k)+0.002*rand());
                green_twig(at,bud,0.00045);
                bead(bud,UP,0.0038,0.0036,colour,5u,2u);
            }
        }
    }
}

// A head of the radius `r`.
fn grow_head(at:vec3f,r:f32) {
    let colour=petal_colour()*(0.82+0.36*rand());
    if buds() {
        ball(at,UP,0.25*r,0.36*r,leaf_colour());
        return;
    }
    switch count_at(n::FORM) {
        case SMOKE:{grow_smoke(at,r,colour);}
        case GLOBE:{grow_globe(at,r,colour);}
        case DAISY:{grow_daisy(at,r,colour);}
        case FLAT:{grow_flat(at,r,colour);}
        case RAY:{grow_rays(at,r,colour);}
        default:{
            let satellite=on(n::SATELLITE) && r==number(n::SATELLITE);
            grow_florets(at,r,colour,select(count_at(n::FLORETS),48u,satellite));
        }
    }
}

// Heads along the top of a stem ------------------------------------------------------------

// The upper part of a stem, which the head covers.
struct Top {start:vec3f, end:vec3f, a:f32}
fn top_at(s:Top,t:f32) -> vec3f {return mix(s.start,s.end,t);}

// The florets of a blazing star, fanned out from inside their bracts. Their thin styles reach
// past the rim.
fn grow_floret_tuft(hub:vec3f,angle:f32,count:u32) {
    let radius=number(n::FLORET_RADIUS);
    let tips=petal_colour();
    for(var i=0u;i<count;i++) {
        let out=ray(angle+golden(i)+0.35*rand());
        let r=sqrt((f32(i)+0.5)/f32(count));
        let root=hub+out*(0.22*radius*r);
        let mouth=root+out*(0.62*radius*r)+UP*(radius*(0.85-0.52*r*r+0.26*rand()));
        let reach=radius*(0.12+0.36*rand())*r;
        let tip=mouth+out*reach+UP*(radius*(0.24+0.55*rand()));
        tube(root,mouth,0.13*radius,0.075*radius,tips*(0.68+0.54*rand()),3u);
        tube(mouth,tip,0.037*radius,0.009*radius,tips*(1.2+0.6*rand()),3u);
    }
}

// Flowers all the way up a spike, with buds at its foot or its tip.
fn grow_spike(s:Top) {
    let form=count_at(n::FORM);
    let brush=form==BRUSH;
    let count=select(select(24u,20u,form==LIP),76u,brush);
    let leaf=leaf_colour();
    let tips=petal_colour();
    for(var k=0u;k<count;k++) {
        let t=f32(k)/f32(count);
        let base=top_at(s,1.0-number(n::SPIKE)*(1.0-t));
        let a=s.a+golden(k);
        let w=number(n::RADIUS)*(1.0-0.28*t);
        let at=base+ray(a)*(0.68*w);
        let bud=buds() || select(t>0.87,t<0.24,brush);
        tube(base,at,0.29*w,0.36*w,select(tips,leaf,bud),5u);
        if bud {
            bead(at,UP,0.42*w,0.55*w,select(leaf,0.46*tips,brush),5u,3u);
            continue;
        }
        switch form {
            case BRUSH:{grow_floret_tuft(at,a,22u);}
            case LIP:{grow_lobelia(base,at,a,w);}
            default:{grow_lupine(at,a,w);}
        }
    }
}
fn grow_lobelia(base:vec3f,at:vec3f,a:f32,w:f32) {
    let tips=petal_colour();
    blade(base,UP,ray(a),1.41*w,0.32*w,-0.008,0.003,leaf_colour(),word(n::SPARE));
    for(var j=-1.0;j<=1.0;j+=1.0) {
        blade(at,UP,ray(a+0.63*j),0.65*w,0.22*w,-0.25*w,0.09*w,tips,word(n::FLOWER));
    }
    for(var j=-1.0;j<=1.0;j+=2.0) {
        blade(at,UP,ray(a+0.28*j),0.36*w,0.16*w,0.63*w,0.0,tips,word(n::FLOWER));
    }
    ball(at,ray(a),0.22*w,0.16*w,core_colour());
}
fn grow_lupine(at:vec3f,a:f32,w:f32) {
    let tips=petal_colour();
    for(var j=-1.0;j<=1.0;j+=2.0) {
        blade(at,UP,ray(a+0.6*j),0.69*w,0.28*w,-0.25*w,0.003,tips,word(n::FLOWER));
    }
    ball(at,ray(a),0.48*w,0.48*w,tips);
    blade(at,UP,ray(a),0.28*w,0.55*w,0.79*w,0.0,core_colour(),word(n::FLOWER));
}

// Heads without stalks, each in a dark cup of bracts.
fn grow_buttons(s:Top) {
    for(var j=0u;j<10u;j++) {
        let a=s.a+golden(j);
        let at=top_at(s,1.0-number(n::SPIKE)*f32(j)/10.0)+ray(a)*0.009;
        ball(at,UP,0.009,0.008,0.74*leaf_colour());
        grow_floret_tuft(at+UP*0.006,a,48u);
    }
}

// Several narrow spires from one place.
fn grow_spires(s:Top) {
    let base=top_at(s,1.0-number(n::SPIKE));
    for(var j=0u;j<6u;j++) {
        var tip=s.end;
        if j>0u {tip=beside(base,s.a+golden(j),0.071,0.31+0.12*rand());}
        green_twig(base,tip,0.0018);
        for(var k=0u;k<80u;k++) {
            let u=f32(k)/80.0;
            let w=number(n::RADIUS)*(1.0-0.76*u);
            bead(mix(base,tip,0.32+0.68*u)+ray(golden(k))*(0.55*w),UP,0.64*w,w,petal_colour(),4u,2u);
        }
    }
}

// Bells that hang from a bent neck.
fn grow_onion(s:Top) {
    var hub=s.end;
    let radius=0.018+0.012*rand();
    for(var j=1u;j<=8u;j++) {
        let t=PI*f32(j)/8.0;
        let next=beside(s.end,s.a,radius*(1.0-cos(t)),radius*sin(t));
        green_twig(hub,next,0.002);
        hub=next;
    }
    for(var k=0u;k<24u;k++) {
        let axis=unit(ray(s.a+golden(k))-UP*(0.18+0.09*f32(k)));
        let neck=hub+axis*(0.035+0.017*rand());
        green_twig(hub,neck,0.0006);
        let rim=neck-UP*0.01;
        tube(neck,rim,0.002,0.005,petal_colour(),7u);
        flower(rim,-UP,0.006,6u,petal_colour());
    }
}

// A cone of small petals around a dark middle.
fn grow_thimble(s:Top) {
    ball(s.end,UP,0.009,0.022,colour_at(n::BERRY));
    for(var j=0u;j<38u;j++) {
        let out=ray(golden(j));
        let neck=s.end+out*0.007+UP*(0.00024*f32(j)-0.009);
        let length=0.006+0.005*rand();
        blade(neck,UP,out,length,0.0027,0.005,0.002,petal_colour()*(0.74+0.56*rand()),word(n::FLOWER));
    }
}

fn grow_trumpets(s:Top) {
    let beard=is(BEARD);
    for(var k=0u;k<17u;k++) {
        let out=ray(s.a+golden(k));
        let base=top_at(s,0.69+0.019*f32(k));
        let neck=base+out*(select(0.12,0.026,beard)*(1.0-f32(k)/24.0))+UP*0.015;
        green_twig(base,neck,0.001);
        let axis=unit(out+UP*select(0.49,-0.26,beard));
        let rim=neck+axis*select(0.006,0.024,beard);
        tube(neck,rim,0.002,0.006,petal_colour(),8u);
        flower(rim,axis,select(0.018,0.007,beard),5u,select(petal_colour(),colour_at(n::PALE),beard));
    }
}

fn grow_bells(s:Top) {
    let blue=is(BELLS);
    let tips=petal_colour();
    for(var k=0u;k<8u;k++) {
        let out=ray(s.a+golden(k));
        let base=top_at(s,0.83+0.02*f32(k));
        let reach=(0.023+0.045*rand())*select(0.66,0.72,blue);
        let neck=s.end+out*reach-UP*select(0.002*f32(k),0.016+0.004*f32(k),blue);
        if blue {
            let bend=mix(base,neck,0.6)+UP*0.032;
            green_twig(base,bend,0.0014);
            green_twig(bend,neck,0.0011);
        } else {
            green_twig(base,neck,0.0011);
        }
        let axis=unit(out+UP*select(1.6,-1.8,blue));
        let rim=neck+axis*0.022;
        if blue && k<3u {
            ball(neck,axis,0.007,0.011,colour_at(n::YOUNG));
        } else {
            tube(neck,rim,0.002,select(0.002,0.011,blue),tips,8u);
            flower(rim,axis,select(0.013,0.012,blue),5u,tips);
        }
    }
}

// Long narrow spikes, of which a band is in flower if `flowering`.
fn grow_wands(s:Top,flowering:bool) {
    let vervain=is(VERVAIN);
    let tips=petal_colour();
    for(var j=0u;j<select(1u,10u,vervain);j++) {
        let base=top_at(s,0.61+0.025*f32(j));
        var top=s.end;
        var foot=top_at(s,select(0.77,0.89,vervain));
        if j>0u {
            top=beside(s.end,s.a+golden(j),0.19-0.013*f32(j),0.023*f32(j)-0.235);
            foot=top-UP*0.105;
        }
        green_twig(base,foot,0.0016);
        green_twig(foot,top,0.002);
        let r=select(0.006,0.004,vervain);
        for(var k=0u;k<48u;k++) {
            let t=f32(k)/48.0;
            let at=mix(foot,top,t);
            let a=s.a+select(0.5*PI*f32(k),golden(k),vervain);
            let out=unit(ray(a)+UP*0.36);
            bead(at+out*r,out,r,1.3*r,select(leaf_colour(),tips,t>0.7),5u,3u);
            if !flowering || t<=select(0.1,0.38,vervain) || t>=0.72 {continue;}
            let lip=at+out*select(0.027,0.009,vervain);
            tube(at,lip,0.48*r,r,tips,6u);
            if vervain {
                flower(lip,out,0.004,5u,tips);
                continue;
            }
            for(var side=-1.0;side<=1.0;side+=2.0) {
                blade(lip,UP,ray(a),0.01,0.006,0.007*side,0.002*side,tips,word(n::FLOWER));
            }
        }
    }
}

// Grows the head of a stem without side branches. Returns false for other plants.
fn grow_top(s:Top) -> bool {
    switch count_at(n::FORM) {
        case BRUSH,PEA,LIP:{grow_spike(s);}
        case BUTTON:{grow_buttons(s);}
        case SPIRE:{grow_spires(s);}
        case ONION:{grow_onion(s);}
        case THIMBLE:{grow_thimble(s);}
        case BEARD,SENNA:{grow_trumpets(s);}
        case BELLS,PHLOX:{grow_bells(s);}
        case VERVAIN,OBEDIENT:{grow_wands(s,true);}
        default:{return false;}
    }
    return true;
}

// The head of a stem with side branches, or of one of these, and smaller ones around it.
fn grow_crown(s:Top) {
    let radius=number(n::RADIUS);
    grow_head(s.end,radius);
    if on(n::JOINTED) {
        for(var i=0u;i<5u;i++) {
            let tip=beside(s.end,s.a+golden(i),0.025,0.012*sin(golden(i)));
            green_twig(top_at(s,0.94),tip,0.0015);
            if i==0u {grow_head(tip,radius);} else {ball(tip,UP,0.005,0.007,leaf_colour());}
        }
    }
    if on(n::SATELLITE) {
        for(var i=0u;i<3u;i++) {
            let tip=beside(s.end,s.a+golden(i),0.137,-0.056-0.045*rand());
            twig(top_at(s,0.87),tip,0.0035,colour_at(n::PEDUNCLE));
            grow_head(tip,number(n::SATELLITE));
        }
    }
    for(var i=0u;i<count_at(n::CLUSTER);i++) {
        let tip=beside(s.end,s.a+golden(i),select(0.044,0.032+0.005*f32(i),on(n::CLUSTERED)),0.044*(rand()-0.6));
        green_twig(top_at(s,0.82),tip,0.0009);
        grow_head(tip,radius);
    }
}
