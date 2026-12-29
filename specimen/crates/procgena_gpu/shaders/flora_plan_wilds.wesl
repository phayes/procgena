// Places wild plants of the highlands, shores and marshes. After ProcThreeTree 2.31.0,
// nature/{wilds,marsh,paramo}.js. See flora/LICENSE-TreeGen.
import package::surface::{PI, UP};
import package::flora_plan_data::{number, rand, around};
import package::flora_plants_plan::{TAU, TURN};
import package::flora_plan_brush::{begin_layout, end_layout, power, count_at};
import package::flora_plan_herb::{ink, polar, either_way, varied, new_limb, stem, ball, hair, straight_hair, stamens,
    next_hoop, on_hoop, BARK, LEAF, PETAL, FRUIT};
import package::flora_plan_growth::{base, accent, golden, beyond, begin_tube, mark, REACH, begin_net, knot, begin_strand,
    tilted_hair, bulb, shaped, shaped_as, upright, Turn, strap, Sway, fan, funnel, speck, receptacle, petals_marked, Ring,
    Mound, mound, on_mound, begin_cover, covering, bloom, Bloom};
import package::flora_plan_looks::BUD;
import package::flora_plan_values::wilds as n;

// Forms, in the order of plan-wilds.mjs.
const VELLOZIA=0u;
const HERCULES=1u;
const HAMATA=2u;
const PLANTAGO=3u;
const BEACH_GLORY=4u;
const PURSLANE=5u;
const SEA_HOLLY=6u;
const POLKA_DOT=7u;
const ARUM=8u;
const SEA_LAVENDER=9u;
const RUSH=10u;
const SEDGE=11u;
const ESPELETIA=12u;

const WHITE=vec3f(1.0);

// A straight tube whose radius changes evenly from `r` to `s`.
fn rod(a:vec3f,b:vec3f,r:f32,s:f32,colour:vec3f,rows:u32,cols:u32,material:u32) {
    begin_tube(rows,cols,colour,material);
    for(var j=0u;j<=rows;j++) {
        let t=f32(j)/f32(rows);
        mark(j,mix(a,b,t),b-a,mix(r,s,t));
    }
}
// A tube from `a` to `b` whose middle bows out along `bow`.
fn bowed_rod(a:vec3f,b:vec3f,bow:vec3f,r:f32,colour:vec3f,rows:u32,cols:u32) {
    begin_tube(rows,cols,colour,BARK);
    for(var j=0u;j<=rows;j++) {
        let t=f32(j)/f32(rows);
        let ahead=min(1.0,t+REACH);
        let behind=max(0.0,t-REACH);
        mark(j,mix(a,b,t)+bow*sin(PI*t),(b-a)*(ahead-behind)+bow*(sin(PI*ahead)-sin(PI*behind)),r);
    }
}

// Vellozia ----------------------------------------------------------------------------------

fn trunk_at(a:f32,r:f32,h:f32,t:f32) -> vec3f {return polar(a,r+0.13*t*t*(0.4+5.0*r),h*t);}
fn vellozia(phase:f32) {
    let bark=ink(0x7a6a58u);
    let violet=mix(accent(),ink(0xcdb8ffu),0.25);
    let count=count_at(n::COUNT);
    for(var i=0u;i<count;i++) {
        let a=phase+f32(i)*TURN;
        let h=0.2+0.26*rand();
        let r=0.16*sqrt(f32(i)/f32(count));
        let top=trunk_at(a,r,h,1.0);
        new_limb(trunk_at(a,r,h,0.0),top);
        // Broken leaf bases ring the stem like overlapping scales, two rows for each.
        begin_net(22u,8u,BARK,true);
        for(var j=0u;j<=22u;j++) {
            let t=f32(j)/22.0;
            let scale=0.5*f32(j%2u);
            next_hoop(j,trunk_at(a,r,h,t),trunk_at(a,r,h,min(1.0,t+REACH))-trunk_at(a,r,h,max(0.0,t-REACH)));
            for(var k=0u;k<8u;k++) {
                let x=TAU*f32(k)/8.0;
                knot(on_hoop(x,0.026*(0.92+0.3*scale)*(1.0-0.15*t)),bark*(0.62+0.5*scale+0.12*cos(5.0*x+2.0*f32(j/2u))));
            }
        }
        for(var j=0u;j<30u;j++) {
            let q=f32(j)/30.0;
            upright(top+UP*(0.02*q),a+f32(j)*TURN,(0.4-0.1*q)*(0.85+0.25*rand()),0.62*number(n::WIDTH),
                varied(mix(base(),ink(0x86a046u),0.25),0.3),1.35-1.15*q,2.35-1.7*q,n::LEAF);
        }
        for(var k=0u;k<select(1u,2u,i%3u==0u);k++) {
            let d=a+2.1*f32(k)+either_way();
            let end=beyond(top,d,0.075,0.3+0.05*f32(k));
            bowed_rod(top,end,polar(d,-0.015,0.0),0.0055,base(),4u,5u);
            let axis=normalize(polar(d,0.75,0.75));
            receptacle(end,axis,0.15,0.13,base());
            petals_marked(end,axis,0.15,violet,phase,Ring(3u,0.7,1.55,1.0,0.15,0u),n::PETAL,WHITE);
            petals_marked(end,axis,0.15,violet,phase,Ring(3u,0.6,1.4,0.95,0.165,1u),n::PETAL,WHITE);
            stamens(end,axis,18u,0.026,0.045,ink(0xe6a51eu),ink(0xf7cf3bu),0.0032,0.2);
            straight_hair(end,end+axis*0.062,0.005,ink(0xe8cf4au),0.0,BARK);
        }
    }
}

