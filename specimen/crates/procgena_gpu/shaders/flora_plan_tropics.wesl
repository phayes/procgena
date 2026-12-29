// Places large-leaved plants of the tropics. After ProcThreeTree 2.31.0,
// nature/{tropics,canopy}.js. See flora/LICENSE-TreeGen.
import package::surface::{PI, UP, unit};
import package::flora_plan_data::{number, rand};
import package::flora_plants_plan::{TAU, TURN};
import package::flora_plan_brush::{begin_layout, end_layout, power, count_at};
import package::flora_plan_herb::{ink, polar, either_way, varied, new_limb, petiole, sheathed, stem, ball, next_hoop,
    on_hoop, BARK, LEAF, FRUIT};
import package::flora_plan_growth::{base, accent, beyond, begin_tube, mark, REACH, begin_net, knot, strap, ray, Sway,
    STILL, bulb, trumpet, Trumpet, corolla, Corolla};
import package::flora_plan_flesh::{lamina, lamina_facing, margin, pulp, Pulp};
import package::flora_plan_looks::{BUD, SPADIX};
import package::flora_plan_values::tropics as n;

// Forms, in the order of plan-tropics.mjs.
const EAR=0u;
const TARO=1u;
const CALADIUM=2u;
const ANTHURIUM=3u;
const MONSTERA=4u;
const SPLIT=5u;
const BANANA=6u;
const BROMELIAD=7u;
const VASE=8u;
const PARADISE=9u;
const PEACE=10u;
const CROTON=11u;
const PRAYER=12u;
const GINGER=13u;
const PANDANUS=14u;

const WHITE=vec3f(1.0);
fn plain_pulp(length:f32,width:f32,thick:f32) -> Pulp {return Pulp(length,width,thick,0.0,vec3f(0.0),vec3f(0.0));}
fn twisted(twist:f32) -> Sway {return Sway(0.0,twist,vec3f(0.0));}

// Clumps of heart-shaped leaves -------------------------------------------------------------

// Numbers of the table `clump`, which plan-tropics.mjs explains.
const LONG=0u;
const HIGH=1u;
const WIDE=2u;
const OUTER_PITCH=3u;
const INNER_PITCH=4u;
const STALK=5u;
const LOBES=6u;
const CLEFT_ROWS=7u;
const BOW=8u;
const SWAY=9u;
fn clump(at:u32) -> f32 {return number(n::CLUMP+at);}

// The share of its space that lobe `k` fills on the side `s`, at `q` of the way to the margin.
fn lobe_width(q:f32,k:u32,s:f32) -> f32 {
    if count_at(n::FORM)==SPLIT {
        // Narrow, wavy lobes that are cut most of the way in.
        return (1.0-saturate(5.0*(q-0.2))*(0.4+0.1*sin(12.0*q+f32(k)+s)))*(1.0-0.8*power(saturate((q-0.72)/0.28),2.4));
    }
    // Lobes that part at a hole beside the midrib, meet again and end in a slit.
    let far=(q-0.27)/0.12;
    let hole=max(0.0,1.0-far*far)*select(0.3,0.5,(k+select(0u,1u,s>0.0))%3u!=0u);
    let slit=0.2*saturate(5.0*(q-select(0.54,0.46,k%2u==1u)));
    return (1.0-hole-slit)*(1.0-0.62*power(saturate((q-0.8)/0.2),3.0));
}
struct Cleft {at:vec3f, dir:vec3f, side:vec3f, over:vec3f, length:f32}
fn cleft_point(o:Cleft,t:f32,q:f32,s:f32,z:f32) -> vec3f {
    let middle=power((t-0.17)/0.83,1.05);
    let end=margin(n::BROAD,t,false);
    let y=middle+(end.x-middle)*q+clump(BOW)*q*q*(1.0-t)*min(1.0,3.0*t);
    let w=end.y*q;
    let far=max(0.0,y);
    return o.at+(o.dir*y+o.side*(s*w)+o.over*(z-0.24*(far*far+0.55*w*w)+0.2*w*(1.0-0.9*w)))*o.length;
}
// A leaf of which each lobe is a surface of its own, from the midrib to the margin.
fn cleft_leaf(at:vec3f,dir:vec3f,length:f32,colour:vec3f,vein:vec3f) {
    let side=normalize(cross(dir,UP));
    let o=Cleft(at,dir,side,normalize(cross(side,dir)),length);
    let tint=varied(colour,0.22);
    let lobes=u32(clump(LOBES));
    let rows=u32(clump(CLEFT_ROWS));
    for(var s=-1.0;s<=1.0;s+=2.0) {
        for(var k=0u;k<lobes;k++) {
            let hang=clump(SWAY)*either_way();
            let first=k==0u;
            let last=k==lobes-1u;
            begin_net(rows,4u,LEAF,false);
            for(var j=0u;j<=rows;j++) {
                let q=1.0-power(1.0-f32(j)/f32(rows),1.35);
                for(var i=0u;i<=4u;i++) {
                    let x=(1.0-0.5*f32(i))*s;
                    // The tip of the leaf and the notch at the stalk keep their full outline.
                    var part=1.0;
                    if !((last && x>0.0) || (first && x<0.0)) {part=lobe_width(q,k,s);}
                    let t=saturate((f32(k)+0.5+0.5*x*part)/f32(lobes));
                    let c=tint*(0.97+0.07*(1.0-abs(x))-0.05*q);
                    knot(cleft_point(o,t,q*select(1.0-0.05*x*x,1.0,first || last),s,q*q*(hang-0.012*x*x)),
                        mix(c,vein,0.4*max(0.0,1.0-4.0*abs(x))*(1.0-0.6*q)));
                }
            }
        }
    }
    // The raised midrib covers the line where the lobes meet.
    begin_tube(7u,4u,vein,FRUIT);
    for(var j=0u;j<=7u;j++) {
        let t=f32(j)/7.0;
        mark(j,cleft_point(o,0.17+0.8*t,0.0,1.0,0.0),
            cleft_point(o,0.17+0.8*min(1.0,t+REACH),0.0,1.0,0.0)-cleft_point(o,0.17+0.8*max(0.0,t-REACH),0.0,1.0,0.0),
            length*0.014*(1.0-0.8*t));
    }
}

