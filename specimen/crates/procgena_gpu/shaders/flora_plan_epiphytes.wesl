// Places air plants, bromeliads and mistletoe cactus. After ProcThreeTree 2.31.0,
// nature/{epiphytes,ecuador-epiphytes}.js. See flora/LICENSE-TreeGen.
import package::surface::{PI, UP};
import package::flora_plan_data::{number, rand};
import package::flora_plants_plan::{TAU, TURN};
import package::flora_plan_brush::{begin_layout, end_layout, power, count_at};
import package::flora_plan_herb::{ink, polar, either_way, varied, new_limb, stem, ball, BARK, LEAF, PETAL, FRUIT};
import package::flora_plan_growth::{base, accent, beyond, begin_tube, begin_thread, mark, REACH, begin_net, knot, strap,
    Sway, STILL, bulb, needle_across, trumpet, Trumpet, bloom, Bloom, corolla, Corolla};
import package::flora_plan_flesh::{pulp, Pulp};
import package::flora_plan_looks::ONE_TONE;
import package::flora_plan_values::epiphytes as n;

// Forms, in the order of plan-epiphytes.mjs.
const XERIC=0u;
const SPANISH=1u;
const BLUSH=2u;
const QUILL=3u;
const RECURVATA=4u;
const TECTORUM=5u;
const MONOSTACHIA=6u;
const COMPLANATA=7u;
const CHANTINII=8u;
const CONIFERA=9u;
const SANGUINEA=10u;

fn plain_pulp(length:f32,width:f32,thick:f32) -> Pulp {return Pulp(length,width,thick,0.0,vec3f(0.0),vec3f(0.0));}

// Air plants --------------------------------------------------------------------------------

// Silver leaves that roll up at their ends.
fn rolled(a:f32,length:f32,curl:f32,t:f32) -> vec3f {
    let reach=0.16*t+0.84*(1.0-cos(curl*t))/curl;
    return polar(a+0.38*curl*t*t,length*reach,length*(0.09*t+1.22*sin(t*curl)/curl));
}
fn silver_plant(phase:f32) {
    let count=count_at(n::COUNT);
    for(var i=0u;i<count;i++) {
        let a=phase+f32(i)*TURN;
        let k=f32(i)/f32(count);
        let skin=varied(base(),0.28);
        let length=(0.97-0.42*k)*(0.9+0.19*rand());
        let curl=(1.0-k)*4.53+0.61+0.56*either_way();
        let width=number(n::WIDTH)*(1.4-0.65*k);
        let tint=varied(skin,0.2);
        new_limb(vec3f(0.0),rolled(a,length,curl,1.0));

        let side=cross(polar(a,1.0,0.0),UP);
        let cols=select(6u,8u,width>=0.044);
        begin_net(30u,cols,LEAF,false);
        for(var j=0u;j<=30u;j++) {
            let t=f32(j)/30.0;
            let middle=rolled(a,length,curl,t);
            let w=width*(0.012+power(sin(PI*t),0.49)*(1.0-0.93*(t-0.5)))*(1.42-t);
            let turn=0.67*curl*t;
            for(var c=0u;c<=cols;c++) {
                let x=2.0*f32(c)/f32(cols)-1.0;
                let edge=abs(x);
                let light=(0.59+0.54*sqrt(t))*(1.0-0.095*edge+0.11*power(1.0-edge,12.0)+0.05*cos(7.0*x+6.0*t));
                knot(middle+side*(x*w*cos(turn))+UP*(w*(0.62*x*x+x*sin(turn))),
                    mix(tint*light,accent(),0.44*power(edge,5.0)));
            }
        }
    }
}

