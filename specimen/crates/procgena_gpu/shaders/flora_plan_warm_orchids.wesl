// Places orchids of warm countries. After ProcThreeTree 2.31.0,
// nature/{epiphytes,orchid,ecuador-orchids,madagascar-flowers}.js. See flora/LICENSE-TreeGen.
import package::surface::{PI, UP};
import package::flora_plan_data::{number, rand, around};
import package::flora_plants_plan::{TAU, TURN};
import package::flora_plan_brush::{begin_layout, end_layout, power, count_at};
import package::flora_plan_herb::{ink, polar, either_way, varied, new_limb, stem, ball, BARK, PETAL, FRUIT};
import package::flora_plan_growth::{base, accent, beyond, begin_tube, begin_thread, mark, REACH, begin_net, knot, strap,
    Sway, STILL, bulb};
import package::flora_plan_flesh::{pulp, Pulp};
import package::flora_plan_looks::{CAPSULE, GROOVED, PLEATED};
import package::flora_plan_values::warm_orchids as n;

// Forms, in the order of plan-warm-orchids.mjs.
const MOTH=0u;
const COOKTOWN=1u;
const ONCIDIUM=2u;
const CATTLEYA=3u;
const PURPURATA=4u;
const COCCINEA=5u;
const VAMPIRA=6u;
const MAXIMA=7u;
const BESSEAE=8u;
const LONGIFOLIUM=9u;
const VEXILLARIA=10u;
const MACROPHYLLA=11u;
const SOBRALIA=12u;
const CAUDATA=13u;
const ARCUIGERA=14u;
const GONGORA=15u;
const NOCTURNUM=16u;
const MEDUSAE=17u;
const SESQUIPEDALE=18u;
const EBURNEUM=19u;
const LEONIS=20u;
const MAGDALENAE=21u;
const CITRATA=22u;
const ARTICULATA=23u;
const FASTUOSA=24u;
const VIGUIERI=25u;
fn form() -> u32 {return count_at(n::FORM);}

const WHITE=vec3f(1.0);
fn gold() -> vec3f {return ink(0xf7bb28u);}
fn maroon() -> vec3f {return ink(0x692033u);}
fn twisted(twist:f32,colour:vec3f) -> Sway {return Sway(0.0,twist,colour);}

// Flowers with three sepals, two petals and a lip -------------------------------------------

// Numbers of the table `flower`. The sepals and the petals have four each, see `flower` in
// plan-warm-orchids.mjs.
const SEPALS=0u;
const PETALS=4u;
const LIP=8u;
const LIP_LENGTH=9u;
const LIP_SPREAD=10u;
const LIP_SIZE=11u;
const LIP_WAVE=12u;
const RUFFLE=13u;
const CURL=14u;
const FLIP=15u;
const SMALL=16u;
const SIZE=17u;
const SPUR=18u;
fn part(at:u32) -> f32 {return number(n::FLOWER+at);}

// The place of a flower: its axis faces out of the spray, `top` up, and `r` is its size.
struct Face {at:vec3f, axis:vec3f, right:vec3f, top:vec3f, r:f32}
fn place(o:Face,x:f32,y:f32,z:f32) -> vec3f {return o.at+(o.right*x+o.top*y+o.axis*z)*o.r;}
fn spoke(o:Face,a:f32) -> vec3f {return o.top*cos(a)+o.right*sin(a);}

// The colours of a flower. `tube` is that of the inner half of a rolled lip, and `edge` that of
// its rim.
struct Tints {sepal:vec3f, petal:vec3f, lip:vec3f, throat:vec3f, tube:vec3f, edge:vec3f, column:vec3f}
fn tints() -> Tints {
    let c=accent();
    let ivory=ink(0xfffbe8u);
    let yellow=ink(0xf4b81fu);
    var o=Tints(c,c,c,yellow,c,c,WHITE);
    switch form() {
        case MOTH:{
            o.sepal=mix(c,WHITE,0.9);
            o.petal=o.sepal;
            o.lip=WHITE;
        }
        case COOKTOWN:{
            o.sepal=mix(c,ink(0xf08be8u),0.45);
            o.petal=o.sepal;
            o.lip=mix(c,ink(0xa01468u),0.6);
            o.throat=ink(0x4a0a3cu);
            o.column=mix(c,WHITE,0.5);
        }
        case CATTLEYA:{
            o.lip=ink(0xb81668u);
            o.throat=ink(0xf6b52cu);
            o.edge=mix(c,WHITE,0.35);
        }
        case PURPURATA:{
            o.sepal=mix(c,WHITE,0.4);
            o.petal=o.sepal;
            o.lip=ink(0xb01a62u);
            o.throat=ink(0xe7b14au);
            o.tube=ink(0xc65b93u);
            o.edge=ink(0xb04084u);
        }
        case COCCINEA:{o=Tints(0.62*c,c,ink(0xff9a12u),ink(0xffd83au),ink(0xffa81cu),ink(0xf2551au),ink(0xffc040u));}
        case MAXIMA:{o=Tints(c,c,mix(c,ivory,0.55),gold(),mix(c,ink(0x8c1070u),0.55),mix(c,ivory,0.7),WHITE);}
        case SOBRALIA:{
            let pale=mix(c,ivory,0.45);
            o=Tints(pale,pale,ink(0xc02a86u),gold(),pale,ink(0xd861a6u),WHITE);
        }
        case VEXILLARIA:{o.lip=mix(c,WHITE,0.25);}
        case MACROPHYLLA:{
            o.sepal=mix(c,ink(0x7d7a3eu),0.55);
            o.petal=ivory;
            o.lip=ivory;
            o.throat=mix(ivory,ink(0xd9789au),0.35);
        }
        case MEDUSAE:{
            o.sepal=mix(c,ink(0xc9808au),0.5);
            o.petal=o.sepal;
            o.lip=mix(c,ink(0x5a1024u),0.6);
            o.column=ink(0x8c9a4au);
        }
        case SESQUIPEDALE,LEONIS,MAGDALENAE,CITRATA,ARTICULATA,FASTUOSA:{
            o.sepal=mix(c,WHITE,0.5);
            o.petal=o.sepal;
            o.lip=ink(0xfffef4u);
        }
        case EBURNEUM,VIGUIERI:{o.lip=ink(0xfffef4u);}
        default:{}
    }
    return o;
}

