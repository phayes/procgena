// Places plants that catch insects: flytraps, sundews and pitcher plants. After ProcThreeTree
// 2.31.0, nature/{water,dew}.js. See flora/LICENSE-TreeGen.
import package::surface::{PI, UP};
import package::flora_plan_data::{number, rand};
import package::flora_plants_plan::{TAU, TURN};
import package::flora_plan_brush::{begin_layout, end_layout, power, count_at};
import package::flora_plan_herb::{ink, polar, either_way, varied, new_limb, stem, straight_hair, next_hoop, on_hoop,
    BARK, LEAF, PETAL, FRUIT};
import package::flora_plan_growth::{base, accent, beyond, begin_tube, mark, REACH, begin_net, knot, tilted_hair, bulb,
    shaped_as, last_piece, on_shaped, upright, Turn, strap, Sway, STILL};
import package::flora_plan_looks::DROP;
import package::flora_plan_values::traps as n;

// Forms, in the order of plan-traps.mjs.
const FLYTRAP=0u;
const PITCHER=1u;
const SUNDEW=2u;
const ISLAND_SUNDEW=3u;
const RED_PITCHER=5u;

// Flytraps ----------------------------------------------------------------------------------

struct Jaw {hinge:vec3f, out:vec3f, side:vec3f, open:f32}
// A point of one half of a trap: `u` runs along the hinge, and `t` from there to the rim.
fn on_jaw(o:Jaw,u:f32,t:f32) -> vec3f {
    let w=number(n::WIDTH);
    let reach=1.55*w*t*max(0.0,sin(PI*u));
    return o.hinge+o.out*(w*(1.89-1.87*cos(PI*u)))+o.side*(reach*cos(o.open))+UP*(reach*sin(o.open));
}
fn flytrap(phase:f32) {
    let w=number(n::WIDTH);
    for(var i=0u;i<count_at(n::COUNT);i++) {
        let a=phase+f32(i)*TURN;
        let l=0.65+0.35*rand();
        let rise=l*(0.39+0.63*either_way());
        let tip=polar(a,l,rise);
        new_limb(vec3f(0.0),tip);
        strap(vec3f(0.0),polar(a,1.0,0.0),UP,l,rise,0.87*w,base(),0.14,n::BLADE,STILL);
        let open=0.29+0.94*rand();
        for(var s=-1.0;s<=1.0;s+=2.0) {
            let jaw=Jaw(tip,polar(a,1.0,0.0),polar(a+0.5*PI,s,0.0),open);
            begin_net(6u,20u,PETAL,false);
            for(var j=0u;j<=6u;j++) {
                let t=f32(j)/6.0;
                for(var k=0u;k<=20u;k++) {knot(on_jaw(jaw,f32(k)/20.0,t),mix(accent(),base(),t*t*t*t));}
            }
            // Bristles along the rim close the gap like a cage.
            for(var j=1u;j<14u;j++) {
                let foot=on_jaw(jaw,f32(j)/14.0,1.0);
                stem(foot,foot+UP*(0.55*w)-jaw.side*(0.21*w*sin(open)),0.048*w,0.001*w,base(),3u);
            }
        }
    }
}

// Trumpets ----------------------------------------------------------------------------------