fn short_trunk(phase:f32,t:f32,crown:f32) -> vec3f {return polar(phase,0.03*sin(3.0*t),crown*t);}
fn aroid(phase:f32) {
    let f=count_at(n::FORM);
    let split=f==SPLIT;
    var crown=0.0;
    if split || f==EAR {
        // A short trunk marked by old leaf scars.
        crown=select(0.12,0.2,split);
        let bark=select(ink(0x7b7350u),ink(0x8b7a5eu),split);
        begin_net(12u,14u,FRUIT,true);
        for(var j=0u;j<=12u;j++) {
            let t=f32(j)/12.0;
            next_hoop(j,short_trunk(phase,t,crown),
                short_trunk(phase,min(1.0,t+REACH),crown)-short_trunk(phase,max(0.0,t-REACH),crown));
            let turn=(floor(6.0*t)%2.0)*PI;
            for(var i=0u;i<14u;i++) {
                let a=TAU*f32(i)/14.0;
                let scar=split && cos(3.0*a+turn)>0.72 && cos(12.0*PI*t)<0.1;
                knot(on_hoop(a,select(0.045,0.05,split)*(1.05-0.2*t)),
                    mix(bark*(0.95+0.1*cos(40.0*t)),ink(0xe0d2acu),select(0.0,0.6,scar)));
            }
        }
    }

    let extra=f==MONSTERA || f==ANTHURIUM;
    let count=count_at(n::COUNT)+select(0u,3u,extra);
    var vein=mix(base(),accent(),0.65);
    if f==ANTHURIUM {vein=mix(base(),ink(0xa5c882u),0.5);}
    if f==CALADIUM {vein=mix(accent(),WHITE,0.45);}
    for(var i=0u;i<count;i++) {
        let t=(f32(i)+0.4)/f32(count);
        let a=phase+f32(i)*TURN+0.12*either_way();
        let size=clump(LONG)*(1.0-0.3*t*t)*(0.88+0.22*rand());
        let foot=polar(a,select(0.05,0.02,crown>0.0)*(1.0-t),crown*(0.75+0.25*t));
        let high=crown+(clump(HIGH)-0.5*crown)*(0.42+0.58*power(t,0.8))*(0.92+0.14*rand());
        let at=polar(a,clump(WIDE)*(1.0-0.75*t)*(0.85+0.25*rand()),high);
        new_limb(foot,at);
        sheathed(foot,at,clump(STALK)*(0.85+0.25*(1.0-t)),varied(mix(base(),accent(),select(0.25,0.45,f==TARO)),0.28),
            0.1*(1.0-t),0.62,7u,6u,0.7);
        let pitch=mix(clump(OUTER_PITCH),clump(INNER_PITCH),t)+0.12*either_way();
        let dir=normalize(polar(a+0.25*either_way(),1.0,pitch));
        let skin=varied(base(),0.3);
        if clump(LOBES)>0.0 {cleft_leaf(at,dir,size,skin,vein);} else {lamina(at,dir,size,skin,vein,n::BROAD);}
    }
    if f==ANTHURIUM {flamingo_flowers(phase);}
}
fn flamingo_flowers(phase:f32) {
    for(var i=0u;i<5u;i++) {
        let k=f32(i);
        let a=phase+1.2+k*TURN;
        let at=polar(a,0.12+0.05*k,0.98-0.06*k+0.05*either_way());
        let foot=polar(a,0.02,0.0);
        new_limb(foot,at);
        petiole(foot,at,0.006,mix(base(),accent(),0.12),0.06,0.8,6u,5u);
        lamina(at,normalize(polar(a,1.0,-0.55)),0.21,accent(),accent(),n::HOOD);

        // The spike of tiny flowers.
        let axis=normalize(polar(a,1.0,0.95));
        begin_net(8u,8u,FRUIT,true);
        for(var j=0u;j<=8u;j++) {
            let t=0.125*f32(j);
            next_hoop(j,at+axis*(0.13*t),axis);
            let r=0.0105*(1.0-0.35*t)*sqrt(max(0.01,1.0-power(t,10.0)));
            let c=mix(ink(0xf3d98au),ink(0xf0f0d2u),t);
            for(var q=0u;q<8u;q++) {
                let x=TAU*0.125*f32(q);
                knot(on_hoop(x,r),c*(0.95+0.08*cos(40.0*t+4.0*x)));
            }
        }
    }
}

