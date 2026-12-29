// Places kalanchoes, slender aloes and other fleshy plants of rocks and shores. After
// ProcThreeTree 2.31.0, nature/{outcrops,madagascar-flowers,ecuador-ground}.js. See
// flora/LICENSE-TreeGen.
import package::surface::{PI, UP};
import package::flora_plan_data::{number, rand};
import package::flora_plants_plan::{TAU, TURN};
import package::flora_plan_brush::{begin_layout, end_layout, power, count_at};
import package::flora_plan_herb::{ink, polar, either_way, varied, new_limb, stem, petiole, ball, next_hoop, on_hoop,
    BARK, LEAF, PETAL, FRUIT};
import package::flora_plan_growth::{base, accent, beyond, begin_tube, mark, REACH, begin_net, knot, needle, strap, Sway,
    STILL, corolla, Corolla, trumpet, Trumpet, bloom, Bloom};
import package::flora_plan_flesh::{lamina, pulp, Pulp};
import package::flora_plan_values::outcrops as n;

// Forms, in the order of plan-outcrops.mjs.
const FELT_BUSH=0u;
const PANDA=1u;
const COPPER_SPOONS=2u;
const KATY=3u;
const WALKING=4u;
const BELLATULA=5u;
const ALBIFLORA=6u;
const JEWEL=7u;

// Kalanchoes --------------------------------------------------------------------------------

// The colour of bark with faint scars of old leaves.
fn scarred(c:vec3f,t:f32,a:f32) -> vec3f {return c*(0.94+0.1*cos(46.0*t)+0.07*cos(3.0*a+9.0*t));}

fn felt_trunk(phase:f32,t:f32) -> vec3f {return polar(phase,0.05*sin(2.6*t),0.34*t);}
fn felt_branch(a:vec3f,b:vec3f,d:f32,t:f32) -> vec3f {return mix(a,b,t)+polar(d,0.06*sin(PI*t),0.0);}
fn felt_bush(phase:f32) {
    let bark=ink(0x8c7a63u);
    new_limb(vec3f(0.0),felt_trunk(phase,1.0));
    begin_net(12u,10u,FRUIT,true);
    for(var j=0u;j<=12u;j++) {
        let t=f32(j)/12.0;
        next_hoop(j,felt_trunk(phase,t),felt_trunk(phase,min(1.0,t+REACH))-felt_trunk(phase,max(0.0,t-REACH)));
        for(var i=0u;i<10u;i++) {
            let x=TAU*f32(i)/10.0;
            knot(on_hoop(x,0.034*(1.0-0.2*t)*(1.0+0.4*power(1.0-t,5.0))),scarred(bark,t,x));
        }
    }

    for(var k=0u;k<4u;k++) {
        let a=phase+f32(k)*TURN;
        let foot=felt_trunk(phase,select(1.0,0.62+0.1*f32(k),k>0u));
        var top=polar(a,0.05,0.86);
        if k>0u {top=polar(a,0.27+0.05*either_way(),0.72-0.06*f32(k));}
        new_limb(foot,top);
        begin_net(14u,8u,FRUIT,true);
        for(var j=0u;j<=14u;j++) {
            let t=f32(j)/14.0;
            next_hoop(j,felt_branch(foot,top,a,t),
                felt_branch(foot,top,a,min(1.0,t+REACH))-felt_branch(foot,top,a,max(0.0,t-REACH)));
            for(var i=0u;i<8u;i++) {
                // Old leaf bases leave blunt knobs in opposite pairs.
                let x=TAU*f32(i)/8.0;
                let knob=0.35*power(cos(2.0*x),6.0)*pow(max(0.0,cos(38.0*t)),2.0);
                knot(on_hoop(x,(0.026-0.009*t)*(1.0+knob)),scarred(bark,t,x));
            }
        }
        let axis=normalize(felt_branch(foot,top,a,1.0)-felt_branch(foot,top,a,0.8));
        for(var j=0u;j<7u;j++) {
            for(var s=0u;s<2u;s++) {
                let q=f32(j)/6.0;
                let d=a+f32(s)*PI+0.5*PI*f32(j)+0.22*either_way();
                let at=felt_branch(foot,top,a,0.6+0.4*q);
                let size=number(n::WIDTH)*(0.68-0.34*q*q)*(0.92+0.16*rand());
                let out=normalize(polar(d,1.0,1.5*power(q,1.6)-0.12));
                let joint=at+out*(0.72*size*(1.0-0.45*q))+axis*(0.1*size);
                petiole(at,joint,0.0105*(1.0-0.4*q),mix(base(),ink(0xa9b48cu),0.6),0.1,0.62,4u,5u);
                let c=mix(1.1*mix(base(),ink(0xa9ba92u),0.65),ink(0xb9a877u),0.4*saturate(1.6*q-0.9));
                lamina(joint,normalize(polar(d,1.0,1.75*q-0.5)),size,c,vec3f(0.0),n::LEAF);
            }
        }
    }
}