// Countless fine, curling threads hang in soft ropes.
struct Rope {foot:vec3f, a:f32, i:f32, swing:f32, long:f32}
fn rope_at(o:Rope,t:f32) -> vec3f {
    return beyond(o.foot,o.a,0.05*t+0.02*sin(5.0*t+o.i),-o.long*t)+polar(o.a+0.5*PI,0.045*o.swing*sin(3.4*t)*t,0.0);
}
fn spanish_moss(phase:f32) {
    let silver=1.32*mix(mix(base(),accent(),0.5),ink(0xd2dccdu),0.72);
    let ropes=count_at(n::COUNT)+6u;
    for(var i=0u;i<ropes;i++) {
        let a=phase+f32(i)*TURN;
        var h=1.0;
        if i>0u {h=0.42+0.58*rand();}
        let swing=either_way();
        let drop=0.06*rand();
        let o=Rope(polar(a,sqrt(f32(i)/f32(ropes))*0.15,1.0-drop),a,f32(i),swing,h-drop);
        new_limb(o.foot,rope_at(o,1.0));
        begin_tube(9u,3u,silver,FRUIT);
        for(var j=0u;j<=9u;j++) {
            let t=f32(j)/9.0;
            mark(j,rope_at(o,t),rope_at(o,min(1.0,t+REACH))-rope_at(o,max(0.0,t-REACH)),0.0026*(1.0-0.6*t));
        }

        let threads=u32(floor(88.0*h+0.5));
        for(var j=0u;j<threads;j++) {
            let at=rope_at(o,(f32(j)+rand())/f32(threads+2u));
            let q=rand()*TAU;
            let long=0.075+0.08*rand();
            let loops=3.0+4.0*rand();
            let wide=0.016+0.022*rand();
            let flip=select(-1.0,1.0,either_way()>0.0);
            begin_thread(5u,0.0074,varied(mix(silver,ink(0x8c9a84u),0.45*rand()),0.5),polar(q+1.2,1.0,0.4));
            for(var row=0u;row<=5u;row++) {
                let t=0.2*f32(row);
                mark(row,beyond(at,q+flip*loops*t,wide*sin(0.5*PI*min(1.0,2.2*t)),0.012*sin(9.0*t)-long*t),UP,0.0);
            }
        }
    }
}

// A tight ball of stiff, tapering leaves that blush towards the middle, with violet tubes.
fn blushing_plant(phase:f32) {
    let count=count_at(n::COUNT)+14u;
    for(var i=0u;i<count;i++) {
        let t=(f32(i)+0.3)/f32(count);
        let a=phase+f32(i)*TURN;
        let dir=normalize(polar(a,1.0,2.7*power(t,1.5)-0.1));
        let long=0.62*(1.0-0.36*t)*(0.9+0.2*rand());
        let skin=mix(mix(base(),ink(0xa9b7a2u),0.42),accent(),0.95*saturate(2.1*(t-0.42)));
        let foot=polar(a,0.05*(1.0-t),0.0);
        new_limb(foot,foot+dir*long);
        pulp(foot,dir,UP,skin,Pulp(long,0.052*(1.0-0.3*t),0.02,0.0,ink(0xd9ded2u),
            vec3f(0.2*either_way()*(1.0-t),0.0,0.0)),n::THORN);
    }
    let violet=ink(0x5b34adu);
    for(var i=0u;i<4u;i++) {
        let a=phase+f32(i)*TURN;
        let dir=normalize(polar(a,0.24,1.0));
        let at=polar(a,0.025,0.34);
        let long=0.3-0.03*f32(i);
        trumpet(at,dir,long,0.0145,violet,Trumpet(1.02,3.0,0.0,5u,7u,0.35,ink(0x7a4fd0u)));
        let mouth=at+dir*(long-0.01);
        for(var k=0u;k<5u;k++) {
            let out=normalize(dir+polar(1.257*f32(k),0.16,0.0));
            let tip=mouth+out*(0.07+0.015*rand());
            stem(mouth-dir*0.03,tip,0.0028,0.0022,select(violet,vec3f(1.0),k==0u),3u);
            ball(tip,out,0.007,0.012,select(ink(0xf2c51fu),ink(0xfbfbf4u),k==0u),3u,5u,FRUIT);
        }
    }
}