// Puyas -------------------------------------------------------------------------------------

fn spike_at(phase:f32,t:f32) -> vec3f {return polar(phase,0.004+0.02*t,0.05+0.95*t);}
fn spike_radius(narrow:bool,t:f32) -> f32 {
    if narrow {
        let far=max(0.0,(t-0.72)/0.281);
        return 0.034*(0.92-0.35*t)*sqrt(max(0.0,1.0-far*far))*min(1.0,0.55+4.0*t);
    }
    let far=max(0.0,(t-0.84)/0.161);
    return 0.058*(0.8+0.3*t)*sqrt(max(0.0,1.0-far*far))*min(1.0,0.55+4.0*t);
}
// A flowering spike packed in pale wool. Dry bracts fold back from it, and dark flowers look out
// between them.
fn puya(phase:f32,narrow:bool) {
    let dry=ink(0x94765au);
    let wool=mix(accent(),ink(0xcfc5b2u),select(0.78,0.72,narrow));
    let teal=select(ink(0x2f7391u),ink(0x28506bu),narrow);
    let crown=polar(phase,0.004,0.05);
    let count=count_at(n::COUNT);
    for(var i=0u;i<count;i++) {
        let t=(f32(i)+0.5)/f32(count);
        let a=phase+TURN*f32(i);
        let length=select(0.38,0.29,narrow)*(0.84+0.2*rand());
        let lean=1.72-1.45*t+0.05*either_way();
        let c=select(mix(base(),ink(0x7c9a4au),select(0.3,0.12,narrow)),dry,t<0.16);
        let at=crown+UP*(0.03*t);
        new_limb(at,at+polar(a,length*sin(lean),length*cos(lean)));
        shaped_as(at,polar(a,1.0,0.0),UP,length,0.95*number(n::WIDTH),c,min(lean,1.62),lean+0.28,n::LEAF,
            Turn(0.0,0.0,ink(0xc9a57au)));
    }

    let first=select(0.48,0.4,narrow);
    let last=spike_at(phase,1.0);
    new_limb(spike_at(phase,0.0),last);
    let r=select(0.021,0.014,narrow);
    rod(spike_at(phase,0.0),spike_at(phase,first+0.1),r,r-0.006,mix(dry,wool,0.3),9u,8u,BARK);
    for(var i=0u;i<22u;i++) {
        let a=phase+f32(i)*TURN;
        upright(beyond(spike_at(phase,0.1+(first-0.1)*f32(i)/22.0),a,0.012,0.0),a,0.085,0.011,dry,0.12,0.55,n::CLASP);
    }
    let foot=spike_at(phase,first);
    begin_net(20u,12u,PETAL,true);
    for(var j=0u;j<=20u;j++) {
        let t=f32(j)/20.0;
        next_hoop(j,mix(foot,last,t),last-foot);
        for(var k=0u;k<12u;k++) {
            let x=TAU*f32(k)/12.0;
            knot(on_hoop(x,spike_radius(narrow,t)*(1.0+0.07*sin(60.0*t))),wool*(0.8+0.2*pow(cos(9.0*x+47.0*t),2.0)));
        }
    }

    let flowers=select(165u,170u,narrow);
    let size=select(0.058*0.62,0.034*0.9,narrow);
    for(var i=0u;i<flowers;i++) {
        let t=0.02+0.95*(f32(i)+0.5)/f32(flowers);
        let a=phase+f32(i)*TURN;
        let root=beyond(mix(foot,last,t),a,0.9*spike_radius(narrow,t),0.0);
        upright(root-UP*(0.2*size),a,size,0.3*size,mix(dry,wool,0.35*rand()),0.6,1.9,n::BRACT);
        // Loose woolly hairs blur the edge of the spike.
        for(var k=0u;k<4u;k++) {
            let dir=polar(a+0.6*either_way(),1.0,0.7*either_way());
            let aside=polar(a+0.5*PI,either_way(),either_way());
            let end=root+dir*(0.75*size)+aside*(0.45*size);
            tilted_hair(root,0.5*(root+end),end,0.2*size,wool,1u,0.85,PETAL,PI*rand());
        }
        if i%3u==0u || t>0.93 {continue;}
        let out=normalize(polar(a,0.92,0.42));
        let mouth=root+out*(0.12*size);
        for(var k=0u;k<3u;k++) {
            let q=f32(k)*TAU/3.0+f32(i);
            let ring=polar(a+0.5*PI,cos(q),sin(q));
            shaped(mouth,normalize(ring-out*dot(ring,out)),out,0.72*size,0.24*size,teal,0.12,0.95,n::PETAL);
        }
        straight_hair(mouth,mouth+out*(0.8*size),0.13*size,ink(0xe08a2cu),-0.4,BARK);
    }
}

