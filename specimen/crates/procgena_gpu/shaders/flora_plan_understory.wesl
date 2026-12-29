// Places broad-leaved plants of the rainforest floor: heliconias, dumb cane, philodendrons, nerve
// plant and spiral flag. After ProcThreeTree 2.31.0, nature/jungle.js. See
// flora/LICENSE-TreeGen.
import package::surface::{PI, UP};
import package::flora_plan_data::{number, rand};
import package::flora_plants_plan::{TAU, TURN};
import package::flora_plan_brush::{begin_layout, end_layout, power, count_at};
import package::flora_plan_herb::{ink, polar, either_way, varied, new_limb, petiole, sheathed, along, next_hoop, on_hoop,
    FRUIT};
import package::flora_plan_growth::{base, accent, beyond, begin_tube, mark, REACH, begin_net, knot, ray, Sway, needle,
    needle_across, trumpet, Trumpet};
import package::flora_plan_flesh::{lamina, pulp, Pulp};
import package::flora_plan_values::understory as n;

// Forms, in the order of plan-understory.mjs.
const CHARTACEA=0u;
const HIRSUTA=1u;
const ROSTRATA=2u;
const SEGUINE=3u;
const VERRUCOSUM=4u;
const MAMEI=5u;
const PASTAZANUM=6u;
const ALBIVENIS=7u;
const SCABER=8u;
const STRICTA=9u;

// Heliconia ---------------------------------------------------------------------------------

// How the flower spike of each heliconia is built. `hang` is set if it hangs.
struct Spike {hang:bool, bracts:u32, long:f32, deep:f32, span:f32, tip:vec3f, edge:f32}
fn spike_of(f:u32) -> Spike {
    switch f {
        case CHARTACEA:{return Spike(true,9u,0.2,0.034,0.56,ink(0xb9c79au),0.6);}
        case STRICTA:{return Spike(false,7u,0.215,0.034,0.27,ink(0x7d9a35u),0.4);}
        case HIRSUTA:{return Spike(false,6u,0.13,0.013,0.2,ink(0xffc52cu),0.4);}
        default:{return Spike(true,14u,0.185,0.05,0.52,ink(0xffd21fu),0.5);}
    }
}
fn shoot_at(foot:vec3f,a:f32,lean:f32,high:f32,t:f32) -> vec3f {return foot+polar(a,lean*power(t,1.6),high*t);}