// Channelled leaves around a flat paddle of overlapping bracts.
fn pink_quill(phase:f32) {
    let count=count_at(n::COUNT);
    for(var i=0u;i<count;i++) {
        let a=phase+f32(i)*TURN;
        let k=f32(i)/f32(count);
        let skin=varied(base(),0.28);
        let length=(0.97-0.42*k)*(0.9+0.19*rand());
        let level=length*(1.0-0.93*k);
        let rise=length*(1.33*k+0.25);
        new_limb(vec3f(0.0),polar(a,level,rise));
        let twist=0.58*either_way();
        strap(vec3f(0.0),polar(a,1.0,0.0),UP,level,rise,number(n::WIDTH),skin,length*(0.46-0.31*k),n::LEAF,
            Sway(0.157*either_way(),twist,vec3f(0.0)));
    }

    let violet=ink(0x5a35b8u);
    let side=polar(phase,1.0,0.0);
    var face=polar(phase+0.5*PI,1.0,0.0);
    if face.z<0.0 {face=-face;}
    new_limb(vec3f(0.0),UP*1.1);
    stem(vec3f(0.0),UP*0.66,0.0085,0.0085,mix(base(),accent(),0.25),7u);
    let hot=mix(accent(),ink(0xff4faeu),0.5);
    for(var j=0u;j<21u;j++) {
        let t=f32(j)/20.0;
        let hand=select(-1.0,1.0,j%2u==1u);
        let at=UP*(0.66+0.44*t)+side*(0.004*hand);
        let wide=0.74+0.5*sin(PI*(0.1+0.66*t));
        let dir=normalize(side*(hand*(1.08-0.92*t*t))+UP*0.75);
        // Lower bracts are thicker, so each one laps over the next above it.
        pulp(at,dir,face,varied(hot,0.3),Pulp(0.2*wide,0.047*wide,0.027-0.016*t,0.0,ink(0xa8c25au),ink(0xffb3dcu)),n::PADDLE);
        if j!=6u && j!=11u && j!=14u {continue;}
        let edge=at+dir*(0.184*wide);
        trumpet(edge-dir*0.03,dir,0.045,0.008,violet,Trumpet(1.0,3.0,0.0,3u,6u,0.0,violet));
        corolla(edge+dir*0.012,normalize(side*hand+UP*0.35+face*0.8),0.088,violet,
            Corolla(3.0,1u,0.12,0.62,0.0,ink(0xefe6ffu),f32(j)),n::PETAL);
    }
}

// Wiry threads leave the middle in every direction and curl back.
fn ball_moss(phase:f32) {
    let grey=mix(base(),ink(0xa3b094u),0.7);
    let count=3u*count_at(n::COUNT);
    for(var i=0u;i<count;i++) {
        let y=1.0-1.62*(f32(i)+0.5)/f32(count);
        let a=phase+f32(i)*TURN;
        let dir=polar(a,sqrt(max(0.0,1.0-y*y)),y);
        let long=0.44*(0.72+0.45*rand());
        let curl=0.5+0.6*rand();
        // Tips hook back towards the plant, whichever way the leaf set out.
        let down=normalize(polar(a+1.9+0.9*either_way(),1.0,-0.45)-dir*0.5);
        new_limb(vec3f(0.0),dir*(long*(1.0-0.42*curl))+down*(0.62*long*curl));
        let skin=varied(mix(grey,accent(),0.4*rand()),0.5);
        begin_thread(6u,0.017,skin,polar(a+0.5*PI,1.0,0.5*either_way()));
        for(var j=0u;j<=6u;j++) {
            let t=f32(j)/6.0;
            mark(j,dir*(long*(t-0.42*curl*t*t))+down*(long*curl*(0.5*t*t+0.12*t*t*t)),UP,0.0);
        }
    }
    for(var i=0u;i<9u;i++) {
        // Thin upright stalks end in a few small bracts and seed capsules.
        let a=phase+f32(i)*TURN;
        let dir=normalize(polar(a,0.42*sqrt(f32(i)/9.0),1.0));
        let tip=dir*(0.47+0.08*either_way());
        new_limb(vec3f(0.0),tip);
        stem(dir*0.1,tip,0.0055,0.0035,mix(grey,ink(0x8c7a52u),0.4),4u);
        for(var k=0u;k<2u;k++) {
            pulp(tip,normalize(dir+polar(a+2.6*f32(k),0.35,0.0)),UP,mix(accent(),ink(0x8a6a4au),0.5),
                plain_pulp(0.085,0.0095,0.0095),n::CAPSULE);
        }
    }
}

