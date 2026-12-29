// Places bromeliads, gingers, begonias and other plants of Brazil. After ProcThreeTree 2.31.0,
// nature/{brazil,jungle,bower}.js. See flora/LICENSE-TreeGen.
import package::surface::{PI, UP};
import package::flora_plan_data::{number, rand};
import package::flora_plants_plan::{TAU, TURN};
import package::flora_plan_brush::{begin_layout, end_layout, power, count_at};
import package::flora_plan_herb::{ink, polar, either_way, varied, new_limb, petiole, sheathed, stem, ball, next_hoop,
    on_hoop, LEAF, PETAL, FRUIT};
import package::flora_plan_growth::{base, accent, beyond, begin_tube, mark, REACH, begin_net, knot, strap, ray, Sway,
    STILL, needle_across, trumpet, Trumpet, bloom, Bloom, corolla, Corolla, flat_ball};
import package::flora_plan_flesh::{lamina, lamina_as, lamina_point, Lamina, pulp, Pulp};
import package::flora_plan_values::jungle as n;

// Forms, in the order of plan-jungle.mjs.
const CAROLINAE=0u;
const CARINATA=1u;
const IMPERIALIS=2u;
const BLANCHETIANA=3u;
const LACINIOSA=4u;
const VARIEGATA=5u;
const PONTEDERIA=6u;
const COSTUS=7u;
const MONTRICHARDIA=8u;
const SINNINGIA=9u;
const MACULATA=10u;

fn plain_pulp(length:f32,width:f32,thick:f32) -> Pulp {return Pulp(length,width,thick,0.0,vec3f(0.0),vec3f(0.0));}
fn marked(twist:f32,colour:vec3f) -> Sway {return Sway(0.0,twist,colour);}
// A straight upright stalk that leans along x and z with the square of its height.
struct Post {high:f32, lean:vec2f, r:f32, taper:f32}
fn post_at(o:Post,t:f32) -> vec3f {return vec3f(o.lean.x*t*t,o.high*t,o.lean.y*t);}
fn draw_post(o:Post,colour:vec3f,rows:u32,cols:u32) {
    begin_tube(rows,cols,colour,FRUIT);
    for(var j=0u;j<=rows;j++) {
        let t=f32(j)/f32(rows);
        mark(j,post_at(o,t),post_at(o,min(1.0,t+REACH))-post_at(o,max(0.0,t-REACH)),o.r*(1.0-o.taper*t));
    }
}

// Bromeliads --------------------------------------------------------------------------------

fn bromeliad(phase:f32,blush:bool) {
    let count=count_at(n::COUNT);
    let size=select(1.0,1.5,blush);
    for(var i=0u;i<count;i++) {
        let t=f32(i)/f32(count);
        let a=f32(i)*TURN+phase;
        let at=polar(a,0.056*(1.0-t),0.102*t);
        let rise=size*(0.05+0.41*t+0.051*either_way());
        let length=size*(0.642-0.528*t+0.043*either_way());
        let c=mix(base(),accent(),select(0.117*t,saturate(4.6*(t-0.56)),blush));
        new_limb(at,beyond(at,a,length,rise));
        strap(at,polar(a,1.0,0.0),UP,length,rise,number(n::WIDTH),c,0.32*length,n::CHANNELLED,
            marked(0.273*either_way(),vec3f(0.0)));
    }
    if blush {return;}

    let end=UP*0.76;
    new_limb(vec3f(0.0),end);
    stem(vec3f(0.0),end,0.014,0.006,accent(),7u);
    for(var i=0u;i<11u;i++) {
        let k=f32(i);
        strap(end-UP*(0.036*k),polar(phase+k*PI,1.0,0.0),UP,0.047+0.009*k,0.132-0.004*k,0.051,accent(),-0.028,n::GILT,
            marked(0.0,ink(0xf9c642u)));
    }
}