// A sepal or petal at the angle `a` from the top. `shape` is its place in the table.
fn tepal(o:Face,a:f32,shape:u32,colour:vec3f,z:f32,wavy:f32) {
    let long=part(shape);
    let full=part(shape+2u);
    let rounded=full>0.5;
    let out=spoke(o,a);
    let side=spoke(o,a+0.5*PI);
    let tone=varied(colour,0.1);
    let spin=rand()*TAU;
    let small=part(SMALL)>0.0;
    let rows=select(10u,6u,small);
    let cols=select(8u,2u,small);
    begin_net(rows,cols,PETAL,false);
    for(var j=0u;j<=rows;j++) {
        let t=f32(j)/f32(rows);
        var w=power(sin(PI*power(t,0.62)),0.8)*(1.0-0.25*t);
        if rounded {w=power(sin(PI*power(min(1.0,0.03+0.97*t),0.82)),0.55);}
        w=part(shape+1u)*(0.1*(1.0-t)+w);
        for(var i=0u;i<=cols;i++) {
            let x=2.0*f32(i)/f32(cols)-1.0;
            let reach=long*t*(1.0-0.06*x*x*full);
            let lift=z+part(CURL)*(sin(0.9*PI*t)-1.3*t*t)+0.35*w*x*x*select(0.7,0.35,rounded)
                +wavy*t*x*x*sin(13.0*t+5.0*x+spin);
            let c=tone*(1.03+0.09*t-0.04*abs(x));
            knot(o.at+(out*reach+side*(x*w)+o.axis*lift)*o.r,tepal_paint(c,tone,t,x));
        }
    }
}
fn tepal_paint(c:vec3f,tone:vec3f,t:f32,x:f32) -> vec3f {
    switch form() {
        case ONCIDIUM:{return mix(c,ink(0x8a4a1cu),select(0.0,0.75,sin(19.0*t)>0.1));}
        // Darker veins and a darker foot keep the five parts apart from a distance.
        case COCCINEA:{
            return c*(0.7+0.34*t-select(0.0,0.13,abs(abs(x)-0.5)<0.1)-0.2*power(1.0-abs(x),6.0));
        }
        default:{return mix(c,0.86*tone,select(0.0,0.35*(1.0-t),abs(x)<0.04));}
    }
}

// A lip like a fan, which narrows to a claw and may have a cleft in its tip.
struct Fan {length:f32, spread:f32, cleft:f32, wave:f32, out:f32, bend:f32, claw:f32, rows:u32, cols:u32}
fn fan_lip(o:Face,c:Tints,s:Fan) {
    begin_net(s.rows,s.cols,PETAL,false);
    for(var j=0u;j<=s.rows;j++) {
        let t=f32(j)/f32(s.rows);
        for(var i=0u;i<=s.cols;i++) {
            let x=2.0*f32(i)/f32(s.cols)-1.0;
            let a=x*s.spread*min(1.0,s.claw+1.4*t);
            let reach=s.length*t*(1.0-s.cleft*exp(-25.0*x*x)*t*t)*(1.0-0.12*x*x*x*x);
            let ruffled=s.wave*t*t*sin(16.0*x)*(0.3+0.7*abs(x));
            let z=0.08+s.out*sin(PI*min(1.0,0.8*t))-s.bend*t*t+ruffled+0.12*x*x*t;
            knot(place(o,sin(a)*reach,-cos(a)*reach,z),fan_paint(c,c.lip*(1.0+0.08*t),t,x));
        }
    }
}
fn fan_paint(o:Tints,c:vec3f,t:f32,x:f32) -> vec3f {
    switch form() {
        case ONCIDIUM:{return select(c,mix(ink(0x8a4a1cu),c,saturate(3.0*t-0.2+0.3*abs(x))),t<0.3);}
        // A yellow foot with short dark streaks runs into the pale lip.
        case VEXILLARIA:{
            if t>=0.32 {return c;}
            return mix(select(gold(),maroon(),sin(26.0*x)>0.35 && t>0.1),c,saturate(4.0*(t-0.16)));
        }
        case MEDUSAE:{return c*(0.8+0.35*t);}
        default:{return mix(o.throat,c,saturate(3.4*t-0.5));}
    }
}