// The axis of the spike turns a little at every bract.
fn zigzag(s:Spike,t:f32) -> f32 {return 0.007*(2.0*abs((t*f32(s.bracts))%2.0-1.0)-1.0);}
fn spike_at(s:Spike,top:vec3f,a:f32,t:f32) -> vec3f {
    let out=polar(a,1.0,0.0);
    let flat=polar(a+0.5*PI,1.0,0.0);
    if !s.hang {
        let turn=select(0.0,zigzag(s,(t-0.25)/0.75),t>0.25);
        return top+UP*((0.1+s.span)*t)+out*(0.03*t)+flat*turn;
    }
    let w=saturate(t/0.24);
    let y=select(0.0925-s.span*(t-0.24)/0.76,0.13*sin(2.35*w),t<0.24);
    return top+out*(0.17*(1.0-cos(0.5*PI*w))+0.02*t)+UP*y+flat*select(0.0,zigzag(s,(t-0.24)/0.76),t>0.24);
}
fn heliconia_spike(s:Spike,f:u32,top:vec3f,a:f32) {
    let rows=14u+s.bracts;
    begin_net(rows,6u,FRUIT,true);
    for(var j=0u;j<=rows;j++) {
        let t=f32(j)/f32(rows);
        next_hoop(j,spike_at(s,top,a,t),spike_at(s,top,a,min(1.0,t+REACH))-spike_at(s,top,a,max(0.0,t-REACH)));
        let c=mix(base(),accent(),saturate(6.0*t-0.6));
        for(var k=0u;k<6u;k++) {knot(on_hoop(TAU*f32(k)/6.0,0.0085*(1.0-0.45*t)),c);}
    }

    let first=select(0.25,0.24,s.hang);
    let out=polar(a,1.0,0.0);
    for(var k=0u;k<s.bracts;k++) {
        let t=f32(k)/f32(s.bracts-1u);
        let at=spike_at(s,top,a,first+(1.0-first)*t);
        let right=select(-1.0,1.0,k%2u==1u);
        var twist=0.0;
        if f==CHARTACEA {twist=0.2*f32(k);} else if s.hang {twist=0.11*f32(k);}
        var lift=0.55+0.9*t;
        if s.hang {lift=select(select(-0.12-0.4*t,0.12-0.35*t,f==CHARTACEA),-1.4,t>0.9);}
        let across=polar(a+0.5*PI,right*cos(twist),0.0)+out*(right*sin(twist));
        let dir=normalize(across+UP*lift);
        let size=s.long*(1.0-0.45*t);

        // Shaped like a boat: thin across, deep at the foot and hooked at the point.
        let upper=sign(cross(dir,out).y);
        pulp(at-dir*0.012,dir,out,accent(),Pulp(size,s.deep*(1.0-0.3*t),0.62*s.deep,
            select(0.0,0.2*upper,s.hang && t<0.9),s.tip,vec3f(upper,s.edge,select(0.0,1.0,f==ROSTRATA))),n::BRACT);
        if k%2u==0u && t<0.8 {
            needle_across(at+dir*(0.35*size)+UP*(0.5*s.deep),normalize(dir+UP*0.5),0.26*size,0.007,ink(0xe9e08au),out);
        }
    }
}
fn heliconia(phase:f32,f:u32) {
    let s=spike_of(f);
    let canes=select(max(9u,count_at(n::COUNT)),8u,s.hang);
    let vein=mix(base(),ink(0xb4c97au),select(0.6,0.32,s.hang));
    for(var i=0u;i<canes;i++) {
        let a=phase+f32(i)*TURN;
        let bears=i<select(3u,4u,f==STRICTA);
        let r=sqrt((f32(i)+0.3)/f32(canes));
        let foot=polar(a,0.13*r,0.0);
        var high:f32;
        if bears {high=select(0.62,0.8,s.hang)-0.05*f32(i);} else {high=0.6+0.14*rand();}
        let lean=0.05+0.14*r;
        let top=shoot_at(foot,a,lean,high,1.0);
        new_limb(foot,top);
        begin_tube(7u,6u,varied(mix(base(),ink(0x7f9a4cu),0.35),0.28),FRUIT);
        for(var j=0u;j<=7u;j++) {
            let t=f32(j)/7.0;
            mark(j,shoot_at(foot,a,lean,high,t),shoot_at(foot,a,lean,high,min(1.0,t+REACH))
                -shoot_at(foot,a,lean,high,max(0.0,t-REACH)),0.0125*(1.0-0.45*t));
        }

        // Paddle leaves alternate in two ranks and clear the side with the flowers.
        let rank=a+0.5*PI+0.3*either_way();
        let leaves=select(4u,3u,s.hang)-select(0u,1u,bears);
        for(var k=0u;k<leaves;k++) {
            let t=0.52+0.48*f32(k)/f32(leaves-1u);
            let q=rank+f32(k)*PI+0.2*either_way();
            var pitch=0.75+1.1*t*f32(k)/f32(leaves);
            if s.hang {pitch=1.15+2.1*f32(k)/f32(leaves)+0.25*either_way();}
            let root=shoot_at(foot,a,lean,high,t);
            let at=root+normalize(polar(q,1.0,pitch+0.8))*select(0.085,0.15,s.hang);
            petiole(root,at,0.007,base(),0.04,0.62,3u,5u);
            let length=select(select(0.4,0.52,s.hang),0.36,f==STRICTA)*(0.88+0.22*rand());
            lamina(at,normalize(polar(q,1.0,pitch)),length,varied(base(),0.4),vein,n::LEAF);
        }
        if bears {heliconia_spike(s,f,top,a);}
    }
}

// Dumb cane ---------------------------------------------------------------------------------