// Banana ------------------------------------------------------------------------------------

fn banana_trunk(phase:f32,t:f32) -> vec3f {return polar(phase,0.03*t*t,0.66*t);}
fn fruit_stalk(top:vec3f,a:f32,t:f32) -> vec3f {
    return beyond(top,a,0.2*sin(0.5*PI*min(1.0,1.25*t))+0.015*t,0.17*sin(2.4*t)-0.36*power(t,1.6));
}
// A long leaf that is torn into 11 strips on each side.
fn torn_leaf(at:vec3f,dir:vec3f,length:f32,t:f32) {
    // How far each tear reaches towards the midrib, and how much each strip hangs.
    var tears:array<f32,24>;
    var hang:array<f32,24>;
    for(var i=0u;i<24u;i++) {
        tears[i]=1.0;
        if rand()<0.62-0.3*t {tears[i]=0.12+0.5*rand();}
    }
    for(var i=0u;i<24u;i++) {hang[i]=rand();}
    let skin=varied(mix(base(),accent(),0.05+0.25*t),0.3);
    let tint=varied(skin,0.22);
    rand();
    let vein=mix(base(),ink(0xdfe3a0u),0.5);
    let side=normalize(cross(dir,UP));
    let over=normalize(cross(side,dir));
    let droop=0.55-0.3*t;

    // Four rows for each strip: the bottom of the tear, then the near edge, the middle and the
    // far edge of the strip.
    var steps=array<f32,4>(0.0,0.04,0.5,0.96);
    begin_net(44u,12u,LEAF,false);
    for(var j=0u;j<=44u;j++) {
        let strip=j/4u;
        let u=min(1.0,(f32(strip)+steps[j%4u])/11.0);
        let wide=0.158*power(min(1.0,9.0*u+0.12),0.6)*sqrt(max(0.0,1.0-power(u,9.0)));
        for(var i=0u;i<=12u;i++) {
            let x=f32(i)/6.0-1.0;
            let edge=abs(x);
            let right=select(0u,1u,x>=0.0);
            let s=select(-1.0,1.0,x>=0.0);
            let tear=tears[12u*right+strip];
            let q=min(edge,select(1.0,tear,j%4u==0u));
            let y=u+0.035*(1.0-u)*q;
            let w=wide*q;
            // Row 0 has the first pair, and every later strip the next one.
            let weight=hang[2u*((j+3u)/4u)+right];
            let z=0.55*w*(1.0-0.9*w)-droop*(y*y+0.55*w*w)-0.1*q*q*weight*(0.4+u)-0.0352*q*q;
            var c=tint*(0.93+0.1*cos(9.0*u+2.0*x)-0.05*edge);
            if edge<0.03 {c=mix(c,vein,0.8);}
            if edge>0.95 && tears[12u*select(0u,1u,x>0.0)+strip]<1.0 {c=mix(c,ink(0xb39a55u),0.4);}
            else if j%2u==0u {c*=1.05;}
            knot(at+(dir*y+side*(s*w)+over*z)*length,c);
        }
    }
}
fn banana(phase:f32) {
    // A stem of wrapped leaf sheaths.
    let sheath=mix(base(),ink(0xa9a45au),0.55);
    let top=banana_trunk(phase,1.0);
    new_limb(vec3f(0.0),top);
    begin_net(14u,14u,BARK,true);
    for(var j=0u;j<=14u;j++) {
        let t=f32(j)/14.0;
        next_hoop(j,banana_trunk(phase,t),banana_trunk(phase,min(1.0,t+REACH))-banana_trunk(phase,max(0.0,t-REACH)));
        for(var i=0u;i<14u;i++) {
            let a=TAU*f32(i)/14.0;
            knot(on_hoop(a,0.05*(1.0-0.42*t)*(1.0+0.18*power(1.0-t,6.0))),
                mix(sheath*(0.95+0.12*cos(2.0*a+5.0*t)),ink(0x6d4c30u),saturate(0.75*cos(3.0*a+7.0*t)-0.15-0.5*t)));
        }
    }

    let count=count_at(n::COUNT)-2u;
    for(var i=0u;i<count;i++) {
        let t=(f32(i)+0.4)/f32(count);
        let a=phase+f32(i)*TURN;
        let long=0.6*(1.0-0.2*abs(t-0.45))*(0.9+0.18*rand());
        let pitch=0.42+2.6*power(t,1.5);
        let foot=banana_trunk(phase,0.84+0.16*t);
        let at=foot+normalize(polar(a,1.0,pitch+0.9))*(0.15*(1.0-0.3*t));
        let dir=normalize(polar(a,1.0,pitch));
        new_limb(foot,at+dir*long);
        sheathed(foot,at,0.015,mix(base(),accent(),0.55),0.05,0.7,6u,6u,0.5);
        torn_leaf(at,dir,long,t);
    }

    // A rolled young leaf stands in the middle.
    begin_tube(5u,6u,mix(base(),accent(),0.6),FRUIT);
    for(var j=0u;j<=5u;j++) {
        let t=0.2*f32(j);
        mark(j,beyond(top,phase,0.03*t,0.34*t),polar(phase,0.03,0.34),0.011*(1.1-t));
    }

    // The fruit stalk bends over, with hands of fruit above the purple bud.
    let a=phase+0.75;
    let fork=banana_trunk(phase,0.98);
    new_limb(fork,fruit_stalk(fork,a,1.0));
    begin_tube(12u,6u,mix(base(),ink(0x8d8f4au),0.4),FRUIT);
    for(var j=0u;j<=12u;j++) {
        let t=f32(j)/12.0;
        mark(j,fruit_stalk(fork,a,t),fruit_stalk(fork,a,min(1.0,t+REACH))-fruit_stalk(fork,a,max(0.0,t-REACH)),
            0.011*(1.0-0.35*t));
    }
    for(var h=0u;h<5u;h++) {
        let at=fruit_stalk(fork,a,0.5+0.075*f32(h));
        for(var k=0u;k<9u;k++) {
            let out=normalize(polar(a+f32(k)*TAU/9.0+0.35*f32(h),1.0,0.2));
            pulp(at+out*0.008,out,UP,varied(select(ink(0x9fb345u),ink(0xc9c04au),h<2u),0.28),
                plain_pulp(0.075-0.006*f32(h),0.0105,0.0105),n::BERRY);
        }
    }
    bulb(fruit_stalk(fork,a,1.0)-UP*0.045,-UP,0.026,0.06,ink(0x6e2a45u),7u,10u,FRUIT,BUD,vec3f(0.0));
}