// The sides of this lip roll around the column, and then open into a frilled lobe.
fn rolled_lip(o:Face,c:Tints) {
    let size=part(LIP_SIZE);
    let veined=form()==MAXIMA;
    begin_net(16u,28u,PETAL,false);
    for(var j=0u;j<=16u;j++) {
        let t=f32(j)/16.0;
        let open=saturate((t-0.42)/0.58);
        for(var i=0u;i<=28u;i++) {
            let x=2.0*f32(i)/28.0-1.0;
            let a=x*PI*(0.96-0.42*power(open,0.7));
            let r=0.13+0.07*t+0.34*power(open,1.25)*(1.0-0.18*x*x);
            let frill=0.075*power(open,1.4)*sin(21.0*x+1.0)*(0.5+0.6*abs(x));
            let forward=0.1+0.62*sin(0.5*PI*min(1.0,1.15*t))-0.3*open*open*(0.4+0.6*cos(a))+frill;
            let y=0.11-0.55*part(LIP_LENGTH)*t*(0.45+0.55*t)-cos(a)*r*(1.0+0.35*open);

            let skin=c.lip*(0.96+0.12*t);
            let rim=mix(skin,c.edge,0.8*saturate(9.0*(t-0.86)));
            var inner=mix(rim,c.throat,saturate(1.25-5.0*abs(t-0.45))*saturate(1.4-2.6*abs(x)));
            if veined {
                // Dark veins run into the frill, beside a bright line in the middle.
                let line=0.5+0.5*cos(14.0*PI*x);
                inner=mix(rim,ink(0xb30d7cu),(0.45+0.55*line)*saturate(9.0*(0.9+0.08*line-t)));
                if abs(x)<0.09 {inner=mix(skin,c.throat,0.95);}
            }
            if t<0.35 {inner=mix(inner,c.tube,0.75);}
            knot(place(o,sin(a)*r*(1.0+0.3*open)*size,y*size,forward*size),inner);
        }
    }
}

// Two raised side lobes, a narrow lobe in the middle and a pair of fine tendrils.
fn moth_lip(o:Face,c:Tints) {
    let yellow=ink(0xf4b81fu);
    for(var s=-1.0;s<=1.0;s+=2.0) {
        begin_net(5u,4u,PETAL,false);
        for(var j=0u;j<=5u;j++) {
            let t=f32(j)/5.0;
            let w=0.13*power(sin(PI*(0.12+0.84*t)),0.7);
            for(var i=0u;i<=4u;i++) {
                let x=0.5*f32(i)-1.0;
                let skin=mix(yellow,c.lip,saturate(1.9*t-0.3));
                knot(place(o,s*(0.05+0.23*t+0.03*x),-0.12-0.02*t+x*w+0.12*t*t,0.1+0.27*t-0.1*t*t*x),
                    mix(skin,ink(0xb8324au),(1.0-t)*0.5*select(0.2,1.0,abs(x)>0.4)));
            }
        }
    }
    begin_net(7u,6u,PETAL,false);
    for(var j=0u;j<=7u;j++) {
        let t=f32(j)/7.0;
        let w=0.055+0.17*power(sin(PI*saturate((t-0.12)/0.8)),1.1)*(1.0-0.35*t);
        for(var i=0u;i<=6u;i++) {
            let x=f32(i)/3.0-1.0;
            knot(place(o,x*w*select(1.0,0.5,t>0.96),-0.13-0.43*t,0.13+0.2*sin(0.8*PI*t)+0.05*x*x),
                mix(yellow,c.lip,saturate(2.2*t-0.6+0.4*abs(x))));
        }
    }
    for(var s=-1.0;s<=1.0;s+=2.0) {
        begin_thread(5u,0.03*o.r,c.lip,o.axis);
        for(var j=0u;j<=5u;j++) {
            let t=f32(j)/5.0;
            mark(j,place(o,s*(0.03+0.12*sin(3.6*t)),-0.55-0.13*sin(2.6*t),0.24+0.2*t),UP,0.0);
        }
    }
}

// Raised sides hold the column, and then the lip juts out to a point.
fn beak_lip(o:Face,c:Tints) {
    begin_net(12u,10u,PETAL,false);
    for(var j=0u;j<=12u;j++) {
        let t=f32(j)/12.0;
        let cup=saturate(1.25-1.9*t);
        let w=0.25*power(sin(PI*power(min(1.0,0.22+0.78*t),0.9)),0.7)*(1.0-0.25*t)+0.004;
        for(var i=0u;i<=10u;i++) {
            let x=0.2*f32(i)-1.0;
            let stripe=saturate(1.4*cos(9.0*x))*saturate(1.5-1.9*t);
            knot(place(o,x*w*(1.0-0.25*cup*x*x),-0.03-0.66*power(t,1.15),
                    0.06+0.42*sin(PI*min(1.0,0.85*t))-0.02*t+(0.34*cup+0.05)*x*x),
                mix(mix(c.throat,c.lip,saturate(2.6*t-0.25)),c.throat,0.6*stripe));
        }
    }
}

fn fringed_lip(o:Face,c:Tints) {
    fan_lip(o,c,Fan(0.62,1.75,0.0,0.0,0.12,0.12,1.0,9u,20u));
    for(var i=0u;i<46u;i++) {
        let a=(f32(i)/45.0*2.0-1.0)*1.8+0.05*either_way();
        let long=0.34+0.2*rand();
        let wave=either_way();
        begin_thread(2u,0.05*o.r,0.9*c.lip,spoke(o,a+0.5*PI));
        for(var j=0u;j<=2u;j++) {
            let t=0.5*f32(j);
            let reach=0.58+long*t;
            mark(j,place(o,sin(a)*reach+0.05*wave*sin(4.0*t),-cos(a)*reach-0.1*t*t,0.1+0.05*t*wave),UP,0.0);
        }
    }
}