struct Tube {a:f32, rank:f32, i:f32, l:f32}
fn trumpet_at(o:Tube,t:f32) -> vec3f {
    return polar(o.a,0.047*o.rank+(0.039+0.33*o.rank)*t*(1.84-0.84*t),o.l*t)+polar(o.a+0.5*PI,0.029*sin(o.i+2.7*t)*t,0.0);
}
fn trumpet_ahead(o:Tube,t:f32) -> vec3f {return trumpet_at(o,min(1.0,t+REACH))-trumpet_at(o,max(0.0,t-REACH));}
fn trumpet_radius(t:f32) -> f32 {
    return number(n::WIDTH)*(0.21+0.46*t+0.32*power(t,13.0)-0.081*sin(PI*t));
}
fn trumpets(phase:f32) {
    let w=number(n::WIDTH);
    let count=count_at(n::COUNT);
    for(var i=0u;i<count;i++) {
        let a=phase+f32(i)*TURN;
        let l=0.65+0.35*rand();
        let rank=(f32(i)+0.5)/f32(count);
        let o=Tube(a,rank,f32(i),l);
        let out=polar(a,1.0,0.0);
        let side=polar(a+0.5*PI,1.0,0.0);
        let top=trumpet_at(o,1.0);
        new_limb(trumpet_at(o,0.0),top);

        // The tube with its red veins, and its dark inside near the mouth.
        begin_net(38u,40u,BARK,true);
        for(var j=0u;j<=38u;j++) {
            let t=f32(j)/38.0;
            next_hoop(j,trumpet_at(o,t),trumpet_ahead(o,t));
            for(var k=0u;k<40u;k++) {
                let q=TAU*f32(k)/40.0;
                let vein=power(sin(9.0*q+sin(12.0*t)),6.0);
                knot(on_hoop(q,trumpet_radius(t)),mix(base(),accent(),0.41*vein*t+0.23*power(t,9.0)));
            }
        }
        begin_tube(6u,40u,0.28*accent(),BARK);
        for(var j=0u;j<=6u;j++) {
            let t=0.79+0.21*f32(j)/6.0;
            mark(j,trumpet_at(o,t),trumpet_ahead(o,t),0.89*trumpet_radius(t));
        }
        begin_net(7u,40u,PETAL,true);
        for(var j=0u;j<=7u;j++) {
            let t=f32(j)/7.0;
            for(var k=0u;k<40u;k++) {
                knot(beyond(top,TAU*f32(k)/40.0,w*(1.0+0.085*cos(TAU*t)),0.13*w*sin(TAU*t)),
                    mix(base(),accent(),0.18+0.19*sin(PI*t)));
            }
        }

        // Short leaves fill the rosette between the tubes.
        strap(vec3f(0.0),polar(a+0.38,1.0,0.0),UP,0.09+0.19*rank,l*(0.43-0.29*rank),0.38*w,base(),0.065,n::BLADE,
            Sway(0.0,0.34*sin(a),vec3f(0.0)));
        // A wing runs down from the mouth, and the hood stands clear of the opening.
        begin_net(19u,3u,LEAF,false);
        for(var j=0u;j<=19u;j++) {
            let t=f32(j)/19.0;
            for(var k=0u;k<=3u;k++) {
                let u=f32(k)/3.0;
                knot(trumpet_at(o,t)+out*(trumpet_radius(t)*(0.93+0.77*u*(1.0-power(t,6.0)))),base()*(0.74+0.36*u));
            }
        }
        begin_net(26u,24u,LEAF,false);
        for(var j=0u;j<=26u;j++) {
            let t=f32(j)/26.0;
            let neck=min(1.0,t/0.39);
            let hood=max(0.0,(t-0.39)/0.61);
            for(var k=0u;k<=24u;k++) {
                let x=f32(k)/12.0-1.0;
                let pos=top+out*(w*(2.24*hood*(1.0-0.36*x*x)-0.94))
                    +UP*(w*(neck+0.41*sin(PI*hood)-hood*(0.19+0.2*x*x)))
                    +side*(w*x*(0.34+0.93*power(sin(PI*t),2.0)));
                knot(pos,mix(base(),accent(),0.76*power(1.0-t,3.0)*(1.0-x*x)));
            }
        }
    }
}

// Sundews -----------------------------------------------------------------------------------