struct Shoot {foot:vec3f, top:vec3f, a:f32, bow:f32}
fn shoot_at(o:Shoot,t:f32) -> vec3f {return mix(o.foot,o.top,t)+polar(o.a,o.bow*sin(PI*t),0.0);}
// Stems with thick leaves in crossed pairs.
fn leafy_kalanchoe(phase:f32,f:u32) {
    let panda=f==PANDA;
    let copper=f==COPPER_SPOONS;
    let katy=f==KATY;
    let w=number(n::WIDTH);
    var stems=7u;
    var pairs=5u;
    var wood=mix(base(),ink(0x8b9a5au),0.4);
    if panda {stems=6u; pairs=8u; wood=ink(0xa39b82u);}
    if copper {stems=5u; pairs=7u; wood=ink(0xa9774fu);}
    for(var k=0u;k<stems;k++) {
        let a=phase+f32(k)*TURN;
        let u=sqrt(f32(k)/f32(stems));
        let h=select(select(0.24,0.86,copper),0.56,panda)*(1.0-select(0.38,0.42,copper)*u*u+0.06*either_way());
        let o=Shoot(polar(a,u*select(0.07,0.16,katy),0.0),polar(a,u*select(select(0.26,0.36,copper),0.33,panda),h),a,0.05*u);
        let end=shoot_at(o,1.0);
        new_limb(o.foot,end);
        begin_net(10u,7u,FRUIT,true);
        for(var j=0u;j<=10u;j++) {
            let t=0.1*f32(j);
            next_hoop(j,shoot_at(o,t),shoot_at(o,min(1.0,t+REACH))-shoot_at(o,max(0.0,t-REACH)));
            for(var i=0u;i<7u;i++) {
                let x=TAU*f32(i)/7.0;
                knot(on_hoop(x,select(0.015,0.013,katy)*(1.1-0.4*t)),scarred(wood,t,x));
            }
        }

        for(var j=0u;j<pairs;j++) {
            for(var s=0u;s<2u;s++) {
                let q=(f32(j)+0.5)/f32(pairs);
                let d=a+f32(s)*PI+f32(j)*(0.5*PI)+select(0.0,0.35*f32(j),panda)+0.15*either_way();
                var along=0.2+0.8*q;
                var rise=0.1+0.7*q;
                var tint=base();
                var share=vec3f(0.78,0.36,0.065);
                if panda {
                    along=0.36+0.64*q;
                    rise=0.32+1.6*power(q,1.5);
                    share=vec3f(0.82,0.3,0.1);
                } else if copper {
                    along=0.28+0.72*q;
                    rise=0.12+1.7*q*q;
                    share=vec3f(0.86,0.3,0.065);
                    tint=mix(mix(base(),ink(0xa8a58du),0.4),accent(),saturate(1.35*q-0.1));
                }
                let size=w*share.x*(1.0-0.5*power(q,2.4))*(0.92+0.15*rand());
                pulp(shoot_at(o,along),normalize(polar(d,1.0,rise)),UP,tint,
                    Pulp(size,size*share.y,size*share.z,0.0,accent(),vec3f(0.0)),n::PULP);
            }
        }
        if !katy || k>5u {continue;}

        // A dense head of small flowers with four petals.
        let hub=end+polar(a,0.25*u,1.0)*(0.2+0.05*rand());
        stem(end,hub,0.008,0.006,wood,7u);
        for(var j=0u;j<30u;j++) {
            let r=sqrt((f32(j)+0.5)/30.0);
            let q=a+f32(j)*TURN;
            let at=beyond(hub,q,0.13*r,0.075*(1.0-r*r)+0.03);
            let axis=normalize(polar(q,0.75*r,1.0));
            if j%2u==0u {stem(hub,at,0.0018,0.0022,mix(base(),accent(),0.35),3u);}
            if j%9u==5u {
                ball(at,axis,0.007,0.014,mix(base(),accent(),0.7),3u,5u,FRUIT);
            } else {
                corolla(at,axis,0.036,accent(),Corolla(4.0,1u,0.18,0.62,0.0,mix(accent(),ink(0xffb347u),0.35),q),n::PETAL);
            }
        }
    }
}