// One broad, waxy lip like a boat that ends in a short point.
fn shell_lip(o:Face,c:Tints) {
    begin_net(8u,8u,PETAL,false);
    for(var j=0u;j<=8u;j++) {
        let t=f32(j)/8.0;
        let w=part(LIP_SPREAD)*power(sin(PI*power(min(1.0,0.1+0.9*t),0.72)),0.75)*(1.0-0.15*t);
        for(var i=0u;i<=8u;i++) {
            let x=0.25*f32(i)-1.0;
            knot(place(o,x*w*(1.0-0.1*x*x),-part(LIP_LENGTH)*t,0.07+0.16*sin(PI*t)+0.42*w*x*x-0.12*t*t),
                mix(mix(c.lip,ink(0xdfeab0u),0.6*power(1.0-t,3.0)),WHITE,0.2));
        }
    }
}

fn orchid_flower(at:vec3f,axis:vec3f,r:f32) {
    let c=tints();
    let right=-normalize(cross(axis,UP));
    var top=normalize(cross(right,axis));
    if top.y<0.0 {top=-top;}
    let o=Face(at,axis,right,top*part(FLIP),r);

    tepal(o,0.0,SEPALS,c.sepal,0.0,0.0);
    tepal(o,part(SEPALS+3u),SEPALS,c.sepal,0.0,0.0);
    tepal(o,-part(SEPALS+3u),SEPALS,c.sepal,0.0,0.0);
    tepal(o,part(PETALS+3u),PETALS,c.petal,0.045,part(RUFFLE));
    tepal(o,-part(PETALS+3u),PETALS,c.petal,0.045,part(RUFFLE));

    let long=part(LIP_LENGTH);
    let spread=part(LIP_SPREAD);
    switch count_at(n::FLOWER+LIP) {
        case 0u:{rolled_lip(o,c);}
        case 1u:{moth_lip(o,c);}
        case 2u:{
            let small=part(SMALL)>0.0;
            fan_lip(o,c,Fan(long,spread,0.3,0.05,0.12,0.1,0.25,select(12u,6u,small),select(18u,8u,small)));
        }
        case 3u:{fan_lip(o,c,Fan(long,spread,0.0,part(LIP_WAVE),0.3,0.35,0.75,10u,12u));}
        case 4u:{beak_lip(o,c);}
        case 5u:{fringed_lip(o,c);}
        default:{shell_lip(o,c);}
    }

    // The small smooth column in the middle.
    let foot=place(o,0.0,0.02,0.0);
    let nose=place(o,0.0,-0.02,0.17);
    begin_tube(4u,6u,c.column,FRUIT);
    for(var j=0u;j<=4u;j++) {
        let t=0.25*f32(j);
        mark(j,mix(foot,nose,t),nose-foot,r*(0.05+0.028*sin(PI*t))*sqrt(max(0.05,1.0-power(t,8.0))));
    }
}

// Asian, Australian and Brazilian orchids ---------------------------------------------------

fn spike_at(foot:vec3f,a:f32,reach:f32,rise:f32,t:f32) -> vec3f {
    let moth=form()==MOTH;
    return beyond(foot,a,reach*power(t,select(1.66,2.58,moth)),rise*t*(1.0+select(0.19,0.64,moth)*(1.0-t)));
}
fn root_at(foot:vec3f,a:f32,i:u32,t:f32) -> vec3f {
    return beyond(foot,a+0.24*sin(7.0*t+f32(i)),0.236*t,0.064*t*sin(PI*t));
}
fn bloom_of(at:vec3f,a:f32,r:f32) {
    let axis=normalize(polar(a,1.0,select(0.14,0.02,form()==MOTH)+0.14*either_way()));
    orchid_flower(at,axis,r*(1.0+0.08*either_way()));
}