// Long white hairs give every thin leaf a fuzzy coat.
struct Arch {dir:vec3f, out:vec3f, side:vec3f, long:f32, bend:f32, sweep:f32}
fn arch_at(o:Arch,s:f32) -> vec3f {
    return (o.dir*s+o.out*(o.bend*(0.9*s-1.6*s*s))+o.side*(o.sweep*s*s))*o.long;
}
fn snowball(phase:f32) {
    let snow=ink(0xe9ede4u);
    let silver=mix(mix(base(),ink(0x9db39au),0.4),snow,0.5);
    let count=count_at(n::COUNT);
    for(var i=0u;i<count;i++) {
        let t=(f32(i)+0.5)/f32(count);
        let a=phase+f32(i)*TURN;
        let dir=normalize(polar(a,1.0,3.2*power(t,1.5)-0.55));
        let long=0.5*(1.0-0.32*t)*(0.88+0.24*rand());
        let side=polar(a+0.5*PI,1.0,0.0);
        var out=normalize(cross(side,dir));
        if out.y<0.0 {out=-out;}
        // Soft leaves arch over, and each sweeps a little to one side.
        let o=Arch(dir,out,side,long,0.7-0.3*t,0.55*either_way());
        new_limb(vec3f(0.0),arch_at(o,1.0));
        begin_net(7u,2u,FRUIT,false);
        for(var j=0u;j<=7u;j++) {
            let s=f32(j)/7.0;
            for(var x=-1.0;x<=1.0;x+=1.0) {
                knot(arch_at(o,s)+side*(0.019*x*power(1.0-s,0.75)+0.0001)+out*(0.011*abs(x)*(1.0-s)),
                    silver*(0.72+0.34*s+0.08*abs(x)));
            }
        }
        for(var k=0u;k<46u;k++) {
            let s=0.06+0.93*f32(k)/46.0;
            let hand=select(-1.0,1.0,k%2u==1u);
            let q=hand*(0.9+0.35*either_way());
            let hair=normalize(side*sin(q)+out*(0.8*cos(q))+dir*1.25);
            needle_across(arch_at(o,s)+side*(0.015*hand*power(1.0-s,0.75)),hair,0.019*(1.0-0.3*s)*(0.7+0.6*rand()),0.0045,
                snow,dir);
        }
    }
}

// Rosettes ----------------------------------------------------------------------------------

fn rosette(phase:f32,f:u32) {
    let red=f==SANGUINEA;
    var tilt=vec2f(-0.167,1.512);
    if red {tilt=vec2f(-0.236,1.231);}
    if f==COMPLANATA {tilt=vec2f(-0.871,2.394);}
    if f==CHANTINII {tilt=vec2f(0.136,1.512);}
    let count=count_at(n::COUNT);
    for(var i=0u;i<count;i++) {
        let t=f32(i)/f32(count);
        let a=phase+f32(i)*TURN;
        let pitch=tilt.x+tilt.y*t;
        let long=select(0.676-0.131*t,0.704-0.459*t,red)*(0.867+0.228*rand());
        let inner=red && t>0.484;
        new_limb(vec3f(0.0),polar(a,long*cos(pitch),long*sin(pitch)));
        strap(vec3f(0.0),polar(a,1.0,0.0),UP,long*cos(pitch),long*sin(pitch),number(n::WIDTH),select(base(),accent(),inner),
            0.179*(1.0-0.816*t),select(n::LEAF,n::INNER,inner),
            Sway(0.0,0.267*either_way(),select(accent(),ink(0xfff8dcu),f==CHANTINII)));
    }
}

// Tubular flowers sit deep in the cup and rise from its floor.
fn cup_flowers(phase:f32) {
    for(var i=0u;i<11u;i++) {
        let k=f32(i)/11.0;
        let a=phase+f32(i)*TURN;
        let r=0.045*sqrt(k);
        let at=polar(a,0.5*r,0.02);
        let dir=normalize(polar(a,0.16+r,1.0));
        let c=mix(ink(0xffc40bu),ink(0xfff8dcu),0.25*rand());
        new_limb(at,at+dir*0.2);
        trumpet(at,dir,0.215-0.05*k,0.0115,c,Trumpet(1.15,3.0,0.0,4u,6u,0.3,c));
    }
}