// Vases of leaves ---------------------------------------------------------------------------

fn vase(phase:f32,silver:bool) {
    let count=count_at(n::COUNT);
    for(var i=0u;i<count;i++) {
        let t=(f32(i)+0.4)/f32(count);
        let a=phase+f32(i)*TURN;
        let long=select(0.8,0.66,silver)*(1.0-0.28*t)*(0.92+0.16*rand());
        let pitch=select(0.18+1.35*t,0.35+1.75*t,silver);
        let level=long/sqrt(1.0+pitch*pitch);
        let rise=level*pitch-long*select(0.3,0.14,silver)*(1.0-0.5*t);
        let foot=polar(a,0.025,0.0);
        new_limb(foot,beyond(foot,a,level,rise));
        let twist=0.16*either_way();
        strap(foot,polar(a,1.0,0.0),UP,level,rise,select(0.036,0.062,silver),base(),
            long*select(0.24,0.14,silver)*(1.0-0.35*t),n::STRAP,Sway(0.06*either_way(),twist,vec3f(f32(i),0.0,0.0)));
    }

    let top=UP*select(0.36,0.46,silver);
    new_limb(vec3f(0.0),top);
    stem(vec3f(0.0),top,0.016,0.014,select(mix(base(),accent(),0.5),mix(accent(),WHITE,0.3),silver),7u);
    if silver {silver_cone(phase,top);} else {scarlet_star(phase,top);}
}
fn scarlet_star(phase:f32,top:vec3f) {
    // Three tiers of glossy bracts: their number, length, pitch and height.
    var tiers=array<vec4f,3>(vec4f(9.0,0.3,0.2,0.0),vec4f(8.0,0.25,0.62,0.035),vec4f(6.0,0.17,1.5,0.06));
    for(var l=0u;l<3u;l++) {
        let tier=tiers[l];
        for(var i=0u;i<u32(tier.x);i++) {
            let a=phase+f32(i)*TAU/tier.x+0.4*f32(l)+0.1*either_way();
            let size=tier.y*(0.92+0.16*rand());
            ray(top+UP*(tier.w-0.01),a,size,tier.z,0.036-0.005*f32(l),accent(),0.12*size,n::BRACT,Sway(0.0,0.0,accent()));
        }
    }
    for(var i=0u;i<9u;i++) {
        let k=f32(i)/9.0;
        let a=f32(i)*TURN;
        pulp(top+polar(a,0.03*sqrt(k),0.03),normalize(polar(a,0.22,1.0)),polar(a,1.0,0.0),
            mix(ink(0xf3a934u),ink(0xfff6d8u),0.7*rand()),plain_pulp(0.125-0.02*k,0.011,0.011),n::BERRY);
    }
}
// Narrow, toothed bracts stand out from a dense cone.
fn silver_cone(phase:f32,top:vec3f) {
    let pale=mix(accent(),ink(0xffd2e4u),0.4);
    for(var i=0u;i<84u;i++) {
        let t=f32(i)/84.0;
        let long=0.205*(1.0-0.42*t);
        ray(top+UP*(0.13*t),f32(i)*TURN,long,2.6*power(t,1.3)-0.35,0.018,mix(accent(),pale,0.8*rand()),0.1*long,n::BRACT,STILL);
    }
    for(var i=0u;i<11u;i++) {
        let k=f32(i);
        let dir=normalize(polar(phase+k*TURN,1.0,0.35+0.14*k));
        trumpet(top+UP*(0.045+0.007*k)+dir*0.075,dir,0.055,0.0085,ink(0x6d5bd0u),
            Trumpet(1.3,3.0,0.0,3u,6u,0.5,ink(0xa78be8u)));
    }
}