// How the plants of one form differ, in the order: how far and how high the flowers stand, how
// many places for flowers a stalk has, and the first of them.
fn flower_stalk(foot:vec3f,tip:vec3f,a:f32,nth:u32) {
    let f=form();
    let moth=f==MOTH;
    let cane=f==COOKTOWN;
    let dancing=f==ONCIDIUM;
    let width=number(n::WIDTH);
    var measure=vec2f(0.26,0.52);
    var levels=select(3u,2u,f==COCCINEA);
    if moth {measure=vec2f(0.53,0.79); levels=7u;}
    if cane {measure=vec2f(0.27,0.38); levels=5u;}
    if dancing {measure=vec2f(0.31,0.86); levels=11u;}

    let dir=select(a,0.35,moth)+PI*f32(nth)+0.31*either_way();
    let reach=measure.x*(0.93+0.19*either_way());
    let rise=measure.y*(0.94+0.16*either_way());
    new_limb(foot,spike_at(tip,dir,reach,rise,1.0));
    begin_tube(14u,6u,0.69*base(),BARK);
    for(var j=0u;j<=14u;j++) {
        let t=f32(j)/14.0;
        mark(j,spike_at(tip,dir,reach,rise,t),
            spike_at(tip,dir,reach,rise,min(1.0,t+REACH))-spike_at(tip,dir,reach,rise,max(0.0,t-REACH)),
            0.0094*(1.0-0.75*t));
    }

    let first=select(0.66,0.39,moth || cane || dancing);
    for(var k=0u;k<levels;k++) {
        let t=first+(0.98-first)*f32(k)/f32(levels-1u);
        let node=spike_at(tip,dir,reach,rise,t);
        let hand=select(-1.0,1.0,k%2u==1u);
        // Moth orchids turn every flower to one side of the arching stalk.
        var facing=dir+f32(k)*TURN;
        if moth {facing=0.5*PI+0.75*hand;}
        else if !dancing {facing=dir+hand*(select(0.5,0.93,cane)+0.29*either_way());}
        let long=select(0.72*width,0.3*(1.0-0.68*t),dancing);
        let end=beyond(node,facing,long,0.44*long);
        stem(node,end,0.004,0.0023,base(),7u);
        if k==levels-1u {
            bulb(end,polar(facing,0.8,0.6),0.17*width,0.34*width,mix(base(),accent(),0.7),6u,11u,FRUIT,CAPSULE,vec3f(0.0));
        } else if dancing {
            for(var m=0u;m<4u;m++) {
                let root=mix(node,end,0.34+0.22*f32(m));
                let d=facing+select(-1.0,1.0,m%2u==1u)*1.14;
                let at=beyond(root,d,0.041,0.024);
                stem(root,at,0.0025,0.001,base(),7u);
                bloom_of(at,d,0.78*width);
            }
        } else {
            var turn=facing;
            if moth {turn=0.5*PI+select(-0.3,0.4,k%2u==1u)+0.15*either_way();}
            bloom_of(end,turn,width*select(1.0,0.82,moth)*(1.0-0.23*t));
        }
    }
}

fn eastern_orchid(phase:f32) {
    let f=form();
    let moth=f==MOTH;
    let cane=f==COOKTOWN;
    let dancing=f==ONCIDIUM;
    var plants=count_at(n::COUNT);
    if moth {plants=1u;}
    if dancing {plants=5u;}
    var blades=select(2u,1u,f==PURPURATA || f==COCCINEA);
    var shape=vec3f(0.19,1.7,0.3);
    if moth {blades=7u; shape=vec3f(0.362,0.0,0.31);}
    if cane {blades=6u; shape=vec3f(0.224,0.32,0.151);}
    if dancing {blades=4u; shape=vec3f(0.428,0.92,0.066);}
    for(var i=0u;i<plants;i++) {
        let a=phase+f32(i)*TURN;
        let r=0.148*sqrt(f32(i)/f32(plants));
        let foot=polar(a,r,0.0);
        var h=select(0.078,0.145,dancing);
        if cane {h=0.38+0.29*rand();} else if !moth && !dancing {h=0.273+0.074*rand();}
        let tip=polar(a,r+0.32*h,h);
        new_limb(foot,tip);
        if cane {
            begin_tube(32u,8u,varied(base(),0.28),BARK);
            for(var j=0u;j<=32u;j++) {
                let t=f32(j)/32.0;
                mark(j,mix(foot,tip,t),tip-foot,0.022*(0.75+0.39*sin(PI*t)+0.131*cos(16.0*PI*t)));
            }
        } else if !moth {
            bulb(0.5*(foot+tip),normalize(tip-foot),h*select(0.19,0.243,dancing),0.55*h,mix(base(),ink(0x8fa85cu),0.35),
                7u,12u,FRUIT,GROOVED,vec3f(0.0));
        }

        for(var j=0u;j<blades;j++) {
            let k=f32(j);
            let dir=a+k*PI+0.237*either_way();
            let long=shape.x*(0.82+0.31*rand());
            var along=0.91;
            if moth {along=0.02+0.16*k;} else if cane {along=0.31+0.125*k;}
            strap(mix(foot,tip,along),polar(dir,1.0,0.0),UP,long,long*select(shape.y,0.13*k-0.19,moth),long*shape.z,
                base(),0.28*long,n::LEAF,twisted(0.38*either_way(),vec3f(0.0)));
        }
        for(var j=0u;j<select(3u,8u,moth);j++) {
            let dir=a+f32(j)*TURN;
            begin_tube(10u,5u,ink(0x98ad89u),BARK);
            for(var row=0u;row<=10u;row++) {
                let t=0.1*f32(row);
                mark(row,root_at(foot,dir,i,t),
                    root_at(foot,dir,i,min(1.0,t+REACH))-root_at(foot,dir,i,max(0.0,t-REACH)),0.012*(1.0-0.87*t));
            }
        }

        var stalks=select(0u,1u,i<select(3u,4u,dancing || cane));
        if moth {stalks=count_at(n::COUNT);}
        for(var j=0u;j<stalks;j++) {flower_stalk(foot,tip,a,j);}
    }
}

// Orchids of Ecuador ------------------------------------------------------------------------