// A wide rosette of waxy straps, and a branched panicle.
fn panicle_at(foot:vec3f,d:f32,reach:f32,rise:f32,s:f32) -> vec3f {return foot+polar(d,reach*s,reach*rise*power(s,1.3));}
fn panicle_bromeliad(phase:f32,giant:bool) {
    let golden=ink(0xf7c92fu);
    let count=count_at(n::COUNT);
    for(var i=0u;i<count;i++) {
        let t=f32(i)/f32(count);
        let a=f32(i)*TURN+phase;
        let at=polar(a,0.05*(1.0-t),0.02+0.06*t);
        let long=select(0.56,0.5,giant)*(1.0-0.35*t)*(0.94+0.12*rand());
        new_limb(at,beyond(at,a,long,0.3*long));
        if giant {
            let c=mix(mix(base(),ink(0x5f8b46u),0.55),ink(0x8e3446u),0.18+0.4*t);
            ray(at,a,long,0.18+1.7*t,0.066,varied(c,0.3),0.1*long,n::BROAD,marked(0.12*either_way(),ink(0x93354au)));
        } else {
            let c=mix(base(),ink(0xa8b23cu),0.45-0.3*t);
            ray(at,a,long,0.3+1.7*t,0.034,varied(c,0.3),0.16*long,n::NARROW,marked(0.12*either_way(),vec3f(t,0.0,0.0)));
        }
    }

    // The stalk of the panicle.
    let skin=select(accent(),mix(accent(),base(),0.25),giant);
    new_limb(vec3f(0.0),UP);
    begin_tube(14u,7u,skin,FRUIT);
    for(var j=0u;j<=14u;j++) {
        let t=f32(j)/14.0;
        let ahead=min(1.0,t+REACH);
        let behind=max(0.0,t-REACH);
        mark(j,vec3f(0.012*sin(4.0*t),t,0.0),vec3f(0.012*(sin(4.0*ahead)-sin(4.0*behind)),ahead-behind,0.0),
            select(0.0085,0.017,giant)*(1.0-0.7*t));
    }

    // Its branches, each above a bract.
    let arms=select(13u,26u,giant);
    for(var i=0u;i<arms;i++) {
        let t=f32(i)/f32(arms-1u);
        let d=phase+f32(i)*TURN;
        let foot=UP*(select(0.56,0.44,giant)+select(0.42,0.54,giant)*t);
        let reach=select(0.21,0.2,giant)*(1.0-0.72*t)+0.035;
        let rise=select(0.85+0.5*t,0.32,giant);
        begin_tube(4u,5u,skin,FRUIT);
        for(var j=0u;j<=4u;j++) {
            let s=0.25*f32(j);
            mark(j,panicle_at(foot,d,reach,rise,s),panicle_at(foot,d,reach,rise,min(1.0,s+REACH))
                -panicle_at(foot,d,reach,rise,max(0.0,s-REACH)),select(0.0034,0.006,giant)*(1.0-0.5*s));
        }
        let bract=select(0.06,0.085*(1.0-0.6*t),giant);
        ray(foot,d,bract,0.7,select(0.011,0.026*(1.0-0.5*t),giant),select(accent(),mix(base(),accent(),0.4+0.5*t),giant),
            0.1*bract/sqrt(1.49),n::SHEATH,STILL);

        let m=u32(max(5.0,floor(select(14.0,9.0,giant)*(1.0-0.45*t)+0.5)));
        for(var j=0u;j<m;j++) {
            let s=0.14+0.86*f32(j)/f32(m-1u);
            let node=panicle_at(foot,d,reach,rise,s);
            let q=d+select(-1.0,1.0,j%2u==1u)*select(0.62,0.95,giant);
            if !giant {
                // Bracts like boats overlap in two flat ranks on every branch.
                let c=mix(accent(),golden,saturate(0.12+0.95*s+0.35*either_way()));
                ray(node,q,0.05*(1.0-0.3*s),0.75,0.0125,c,-0.004,n::BOAT,marked(0.0,golden));
                continue;
            }
            ray(node,q,0.042,0.65,0.0115,skin,0.0042/sqrt(1.4225),n::SCALE,STILL);
            if j%2u!=i%2u {continue;}
            for(var k=-1.0;k<=1.0;k+=1.0) {
                ray(node,q+0.55*k,0.075,0.95-0.35*abs(k),0.0055,mix(golden,ink(0xfff4c0u),0.45),0.012,n::SPARK,STILL);
            }
        }
    }
}