// A neat cylinder of pressed bracts, green with brown stripes and red above.
fn bract_cylinder(phase:f32) {
    let lean=polar(phase,0.03,0.97);
    new_limb(vec3f(0.0),lean);
    begin_tube(14u,8u,base(),FRUIT);
    for(var j=0u;j<=14u;j++) {
        let t=f32(j)/14.0;
        mark(j,lean*t,lean,select(0.012,0.029*sqrt(max(0.02,1.0-power(2.0*t-1.0,4.0))),j>=7u));
    }
    for(var i=0u;i<9u;i++) {
        strap(lean*(0.12+0.045*f32(i)),polar(phase+f32(i)*TURN,1.0,0.0),UP,0.05,0.1,0.02,base(),-0.01,n::SHEATH,STILL);
    }
    let pale=mix(base(),ink(0xcfe0a0u),0.55);
    let white=ink(0xfff8dcu);
    for(var j=0u;j<78u;j++) {
        let t=f32(j)/78.0;
        let a=phase+f32(j)*TURN;
        let fade=sqrt(max(0.05,1.0-power(t,5.0)));
        let green=t<0.66;
        var c=pale;
        if !green {c=1.1*mix(accent(),ink(0xff7a3au),0.3*rand());}
        strap(lean*(0.5+0.47*t)+polar(a,0.024*fade,0.0),polar(a,1.0,0.0),UP,0.0125*fade,0.062,0.0215*fade+0.004,c,-0.002,
            select(n::TOP,n::BRACT,green),Sway(0.0,0.0,ink(0x5b2f1eu)));
        if t>0.12 && t<0.6 && j%7u==3u {
            trumpet(lean*(0.53+0.47*t)+polar(a,0.03,0.0),normalize(polar(a,1.0,0.7)),0.05,0.009,white,
                Trumpet(1.2,3.0,0.0,3u,6u,0.5,white));
        }
    }
}

fn arm_at(a:f32,h:f32,t:f32) -> vec3f {return polar(a,0.66*t,h*t+0.221*sin(PI*t)-0.424*t*t);}
fn hanging_flowers(phase:f32) {
    for(var i=0u;i<10u;i++) {
        let a=phase+f32(i)*TURN;
        let h=0.21+0.151*either_way();
        new_limb(vec3f(0.0),arm_at(a,h,1.0));
        begin_tube(10u,10u,accent(),BARK);
        for(var j=0u;j<=10u;j++) {
            let t=0.1*f32(j);
            mark(j,arm_at(a,h,t),arm_at(a,h,min(1.0,t+REACH))-arm_at(a,h,max(0.0,t-REACH)),0.006);
        }
        for(var k=0u;k<6u;k++) {
            let at=arm_at(a,h,0.763+0.044*f32(k));
            let q=a+f32(k)*TURN;
            strap(at,polar(q,1.0,0.0),UP,0.053,-0.063,0.018,accent(),0.0053,n::CLAW,STILL);
            if k%3u!=0u {continue;}
            bloom(beyond(at,q,0.053,-0.063),normalize(polar(a,1.0,-1.0)),0.021,ink(0xac49afu),
                Bloom(3.0,1u,0.62,1.0,ink(0xe9af32u),phase,false),n::SMALL);
        }
    }
}

// Bracts that shade from the accent colour to yellow around an upright cone.
fn bract_cone(phase:f32,striped:bool) {
    let lean=polar(phase,0.053,0.948);
    new_limb(vec3f(0.0),lean);
    begin_tube(6u,10u,base(),BARK);
    for(var j=0u;j<=6u;j++) {mark(j,lean*(f32(j)/6.0),lean,0.016);}
    for(var i=0u;i<7u;i++) {
        let rise=select(0.114,select(0.079,-0.159,i<4u),striped);
        strap(lean*(0.54+0.036*f32(i)),polar(phase+f32(i)*TURN,1.0,0.0),UP,0.227,rise,0.047,accent(),0.0227,n::SHEATH,STILL);
    }
    let yellow=ink(0xffc40bu);
    let count=select(63u,28u,striped);
    for(var j=0u;j<count;j++) {
        let t=f32(j)/f32(count);
        let a=phase+f32(j)*TURN;
        let r=select(0.133,0.074,striped)*(1.0-0.779*t*t*t);
        let at=lean*(0.691+0.309*t);
        strap(at,polar(a,1.0,0.0),UP,r,0.069,0.034,mix(accent(),yellow,power(t,1.19)),0.1*r,n::BRACT,STILL);
        if striped && j%3u==0u {
            strap(beyond(at,a,r,0.069),polar(a,1.0,0.0),UP,0.029,0.047,0.018,yellow,0.0029,n::CLAW,STILL);
        }
    }
}