fn dumbcane(phase:f32) {
    new_limb(vec3f(0.0),polar(phase,0.08,0.5));
    begin_net(18u,10u,FRUIT,true);
    let stem=mix(base(),ink(0x7f9b57u),0.55);
    for(var j=0u;j<=18u;j++) {
        let t=f32(j)/18.0;
        let ahead=min(1.0,t+REACH);
        let behind=max(0.0,t-REACH);
        next_hoop(j,polar(phase,0.08*t*t,0.5*t),polar(phase,0.08*(ahead*ahead-behind*behind),0.5*(ahead-behind)));
        for(var k=0u;k<10u;k++) {knot(on_hoop(TAU*f32(k)/10.0,0.028*(1.0-0.22*t)),stem*(0.92+0.14*cos(56.0*t)));}
    }
    let count=count_at(n::COUNT);
    for(var i=0u;i<count;i++) {
        let t=(f32(i)+0.3)/f32(count);
        let a=phase+f32(i)*TURN+0.15*either_way();
        let u=0.62+0.38*t;
        let root=polar(phase,0.08*u*u,0.5*u);
        let at=root+normalize(polar(a,1.0,0.55+2.3*t*t))*(0.2*(1.0-0.15*t));
        new_limb(root,at);
        sheathed(root,at,0.012,mix(base(),ink(0x86a95cu),0.45),0.08,0.62,5u,6u,0.9);
        let length=0.42*(1.0-0.18*t)*(0.9+0.18*rand());
        lamina(at,normalize(polar(a,1.0,1.7*t-0.2)),length,varied(base(),0.3),base(),n::LEAF);
    }
}

// Philodendrons -----------------------------------------------------------------------------

fn velvet_leaf(phase:f32) {
    let hair=ink(0xb0573fu);
    let vein=mix(accent(),ink(0xcfe58au),0.4);
    new_limb(vec3f(0.0),polar(phase+2.0,0.05,0.5));
    begin_tube(10u,7u,mix(base(),ink(0x7d6a4au),0.5),FRUIT);
    for(var j=0u;j<=10u;j++) {
        let t=0.1*f32(j);
        let ahead=min(1.0,t+REACH);
        let behind=max(0.0,t-REACH);
        mark(j,polar(phase+2.0*t,0.05*t,0.5*t),
            polar(phase+2.0*ahead,0.05*ahead,0.5*ahead)-polar(phase+2.0*behind,0.05*behind,0.5*behind),0.012);
    }
    let count=count_at(n::COUNT);
    for(var i=0u;i<count;i++) {
        let t=(f32(i)+0.4)/f32(count);
        let a=phase+f32(i)*TURN;
        let u=0.15+0.85*t;
        let root=polar(phase+2.0*u,0.05*u,0.5*u);
        let at=root+normalize(polar(a,1.0,0.55+1.5*t))*(0.31*(1.0-0.3*t));
        new_limb(root,at);
        let stalk=petiole(root,at,0.0075,mix(hair,base(),0.3),0.12,0.62,5u,5u);
        for(var k=0u;k<26u;k++) {
            let q=normalize(polar(f32(k)*TURN,1.0,0.5*either_way()));
            needle(along(stalk,f32(k+1u)/27.0),q,0.019,0.0035,varied(hair,0.28));
        }
        let dir=normalize(polar(a+0.2*either_way(),1.0,1.2*t-1.15));
        let length=0.42*(0.85+0.25*rand());
        lamina(at,dir,length,varied(base(),0.3),vein,n::LEAF);
    }
}
fn heart_leaf(phase:f32) {
    let count=count_at(n::COUNT);
    for(var i=0u;i<count;i++) {
        let t=(f32(i)+0.4)/f32(count);
        let a=phase+f32(i)*TURN;
        let reach=0.5*(1.0-0.68*t)*(0.88+0.2*rand());
        let at=polar(a,reach,0.36+0.5*t+0.06*either_way());
        let root=polar(a,0.06*(1.0-t),0.0);
        new_limb(root,at);
        sheathed(root,at,0.0125,mix(base(),accent(),0.25),0.1,0.62,7u,6u,0.5);
        let dir=normalize(polar(a+0.2*either_way(),1.0,1.1*t-0.95));
        let length=0.58*(0.86+0.24*rand());
        lamina(at,dir,length,varied(base(),0.3),mix(base(),accent(),0.7),n::LEAF);
    }
}

// Nerve plant -------------------------------------------------------------------------------