// Hooked straps around a mealy spike.
fn hooked_bromeliad(phase:f32) {
    let red=ink(0xc23a36u);
    let count=count_at(n::COUNT);
    for(var i=0u;i<count;i++) {
        let t=f32(i)/f32(count);
        let a=phase+f32(i)*TURN;
        let long=0.92*(1.0-0.35*t)*(0.9+0.18*rand());
        let pitch=0.18+1.5*t;
        let level=long/sqrt(1.0+pitch*pitch);
        let c=mix(mix(base(),ink(0x7f9445u),0.4),red,saturate((t-0.35)*1.7));
        let arch=0.09*long;
        let out=polar(a,1.0,0.0);
        new_limb(vec3f(0.0),polar(a,level,level*pitch));
        strap(vec3f(0.0),out,UP,level,level*pitch,0.0175,varied(c,0.3),arch,n::SPINED,marked(0.0,red));

        // Hooked brown spines line both margins.
        let side=cross(out,UP);
        for(var k=1u;k<9u;k++) {
            let u=f32(k)/9.5;
            let half=0.0175*(0.012+power(sin(PI*u),0.28)*(1.0-0.9*(u-0.5)));
            for(var s=0u;s<2u;s++) {
                let hand=select(-1.0,1.0,s==1u);
                let at=polar(a,level*u,level*pitch*u+arch*4.0*u*(1.0-u)+0.6*half)+side*(hand*half*0.94);
                needle_across(at,normalize(side*hand+out*select(-0.5,0.8,(k+s)%2u==1u)),0.017,0.01,ink(0x6d3524u),out);
            }
        }
    }

    let meal=ink(0xe2dccbu);
    let post=Post(0.92,vec2f(0.0),0.023,0.35);
    new_limb(vec3f(0.0),UP*0.92);
    draw_post(post,mix(meal,red,0.2),8u,8u);
    for(var i=0u;i<56u;i++) {
        let t=f32(i)/56.0;
        let a=f32(i)*TURN;
        let at=post_at(post,0.46+0.54*t);
        let dir=normalize(polar(a,1.0,0.45+1.4*t*t));
        let size=0.05*(1.0-0.45*t);
        if i%9u==0u && t<0.7 {
            let long=0.13*(1.0-0.6*t);
            ray(at,a,long,0.35,0.013,mix(red,meal,0.35),0.1*long/sqrt(1.1225),n::RIBBON,STILL);
        }
        pulp(at+dir*0.006,dir,UP,varied(meal,0.2),plain_pulp(size,0.012,0.011),n::MEALY);
        if i%2u==1u {ball(at+dir*(1.02*size),dir,0.0052,0.009,ink(0x7a53a8u),3u,5u,FRUIT);}
    }
}

// Round leaves like whips, with white bands.
fn whip_at(a:f32,u:f32,long:f32,t:f32) -> vec3f {return polar(a,0.03+u*(0.34*t+0.2*t*t),long*(t-0.2*u*t*t));}
fn banded_bromeliad(phase:f32) {
    for(var i=0u;i<13u;i++) {
        let a=phase+f32(i)*TURN;
        let u=sqrt((f32(i)+0.2)/13.0);
        let long=0.95*(0.78+0.26*rand());
        let c=varied(base(),0.28);
        new_limb(whip_at(a,u,long,0.0),whip_at(a,u,long,1.0));
        begin_net(26u,5u,FRUIT,true);
        for(var j=0u;j<=26u;j++) {
            let t=f32(j)/26.0;
            next_hoop(j,whip_at(a,u,long,t),whip_at(a,u,long,min(1.0,t+REACH))-whip_at(a,u,long,max(0.0,t-REACH)));
            let skin=select(mix(c,ink(0xe9ece2u),0.85),c*0.85,j%4u<2u);
            for(var k=0u;k<5u;k++) {knot(on_hoop(TAU*f32(k)/5.0,0.0115*(1.0-0.93*power(t,2.2))),skin);}
        }
    }
    let post=Post(0.98,vec2f(0.05,0.02),0.0075,0.45);
    new_limb(vec3f(0.0),post_at(post,1.0));
    draw_post(post,accent(),9u,6u);
    for(var i=0u;i<30u;i++) {
        let t=f32(i)/30.0;
        let at=post_at(post,0.52+0.46*t);
        let dir=normalize(polar(f32(i)*TURN,1.0,0.35+0.7*t));
        let tip=at+dir*0.032;
        stem(at,tip,0.0035,0.0045,accent(),4u);
        pulp(tip,dir,UP,accent(),plain_pulp(0.034,0.0085,0.0085),n::BERRY);
        if t>0.25 {
            let c=ink(0x8c1f6eu);
            trumpet(tip+dir*0.028,dir,0.035*(1.0-0.4*t),0.006,c,Trumpet(1.1,3.0,0.0,3u,5u,0.2,c));
        }
    }
}