// Mats and runners --------------------------------------------------------------------------

fn plantago(phase:f32) {
    let m=Mound(1.05,0.3,0.035,0.05,phase);
    new_limb(vec3f(0.0),UP*0.3);
    mound(m,mix(base(),ink(0x3d3a22u),0.12),9u,30u);
    begin_cover(m.r,m.h);
    let shoots=u32(floor(3.1*f32(count_at(n::COUNT))+0.5));
    for(var i=0u;i<shoots;i++) {
        let a=phase+golden(i);
        let q=0.99*covering(i,shoots);
        let at=on_mound(m,a,q);
        let axis=normalize(polar(a,1.1*power(q,4.0)+0.05*either_way(),1.0));
        let size=0.112*(0.86+0.25*rand());
        let tint=varied(mix(base(),accent(),0.1+0.25*rand()),0.35);
        for(var k=0u;k<17u;k++) {
            let s=f32(k)/17.0;
            let ring=polar(f32(i)+f32(k)*TURN,1.0,0.0);
            let dir=normalize(normalize(ring-axis*dot(ring,axis))+axis*(0.12+1.5*s*s));
            let root=at+axis*(0.012+0.016*s);
            let end=root+dir*(size*(1.0-0.45*s));
            tilted_hair(root,0.5*(root+end),end,0.25*size,mix(tint,accent(),0.5*s),2u,0.8,LEAF,0.25*either_way());
        }
    }
}

fn runner_at(a:f32,reach:f32,i:f32,t:f32) -> vec3f {
    return polar(a+0.4*sin(2.2*t+i),0.04+reach*t,0.022+0.02*pow(sin(9.0*t+i),2.0));
}
// Notched leaves stand on stalks along the runners, with single flowers between them.
fn beach_glory(phase:f32) {
    let lush=mix(base(),ink(0x8fae3cu),0.3);
    for(var i=0u;i<count_at(n::COUNT);i++) {
        let a=phase+f32(i)*TURN;
        let reach=1.35+0.65*rand();
        let f=f32(i);
        new_limb(runner_at(a,reach,f,0.0),runner_at(a,reach,f,1.0));
        begin_tube(12u,5u,mix(base(),ink(0x9a5a48u),0.5),BARK);
        for(var j=0u;j<=12u;j++) {
            let t=f32(j)/12.0;
            mark(j,runner_at(a,reach,f,t),runner_at(a,reach,f,min(1.0,t+REACH))-runner_at(a,reach,f,max(0.0,t-REACH)),
                0.0135-0.006*t);
        }
        for(var k=0u;k<9u;k++) {
            let at=runner_at(a,reach,f,(f32(k)+0.6)/9.1);
            let d=a+select(-1.0,1.0,k%2u==1u)*(0.95+0.4*rand());
            let end=beyond(at,d,0.09,0.13+0.13*rand());
            hair(at,beyond(0.5*(at+end),d,0.02,0.0),end,0.012,mix(base(),ink(0xa56a50u),0.4),2u,0.2,BARK);
            fan(end,d,0.155*(1.0-0.3*power(f32(k)/9.0,3.0))*(0.85+0.25*rand()),varied(lush,0.35),1.15+0.35*either_way(),
                n::FOOT);
            if (k+2u*i)%7u!=3u {continue;}

            let top=beyond(at,d+2.4,0.06,0.25+0.1*rand());
            tilted_hair(at,0.5*(at+top),top,0.011,base(),2u,0.1,BARK,0.7);
            let axis=normalize(polar(d+2.1,0.8,0.85));
            for(var s=0u;s<5u;s++) {shaped(top,polar(f32(s)*TAU/5.0,1.0,0.0),axis,0.035,0.013,base(),0.75,0.25,n::BRACT);}
            funnel(top,axis,0.2,0.135,mix(accent(),WHITE,0.12),ink(0xa02f8cu),mix(accent(),ink(0xa8328fu),0.55));
        }
    }
}