// A leaf like a spoon. Hairs cover its upper side, short in the middle and long at the margin,
// and each ends in a clear drop. `tilt` is how far its stalk leans over from upright.
struct Spoon {stalk:f32, length:f32, width:f32, tilt:f32, tentacles:u32}
fn spoon_at(foot:vec3f,lift:vec3f,stalk:f32,t:f32) -> vec3f {
    return foot+lift*(stalk*t)-UP*(0.18*stalk*sin(PI*t));
}
fn spoon(foot:vec3f,a:f32,o:Spoon) {
    let red=mix(accent(),ink(0x8c1e2cu),0.25);
    let dewy=mix(accent(),ink(0xffd9cfu),0.35);
    let lift=polar(a,sin(o.tilt),cos(o.tilt));
    let end=spoon_at(foot,lift,o.stalk,1.0);
    new_limb(foot,end+lift*o.length);

    // The stalk with fine white hairs.
    begin_tube(4u,4u,mix(base(),red,0.72),LEAF);
    for(var j=0u;j<=4u;j++) {
        let t=0.25*f32(j);
        mark(j,spoon_at(foot,lift,o.stalk,t),
            spoon_at(foot,lift,o.stalk,min(1.0,t+REACH))-spoon_at(foot,lift,o.stalk,max(0.0,t-REACH)),o.width*(0.17-0.04*t));
    }
    for(var k=0u;k<7u;k++) {
        let at=spoon_at(foot,lift,o.stalk,0.2+0.11*f32(k));
        straight_hair(at,at+polar(f32(k)*TURN,1.0,0.3)*(0.42*o.width),0.035*o.width,mix(red,ink(0xffffffu),0.35),0.9,BARK);
    }

    shaped_as(end,polar(a,1.0,0.0),UP,o.length,o.width,base(),o.tilt,o.tilt+0.35,n::LEAF,Turn(0.0,0.0,red));
    let count=f32(o.tentacles);
    let leaf=last_piece();
    let middle=on_shaped(leaf,0.0,0.5);
    for(var k=0u;k<o.tentacles;k++) {
        let edge=f32(k)<0.45*count;
        // The outer ones follow the rim, and the others fill the face evenly.
        var x=0.0;
        var t=0.0;
        if edge {
            let q=5.0*(f32(k)+0.5)/(0.45*count)-2.5;
            x=0.97*sin(q);
            t=0.5+0.49*cos(q);
        } else {
            let j=f32(k)-0.45*count;
            let r=0.78*sqrt((j+0.5)/(0.55*count));
            x=r*cos(j*TURN);
            t=0.52+0.46*r*sin(j*TURN);
        }
        let root=on_shaped(leaf,x,t);
        let out=(root-middle)*(select(0.7,1.5,edge)/max(1e-6,0.5*o.length));
        let dir=normalize(polar(a,-cos(o.tilt),sin(o.tilt))*select(1.0,0.45,edge)+out);
        let long=o.width*select(0.42,0.85,edge)*(0.85+0.3*rand());
        let end=root+dir*long+UP*select(0.0,0.16*long,edge);
        tilted_hair(root,0.5*(root+end),end,0.062*o.width,red,1u,0.35,BARK,either_way());
        bulb(end,UP,0.062*o.width,0.07*o.width,dewy,3u,5u,FRUIT,DROP,vec3f(0.0));
    }
}
fn sundew(phase:f32) {
    let count=count_at(n::COUNT);
    for(var i=0u;i<count;i++) {
        let q=(f32(i)+0.5)/f32(count);
        let a=phase+f32(i)*TURN;
        // Old leaves lie on the moss, and young ones rise in the middle.
        let facing=a+0.15*either_way();
        let stalk=0.62-0.24*q+0.08*rand();
        spoon(polar(a,0.04,0.05),facing,Spoon(stalk,0.27,0.125,1.54-0.72*power(q,1.7),40u));
    }
}
fn island_at(phase:f32,t:f32) -> vec3f {return polar(phase+3.0*t,0.018*sin(4.0*t),0.86*t);}
fn island_sundew(phase:f32) {
    new_limb(vec3f(0.0),island_at(phase,1.0));
    begin_tube(10u,6u,mix(base(),mix(accent(),ink(0x8c1e2cu),0.4),0.78),BARK);
    for(var j=0u;j<=10u;j++) {
        let t=0.1*f32(j);
        mark(j,island_at(phase,t),island_at(phase,min(1.0,t+REACH))-island_at(phase,max(0.0,t-REACH)),0.014-0.005*t);
    }
    let count=count_at(n::COUNT);
    for(var i=0u;i<count;i++) {
        let q=f32(i)/f32(count-1u);
        let stalk=0.185*(1.0-0.3*q*q*q)+0.035*rand();
        let tilt=1.75-1.2*power(q,2.2)+0.12*either_way();
        spoon(island_at(phase,0.12+0.88*power(q,0.85)),phase+f32(i)*TURN,Spoon(stalk,0.15,0.041,tilt,30u));
    }
}