// Plants with leafy stems -------------------------------------------------------------------

fn pickerelweed(phase:f32) {
    let count=count_at(n::COUNT);
    let width=number(n::WIDTH);
    for(var i=0u;i<count;i++) {
        let d=phase+f32(i)*TURN;
        let foot=polar(d,0.107*sqrt(f32(i)/f32(count)),0.0);
        let node=foot+polar(d,0.196*rand(),0.247+0.251*rand());
        new_limb(foot,node);
        stem(foot,node,0.011,0.005,base(),7u);
        let lift=0.149+0.135*either_way();
        strap(node,polar(d,1.0,0.0),UP,0.291,lift,width,base(),0.066,n::PICKEREL,marked(0.29*either_way(),vec3f(0.0)));
        for(var side=-1.0;side<=1.0;side+=2.0) {
            strap(node,polar(d+2.03*side,1.0,0.0),UP,0.069,-0.011,0.56*width,base(),0.0069,n::EAR,STILL);
        }
        if i%4u!=0u {continue;}

        let tip=vec3f(node.x,0.924+0.156*either_way(),node.z);
        stem(node,tip,0.006,0.004,base(),7u);
        for(var j=0u;j<49u;j++) {
            let a=d+f32(j)*TURN;
            let at=tip-UP*(0.0049*f32(j));
            let taper=0.51+0.489*sin(PI*(f32(j)+0.19)/54.0);
            let end=beyond(at,a,0.023*taper,0.014);
            stem(at,end,0.006,0.004,accent(),4u);
            bloom(end,polar(a,0.8,0.6),0.019*taper,accent(),Bloom(5.0,1u,0.32,1.0,ink(0xe9af32u),phase,false),n::SMALL);
        }
    }
}

fn spiral_ginger(phase:f32) {
    let count=count_at(n::COUNT);
    for(var i=0u;i<count;i++) {
        let a=phase+f32(i)*TURN;
        let foot=polar(a,0.211*sqrt(f32(i)/f32(count)),0.0);
        let l=0.61+0.32*rand();
        var at=foot+polar(a,0.033,0.0);
        new_limb(foot,foot+polar(a,0.19,l));
        for(var j=0u;j<14u;j++) {
            let t=f32(j+1u)/14.0;
            let up=foot+polar(a,0.19*t,l*t)+polar(a+7.0*t,0.033,0.0);
            stem(at,up,0.011,0.011,base(),7u);
            if j>2u {
                strap(at,polar(a+0.99*f32(j),1.0,0.0),UP,0.245,0.072-0.009*f32(j),number(n::WIDTH),base(),0.054,n::GINGER,
                    marked(0.26*either_way(),vec3f(0.0)));
            }
            at=up;
        }
        if i%3u==2u {continue;}
        for(var j=0u;j<20u;j++) {
            let r=0.029-0.018*power(f32(j)/20.0,3.0);
            strap(at+UP*(0.005*f32(j)),polar(a+f32(j)*TURN,1.0,0.0),UP,r,0.038,0.78*r,accent(),0.0,n::CONE,
                Sway(0.005,0.0,vec3f(0.0)));
        }
    }
}