// A flower whose parts are leaves of their own. Its axis faces out from the spray, and the lip
// hangs below.
fn blade_flower(at:vec3f,a:f32,r:f32) {
    let f=form();
    let spider=f==CAUDATA || f==ARCUIGERA;
    let tailed=f==VAMPIRA;
    let ribbon=f==LONGIFOLIUM;
    let slipper=f==BESSEAE || ribbon;
    let hook=f==GONGORA;
    let star=f==NOCTURNUM;
    let ivory=ink(0xfffbe8u);
    let axis=normalize(polar(a,1.0,select(0.249,-0.137,tailed)));
    let right=polar(a+0.5*PI,1.0,0.0);
    let o=Face(at,axis,right,cross(right,axis),r);

    // Three sepals, two petals and the lip.
    var angles=array<f32,6>(0.0,-2.346,2.346,-1.423,1.423,PI);
    for(var j=0u;j<6u;j++) {
        if slipper && (j==1u || j==2u || j==5u) {continue;}
        if tailed && j>=3u && j<5u {continue;}
        let dir=spoke(o,angles[j]);
        if j==5u {
            let width=select(select(0.43,0.313,spider),0.211,star);
            strap(at,dir,axis,select(1.037,0.568,spider || tailed)*r,0.584*r,width*r,
                select(accent(),ivory,spider || tailed || star),-0.073*r,n::LIP,twisted(select(0.094,0.382,spider),maroon()));
            continue;
        }
        let petal=j>=3u;
        var long=1.0;
        var width=0.223;
        if spider {
            long=select(select(2.19,1.793,j==0u),1.241,petal);
            width=0.098;
        }
        if star {width=0.098;}
        if tailed {long=1.15; width=0.672;}
        if hook {long=1.186; width=0.153;}
        if slipper && petal {width=0.286;}
        if ribbon && petal {long=2.478; width=0.087;}
        var rise=0.143;
        if tailed {rise=0.459;}
        if hook {rise=0.672;}
        let twist=select(select(0.094,0.382,spider),2.21,ribbon && petal);
        strap(at,dir,axis,long*r,rise*r,width*r,accent(),0.084*r,select(n::TEPAL,n::PETAL,petal),
            twisted(twist,select(maroon(),gold(),tailed)));
        if tailed {
            strap(at+dir*(long*r)+axis*(rise*r),dir,axis,1.13*r,-0.196*r,0.038*r,maroon(),0.034*r,n::TAIL,
                Sway(0.303*r,0.0,vec3f(0.0)));
        }
    }

    if slipper || tailed {
        // The pouch of the lip, and its dark opening.
        let pouch=place(o,0.0,-0.358,0.314);
        let skin=select(ivory,accent(),slipper);
        begin_net(9u,11u,FRUIT,true);
        for(var j=0u;j<=9u;j++) {
            let t=f32(j)/9.0;
            let high=PI*(t-0.5);
            let across=0.329*r*max(0.004,cos(high));
            for(var i=0u;i<11u;i++) {
                let q=TAU*f32(i)/11.0;
                knot(pouch+o.top*(0.454*r*sin(high))+around(o.top,0.0)*(cos(q)*across)
                    +around(o.top,0.5*PI)*(0.783*sin(q)*across),mix(skin,gold(),0.584*t*t*t));
            }
        }
        ball(pouch+(axis*0.225+o.top*0.237)*r,o.top,0.166*r,0.083*r,maroon(),7u,11u,FRUIT);
    }
    if star {
        for(var s=1.0;s>=-1.0;s-=2.0) {
            strap(place(o,0.0,-0.54,0.334),spoke(o,2.39*s),axis,0.548*r,0.184*r,0.107*r,ivory,0.0548*r,n::BARB,
                Sway(0.093*r,0.0,vec3f(0.0)));
        }
    }
    let column=at+axis*(0.312*r);
    stem(at,column,0.107*r,0.087*r,ivory,7u);
    ball(column,axis,0.085*r,0.1*r,mix(ivory,gold(),0.4),4u,6u,FRUIT);
}
fn western_flower(at:vec3f,a:f32,r:f32) {
    switch form() {
        case MAXIMA,VEXILLARIA,MACROPHYLLA,SOBRALIA,MEDUSAE:{orchid_flower(at,normalize(polar(a,1.0,0.2)),r);}
        default:{blade_flower(at,a,r);}
    }
}

fn cane_orchid(phase:f32) {
    let f=form();
    let count=count_at(n::COUNT);
    for(var i=0u;i<count;i++) {
        let a=phase+f32(i)*TURN;
        let foot=polar(a,0.078*rand(),0.0);
        let h=(0.88+0.161*either_way())*select(1.0,0.476,f==MEDUSAE);
        let tip=polar(a,0.151+0.292*(f32(i)+0.5)/f32(count),h);
        new_limb(foot,tip);
        stem(foot,tip,0.011,0.008,base(),7u);
        for(var j=0u;j<9u;j++) {
            strap(mix(foot,tip,0.176+0.096*f32(j)),polar(a+0.947+f32(j)*PI,1.0,0.0),UP,select(0.276,0.212,f==MEDUSAE),0.105,
                number(n::WIDTH),base(),0.073,n::LEAF,STILL);
        }
        var r=0.165;
        if f==SOBRALIA {r=0.11;} else if f==MEDUSAE {r=0.152;}
        western_flower(tip,a,r);
    }
}