// A red stem that trails over the ground, or a side shoot of one, which rises from `root`.
struct Trail {root:vec3f, a:f32, reach:f32, i:f32, shoot:bool}
fn trail_at(o:Trail,t:f32) -> vec3f {
    if o.shoot {return beyond(o.root,o.a,o.reach*t*(1.0-0.15*t),0.2*t*t);}
    return polar(o.a+0.42*sin(2.6*t+o.i),0.03+o.reach*t,0.022+0.022*pow(sin(8.0*t+o.i),2.0)+0.13*power(t,5.0));
}
fn draw_trail(o:Trail,r:f32,s:f32,red:vec3f,rows:u32,cols:u32) {
    begin_tube(rows,cols,red,BARK);
    for(var j=0u;j<=rows;j++) {
        let t=f32(j)/f32(rows);
        mark(j,trail_at(o,t),trail_at(o,min(1.0,t+REACH))-trail_at(o,max(0.0,t-REACH)),mix(r,s,t));
    }
}
// Pairs of plump leaves along it, with starry flowers that face the sky.
fn trail_leaves(o:Trail,pairs:u32,scale:f32,red:vec3f,phase:f32) {
    for(var k=0u;k<pairs;k++) {
        let t=(f32(k)+0.9)/f32(pairs);
        let at=trail_at(o,min(1.0,t));
        let heading=trail_at(o,min(1.0,t+0.03))-trail_at(o,max(0.0,t-0.03));
        let a=atan2(heading.z,heading.x);
        for(var s=-1.0;s<=1.0;s+=2.0) {
            let dir=normalize(polar(a+s*(1.15-0.45*t)+select(0.0,0.25*s,k%2u==1u),0.8,0.45+0.5*rand()+0.5*power(t,4.0)));
            let length=0.17*scale*(0.85+0.3*rand())*(1.0-0.35*power(t,5.0));
            let c=varied(mix(base(),ink(0x8fae4au),0.25),0.4);
            begin_net(6u,6u,PETAL,true);
            for(var j=0u;j<=6u;j++) {
                let y=f32(j)/6.0;
                let z=sin(PI*(y-0.5));
                let r=0.135*length*max(0.004,cos(PI*(y-0.5)))*(1.0+0.42*z);
                for(var i=0u;i<6u;i++) {
                    let q=TAU*f32(i)/6.0;
                    knot(at+dir*(0.52*length*(1.0+z))+around(dir,0.0)*(r*cos(q))+around(dir,0.5*PI)*(0.6*r*sin(q)),
                        mix(c*(0.85+0.25*y),red,0.35*power(y,7.0)));
                }
            }
        }
        if (k+1u)%4u!=0u || t>0.95 {continue;}
        let axis=normalize(polar(a+either_way(),0.22,1.0));
        let top=at+axis*0.13;
        straight_hair(at,top,0.012,base(),0.1,BARK);
        receptacle(top,axis,0.092,0.22,base());
        petals_marked(top,axis,0.092,mix(accent(),ink(0xffc4ddu),0.3),phase,Ring(5u,0.85,1.45,1.0,0.3,0u),n::PETAL,
            vec3f(0.0));
        let c=mix(accent(),ink(0x8c2f6bu),0.35);
        stamens(top,axis,16u,0.036,0.034,c,c,0.0045,0.35);
    }
}
fn purslane(phase:f32) {
    let red=ink(0xb4483fu);
    for(var i=0u;i<count_at(n::COUNT);i++) {
        let a=phase+f32(i)*TURN;
        let o=Trail(vec3f(0.0),a,0.9+0.55*rand(),f32(i),false);
        new_limb(trail_at(o,0.0),trail_at(o,1.0));
        draw_trail(o,0.017,0.009,red,11u,6u);
        trail_leaves(o,9u,1.0,red,phase);
        for(var k=0u;k<2u;k++) {
            let shoot=Trail(trail_at(o,0.3+0.27*f32(k)),a+select(0.85,-0.8,k==1u),0.38+0.15*rand(),0.0,true);
            draw_trail(shoot,0.0125,0.0075,red,5u,5u);
            trail_leaves(shoot,4u,0.92,red,phase);
        }
    }
}

// Sea Holly ---------------------------------------------------------------------------------

fn holly_at(a:f32,i:f32,r:f32,h:f32,t:f32) -> vec3f {
    return polar(a+0.3*sin(3.0*t+i),0.03+r*sin(1.5*t),h*t*(0.72+0.28*t));
}
// Small blue domes rest on a ruff of stiff silvery spines.
fn sea_holly(phase:f32) {
    let silver=mix(base(),ink(0xdfe8e4u),0.5);
    let steel=mix(accent(),ink(0x9fb6dau),0.3);
    let edge=Turn(0.0,0.0,silver);
    let count=count_at(n::COUNT);
    for(var i=0u;i<count;i++) {
        let a=phase+f32(i)*TURN;
        let h=0.66+0.14*rand();
        let r=0.3*sqrt((f32(i)+0.3)/f32(count));
        let f=f32(i);
        new_limb(holly_at(a,f,r,h,0.0),holly_at(a,f,r,h,1.0));
        begin_tube(7u,6u,mix(base(),steel,0.12),BARK);
        for(var j=0u;j<=7u;j++) {
            let t=f32(j)/7.0;
            mark(j,holly_at(a,f,r,h,t),holly_at(a,f,r,h,min(1.0,t+REACH))-holly_at(a,f,r,h,max(0.0,t-REACH)),0.0135-0.006*t);
        }
        for(var j=0u;j<6u;j++) {
            let d=a+f32(j)*TURN;
            let at=holly_at(a,f,r,h,0.04+0.11*f32(j));
            let end=beyond(at,d,0.07,0.05);
            straight_hair(at,end,0.011,base(),0.1,BARK);
            let length=0.21-0.012*f32(j);
            let lean=0.95+0.25*either_way();
            shaped_as(end,polar(d,1.0,0.0),UP,length,0.42*length,mix(base(),silver,0.35),lean,lean+0.5,n::LEAF,edge);
        }

        for(var j=0u;j<4u;j++) {
            let d=a+0.7+f32(j)*TURN;
            let root=holly_at(a,f,r,h,select(1.0,0.6+0.11*f32(j),j>0u));
            var top=beyond(root,d,0.02,0.11);
            if j>0u {top=beyond(root,d,0.17,0.1+0.13*rand());}
            bowed_rod(root,top,polar(d,0.02,0.0),0.0062,mix(base(),steel,0.4),3u,5u);
            let size=select(1.4,1.12,j>0u);
            for(var k=0u;k<6u;k++) {
                let lean=1.15+0.2*either_way();
                shaped_as(top,polar(d+f32(k)*TAU/6.0,1.0,0.0),UP,0.098*size,0.42*0.098*size,mix(silver,steel,0.3),lean,
                    lean+0.5,n::BRACT,edge);
            }
            let head=top+UP*(0.03*size);
            ball(head,UP,0.027*size,0.034*size,0.75*steel,5u,8u,FRUIT);
            for(var k=0u;k<64u;k++) {
                let y=1.0-1.72*(f32(k)+0.5)/64.0;
                let wide=sqrt(1.0-y*y);
                let q=f32(k)*TURN;
                let foot=head+polar(q,0.026*wide,0.033*y)*size;
                let end=foot+polar(q,wide,y)*(0.0145*size);
                tilted_hair(foot,0.5*(foot+end),end,0.0085*size,mix(steel,WHITE,0.35*rand()),1u,0.7,PETAL,f32(k));
            }
        }
    }
}