// Begins a stalk from `foot`, bent outwards at the angle `a`, whose rings differ in brightness by
// `band.x`, with `band.y` as the speed of the change. `at` is its shape: how far it leans evenly
// and with the square of the height, and its height.
fn bent_at(foot:vec3f,a:f32,at:vec3f,t:f32) -> vec3f {return foot+polar(a,at.x*t+at.y*t*t,at.z*t);}
fn ringed_cane(foot:vec3f,a:f32,at:vec3f,r:vec2f,colour:vec3f,band:vec2f,rows:u32,cols:u32) {
    begin_net(rows,cols,FRUIT,true);
    for(var j=0u;j<=rows;j++) {
        let t=f32(j)/f32(rows);
        next_hoop(j,bent_at(foot,a,at,t),bent_at(foot,a,at,min(1.0,t+REACH))-bent_at(foot,a,at,max(0.0,t-REACH)));
        let c=colour*(0.93+band.x*cos(band.y*t));
        for(var k=0u;k<cols;k++) {knot(on_hoop(TAU*f32(k)/f32(cols),r.x-r.y*t),c);}
    }
}

fn arrowhead(phase:f32) {
    let count=count_at(n::COUNT);
    let cane=mix(base(),ink(0x8d8a63u),0.55);
    for(var i=0u;i<count;i++) {
        let a=phase+f32(i)*TURN;
        let foot=polar(a,0.2*sqrt(f32(i)/f32(count)),0.0);
        var high=0.84;
        if i>0u {high=0.62+0.24*rand();}
        let bend=vec3f(0.0,select(0.018,0.09,i>0u),high);
        new_limb(foot,bent_at(foot,a,bend,1.0));
        ringed_cane(foot,a,bend,0.0125*vec2f(1.25,0.55),cane,vec2f(0.1,95.0),16u,8u);
        for(var j=0u;j<7u;j++) {
            let t=(f32(j)+0.4)/7.0;
            let q=a+f32(j)*TURN+0.2*either_way();
            let root=bent_at(foot,a,bend,0.86+0.14*t);
            let at=root+normalize(polar(q,1.0,0.45+1.7*t))*(0.17*(0.85+0.25*rand()));
            sheathed(root,at,0.0072,mix(base(),accent(),0.25),0.08,0.62,5u,5u,0.6);
            let length=0.225*(0.88+0.24*rand());
            lamina(at,normalize(polar(q,1.0,1.1*t-0.75)),length,varied(base(),0.4),mix(base(),accent(),0.6),n::ARROW);
        }
    }
}