// Broad leaves with showy flowers -----------------------------------------------------------

fn bird_of_paradise(phase:f32) {
    let count=count_at(n::COUNT);
    for(var i=0u;i<count;i++) {
        let t=(f32(i)+0.4)/f32(count);
        let a=phase+f32(i)*TURN;
        let foot=polar(a,0.075*sqrt(1.0-t),0.0);
        let at=polar(a,0.3*(1.0-0.7*t),0.42+0.28*t*(0.9+0.2*rand()));
        new_limb(foot,at);
        sheathed(foot,at,0.0125,varied(mix(base(),accent(),0.03),0.28),0.05,0.7,6u,6u,0.4);
        let dir=normalize(polar(a+0.12*either_way(),1.0,1.6+1.5*t));
        let long=0.35*(0.88+0.2*rand());
        lamina(at-UP*0.014,dir,long,varied(mix(base(),ink(0x86a593u),0.3),0.28),ink(0xc9cf9au),n::BROAD);
    }
    for(var i=0u;i<5u;i++) {
        let a=phase+0.7+f32(i)*TURN;
        let at=polar(a,0.16+0.03*f32(i),0.93-0.055*f32(i)+0.04*either_way());
        let foot=polar(a,0.02,0.0);
        new_limb(foot,at);
        petiole(foot,at,0.0105,base(),0.05,0.85,6u,6u);

        // A beak like a boat, green with a red upper edge.
        let out=normalize(polar(a,1.0,0.16));
        let side=polar(a+0.5*PI,1.0,0.0);
        begin_net(9u,10u,FRUIT,true);
        for(var j=0u;j<=9u;j++) {
            let t=f32(j)/9.0;
            let r=0.021*sqrt(max(0.0,1.0-t))*(0.75+1.1*t*(1.0-t));
            for(var k=0u;k<10u;k++) {
                let q=TAU*0.1*f32(k);
                knot(at+out*(0.2*t-0.012)+side*(0.62*r*cos(q))+UP*(r*(sin(q)+0.25)),
                    mix(mix(base(),ink(0x6d7f86u),0.35)*(0.95+0.12*sin(q)),ink(0xb5443fu),saturate(1.6*sin(q)-0.5+0.4*t)));
            }
        }
        for(var k=0u;k<6u;k++) {
            let hand=select(-0.3,0.3,k%2u==1u);
            ray(at+out*(0.03+0.012*f32(k)),a+hand,0.17+select(0.0,0.012,k%2u==1u),5.0-0.72*f32(k),0.017,varied(accent(),0.28),
                0.012,n::BRACT,Sway(0.0,0.0,accent()));
        }
        for(var k=0u;k<2u;k++) {
            strap(at+out*(0.045+0.03*f32(k)),polar(a,1.0,0.0),UP,0.105,0.085,0.0125,1.15*ink(0x2f43c4u),0.0,n::TONGUE,STILL);
        }
    }
}