// Broad leaves ------------------------------------------------------------------------------

fn dot_stem(a:f32,q:f32,h:f32,t:f32) -> vec3f {return polar(a,0.04+0.34*q*power(t,1.3),h*t);}
fn polka_dot(phase:f32) {
    let stems=count_at(n::COUNT)+3u;
    for(var i=0u;i<stems;i++) {
        let a=phase+f32(i)*TURN;
        let q=sqrt(f32(i)/f32(stems));
        let h=0.92-0.38*q*q-0.1*rand();
        new_limb(dot_stem(a,q,h,0.0),dot_stem(a,q,h,1.0));
        begin_tube(6u,5u,mix(base(),ink(0x8d5a63u),0.35),BARK);
        for(var j=0u;j<=6u;j++) {
            let t=f32(j)/6.0;
            mark(j,dot_stem(a,q,h,t),dot_stem(a,q,h,min(1.0,t+REACH))-dot_stem(a,q,h,max(0.0,t-REACH)),0.0125-0.006*t);
        }
        for(var j=0u;j<6u;j++) {
            let at=dot_stem(a,q,h,min(1.0,0.24+0.15*f32(j)));
            for(var s=0u;s<2u;s++) {
                let d=a+f32(s)*PI+0.5*PI*f32(j)+0.25*either_way();
                let end=beyond(at,d,0.035,0.022);
                straight_hair(at,end,0.007,base(),0.1,BARK);
                let length=select(0.19,0.13,j==5u)*(0.85+0.25*rand());
                var lean=0.55;
                if j<5u {lean=0.95+0.25*either_way();}
                // Two numbers that make the splashes of every leaf different.
                let first=20.0*rand();
                let second=20.0*rand();
                shaped_as(end,polar(d,1.0,0.0),UP,length,0.33*length,mix(base(),ink(0x4f8a45u),0.35),lean,lean+0.75,n::LEAF,
                    Turn(0.0,0.0,vec3f(first,second,select(0.25,-0.1,j>3u))));
            }
        }
    }
}