// Quilted leaves that lie flat under nodding, closed bells.
fn bell(at:vec3f,dir:vec3f,side:vec3f,inner:bool) {
    let other=normalize(cross(side,dir));
    let throat=ink(0x6d1247u);
    let pale=mix(accent(),ink(0xffe3f2u),0.55);
    let rows=select(9u,5u,inner);
    begin_net(rows,20u,PETAL,true);
    for(var j=0u;j<=rows;j++) {
        // The bell starts closed, swells, then rolls back into five lobes.
        let t=f32(j)/f32(rows);
        let s=select(t,0.05+0.62*t,inner);
        let open=saturate((s-0.62)/0.38);
        for(var i=0u;i<20u;i++) {
            let q=TAU*f32(i)/20.0;
            let lobe=power(0.5+0.5*cos(5.0*q),0.45);
            let r=(0.046*power(sin(0.5*PI*min(1.0,1.8*s)),0.7)+0.075*power(open,1.5)*(0.6+0.4*lobe))*select(1.0,0.94,inner);
            let y=0.16*min(1.0,s/0.72)+0.06*open*(1.0-open)-0.02*open*open*lobe;
            var c=mix(pale,accent(),saturate(2.6*open+0.15))*(0.95+0.12*open);
            if inner {c=mix(throat,pale,saturate(1.5*t-0.5));}
            knot(at+dir*y+side*(cos(q)*r)+other*(sin(q)*r),c);
        }
    }
}
fn gloxinia(phase:f32) {
    let count=count_at(n::COUNT)+2u;
    for(var i=0u;i<count;i++) {
        let t=f32(i)/f32(count);
        let a=phase+f32(i)*TURN;
        let at=polar(a,0.05*(1.0-t),0.06+0.1*t);
        let length=0.5*(1.0-0.35*t)*(0.92+0.14*rand());
        new_limb(at,beyond(at,a,length,0.1*length));
        lamina(at,normalize(polar(a,1.0,0.1+0.5*t)),length,varied(mix(base(),ink(0x5d8a4eu),0.35),0.3),
            mix(base(),ink(0xb9cf95u),0.5),n::VELVET);
    }
    for(var j=0u;j<7u;j++) {
        let a=phase+0.6+f32(j)*TURN;
        let at=polar(a,0.07+0.045*sqrt(f32(j)),0.52-0.022*f32(j)+0.03*either_way());
        let foot=polar(a,0.02,0.05);
        new_limb(foot,at);
        petiole(foot,at,0.008,mix(base(),ink(0x9c6a5au),0.35),0.06,0.62,6u,6u);
        let dir=normalize(polar(a,1.0,0.26+0.3*either_way()));
        let side=polar(a+0.5*PI,1.0,0.0);
        let other=normalize(cross(side,dir));
        bell(at,dir,side,false);
        bell(at,dir,side,true);
        for(var k=0u;k<5u;k++) {
            let q=f32(k)*TAU/5.0;
            strap(at-dir*0.004,normalize(side*cos(q)+other*sin(q)+dir*0.7),dir,0.052,0.0,0.014,
                mix(base(),ink(0x8bab5cu),0.5),-0.01,n::SEPAL,STILL);
        }
    }
}

// Crisp silver dots on lopsided leaves.
fn silver_dots(leaf:Lamina,size:f32) {
    for(var k=0u;k<20u;k++) {
        let y=0.14+0.74*fract(f32(k)*0.7549);
        let x=(2.0*fract(f32(k)*0.5698+0.3)-1.0)*0.84;
        let r=size*(0.011+0.012*rand());
        let at=lamina_point(leaf,x,y,1u);
        let across=normalize(lamina_point(leaf,x+0.03,y,1u)-at)*r;
        let along=normalize(lamina_point(leaf,x,y+0.02,1u)-at)*(1.5*r);
        var over=normalize(cross(across,along))*(0.006*size);
        if over.y<0.0 {over=-over;}
        begin_net(2u,2u,FRUIT,false);
        for(var i=0u;i<9u;i++) {
            let e=f32(i%3u)-1.0;
            let f=f32(i/3u)-1.0;
            let corner=select(1.0,0.72,e!=0.0 && f!=0.0);
            knot(at+over+across*(e*corner)+along*(f*corner),ink(0xeef2ecu));
        }
    }
}
fn begonia(phase:f32) {
    let petal=mix(accent(),ink(0xfff6f4u),0.7);
    for(var i=0u;i<=count_at(n::COUNT);i++) {
        let a=phase+f32(i)*TURN;
        let foot=polar(a,0.05+0.03*f32(i),0.0);
        var h=0.95;
        if i>0u {h=0.55+0.35*rand();}
        let bend=vec3f(0.05,0.13,h);
        new_limb(foot,bent_at(foot,a,bend,1.0));
        ringed_cane(foot,a,bend,0.0105*vec2f(1.0,0.45),mix(0.8*base(),ink(0x7c6a4cu),0.4),vec2f(0.12,50.0),14u,7u);
        for(var j=0u;j<8u;j++) {
            let t=0.24+0.108*f32(j);
            let node=bent_at(foot,a,bend,t);
            let hand=select(-1.0,1.0,j%2u==1u);
            let d=a+1.15*hand+0.3*either_way();
            let at=node+normalize(polar(d,1.0,0.45))*0.075;
            stem(node,at,0.0045,0.0035,ink(0xa5574fu),7u);
            let size=0.29*(0.85+0.25*rand())*(1.0-0.25*t*t);
            let dir=normalize(polar(d,1.0,0.25*either_way()-0.62));
            let leaf=lamina_as(at,dir,size,varied(base(),0.3),ink(0xa8434bu),n::WING,hand);
            silver_dots(leaf,size);
            if j!=4u && j!=7u {continue;}

            // Loose clusters hang from a slender forked stalk.
            let hub=beyond(node,d-1.2,0.09,-0.015);
            stem(node,hub,0.003,0.0025,accent(),7u);
            for(var k=0u;k<9u;k++) {
                let q=TURN*f32(k);
                let end=beyond(hub,q,0.05*sqrt(f32(k+1u)/9.0),-0.045-0.05*rand());
                stem(hub,end,0.0016,0.0014,accent(),3u);
                if k%3u==2u {flat_ball(end,UP,0.009,0.014,0.6,petal,4u,6u,FRUIT); continue;}
                let axis=normalize(polar(q,0.7,-0.7));
                corolla(end,axis,0.029,petal,Corolla(4.0,1u,0.35,0.62,0.0,accent(),phase),n::BEGONIA);
                ball(end+axis*(0.029*0.085),axis,0.00377,0.00377,ink(0xf2c445u),4u,6u,FRUIT);
            }
        }
    }
}

