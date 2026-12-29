// Places plants of plantations: tea, coffee, cocoa, tobacco and sugar cane. After ProcThreeTree
// 2.31.0, nature/{garden,wilds}.js. See flora/LICENSE-TreeGen.
import package::surface::{PI, UP};
import package::flora_plan_data::{number, rand};
import package::flora_plants_plan::{TAU, TURN};
import package::flora_plan_brush::{begin_layout, end_layout, power, count_at};
import package::flora_plan_herb::{ink, polar, either_way, varied, new_limb, stem, ball, next_hoop, on_hoop, BARK, LEAF,
    FRUIT};
import package::flora_plan_growth::{base, accent, beyond, shaped_as, Turn, begin_tube, mark, REACH, bulb, begin_net, knot,
    strap, Sway, bloom, Bloom};
import package::flora_plan_looks::FLUTED;
import package::flora_plan_values::plantation as n;

// Forms, in the order of plan-plantation.mjs.
const TEA=0u;
const COFFEE=1u;
const COCOA=2u;
const TOBACCO=3u;

fn tobacco(phase:f32) {
    let count=count_at(n::COUNT);
    let w=number(n::WIDTH);
    new_limb(vec3f(0.0),UP);
    stem(vec3f(0.0),UP,0.022,0.005,base(),12u);
    for(var i=0u;i<count;i++) {
        let a=f32(i)*TURN+phase;
        let t=(f32(i)+0.5)/f32(count);
        let at=UP*(0.07+0.78*t);
        let twist=0.31*either_way();
        new_limb(at,at+polar(a,0.38-0.19*t,0.19*t-0.079));
        strap(at,polar(a,1.0,0.0),UP,0.38-0.19*t,0.19*t-0.079,w*(1.0-0.51*t),base(),0.15,n::LEAF,
            Sway(0.0,twist,vec3f(0.0)));
        if i>=9u {continue;}
        let top=polar(a,0.058,1.0+0.085*rand());
        stem(UP,top,0.004,0.009,base(),7u);
        bloom(top,UP,0.036,accent(),Bloom(5.0,1u,0.57,1.0,ink(0xe9af32u),phase,false),n::PETAL);
    }
}

// A branch from `start` to `end` that sways to one side by `sway` and bows up by `bow`.
struct Branch {start:vec3f, end:vec3f, side:vec3f, bow:f32}
fn branch_at(s:Branch,t:f32) -> vec3f {return mix(s.start,s.end,t)+(s.side+UP*s.bow)*sin(PI*t);}

fn bush(phase:f32) {
    let f=count_at(n::FORM);
    let tea=f==TEA;
    let coffee=f==COFFEE;
    let cocoa=f==COCOA;
    let count=count_at(n::COUNT);
    let w=number(n::WIDTH);
    let bark=ink(0x705342u);
    new_limb(vec3f(0.0),UP);
    stem(vec3f(0.0),UP,select(0.022,0.043,cocoa),0.005,bark,12u);
    for(var i=0u;i<count;i++) {
        let a=f32(i)*TURN+phase;
        let t=(f32(i)+0.5)/f32(count);
        var foot=0.031;
        if cocoa {foot=0.38+0.54*t;} else if coffee {foot=0.126+0.722*t;}
        let out=select(0.486,0.57,tea)*(1.0-0.58*t*t*t);
        var top:f32;
        if tea {top=0.54+0.29*t+0.18*rand();} else {top=foot+0.106+0.131*rand();}
        let sway=0.069*either_way();
        let s=Branch(UP*foot,polar(a,out,top),polar(a+0.5*PI,sway,0.0),select(0.048,-0.07,tea));
        new_limb(s.start,s.end);
        begin_tube(9u,7u,bark,BARK);
        for(var j=0u;j<=9u;j++) {
            let u=f32(j)/9.0;
            mark(j,branch_at(s,u),branch_at(s,min(1.0,u+REACH))-branch_at(s,max(0.0,u-REACH)),
                0.003+select(0.009,0.013,tea)*(1.0-u));
        }

        let nodes=select(9u,16u,tea);
        for(var j=1u;j<=nodes;j++) {
            let u=f32(j)/f32(nodes);
            let at=branch_at(s,select(u,0.19+0.81*u,tea));
            for(var m=0u;m<select(1u,2u,coffee);m++) {
                let right=select(j%2u==1u,m==0u,coffee);
                let d=a+select(-1.0,1.0,right)*(1.43-0.66*u)+select(0.36,0.89,tea)*either_way();
                let size=(0.84+0.32*rand())*(1.0-0.23*power(u,4.0));
                // How long and how wide the leaf is, in widths, and how far it rises.
                var o=vec3f(3.35,1.0,-0.034);
                if tea {o=vec3f(4.08,1.14,0.062);} else if cocoa {o=vec3f(4.2,1.0,-0.089);} else {o.y=0.74;}
                let rise=o.z+0.069*either_way();
                var colour=base()*(0.71+0.43*u);
                if tea {colour=mix(base(),accent(),0.64*power(u,4.0));}
                let arch=(0.021+0.029*rand())*size;
                let twist=0.49*either_way();
                let curve=0.43*w*either_way();
                strap(at,polar(d,1.0,0.0),UP,size*w*o.x,rise,w*size*o.y,colour,arch,n::LEAF,Sway(curve,twist,vec3f(0.0)));
                if !coffee || j>=8u {continue;}
                for(var k=0u;k<3u;k++) {
                    let berry=beyond(at,d+f32(k),0.021,0.011*either_way());
                    ball(berry,UP,0.014,0.016,select(base(),accent(),rand()<0.74),6u,9u,FRUIT);
                }
            }
        }
        if cocoa {
            let pod=polar(a,0.074,0.23+0.056*f32(i));
            stem(UP*(pod.y+0.043),pod,0.006,0.005,bark,7u);
            bulb(pod,normalize(polar(a,0.34,-0.94)),0.037,0.082,varied(accent(),0.28),11u,24u,FRUIT,FLUTED,vec3f(0.0));
        }
    }
}