// A flat rosette with scalloped leaves. Its lowest leaves lie on the soil.
fn rosette(at:vec3f,s:f32,leaves:u32,phase:f32) {
    let w=s*number(n::WIDTH);
    stem(at,at+UP*(0.07*s),0.05*s,0.035*s,mix(base(),accent(),0.45),7u);
    for(var j=0u;j<leaves;j++) {
        let q=f32(j)/f32(leaves);
        let dir=normalize(polar(phase+f32(j)*TURN,1.0,1.15*power(q,1.25)-0.02));
        let length=w*(1.0-0.45*q)*(0.92+0.15*rand());
        let foot=at+UP*(0.035*s);
        new_limb(foot,foot+dir*length);
        pulp(foot,dir,UP,mix(base(),accent(),0.12+0.1*rand()),
            Pulp(length,0.33*w*(1.0-0.35*q),0.035*w,0.0,ink(0x8e2a24u),vec3f(0.16*q-0.05,0.0,0.0)),n::PULP);
    }
}
fn walker_at(a:f32,reach:f32,sway:f32,t:f32) -> vec3f {
    return polar(a,reach*t,0.05+0.62*t*(1.0-t)-0.035*t)+polar(a+0.5*PI,sway*sin(PI*t),0.0);
}
fn walking_kalanchoe(phase:f32) {
    rosette(vec3f(0.0),1.0,9u,phase);
    for(var k=0u;k<4u;k++) {
        // Thin runners arch out of the rosette, and each sets a plantlet on the soil.
        let a=phase+0.5+1.67*f32(k);
        let reach=0.62+0.2*rand();
        let sway=select(-0.08,0.08,k%2u==1u);
        begin_tube(12u,5u,mix(base(),accent(),0.45),BARK);
        for(var j=0u;j<=12u;j++) {
            let t=f32(j)/12.0;
            mark(j,walker_at(a,reach,sway,t),
                walker_at(a,reach,sway,min(1.0,t+REACH))-walker_at(a,reach,sway,max(0.0,t-REACH)),0.0065-0.002*t);
        }
        rosette(polar(a,reach,0.0),0.3,5u,phase);
    }
}

// Aloes -------------------------------------------------------------------------------------

fn slender_aloe(phase:f32,white:bool) {
    let at=polar(phase,0.01,0.02);
    stem(vec3f(0.0),at,0.03,0.024,base(),7u);
    let count=count_at(n::COUNT);
    for(var j=0u;j<count;j++) {
        let a=f32(j)*TURN+phase;
        let q=(f32(j)+0.4)/f32(count);
        let angle=1.59*q-0.41;
        let length=number(n::WIDTH)*(1.0-0.38*q*q*q+0.088*either_way());
        let foot=at-UP*(0.045*(1.0-q));
        let level=length*cos(angle);
        let rise=length*sin(angle);
        new_limb(foot,beyond(foot,a,level,rise));
        strap(foot,polar(a,1.0,0.0),UP,level,rise,0.041*length,base(),0.226*length*(1.0-q),n::BLADE,
            Sway(0.0,0.21*either_way(),vec3f(0.0)));
    }

    // One spike of small nodding bells on stalks as thin as hair. The youngest buds stay shut.
    let top=at+UP*0.425;
    new_limb(at,top);
    stem(at,top,0.007,0.0055,mix(base(),accent(),0.22),7u);
    let span=0.043*(1.0+0.126*either_way());
    let o=Shoot(top,beyond(top,phase,span,0.414+0.065*either_way()),phase,0.23*span);
    begin_tube(7u,5u,mix(base(),accent(),0.3),BARK);
    for(var j=0u;j<=7u;j++) {
        let t=f32(j)/7.0;
        mark(j,shoot_at(o,t),shoot_at(o,min(1.0,t+REACH))-shoot_at(o,max(0.0,t-REACH)),0.0055-0.003*t);
    }
    for(var j=0u;j<22u;j++) {
        let q=f32(j)/22.0;
        let start=shoot_at(o,1.0-0.648*(1.0-q));
        let a=phase+f32(j)*TURN;
        let tilt=1.9*power(q,1.5)-1.05;
        let dir=polar(a,cos(tilt),sin(tilt));
        let out=start+polar(a,1.0,0.1)*(0.022*(1.0-0.5*q));
        stem(start,out,0.0016,0.0013,accent(),3u);
        let shut=q>0.6;
        trumpet(out,dir,0.05*(1.0-0.45*q),0.0095*(1.0-0.4*q),accent(),Trumpet(select(select(1.7,2.5,white),0.6,shut),6.0,0.0,
            5u,9u,select(0.7,0.0,shut),select(ink(0xffc9b5u),ink(0xffffffu),white)));
        if !white || q>=0.6 {continue;}
        for(var s=0u;s<3u;s++) {
            strap(out+dir*0.03,normalize(dir+polar(2.1*f32(s)+f32(j),0.3,0.0)),UP,0.034,0.0,0.0035,ink(0xf0a623u),0.0,
                n::ANTHER,STILL);
        }
    }
}