fn false_stem(phase:f32,t:f32) -> vec3f {return polar(phase,0.012*sin(3.0*t),0.34*t);}
struct Stalk {root:vec3f, a:f32, out:f32, rise:f32}
fn arum_stalk(o:Stalk,t:f32) -> vec3f {return beyond(o.root,o.a,o.out*t*(0.55+0.6*t),o.rise*t);}
// Clasping green sheaths make a false stem like that of a banana, below upright arrowheads.
fn arum(phase:f32) {
    let sheath=mix(base(),ink(0xa8b96au),0.5);
    let dry=ink(0x8f7350u);
    let rib=mix(accent(),ink(0xdfe6a8u),0.4);
    new_limb(vec3f(0.0),false_stem(phase,1.0));
    begin_net(12u,14u,LEAF,true);
    for(var j=0u;j<=12u;j++) {
        let t=f32(j)/12.0;
        next_hoop(j,false_stem(phase,t),false_stem(phase,min(1.0,t+REACH))-false_stem(phase,max(0.0,t-REACH)));
        let r=0.074-0.03*t+0.012*power(1.0-t,6.0);
        for(var k=0u;k<14u;k++) {
            let x=TAU*f32(k)/14.0;
            // Slanting edges of the sheaths wind up the stem, and dead ones brown its foot.
            knot(on_hoop(x,r*(1.0+0.12*power(sin(x+14.0*t),5.0))),
                mix(sheath,dry,max(0.0,0.85-3.4*t))*(0.86+0.16*sin(x+14.0*t)));
        }
    }
    for(var k=0u;k<7u;k++) {
        let a=phase+f32(k)*TURN;
        upright(polar(a,0.055,0.05+0.02*f32(k)),a,0.15,0.03,dry,0.5,2.7,n::BRACT);
    }

    let count=count_at(n::COUNT);
    for(var i=0u;i<count;i++) {
        let q=(f32(i)+0.5)/f32(count);
        let a=phase+f32(i)*TURN;
        let length=0.2+0.1*q+0.04*rand();
        let open=1.05-0.92*q;
        let o=Stalk(false_stem(phase,0.62+0.36*q)+polar(a,0.02,0.0),a,length*sin(open),length*cos(0.75*open));
        let end=arum_stalk(o,1.0);
        new_limb(o.root,end);
        begin_tube(7u,7u,sheath,LEAF);
        for(var j=0u;j<=7u;j++) {
            let t=f32(j)/7.0;
            mark(j,arum_stalk(o,t),arum_stalk(o,min(1.0,t+REACH))-arum_stalk(o,max(0.0,t-REACH)),0.021-0.011*t);
        }
        shaped_as(end,polar(a+0.15*either_way(),1.0,0.0),UP,0.36+0.06*rand(),0.155,
            varied(mix(base(),ink(0x5f9a3au),0.35),0.3),open+0.02,open+0.55+0.35*(1.0-q),n::LEAF,Turn(0.0,0.0,rib));
    }

    // One white spathe wraps its spadix among the inner stalks.
    let d=phase+1.2;
    let foot=false_stem(phase,0.95);
    let top=beyond(foot,d,0.09,0.13);
    new_limb(foot,top);
    rod(foot,top,0.013,0.013,sheath,4u,6u,BARK);
    begin_tube(5u,6u,ink(0xe9cf8eu),PETAL);
    for(var j=0u;j<=5u;j++) {
        let t=f32(j)/5.0;
        mark(j,top+UP*(0.17*t),UP,0.009*(1.0-0.7*t*t));
    }
    upright(beyond(top,d+PI,0.012,0.0),d+PI,0.25,0.05,ink(0xfbf8eau),0.3,-0.25,n::PETAL);
}

// Sea Lavender ------------------------------------------------------------------------------

fn lavender_stem(a:f32,i:f32,r:f32,h:f32,t:f32) -> vec3f {return polar(a+0.12*sin(5.0*t+i),0.02+r*power(t,1.3),h*t);}
fn arm_at(root:vec3f,d:f32,reach:f32,s:f32) -> vec3f {return beyond(root,d,reach*s,0.17*s*(1.0-0.35*s));}
fn twig_at(root:vec3f,e:f32,length:f32,s:f32) -> vec3f {return beyond(root,e,length*s,length*(0.75*s-0.4*s*s));}
// Leafless stems branch into flat arching sprays. Papery flowers line the upper side of every
// twig, above a rosette of long leaves like spoons.
fn sea_lavender(phase:f32) {
    for(var i=0u;i<22u;i++) {
        let a=phase+f32(i)*TURN;
        let q=(f32(i)+0.5)/22.0;
        let foot=polar(a,0.02,0.01);
        new_limb(foot,foot+polar(a,0.4,0.0));
        upright(foot,a,0.42-0.12*q,0.056,varied(base(),0.3),0.35+0.6*(1.0-q),1.5+0.25*either_way(),n::LEAF);
    }
    let green=mix(base(),ink(0x8a8a5au),0.3);
    let bract=mix(base(),ink(0xa8596au),0.6);
    let heart=mix(accent(),WHITE,0.55);
    let count=count_at(n::COUNT);
    for(var i=0u;i<count;i++) {
        let a=phase+0.6+f32(i)*TURN;
        let h=0.78+0.22*rand();
        let r=0.36*sqrt((f32(i)+0.2)/f32(count));
        let f=f32(i);
        new_limb(lavender_stem(a,f,r,h,0.0),lavender_stem(a,f,r,h,1.0));
        begin_tube(8u,5u,green,BARK);
        for(var j=0u;j<=8u;j++) {
            let t=f32(j)/8.0;
            mark(j,lavender_stem(a,f,r,h,t),
                lavender_stem(a,f,r,h,min(1.0,t+REACH))-lavender_stem(a,f,r,h,max(0.0,t-REACH)),0.0085*(1.0-0.65*t));
        }
        for(var j=0u;j<8u;j++) {
            let t=0.42+0.083*f32(j);
            let root=lavender_stem(a,f,r,h,t);
            let d=a+f32(j)*TURN;
            let reach=0.27*(1.2-0.75*t);
            begin_strand(3u,0.007,green,0.4,BARK,root,arm_at(root,d,reach,1.0),0.0);
            for(var s=0u;s<=3u;s++) {mark(s,arm_at(root,d,reach,f32(s)/3.0),UP,0.0);}
            for(var k=0u;k<4u;k++) {
                let fork=arm_at(root,d,reach,select(0.98,0.35+0.2*f32(k),k>0u));
                let side=select(select(-0.75,0.75,k%2u==1u),0.0,k==0u);
                let e=d+side+0.2*either_way();
                let length=0.1+0.035*rand();
                begin_strand(3u,0.0045,green,0.3,BARK,fork,twig_at(fork,e,length,1.0),0.0);
                for(var s=0u;s<=3u;s++) {mark(s,twig_at(fork,e,length,f32(s)/3.0),UP,0.0);}
                for(var m=0u;m<8u;m++) {
                    let at=twig_at(fork,e,length,0.12+0.125*f32(m));
                    let axis=normalize(polar(e+select(-0.9,0.9,m%2u==1u),0.55,1.0));
                    let mouth=at+axis*0.015;
                    straight_hair(at,mix(at,mouth,1.05),0.008,bract,-0.4,PETAL);
                    speck(mouth,axis,0.0115+0.003*rand(),varied(mix(accent(),WHITE,0.28*rand()),0.4),heart,f32(m));
                }
            }
        }
    }
}