fn peace_lily(phase:f32) {
    let count=count_at(n::COUNT)+3u;
    for(var i=0u;i<count;i++) {
        let t=(f32(i)+0.4)/f32(count);
        let a=phase+f32(i)*TURN;
        let foot=polar(a,0.03,0.0);
        let at=polar(a,0.26*(1.0-0.65*t),0.24+0.3*t+0.05*either_way());
        new_limb(foot,at);
        sheathed(foot,at,0.0065,base(),0.12,0.62,6u,5u,0.6);
        let dir=normalize(polar(a+0.2*either_way(),1.0,1.1*t-0.15));
        let long=0.42*(0.88+0.22*rand());
        lamina(at,dir,long,varied(base(),0.4),mix(base(),ink(0xa9c27au),0.5),n::BROAD);
    }
    let ivory=mix(accent(),WHITE,0.5);
    for(var i=0u;i<6u;i++) {
        let k=f32(i);
        let a=phase+0.5+k*TURN;
        let foot=polar(a,0.02,0.0);
        let at=polar(a,0.1+0.045*k,0.93-0.045*k+0.04*either_way());
        new_limb(foot,at);
        petiole(foot,at,0.005,mix(base(),ink(0x9fbc78u),0.5),0.05,0.8,6u,5u);
        // The hood stands behind the spike and curls forward at its point.
        let face=normalize(polar(a,1.0,0.25));
        lamina_facing(at,normalize(polar(a,0.14,1.0)),face,0.24*(0.92+0.14*rand()),ivory,ivory,n::HOOD);
        let root=at+face*0.022;
        stem(at,root+UP*0.012,0.004,0.004,ivory,7u);
        bulb(root+UP*0.062,normalize(polar(a,0.12,1.0)),0.0115,0.056,ink(0xefe7b4u),10u,9u,FRUIT,SPADIX,vec3f(0.0));
    }
}

fn branch_at(a:f32,u:f32,high:f32,t:f32) -> vec3f {return polar(a,0.045*u+0.4*u*power(t,1.3),high*t);}
fn croton(phase:f32) {
    let gold=ink(0xf2c233u);
    let red=ink(0xb8202cu);
    for(var i=0u;i<8u;i++) {
        let a=phase+f32(i)*TURN;
        let u=sqrt(f32(i)/8.0);
        let high=0.86-0.32*u*u+0.07*either_way();
        new_limb(branch_at(a,u,high,0.0),branch_at(a,u,high,1.0));
        begin_tube(7u,6u,ink(0x85745au),FRUIT);
        for(var j=0u;j<=7u;j++) {
            let t=f32(j)/7.0;
            mark(j,branch_at(a,u,high,t),branch_at(a,u,high,min(1.0,t+REACH))-branch_at(a,u,high,max(0.0,t-REACH)),
                0.0135*(1.0-0.5*t));
        }
        // Leaves age from green and gold to red.
        for(var j=0u;j<19u;j++) {
            let t=f32(j)/18.0;
            let young=power(t,1.5);
            let long=0.27*(1.0-0.38*young)*(0.88+0.24*rand());
            let pitch=1.75*young-0.15+0.2*either_way();
            let old=saturate(1.0-young+0.35*either_way());
            let skin=mix(mix(base(),gold,0.12),red,old*(0.35+0.55*rand()));
            let rib=mix(gold,mix(accent(),red,0.5*rand()),old);
            ray(branch_at(a,u,high,0.3+0.7*t),f32(j)*TURN+a,long,pitch,0.041,skin,0.12*long,n::STRAP,
                Sway(0.0,0.25*either_way(),rib));
        }
    }
}

// Oval leaves lie almost flat on short, spreading stems.
fn prayer_plant(phase:f32) {
    let count=count_at(n::COUNT)+1u;
    let stalk=mix(1.2*base(),ink(0xa0555au),0.15);
    for(var i=0u;i<count;i++) {
        let t=(f32(i)+0.3)/f32(count);
        let a=phase+f32(i)*TURN;
        let reach=0.86*sqrt(1.0-t)*(0.88+0.2*rand());
        let at=polar(a,reach,0.24+0.5*t+0.12*either_way());
        let foot=polar(a+0.3,0.38*sqrt(1.0-t),0.0);
        new_limb(foot,at);
        sheathed(foot,at,0.016,stalk,0.12,0.62,6u,5u,0.4);
        let dir=normalize(polar(a+0.35*either_way(),1.0,0.55*t-0.06));
        let long=0.78*(0.85+0.25*rand());
        lamina(at,dir,long,varied(mix(base(),accent(),0.2),0.28),vec3f(0.0),n::BROAD);
    }
}