// Sugar cane --------------------------------------------------------------------------------

fn cane_at(a:f32,r:f32,h:f32,t:f32) -> vec3f {return polar(a,r+0.12*(0.3+4.0*r)*t*t,h*t);}
fn sugar_cane(phase:f32) {
    let straw=mix(accent(),ink(0xb59a66u),0.5);
    let wax=ink(0xa58d8au);
    let count=count_at(n::COUNT);
    for(var i=0u;i<count;i++) {
        let a=phase+f32(i)*TURN;
        var h=0.72;
        if i>0u {h=0.56+0.16*rand();}
        let r=0.17*sqrt(f32(i)/f32(count));
        let waxy=mix(base(),wax,0.45+0.3*rand());
        let tint=mix(waxy,ink(0x7b4a52u),0.2*rand());
        new_limb(cane_at(a,r,h,0.0),cane_at(a,r,h,1.0));

        // Each of its 11 joints is a dark ring under a pale waxy band.
        begin_net(44u,8u,LEAF,true);
        for(var j=0u;j<=44u;j++) {
            let t=f32(j)/44.0;
            next_hoop(j,cane_at(a,r,h,t),cane_at(a,r,h,min(1.0,t+REACH))-cane_at(a,r,h,max(0.0,t-REACH)));
            let girth=number(n::WIDTH)*(1.0-0.35*t)*(1.0+0.12*pow(abs(cos(0.25*PI*f32(j))),14.0));
            var c=mix(tint,ink(0xddd6c8u),select(0.08,0.5,j%4u==3u));
            if j%4u==0u {c=0.6*tint;}
            for(var k=0u;k<8u;k++) {knot(on_hoop(TAU*f32(k)/8.0,girth),c);}
        }

        for(var k=0u;k<15u;k++) {
            let j=f32(k);
            let d=a+j*PI+0.5*either_way();
            let dead=k<3u;
            var length=0.3;
            if !dead {length=0.42+0.1*rand();}
            if k>12u {length*=0.8;}
            let lift=select(0.72-0.55*j/14.0,1.2,dead);
            var colour=straw;
            var bent=3.0;
            if !dead {
                colour=varied(mix(base(),ink(0x4f8a35u),0.45),0.35);
                bent=lift+1.15+0.75*rand();
            }
            let curve=0.12*either_way();
            let twist=0.7*either_way();
            shaped_as(cane_at(a,r,h,0.5+0.5*j/14.0),polar(d,1.0,0.0),UP,length,0.0155,colour,lift,bent,n::BLADE,
                Turn(twist,curve,vec3f(0.0)));
        }
    }
}

fn grow_plantation_crops() {
    if begin_layout()==0u {return;}
    let phase=TAU*rand();
    switch count_at(n::FORM) {
        case TEA,COFFEE,COCOA:{bush(phase);}
        case TOBACCO:{tobacco(phase);}
        default:{sugar_cane(phase);}
    }
    end_layout();
}