// Tropical pitchers -------------------------------------------------------------------------

fn crown_at(phase:f32,high:f32,t:f32) -> vec3f {return polar(phase+2.0*t,0.03*t,high*t);}

// A tendril that drops from the tip of a leaf below its pitcher, and turns up into the foot of it.
struct Tendril {a:f32, tip:vec3f, foot:vec3f}
fn tendril_at(o:Tendril,t:f32) -> vec3f {
    let s=1.0-t;
    let sag=select(0.0,0.045*power(sin(PI*t),2.0),o.foot.y>0.08);
    return o.tip*(s*s*s)+beyond(o.tip,o.a,0.08,-0.05)*(3.0*s*s*t)+beyond(o.foot,o.a,-0.075,-0.012)*(3.0*s*t*t)
        +o.foot*(t*t*t)-UP*sag;
}

// A pitcher `h` high and about `w` in radius.
struct Jug {foot:vec3f, a:f32, h:f32, w:f32, red:bool}
fn jug_at(o:Jug,t:f32) -> vec3f {
    let lean=select(0.03,0.012,o.red)*sin(1.6*t)+select(0.012*t,0.0,o.red);
    return beyond(o.foot,o.a,lean,o.h*t);
}
fn jug_ahead(o:Jug,t:f32) -> vec3f {return jug_at(o,t+REACH)-jug_at(o,t-REACH);}
fn jug_radius(o:Jug,t:f32) -> f32 {
    if !o.red {return o.w*(0.13+0.34*power(min(1.0,2.4*t),1.2)+0.36*power(t,2.4));}
    // It has a round belly below a wide neck.
    let belly=0.72*power(sin(PI*min(1.0,1.28*min(t,0.62)+0.03)),0.9);
    return o.w*(0.14+belly+0.32*power((t-0.62)/0.38,1.3));
}
// The mouth slopes up towards the back, where the lid is hinged.
fn sloped(pos:vec3f,middle:vec3f,a:f32,t:f32) -> vec3f {
    return pos-UP*(0.34*dot(pos-middle,polar(a,1.0,0.0))*power(t,5.0));
}
fn jug(o:Jug,i:f32,lime:vec3f,flush:vec3f,rim:vec3f) {
    begin_net(16u,16u,PETAL,true);
    for(var j=0u;j<=16u;j++) {
        let t=f32(j)/16.0;
        let middle=jug_at(o,t);
        next_hoop(j,middle,jug_at(o,min(1.0,t+REACH))-jug_at(o,max(0.0,t-REACH)));
        for(var k=0u;k<16u;k++) {
            let x=TAU*f32(k)/16.0;
            let blotch=max(0.0,sin(5.0*x+9.0*t+i)*sin(17.0*t-3.0*x+2.0*i));
            var share=0.6*blotch*blotch*blotch*t+0.12*t;
            if o.red {share=0.84+0.14*t*(1.0-0.4*blotch);}
            knot(sloped(on_hoop(x,jug_radius(o,t)),middle,o.a,t),mix(lime,flush,share)*(0.9+0.12*t));
        }
    }
    // Seen from above, the throat is pale and darkens downwards.
    begin_net(4u,14u,PETAL,true);
    for(var j=0u;j<=4u;j++) {
        let t=0.25*f32(j);
        let y=0.78+0.22*t;
        let middle=jug_at(o,y);
        next_hoop(j,middle,jug_ahead(o,y));
        for(var k=0u;k<14u;k++) {
            knot(sloped(on_hoop(TAU*f32(k)/14.0,0.93*jug_radius(o,y)),middle,o.a,y),lime*(0.2+0.65*t));
        }
    }
    // Two fringed wings run down the front.
    for(var s=-0.45;s<0.5;s+=0.9) {
        begin_net(12u,1u,PETAL,false);
        for(var j=0u;j<=12u;j++) {
            let t=f32(j)/12.0;
            let y=0.1+0.84*t;
            let middle=jug_at(o,y);
            for(var u=0.0;u<=1.0;u+=1.0) {
                let fringe=0.97+u*select(0.17,0.29,j%2u==1u)*power(sin(PI*t),0.5);
                knot(sloped(beyond(middle,o.a+s,jug_radius(o,y)*fringe,0.0),middle,o.a,y),mix(lime,flush,0.35+0.4*u));
            }
        }
    }
    // The ribbed lip.
    let mouth=jug_at(o,1.0);
    let r=jug_radius(o,1.0);
    begin_net(6u,40u,PETAL,true);
    for(var j=0u;j<=6u;j++) {
        let q=TAU*f32(j)/6.0-0.5;
        for(var k=0u;k<40u;k++) {
            let pos=beyond(mouth,TAU*f32(k)/40.0,r*(1.02+0.17*cos(q)),0.13*r*sin(q));
            knot(sloped(pos,mouth,o.a,1.0),rim*select(0.74,1.22,k%2u==1u));
        }
    }
    // A broad domed lid shelters the mouth without touching it.
    let back=beyond(mouth,o.a,-1.02*r,0.46*r);
    straight_hair(beyond(mouth,o.a,-r,0.3*r),back,0.3*r,lime,0.1,BARK);
    let lift=1.0+0.12*either_way();
    upright(back,o.a,2.15*r,1.02*r,mix(lime,flush,select(0.22,0.86,o.red)),lift,1.75,n::LID);
}
fn tropical_pitchers(phase:f32,red:bool) {
    let lime=select(ink(0xaebb35u),ink(0xa8a84cu),red);
    var flush=ink(0xb8442cu);
    var rim=mix(accent(),ink(0x8fae32u),0.5);
    if red {
        flush=mix(accent(),ink(0x8a1a1au),0.88);
        rim=ink(0x7d1a1cu);
    }
    let high=select(0.72,0.52,red);
    let h=select(0.285,0.235,red);
    let w=number(n::WIDTH)*select(0.95,0.82,red);
    new_limb(vec3f(0.0),crown_at(phase,high,1.0));
    begin_tube(7u,7u,mix(base(),ink(0x7a5a35u),0.3),BARK);
    for(var j=0u;j<=7u;j++) {
        let t=f32(j)/7.0;
        mark(j,crown_at(phase,high,t),crown_at(phase,high,min(1.0,t+REACH))-crown_at(phase,high,max(0.0,t-REACH)),
            0.019-0.007*t);
    }

    let count=count_at(n::COUNT);
    for(var i=0u;i<count+5u;i++) {
        let q=(f32(i)+0.5)/f32(count+5u);
        let a=phase+f32(i)*TURN;
        let start=crown_at(phase,high,0.4+0.6*q);
        let length=(0.4-0.1*q)*(0.92+0.16*rand());
        let lean=0.75*q*q;
        new_limb(start,start+polar(a,length,0.0));
        upright(start,a,length,0.053,varied(base(),0.4),1.05-lean,1.85-lean,n::LEAF);
        if i>=count {continue;}

        let tip=on_shaped(last_piece(),0.0,1.0);
        var foot=beyond(tip,a,0.07+0.05*rand(),0.0);
        foot.y=max(0.02,tip.y-h-0.05-0.09*rand());
        let cord=Tendril(a,tip,foot);
        begin_tube(12u,5u,mix(base(),lime,0.5),BARK);
        for(var j=0u;j<=12u;j++) {
            let t=f32(j)/12.0;
            mark(j,tendril_at(cord,t),tendril_at(cord,min(1.0,t+REACH))-tendril_at(cord,max(0.0,t-REACH)),
                0.0042+0.005*power(t,5.0));
        }
        jug(Jug(foot,a,h,w,red),f32(i),lime,flush,rim);
    }
}

fn grow_traps() {
    if begin_layout()==0u {return;}
    let phase=TAU*rand();
    let f=count_at(n::FORM);
    switch f {
        case FLYTRAP:{flytrap(phase);}
        case PITCHER:{trumpets(phase);}
        case SUNDEW:{sundew(phase);}
        case ISLAND_SUNDEW:{island_sundew(phase);}
        default:{tropical_pitchers(phase,f==RED_PITCHER);}
    }
    end_layout();
}