fn cane_at(foot:vec3f,a:f32,lean:f32,h:f32,t:f32) -> vec3f {return beyond(foot,a,lean*power(t,1.8),h*t);}
fn torch_ginger(phase:f32) {
    // Leafy canes with leaves in two rows.
    for(var i=0u;i<7u;i++) {
        let a=phase+f32(i)*TURN;
        let foot=polar(a,0.17*sqrt((f32(i)+0.4)/7.0),0.0);
        let h=0.98-0.22*rand()*select(0.0,1.0,i>0u);
        let lean=0.1+0.2*sqrt(f32(i)/7.0);
        new_limb(foot,cane_at(foot,a,lean,h,1.0));
        begin_tube(9u,6u,mix(base(),ink(0x8d8a4du),0.3),FRUIT);
        for(var j=0u;j<=9u;j++) {
            let t=f32(j)/9.0;
            mark(j,cane_at(foot,a,lean,h,t),
                cane_at(foot,a,lean,h,min(1.0,t+REACH))-cane_at(foot,a,lean,h,max(0.0,t-REACH)),0.0125*(1.0-0.6*t));
        }
        let rank=a+0.5*PI+0.5*either_way();
        for(var j=0u;j<11u;j++) {
            let t=0.3+0.7*f32(j)/10.5;
            let long=0.27*(0.75+0.5*sin(PI*f32(j+1u)/13.0));
            strap(cane_at(foot,a,lean,h,t),polar(rank+f32(j%2u)*PI+0.12*either_way(),1.0,0.0),UP,0.86*long,
                long*(0.3+0.75*t*t),0.029,varied(base(),0.28),0.2*long,n::STRAP,twisted(0.2*either_way()));
        }
    }

    // Bare stalks, each with a waxy cone of bracts above a broad skirt.
    let pink=ink(0xffd9d8u);
    let throat=0.72*accent();
    for(var i=0u;i<4u;i++) {
        let a=phase+1.0+1.62*f32(i);
        let foot=polar(a,0.14,0.0);
        let at=polar(a,0.3+0.03*f32(i),0.52+0.075*f32(i));
        new_limb(foot,at);
        petiole(foot,at,0.0105,mix(base(),accent(),0.18),0.03,0.9,6u,6u);
        let axis=normalize(polar(a,0.12,1.0));
        corolla(at,axis,0.118,accent(),Corolla(7.0,1u,-0.12,0.62,0.0,throat,phase),n::SKIRT);
        corolla(at+axis*0.012,axis,0.094,accent(),Corolla(8.0,1u,0.22,0.62,0.0,throat,1.0),n::COLLAR);
        ball(at+axis*0.032,axis,0.037,0.056,0.7*accent(),6u,10u,FRUIT);
        let side=polar(a+0.5*PI,1.0,0.0);
        let front=cross(side,axis);
        for(var k=0u;k<48u;k++) {
            let t=(f32(k)+0.5)/48.0;
            let q=f32(k)*TURN;
            let out=front*cos(q)+side*sin(q);
            let r=0.043*sqrt(max(0.0,1.0-power(0.96*t,2.4)));
            let dir=normalize(out*(0.55*(1.0-t)+0.12-0.7*t*t)+axis*(0.8-0.35*t));
            strap(at+axis*(0.012+0.074*t)+out*(0.86*r),dir,out,0.036*(1.0-0.4*t),0.0,0.0125*(1.0-0.25*t),accent(),0.003,
                n::BRACT,Sway(0.0,0.0,pink));
        }
    }
}

// Stems with rings ----------------------------------------------------------------------------