// Mistletoe cactus --------------------------------------------------------------------------

// A hanging thread: where it ends, and how many threads fork from there. `next` counts those
// that are drawn.
struct Thread {end:vec3f, a:f32, long:f32, r:f32, forks:u32, next:u32}
// `depth` is 3 for the first thread of a branch and 0 for the last ones.
struct Droop {at:vec3f, a:f32, long:f32, spread:f32, drift:f32, first:bool}
fn droop_at(o:Droop,t:f32) -> vec3f {
    return beyond(o.at,o.a,o.spread*sin(0.5*PI*min(1.0,1.6*t)),
        select(0.0,0.05*sin(PI*min(1.0,1.4*t)),o.first)-o.long*t)+polar(o.a+0.5*PI,o.long*o.drift*sin(3.0*t),0.0);
}
fn draw_thread(at:vec3f,a:f32,long:f32,r:f32,depth:u32) -> Thread {
    let first=depth==3u;
    let drift=0.1*either_way();
    let o=Droop(at,a,long,select(0.045,0.17,first)*rand(),drift,first);
    let rows=select(4u,7u,first);
    begin_tube(rows,3u,varied(mix(base(),ink(0x86a85cu),0.4),0.4),FRUIT);
    for(var j=0u;j<=rows;j++) {
        let t=f32(j)/f32(rows);
        mark(j,droop_at(o,t),droop_at(o,min(1.0,t+REACH))-droop_at(o,max(0.0,t-REACH)),r*(1.0-0.12*t));
    }
    if depth<2u {
        // Small see-through berries.
        for(var k=0u;k<2u;k++) {
            if rand()>=0.3 {continue;}
            let out=polar(6.28*rand(),2.0*r,0.0);
            bulb(droop_at(o,0.2+0.7*rand())+out,UP,2.1*r,2.3*r,1.05*mix(accent(),vec3f(1.0),0.35),4u,6u,FRUIT,ONE_TONE,vec3f(0.0));
        }
    }
    var forks=0u;
    if depth>0u {forks=select(2u,3u,rand()<0.25);}
    return Thread(droop_at(o,1.0),a,long,r,forks,0u);
}
fn mistletoe(phase:f32) {
    let starts=u32(ceil(0.68*f32(count_at(n::COUNT))));
    // The threads on the way from the first one to the one that is drawn.
    var path:array<Thread,4>;
    for(var i=0u;i<starts;i++) {
        let a=phase+f32(i)*TURN;
        let at=polar(a,0.05*sqrt(f32(i)/f32(starts)),0.0);
        new_limb(at,at-UP);
        path[0]=draw_thread(at,a,0.27*(0.6+0.6*rand()),0.68*number(n::WIDTH),3u);
        var level=0u;
        loop {
            let o=path[level];
            if o.next>=o.forks {
                if level==0u {break;}
                level--;
                continue;
            }
            path[level].next++;
            let q=o.a+(f32(o.next)-0.5*f32(o.forks-1u))*1.7+0.5*either_way();
            let long=o.long*(0.55+0.45*rand());
            level++;
            path[level]=draw_thread(o.end,q,long,0.86*o.r,3u-level);
        }
    }
}

fn grow_epiphytes() {
    if begin_layout()==0u {return;}
    let phase=TAU*rand();
    let f=count_at(n::FORM);
    if f>=MONOSTACHIA && f<=SANGUINEA {rosette(phase,f);}
    switch f {
        case XERIC:{silver_plant(phase);}
        case SPANISH:{spanish_moss(phase);}
        case BLUSH:{blushing_plant(phase);}
        case QUILL:{pink_quill(phase);}
        case RECURVATA:{ball_moss(phase);}
        case TECTORUM:{snowball(phase);}
        case MONOSTACHIA:{bract_cylinder(phase);}
        case COMPLANATA:{hanging_flowers(phase);}
        case CHANTINII,CONIFERA:{bract_cone(phase,f==CHANTINII);}
        case SANGUINEA:{cup_flowers(phase);}
        default:{mistletoe(phase);}
    }
    end_layout();
}