// The stalks with flowers: the size of a flower, how high and how far a stalk reaches, and how
// far its middle is raised.
struct Raceme {flowers:u32, size:f32, rise:f32, reach:f32, arc:f32}
fn raceme() -> Raceme {
    switch form() {
        case VAMPIRA:{return Raceme(1u,0.192,-0.226,0.393,0.041);}
        case MAXIMA:{return Raceme(3u,0.158,0.789,0.46,0.073);}
        case BESSEAE:{return Raceme(2u,0.163,0.937,0.206,0.033);}
        case LONGIFOLIUM:{return Raceme(1u,0.134,0.939,0.278,0.073);}
        case VEXILLARIA:{return Raceme(4u,0.137,0.689,0.382,0.109);}
        case MACROPHYLLA:{return Raceme(1u,0.2,0.5,0.364,0.054);}
        case CAUDATA:{return Raceme(4u,0.129,0.298,0.584,0.115);}
        case ARCUIGERA:{return Raceme(7u,0.104,0.468,0.694,0.163);}
        default:{return Raceme(11u,0.064,-0.776,0.347,0.108);}
    }
}
fn raceme_at(o:Raceme,a:f32,h:f32,hanging:bool,t:f32) -> vec3f {
    return polar(a,o.reach*select(power(t,1.54),sin(1.52*t),hanging),t*h+o.arc*sin(PI*t));
}
fn western_orchid(phase:f32) {
    let f=form();
    let count=count_at(n::COUNT);
    let width=number(n::WIDTH);
    let hanging=f==GONGORA || f==VAMPIRA;
    let bulbous=f==MAXIMA || f==MACROPHYLLA || f==GONGORA || f==CAUDATA || f==ARCUIGERA;
    let falling=f==CAUDATA || f==LONGIFOLIUM;
    for(var i=0u;i<count;i++) {
        let a=phase+f32(i)*TURN;
        let t=(f32(i)+0.5)/f32(count);
        var foot=polar(a,0.078*rand(),0.0);
        let long=select(0.462,0.614,falling)*(0.978-0.552*t);
        let rise=(0.036+0.436*t)*select(select(1.0,0.541,falling),1.27,hanging);
        new_limb(foot,beyond(foot,a,long,rise));
        if bulbous {
            let end=polar(a,0.133,select(0.165,0.294,f==MAXIMA));
            bulb(0.5*(foot+end),normalize(end-foot),0.6*width,0.534*distance(foot,end),mix(base(),ink(0x8fa85cu),0.4),
                6u,10u,FRUIT,PLEATED,vec3f(0.0));
            foot=end;
        }
        strap(foot,polar(a,1.0,0.0),UP,long,rise,width,base(),select(0.097,0.163,falling),n::LEAF,
            twisted(0.312*either_way(),vec3f(0.0)));
    }

    let o=raceme();
    for(var j=0u;j<select(3u,2u,f==GONGORA);j++) {
        let a=phase+f32(j)*TURN;
        let h=o.rise*(1.0+0.143*either_way());
        new_limb(vec3f(0.0),raceme_at(o,a,h,hanging,1.0));
        begin_tube(13u,6u,base(),BARK);
        for(var row=0u;row<=13u;row++) {
            let t=f32(row)/13.0;
            mark(row,raceme_at(o,a,h,hanging,t),
                raceme_at(o,a,h,hanging,min(1.0,t+REACH))-raceme_at(o,a,h,hanging,max(0.0,t-REACH)),0.008);
        }
        for(var i=0u;i<o.flowers;i++) {
            let k=f32(i)/f32(o.flowers);
            let at=raceme_at(o,a,h,hanging,1.0-select(0.647,0.9,f==MAXIMA)*k);
            var facing=a;
            if f!=VAMPIRA {
                facing=a+(0.21*either_way()+select(-0.586,0.826,i%2u==1u)*select(1.0,1.5,f==MAXIMA));
            }
            let tip=beyond(at,facing,0.638*o.size,select(0.25,-0.36,hanging)*o.size);
            stem(at,tip,0.006,0.004,base(),7u);
            western_flower(tip,facing,o.size*(1.0-0.219*k));
        }
    }
}

// Orchids of Madagascar with long spurs -----------------------------------------------------