// Madagascar Jewel --------------------------------------------------------------------------

fn jewel_at(phase:f32,t:f32) -> vec3f {return polar(phase,0.03*sin(3.0*t),0.62*t);}
fn jewel_radius(t:f32) -> f32 {return 0.034*(0.72+0.5*sin(PI*min(1.0,0.2+0.75*t)));}
// A stem with five ribs of brown bristles carries leaves with pale veins.
fn jewel(phase:f32) {
    let skin=mix(base(),ink(0x6f8a4cu),0.55);
    new_limb(vec3f(0.0),jewel_at(phase,1.0));
    begin_net(22u,15u,FRUIT,true);
    for(var j=0u;j<=22u;j++) {
        let t=f32(j)/22.0;
        next_hoop(j,jewel_at(phase,t),jewel_at(phase,min(1.0,t+REACH))-jewel_at(phase,max(0.0,t-REACH)));
        for(var i=0u;i<15u;i++) {
            let x=TAU*f32(i)/15.0;
            let rib=cos(5.0*x);
            knot(on_hoop(x,jewel_radius(t)*(1.0+0.2*rib)),
                mix(skin*(0.9+0.16*rib),ink(0x8a7a58u),0.65*saturate(1.0-3.2*t)+0.25*power(rib,8.0)));
        }
    }
    for(var k=0u;k<5u;k++) {
        for(var j=0u;j<17u;j++) {
            let t=0.12+0.86*f32(j)/17.0;
            let out=polar(f32(k)*TAU/5.0,1.0,0.0);
            let at=jewel_at(phase,t)+out*(1.15*jewel_radius(t));
            for(var i=0u;i<3u;i++) {
                let dir=normalize(out+polar(1.257*f32(k)+1.57,f32(i)-1.0,0.6*either_way())*0.7);
                needle(at,dir,0.02,0.0045,varied(ink(0x7b5138u),0.28));
            }
        }
    }

    for(var i=0u;i<17u;i++) {
        let t=(f32(i)+0.3)/17.0;
        let a=phase+f32(i)*TURN;
        let foot=beyond(jewel_at(phase,0.76+0.24*t),a,0.02,0.0);
        let at=foot+normalize(polar(a,1.0,0.2+2.2*t*t))*0.08;
        let dir=normalize(polar(a,1.0,1.75*t-0.12));
        let length=number(n::WIDTH)*(1.0-0.3*t)*(0.92+0.16*rand());
        new_limb(foot,at+dir*length);
        petiole(foot,at,0.0055,ink(0xa8515au),0.12,0.62,3u,5u);
        lamina(at,dir,length,varied(base(),0.3),vec3f(0.0),n::LEAF);
    }
}

// Sesuvium ----------------------------------------------------------------------------------

// Stems creep over the ground with pairs of plump leaves at every joint.
fn sesuvium(phase:f32) {
    let w=number(n::WIDTH);
    for(var i=0u;i<count_at(n::COUNT);i++) {
        let a=phase+TURN*f32(i);
        let l=0.29+0.711*rand();
        let tint=mix(base(),accent(),select(0.845,0.116,i%3u!=0u));
        new_limb(vec3f(0.0),polar(a,l,0.0));
        var at=vec3f(0.0);
        for(var j=0u;j<9u;j++) {
            let tip=polar(a+0.109*sin(f32(j)),l*f32(j+1u)/9.0,0.021+0.037*rand());
            stem(at,tip,0.015,0.012,tint,7u);
            for(var s=-1.0;s<=1.0;s+=2.0) {
                let axis=normalize(polar(a+1.12*s,1.0,0.74+0.72*rand()));
                ball(tip+axis*0.057,axis,w,0.078,tint,4u,5u,FRUIT);
            }
            at=tip;
        }
        if i%7u==0u {
            bloom(at+UP*0.058,UP,0.057,ink(0xfffde9u),Bloom(5.0,1u,0.35,1.0,ink(0xe9af32u),phase,false),n::RAY);
        }
    }
}

fn grow_outcrops() {
    if begin_layout()==0u {return;}
    let phase=TAU*rand();
    let f=count_at(n::FORM);
    switch f {
        case FELT_BUSH:{felt_bush(phase);}
        case PANDA,COPPER_SPOONS,KATY:{leafy_kalanchoe(phase,f);}
        case WALKING:{walking_kalanchoe(phase);}
        case BELLATULA,ALBIFLORA:{slender_aloe(phase,f==ALBIFLORA);}
        case JEWEL:{jewel(phase);}
        default:{sesuvium(phase);}
    }
    end_layout();
}