fn pine_trunk(phase:f32,t:f32) -> vec3f {return polar(phase,0.05*sin(2.4*t),0.44*t);}
fn stilt_at(a:f32,reach:f32,high:f32,t:f32) -> vec3f {
    return polar(a,0.02+reach*power(sin(0.5*PI*t),0.9),high*(1.0-power(t,1.35)));
}
fn fork_at(foot:vec3f,tip:vec3f,a:f32,t:f32) -> vec3f {return mix(foot,tip,t)+polar(a,0.05*sin(PI*t),0.0);}
// One ring of the bark of a screw pine, which was begun as a net with `cols` columns.
fn bark_ring(j:u32,t:f32,middle:vec3f,ahead:vec3f,r:f32,colour:vec3f,cols:u32) {
    next_hoop(j,middle,ahead);
    for(var i=0u;i<cols;i++) {
        let a=TAU*f32(i)/f32(cols);
        knot(on_hoop(a,r),colour*(0.93+0.11*cos(70.0*t)+0.05*cos(4.0*a)));
    }
}
fn screw_pine(phase:f32) {
    let bark=ink(0x9a8567u);
    new_limb(vec3f(0.0),pine_trunk(phase,1.0));
    begin_net(18u,11u,FRUIT,true);
    for(var j=0u;j<=18u;j++) {
        let t=f32(j)/18.0;
        bark_ring(j,t,pine_trunk(phase,t),pine_trunk(phase,min(1.0,t+REACH))-pine_trunk(phase,max(0.0,t-REACH)),
            0.036*(1.0-0.15*t),bark,11u);
    }
    // Stilt roots run down into the soil.
    for(var i=0u;i<13u;i++) {
        let a=f32(i)*TURN;
        let high=pine_trunk(phase,0.2+0.36*rand()).y;
        let reach=0.09+0.6*high*(0.8+0.4*rand());
        let skin=mix(bark,ink(0x7a6248u),0.6*rand());
        new_limb(stilt_at(a,reach,high,0.0),stilt_at(a,reach,high,1.0));
        begin_net(7u,6u,FRUIT,true);
        for(var j=0u;j<=7u;j++) {
            let t=f32(j)/7.0;
            bark_ring(j,t,stilt_at(a,reach,high,t),
                stilt_at(a,reach,high,min(1.0,t+REACH))-stilt_at(a,reach,high,max(0.0,t-REACH)),0.0125*(1.0-0.1*t),skin,6u);
        }
    }
    // Every branch ends in a spiral tuft of stiff, toothed straps.
    for(var k=0u;k<5u;k++) {
        let a=phase+f32(k)*TURN;
        var foot=pine_trunk(phase,1.0);
        var tip=polar(a,0.05,0.8);
        if k>0u {
            foot=pine_trunk(phase,0.8+0.05*f32(k));
            let reach=0.26+0.05*either_way();
            tip=polar(a,reach,0.66+0.06*either_way());
        }
        new_limb(foot,tip);
        begin_net(9u,9u,FRUIT,true);
        for(var j=0u;j<=9u;j++) {
            let t=f32(j)/9.0;
            bark_ring(j,t,fork_at(foot,tip,a,t),fork_at(foot,tip,a,min(1.0,t+REACH))-fork_at(foot,tip,a,max(0.0,t-REACH)),
                0.025-0.004*t,bark,9u);
        }
        for(var i=0u;i<48u;i++) {
            let t=f32(i)/48.0;
            let long=0.36*(1.0-0.35*t)*(0.92+0.14*rand());
            let pitch=3.0*power(t,1.35)-0.35;
            let level=long/sqrt(1.0+pitch*pitch);
            strap(tip-UP*(0.035*(1.0-t)),polar(2.02*f32(i)+f32(k),1.0,0.0),UP,level,level*pitch-0.2*long*(1.0-t),0.0155,
                varied(mix(base(),accent(),0.25*t),0.28),0.16*long,n::STRAP,STILL);
        }
    }
}

// Spiral leaves near the top of a ringed cane.
fn ti_plant(phase:f32) {
    let skin=mix(base(),ink(0x8a7458u),0.7);
    let top=vec3f(0.046,0.64,0.0);
    new_limb(vec3f(0.0),top);
    begin_net(32u,10u,FRUIT,true);
    for(var j=0u;j<=32u;j++) {
        let t=f32(j)/32.0;
        let ahead=min(1.0,t+REACH);
        let behind=max(0.0,t-REACH);
        next_hoop(j,vec3f(0.046*t*t,0.64*t,0.0),vec3f(0.046*(ahead*ahead-behind*behind),0.64*(ahead-behind),0.0));
        for(var i=0u;i<10u;i++) {
            let a=TAU*0.1*f32(i);
            knot(on_hoop(a,0.021*(1.28-0.49*t)),skin*(0.93+0.12*sin(73.0*t+3.0*a)));
        }
    }
    let count=count_at(n::COUNT);
    for(var i=0u;i<count;i++) {
        let a=f32(i)*TURN+phase;
        let t=(f32(i)+0.37)/f32(count);
        let size=(0.89+0.21*rand())*(1.0-0.3*power(t,5.0));
        let long=0.47*size;
        let foot=vec3f(0.069*0.64,0.64*(0.77+0.23*t),0.0);
        let level=long*(1.0-0.64*t);
        let rise=long*(1.52*t-0.48);
        new_limb(foot,beyond(foot,a,level,rise));
        let c=varied(mix(base(),accent(),0.6*rand()),0.28);
        let twist=0.39*either_way();
        let bend=0.082*either_way();
        strap(foot,polar(a,1.0,0.0),UP,level,rise,number(n::WIDTH)*size,c,0.235*long,n::STRAP,Sway(bend,twist,vec3f(0.0)));
    }
}

fn grow_tropics() {
    if begin_layout()==0u {return;}
    let phase=TAU*rand();
    let f=count_at(n::FORM);
    switch f {
        case EAR,TARO,CALADIUM,ANTHURIUM,MONSTERA,SPLIT:{aroid(phase);}
        case BANANA:{banana(phase);}
        case BROMELIAD,VASE:{vase(phase,f==VASE);}
        case PARADISE:{bird_of_paradise(phase);}
        case PEACE:{peace_lily(phase);}
        case CROTON:{croton(phase);}
        case PRAYER:{prayer_plant(phase);}
        case GINGER:{torch_ginger(phase);}
        case PANDANUS:{screw_pine(phase);}
        default:{ti_plant(phase);}
    }
    end_layout();
}