fn creeper(a:f32,u:f32,t:f32) -> vec3f {
    return polar(a+0.4*t,1.05*u*(0.35+0.65*t),0.05+(0.42-0.2*u)*t*t+0.08*sin(PI*t));
}
fn nerve_plant(phase:f32) {
    let leaf=mix(base(),ink(0x3f7a3fu),0.4);
    for(var i=0u;i<16u;i++) {
        let a=phase+f32(i)*TURN;
        let u=sqrt((f32(i)+0.2)/16.0);
        new_limb(creeper(a,u,0.0),creeper(a,u,1.0));
        begin_tube(5u,5u,mix(leaf,ink(0x9a8a6au),0.3),FRUIT);
        for(var j=0u;j<=5u;j++) {
            let t=0.2*f32(j);
            mark(j,creeper(a,u,t),creeper(a,u,min(1.0,t+REACH))-creeper(a,u,max(0.0,t-REACH)),0.014);
        }
        for(var j=0u;j<3u;j++) {
            for(var s=0u;s<2u;s++) {
                let k=f32(j);
                let q=a+PI*f32(s)+0.5*PI*k+0.25*either_way();
                let length=0.4*(1.0-0.16*k)*(0.88+0.24*rand());
                lamina(beyond(creeper(a,u,0.4+0.3*k),q,0.03,0.0),normalize(polar(q,1.0,0.12+0.22*k)),length,
                    varied(leaf,0.4),accent(),n::LEAF);
            }
        }
    }
}

// Spiral flag -------------------------------------------------------------------------------

fn flag_at(a:f32,h:f32,t:f32) -> vec3f {return polar(a+2.2*t,0.06+0.2*t,h*t);}
fn cone_radius(t:f32) -> f32 {return 0.031*min(1.0,0.72+1.6*t)*sqrt(max(0.0004,1.0-power(t,3.4)));}
fn spiral_flag(phase:f32) {
    for(var j=0u;j<count_at(n::COUNT);j++) {
        let a=f32(j)*TURN+phase;
        let h=0.8+0.08*either_way();
        let top=flag_at(a,h,1.0);
        new_limb(flag_at(a,h,0.0),top);
        begin_tube(14u,7u,mix(base(),ink(0x94a052u),0.35),FRUIT);
        for(var i=0u;i<=14u;i++) {
            let t=f32(i)/14.0;
            mark(i,flag_at(a,h,t),flag_at(a,h,min(1.0,t+REACH))-flag_at(a,h,max(0.0,t-REACH)),0.0135*(1.0-0.25*t));
        }
        for(var i=0u;i<15u;i++) {
            let t=0.22+0.052*f32(i);
            ray(flag_at(a,h,t),a+1.136*f32(i),0.25*(0.85+0.3*sin(3.0*t)),0.2+0.35*t,0.044,varied(base(),0.28),0.045,
                n::RIBBED,Sway(0.025,0.0,vec3f(0.0)));
        }

        // Spiral rows of pressed scales, drawn as raised diamonds on one cone.
        let axis=normalize(polar(a+2.2,0.12,1.0));
        begin_net(20u,16u,FRUIT,true);
        for(var i=0u;i<=20u;i++) {
            let t=f32(i)/20.0;
            next_hoop(i,top+axis*(0.17*t-0.012),axis);
            for(var k=0u;k<16u;k++) {
                let q=TAU*f32(k)/16.0;
                let raised=0.25*(cos(4.0*q+22.0*t)+1.0)*(cos(4.0*q-22.0*t)+1.0);
                let c=mix(accent()*(0.58+0.55*raised),ink(0xffb43au),select(0.0,0.3,raised>0.85));
                knot(on_hoop(q,cone_radius(t)*(1.0+0.14*sqrt(max(0.0,raised)))),c);
            }
        }
        for(var i=0u;i<2u;i++) {
            let q=a+1.0+2.4*f32(i);
            let t=0.6+0.16*f32(i);
            trumpet(top+axis*(0.17*t)+polar(q,0.9*cone_radius(t),0.0),normalize(polar(q,0.75,1.0)),0.062,0.0085,
                ink(0xff7a2eu),Trumpet(1.1,3.0,0.0,4u,6u,0.5,ink(0xffc04au)));
        }
    }
}

fn grow_understory() {
    if begin_layout()==0u {return;}
    let phase=TAU*rand();
    let f=count_at(n::FORM);
    switch f {
        case CHARTACEA,HIRSUTA,ROSTRATA,STRICTA:{heliconia(phase,f);}
        case SEGUINE:{dumbcane(phase);}
        case VERRUCOSUM:{velvet_leaf(phase);}
        case MAMEI,PASTAZANUM:{heart_leaf(phase);}
        case ALBIVENIS:{nerve_plant(phase);}
        case SCABER,default:{spiral_flag(phase);}
    }
    end_layout();
}