// Rushes and sedges -------------------------------------------------------------------------

struct Culm {foot:vec3f, a:f32, lean:f32, h:f32, drop:f32}
fn culm_at(o:Culm,t:f32) -> vec3f {return beyond(o.foot,o.a,o.lean*t*t,o.h*t*(1.0-o.drop*power(t,5.0)));}
fn culm(o:Culm,r:f32,sharp:bool) {
    let c=varied(base(),0.28);
    new_limb(o.foot,culm_at(o,1.0));
    begin_net(19u,8u,BARK,true);
    for(var j=0u;j<=19u;j++) {
        let t=f32(j)/19.0;
        next_hoop(j,culm_at(o,t),culm_at(o,min(1.0,t+REACH))-culm_at(o,max(0.0,t-REACH)));
        let w=r*(1.0-select(0.45*t,0.99*power(t,5.0),sharp));
        for(var k=0u;k<8u;k++) {
            let x=TAU*f32(k)/8.0;
            knot(on_hoop(x,w),c*(0.58+0.52*t+0.093*cos(4.0*x)));
        }
    }
}
fn rush(phase:f32) {
    let count=count_at(n::COUNT);
    for(var i=0u;i<count;i++) {
        let a=phase+TURN*f32(i);
        let q=sqrt((f32(i)+0.5)/f32(count));
        let h=(0.78+0.28*rand())*(1.0-0.35*q);
        let o=Culm(polar(a,0.114*q,0.0),a,0.234*q,h,0.092);
        culm(o,number(n::WIDTH),true);
        if i%3u!=0u {continue;}

        // The flowers burst from one side of the stem, on rays of uneven length.
        let node=culm_at(o,0.73);
        let out=a+2.4*either_way();
        for(var j=0u;j<7u;j++) {
            let ray=normalize(polar(out+0.95*either_way(),1.0,0.9-0.27*f32(j)+0.3*either_way()));
            let length=0.026+0.034*rand();
            straight_hair(node,node+ray*length,0.0022,mix(base(),accent(),0.4),0.4,BARK);
            for(var k=0u;k<4u;k++) {
                let dir=normalize(ray+polar(f32(j)+f32(k)*TURN,1.0,0.3)*select(0.0,0.75,k>0u));
                let at=node+ray*(length*(1.0-0.21*f32(k)));
                bulb(at+dir*0.0085,dir,0.0036,0.0085,varied(accent(),0.7),3u,4u,FRUIT,BUD,vec3f(0.0));
            }
        }
    }
}
fn catkin_at(node:vec3f,a:f32,t:f32) -> vec3f {return beyond(node,a,0.085*sin(1.94*t),-0.27*t*t);}
fn pendulous_sedge(phase:f32) {
    let count=count_at(n::COUNT);
    for(var i=0u;i<count;i++) {
        let a=phase+TURN*f32(i);
        let q=sqrt((f32(i)+0.5)/f32(count));
        let h=(0.78+0.28*rand())*(1.0-0.21*q);
        let o=Culm(polar(a,0.177*q,0.0),a,0.572*q,h,0.34);
        culm(o,0.005,false);
        for(var j=0u;j<10u;j++) {
            let k=0.1*f32(j);
            strap(o.foot,polar(a+f32(j)*TURN,1.0,0.0),UP,0.64-0.31*k,0.26*k+0.1,number(n::WIDTH),base(),0.21+0.22*k,n::BLADE,
                Sway(0.0,0.48*either_way(),vec3f(0.0)));
        }
        // Long catkins hang from the arching tip.
        for(var j=0u;j<5u;j++) {
            let node=culm_at(o,0.672+0.081*f32(j));
            let d=a+f32(j)*TURN;
            begin_net(31u,6u,FRUIT,true);
            for(var k=0u;k<=31u;k++) {
                let t=f32(k)/31.0;
                next_hoop(k,catkin_at(node,d,t),catkin_at(node,d,min(1.0,t+REACH))-catkin_at(node,d,max(0.0,t-REACH)));
                for(var u=0u;u<6u;u++) {
                    knot(on_hoop(TAU*f32(u)/6.0,0.0018+0.0072*power(sin(PI*t),0.6)),accent()*(0.78+0.26*cos(17.0*PI*t)));
                }
            }
        }
    }
}