// Slender stems with three thin, flat, interrupted wings and small pale heads.
fn winged_broom(phase:f32) {
    var steps=array<f32,4>(0.0,0.12,0.86,1.0);
    var widths=array<f32,4>(0.1,0.8,1.0,0.12);
    let count=count_at(n::COUNT)+8u;
    for(var i=0u;i<count;i++) {
        let d=phase+f32(i)*TURN;
        let u=sqrt((f32(i)+0.4)/f32(count));
        let foot=polar(d,0.12*u,0.0);
        let tip=polar(d,0.12*u+0.34*u*(0.7+0.5*rand()),(0.97-0.3*u)*(0.84+0.18*rand()));
        let tint=varied(mix(base(),ink(0x7fa050u),0.3),0.4);
        new_limb(foot,tip);
        stem(foot,tip,0.0042,0.0026,tint,4u);
        for(var j=0u;j<8u;j++) {
            let start=mix(foot,tip,0.05+0.93*f32(j)/8.0);
            let w=0.78*number(n::WIDTH)*(1.0-0.35*f32(j)/8.0);
            for(var k=0u;k<3u;k++) {
                let out=polar(d+f32(k)*TAU/3.0+0.25*f32(j),1.0,0.0);
                begin_net(3u,1u,LEAF,false);
                for(var row=0u;row<4u;row++) {
                    let at=start+(tip-foot)*(0.115*steps[row]);
                    knot(at+out*0.0025,tint*0.85);
                    knot(at+out*(0.0025+w*widths[row]),tint*1.2);
                }
            }
        }
        for(var j=0u;j<15u;j++) {
            let q=normalize(polar(f32(j)*TURN,1.0,0.5));
            let at=mix(foot,tip,0.56+0.44*f32(j)/15.0)+q*0.0065;
            ball(at,q,0.0068,0.0095,varied(mix(accent(),vec3f(1.0),0.25),0.28),3u,5u,FRUIT);
        }
    }
}

fn grow_jungle() {
    if begin_layout()==0u {return;}
    let phase=TAU*rand();
    let f=count_at(n::FORM);
    switch f {
        case CAROLINAE,CARINATA:{bromeliad(phase,f==CAROLINAE);}
        case IMPERIALIS,BLANCHETIANA:{panicle_bromeliad(phase,f==IMPERIALIS);}
        case LACINIOSA:{hooked_bromeliad(phase);}
        case VARIEGATA:{banded_bromeliad(phase);}
        case PONTEDERIA:{pickerelweed(phase);}
        case COSTUS:{spiral_ginger(phase);}
        case MONTRICHARDIA:{arrowhead(phase);}
        case SINNINGIA:{gloxinia(phase);}
        case MACULATA:{begonia(phase);}
        default:{winged_broom(phase);}
    }
    end_layout();
}