fn spur_at(at:vec3f,axis:vec3f,side:vec3f,r:f32,t:f32) -> vec3f {
    let long=part(SPUR);
    return at-axis*(0.4*r*sin(PI*power(t,0.7))*(1.0-0.6*t))+side*(0.07*long*sin(4.0*t))-UP*(long*power(t,1.2));
}
fn comet_flower(at:vec3f,a:f32,r:f32) {
    let axis=normalize(polar(a,1.0,select(0.1,-0.2,form()==CITRATA)));
    orchid_flower(at,axis,r*part(SIZE));

    // The spur with nectar leaves the back of the lip and falls in a slow curve.
    let side=polar(a+0.5*PI,1.0,0.0);
    begin_tube(11u,5u,mix(ink(0xfffbeau),ink(0xb8c98au),0.45),FRUIT);
    for(var j=0u;j<=11u;j++) {
        let t=f32(j)/11.0;
        mark(j,spur_at(at,axis,side,r,t),
            spur_at(at,axis,side,r,min(1.0,t+REACH))-spur_at(at,axis,side,r,max(0.0,t-REACH)),r*(0.045-0.022*t));
    }
}
fn silver_root(a:f32,i:u32,reach:f32,h:f32,t:f32) -> vec3f {
    return polar(a+0.5*sin(4.0*t+f32(i)),0.012+reach*t,h*power(1.0-t,1.6)+0.02*sin(PI*t));
}
struct Stalk {foot:vec3f, a:f32, reach:f32, rise:f32, chain:bool}
fn stalk_at(o:Stalk,t:f32) -> vec3f {
    return beyond(o.foot,o.a,o.reach*sin(1.45*t),
        o.rise*power(t,select(1.0,1.5,o.chain))+select(0.07,0.1,o.chain)*sin(PI*t));
}
fn comet_orchid(phase:f32) {
    let f=form();
    let tiny=f==CITRATA;
    let chain=tiny || f==FASTUOSA || f==ARTICULATA;
    let sickles=f==LEONIS;
    let erect=f==EBURNEUM;
    let low=f==MAGDALENAE;
    var leaves=12u;
    var high=0.55;
    if sickles {leaves=9u; high=0.14;}
    if chain {leaves=7u; high=0.09;}
    if erect {leaves=15u;}
    if low {leaves=9u; high=0.2;}

    // The woody lower stem sends silvery roots over its support.
    let top=UP*high;
    let short=chain || sickles;
    new_limb(vec3f(0.0),top);
    stem(vec3f(0.0),top,select(0.026,0.018,short),0.016,mix(base(),ink(0x8a7f62u),0.45),7u);
    for(var i=0u;i<select(8u,6u,short);i++) {
        let a=phase+f32(i)*TURN;
        let h=high*(0.1+0.5*rand());
        let reach=select(0.17,0.12,short)*(0.7+0.6*rand());
        begin_tube(7u,5u,ink(0xb9bba2u),FRUIT);
        for(var j=0u;j<=7u;j++) {
            let t=f32(j)/7.0;
            mark(j,silver_root(a,i,reach,h,t),
                silver_root(a,i,reach,h,min(1.0,t+REACH))-silver_root(a,i,reach,h,max(0.0,t-REACH)),0.0075*(1.0-0.55*t));
        }
    }

    for(var i=0u;i<leaves;i++) {
        let q=f32(i)/f32(leaves);
        let at=top*(0.126+0.874*q);
        let a=phase+f32(i%2u)*PI+select(0.18,0.05,sickles)*either_way()+select(0.0,1.09,erect || f==ARTICULATA);
        if sickles {
            // Fleshy leaves are flat on their sides and curve like sickles.
            pulp(at,normalize(polar(a,1.0,0.18+1.5*q)),polar(phase+0.5*PI,1.0,0.0),base(),
                Pulp(0.34*(0.85+0.25*sin(PI*q)),0.042,0.011,select(0.3,-0.3,i%2u==1u),vec3f(0.0),vec3f(0.0)),n::SICKLE);
            continue;
        }
        let long=select(select(0.52,0.4,low),0.34,chain)*(1.0-0.4*q*q+0.09*either_way());
        strap(at,polar(a,1.0,0.0),UP,long,long*(1.14*q-select(0.2,0.3,chain)),long*select(select(0.105,0.13,low),0.25,chain),
            base(),0.22*long,n::LEAF,twisted(0.2*either_way(),vec3f(0.0)));
    }

    var stalks=2u;
    if tiny {stalks=3u;} else if f==VIGUIERI {stalks=1u;}
    var total=count_at(n::COUNT);
    if sickles || low || f==SESQUIPEDALE {total=2u;} else if f==FASTUOSA {total=3u;}
    var measure=vec2f(0.4,0.24);
    if tiny {measure=vec2f(0.24,-0.697);}
    else if f==FASTUOSA {measure=vec2f(0.24,0.03);}
    else if chain {measure=vec2f(0.34,-0.5);}
    else if sickles {measure.x=0.3;}
    else if erect {measure=vec2f(0.3,0.62);}
    else if low {measure.x=0.34;}
    for(var j=0u;j<stalks;j++) {
        let a=phase+1.19+f32(j)*select(2.32,2.6,stalks==2u)+select(0.0,0.4,low);
        let o=Stalk(top*select(select(0.72,0.35,low),0.5,chain),a,measure.x,measure.y,chain);
        new_limb(vec3f(0.0),stalk_at(o,1.0));
        begin_tube(14u,6u,mix(base(),ink(0x8f9a55u),0.35),FRUIT);
        for(var row=0u;row<=14u;row++) {
            let t=f32(row)/14.0;
            mark(row,stalk_at(o,t),stalk_at(o,min(1.0,t+REACH))-stalk_at(o,max(0.0,t-REACH)),0.0065-0.0028*t);
        }

        var spread=0.42;
        if chain {spread=select(0.72,0.8,tiny);} else if erect {spread=0.72;}
        for(var i=0u;i<total;i++) {
            let odd=i%2u==1u;
            let at=stalk_at(o,1.0-f32(i)/f32(max(1u,total-1u))*spread);
            var facing=0.0;
            if erect {facing=a+0.5*PI+select(0.0,PI,odd)+0.12*either_way();}
            else {facing=a+select(-1.0,1.0,odd)*(select(0.62,0.75,chain)+0.15*either_way());}
            let middle=beyond(at,facing,select(select(0.075,0.05,erect),0.045,tiny),select(0.01,0.035,odd));
            stem(at,middle,0.0035,0.0045,base(),7u);
            comet_flower(middle,facing,number(n::WIDTH)*(1.0-select(0.07,0.0,chain)*f32(i))*(1.0+0.05*either_way()));
        }
    }
}

fn grow_warm_orchids() {
    if begin_layout()==0u {return;}
    let phase=TAU*rand();
    let f=form();
    if f<=COCCINEA {eastern_orchid(phase);}
    else if f==SOBRALIA || f==NOCTURNUM || f==MEDUSAE {cane_orchid(phase);}
    else if f<SESQUIPEDALE {western_orchid(phase);}
    else {comet_orchid(phase);}
    end_layout();
}