// Frailejones -------------------------------------------------------------------------------

fn flower_axis(o:Stalk,t:f32) -> vec3f {return beyond(o.root,o.a,o.out*t*(1.36-0.36*t),o.rise*t);}
fn espeletia(phase:f32,tall:bool) {
    let felt=ink(0xaaa589u);
    let dry=ink(0x5a493du);
    let heart=ink(0x593414u);
    let x=0.035*either_way();
    let y=select(0.376,1.164,tall)+0.035*either_way();
    let crown=vec3f(x,y,0.031*either_way());
    let w=number(n::WIDTH);
    new_limb(vec3f(0.0),crown);
    rod(vec3f(0.0),crown,0.073,0.096,dry,10u,12u,BARK);

    // Dead leaves stay on the trunk as a skirt.
    let skirt=select(195u,343u,tall);
    for(var i=0u;i<skirt;i++) {
        let t=0.12+0.88*f32(i)/f32(skirt);
        let a=phase+f32(i)*TURN;
        let at=beyond(crown*t,a,0.056+0.022*t,0.0);
        let rise=-min(at.y,0.087+0.148*rand());
        let length=0.034+0.113*rand()+0.137*power(t,9.0);
        let width=w*(0.47+0.62*rand());
        let c=varied(mix(dry,felt,0.025+0.35*rand()),0.49);
        let twist=0.62*either_way();
        let curve=0.033*either_way();
        strap(at,polar(a,1.0,0.0),UP,length,rise,width,c,0.007+0.049*t*t*t,n::SKIRT,Sway(curve,twist,vec3f(0.0)));
    }

    let count=count_at(n::COUNT);
    for(var i=0u;i<count;i++) {
        let t=(f32(i)+0.5)/f32(count);
        let a=phase+f32(i)*TURN+0.09*either_way();
        let tilt=1.54-2.16*t+0.15*either_way();
        let length=(0.33+0.146*sin(2.86*t))*(0.86+0.24*rand());
        let at=crown+UP*((0.5-t)*0.073);
        let c=mix(base(),ink(0xd3d5c7u),0.06+0.54*rand());
        let width=w*(0.72+0.53*rand());
        let twist=0.39*either_way();
        let curve=0.037*either_way();
        new_limb(at,at+polar(a,length*cos(tilt),length*sin(tilt)));
        strap(at,polar(a,1.0,0.0),UP,length*cos(tilt),length*sin(tilt),width,c,0.032*t,n::BLADE,Sway(curve,twist,vec3f(0.0)));
    }

    let stems=4u+u32(floor(2.0*rand()));
    for(var i=0u;i<stems;i++) {
        let a=phase+f32(i)*TURN+0.17*either_way();
        let reach=0.165+0.207*rand();
        let o=Stalk(crown,a,reach,0.451+0.186*rand());
        new_limb(crown,flower_axis(o,1.0));
        begin_tube(9u,6u,felt,BARK);
        for(var j=0u;j<=9u;j++) {
            let t=f32(j)/9.0;
            mark(j,flower_axis(o,t),flower_axis(o,min(1.0,t+REACH))-flower_axis(o,max(0.0,t-REACH)),0.0055-0.0026*t);
        }
        for(var j=0u;j<6u;j++) {
            let fork=flower_axis(o,1.0-0.058*f32(j));
            let d=a+f32(j)*TURN;
            var out=0.0;
            if j>0u {out=0.043+0.04*rand();}
            let end=beyond(fork,d,out,0.035+0.008*f32(j));
            stem(fork,end,0.0032,0.0023,felt,7u);
            let facing=normalize(polar(d,0.8,0.47+0.62*rand()));
            let r=0.022+0.008*rand();
            bloom(end,facing,r,varied(accent(),0.28),Bloom(15.0,1u,0.21,1.0,heart,phase,true),n::RAY);
            ball(end+facing*(0.13*r),facing,0.48*r,0.22*r,heart,4u,8u,FRUIT);
        }
    }
}

fn grow_wilds() {
    if begin_layout()==0u {return;}
    let phase=TAU*rand();
    let f=count_at(n::FORM);
    switch f {
        case VELLOZIA:{vellozia(phase);}
        case HERCULES,HAMATA:{puya(phase,f==HAMATA);}
        case PLANTAGO:{plantago(phase);}
        case BEACH_GLORY:{beach_glory(phase);}
        case PURSLANE:{purslane(phase);}
        case SEA_HOLLY:{sea_holly(phase);}
        case POLKA_DOT:{polka_dot(phase);}
        case ARUM:{arum(phase);}
        case SEA_LAVENDER:{sea_lavender(phase);}
        case RUSH:{rush(phase);}
        case SEDGE:{pendulous_sedge(phase);}
        default:{espeletia(phase,f!=ESPELETIA);}
    }
    end_layout();
}
