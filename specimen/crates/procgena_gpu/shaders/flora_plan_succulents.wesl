// Places succulents: agaves, aloe, haworthia, echeveria, houseleek, aeonium, jade plant, string of
// pearls and living stones. After ProcThreeTree 2.31.0, nature/arid.js. See
// flora/LICENSE-TreeGen.
import package::surface::{PI, UP};
import package::flora_plan_data::{number, rand, Piece, Sample};
import package::flora_plants_plan::{TAU, TURN};
import package::flora_plan_brush::{begin_layout, end_layout, power, count_at};
import package::flora_plan_herb::{ink, polar, either_way, varied, new_limb, stem, ball, next_hoop, on_hoop, herb,
    closed_herb, Herb, spot, BARK, PETAL, FRUIT};
import package::flora_plan_growth::{base, accent, begin_tube, mark, REACH, begin_net, knot, needle_across, bulb,
    trumpet, Trumpet, corolla, Corolla};
import package::flora_plan_flesh::{pulp, Pulp};
import package::flora_plan_looks::PEARL;
import package::flora_plan_values::succulents as n;

// Forms, in the order of plan-succulents.mjs.
const CENTURY=0u;
const VICTORIA=1u;
const BLUE_AGAVE=2u;
const VERA=3u;
const ZEBRA=4u;
const SNOWBALL=5u;
const CHICKS=6u;
const AEONIUM=7u;
const JADE=8u;
const PEARLS=9u;

// Rosettes ----------------------------------------------------------------------------------

// The number of this surface in `flora_plan_own`.
const ROSETTE_LEAF=153u;

// A leaf of a rosette from `at` at the angle `a`. It reaches `r` outwards and `h` upwards, and its
// middle sags or rises by `bow`. `size` is the width of all its leaves, and `share` how far from
// the outside of the rosette it is, from 0 to 1.
struct Leaf {at:vec3f, a:f32, r:f32, h:f32, bow:f32, size:f32, share:f32, form:u32}

fn middle_of(o:Leaf,u:f32) -> vec3f {
    return o.at+polar(o.a,o.r*(u+0.06*sin(PI*u)),o.h*u+o.bow*sin(PI*u));
}
// Half the width of the leaf at `u` of its length.
fn half_width(o:Leaf,u:f32) -> f32 {
    var w:f32;
    switch o.form {
        case VICTORIA:{w=2.28*(0.57+0.51*sin(PI*u))*sqrt(max(0.0,1.0-power(u,8.0)));}
        case SNOWBALL:{w=0.95*(0.3+0.7*power(sin(PI*0.78*u),0.8))*sqrt(max(0.0,1.0-power(u,7.0)));}
        case CHICKS:{w=power(sin(PI*u),0.54)*(0.65+u);}
        case CENTURY:{w=(0.86+0.72*power(sin(PI*min(1.0,1.05*u)),1.3))*power(1.0-u,0.62);}
        default:{w=(0.7+0.48*sin(PI*u))*power(1.0-u,0.52);}
    }
    return o.size*(0.012+w);
}
// How far the two sides stand above the middle, as a share of the half width.
fn trough(form:u32) -> f32 {return select(0.27,0.42,form==CENTURY || form==VERA);}

fn draw_leaf(o:Leaf,colour:vec3f) {
    var rows=24u;
    var cols=18u;
    switch o.form {
        case VICTORIA:{cols=32u;}
        case VERA:{rows=20u; cols=12u;}
        case ZEBRA:{cols=12u;}
        case SNOWBALL:{cols=16u;}
        default:{}
    }
    closed_herb(ROSETTE_LEAF,rows,cols,FRUIT,Herb(vec4f(o.at,o.a),vec4f(o.r,o.h,o.bow,o.size),vec4f(o.share,0.0,0.0,0.0),
        vec4f(0.0),colour,vec3f(0.0),f32(o.form)));
}
fn rosette_leaf(q:Piece,row:u32,column:u32) -> Sample {
    let at=spot(q,row,column);
    let form=u32(q.extra);
    let o=Leaf(q.a.xyz,q.a.w,q.b.x,q.b.y,q.b.z,q.b.w,q.c.x,form);
    let u=at.t;
    let turn=at.u%1.0;
    var theta=TAU*turn;
    var stripe=0.0;
    if form==VICTORIA {
        // One column of vertices follows each white bud imprint, so that its line stays whole.
        let section=floor(4.0*turn);
        let odd=section%2.0==1.0;
        let offset=4.0*turn-section;
        let rank=select(offset,1.0-offset,odd);
        let line=1.31-1.04*saturate((u-0.41)*1.97);
        let spread=max(0.0,(abs(rank-0.5)-0.125)/0.375);
        let angle=line+sign(rank-0.5)*(select(0.5*PI-line,line,rank<0.5)*spread+0.049*(1.0-spread));
        theta=(section+select(0.0,1.0,odd))*0.5*PI+select(angle,-angle,odd);
        if rank==0.5 {stripe=0.88*saturate((u-0.37)*10.0);}
    }
    let q1=cos(theta);
    let y=sin(theta);
    let w=half_width(o,u);
    var back=0.27;
    if form==VERA || form==ZEBRA {back=0.42;} else if form==SNOWBALL {back=0.34;}
    let pos=middle_of(o,u)+polar(o.a+0.5*PI,w*q1,0.0)+UP*(w*(trough(form)*q1*q1+back*y))
        -polar(o.a,w*0.27*y*o.share,0.0);

    // The colour of the tips also marks the edges, the bands of the haworthia and the imprints.
    var amount=0.25*u;
    switch form {
        case ZEBRA:{amount=select(0.0,0.95,y<0.3 && row>1u && row%3u==1u);}
        case SNOWBALL:{amount=0.5*power(u,10.0);}
        case CENTURY,VERA:{amount=0.1*u+select(0.0,0.25,abs(q1)>0.9);}
        case VICTORIA:{amount=max(power(abs(q1),56.0),stripe);}
        case CHICKS:{amount=saturate(power(u,5.0)+0.39*power(abs(q1),8.0));}
        default:{}
    }
    var c=mix(q.colour,accent(),amount)*(0.62+0.49*u+0.12*y);
    if form==CENTURY && row>22u {c=ink(0x3a2a20u);}
    if form==VICTORIA && row==24u {c=ink(0x402f26u);}
    return Sample(pos,vec2f(at.u,at.t),c);
}

fn rosettes(phase:f32,f:u32) {
    let plants=select(1u,6u,f==CHICKS);
    let count=count_at(n::COUNT);
    let toothed=f==CENTURY || f==VERA || f==BLUE_AGAVE;
    for(var j=0u;j<plants;j++) {
        var at=vec3f(0.0);
        if j>0u {at=polar(f32(j)*TURN,0.72+0.08*rand(),0.0);}
        let s=select(1.0,0.45,j>0u);
        new_limb(at,at+UP*s);
        for(var i=0u;i<count;i++) {
            let t=f32(i)/f32(count);
            let length=s*(1.0-0.48*t*t*t)*(0.94+0.12*rand());
            var o=Leaf(at,phase+f32(i)*TURN+f32(j),length*(1.0-0.87*t),0.0,-0.066*length,s*number(n::WIDTH),t,f);
            switch f {
                case VICTORIA:{
                    o.h=(0.23+0.87*sin(1.55*t))*(1.0-0.16*power(t,5.0))+0.025*either_way();
                    o.r=(0.96-0.9*power(t,1.45))*(0.98+0.04*either_way());
                }
                case ZEBRA:{o.h=length*(0.42+0.95*t); o.r*=0.62; o.bow=-0.16*length;}
                case VERA:{o.h=length*(0.34+1.1*t); o.r*=0.72; o.bow=-0.05*length;}
                default:{o.h=length*(select(0.09,0.16,f==CENTURY)+1.23*t+0.055*either_way());}
            }
            if f==CENTURY {o.bow=0.035*length;} else if f==BLUE_AGAVE {o.bow=0.147*length;}
            draw_leaf(o,varied(select(base(),mix(base(),ink(0xa9bdb4u),0.5),f==CENTURY),0.28));
            if toothed {teeth(o);}
        }
    }
    if f==VERA {aloe_flowers();}
}
// The spines along both edges of a leaf.
fn teeth(o:Leaf) {
    let century=o.form==CENTURY;
    let side=polar(o.a+0.5*PI,1.0,0.0);
    let out=polar(o.a,1.0,0.0);
    let colour=select(ink(0xece2b4u),ink(0x5d3c26u),century);
    for(var k=1u;k<11u;k++) {
        let u=f32(k)/12.0;
        let w=half_width(o,u);
        for(var s=-1.0;s<=1.0;s+=2.0) {
            let at=middle_of(o,u)+side*(s*(w-0.03*o.size))+UP*(w*trough(o.form));
            needle_across(at,normalize(side*s+out*0.5),o.size*select(0.2,0.24,century),o.size*select(0.12,0.15,century),
                colour,out);
        }
    }
}
// A slender stalk with loose, nodding tubes that open from the base up.
fn aloe_flowers() {
    let top=vec3f(0.03,1.72,0.0);
    new_limb(vec3f(0.0),top);
    stem(vec3f(0.0),top,0.015,0.007,mix(base(),ink(0x8f8a63u),0.4),7u);
    let yellow=mix(accent(),ink(0xf4cf45u),0.72);
    for(var k=0u;k<44u;k++) {
        let t=f32(k)/44.0;
        let dir=normalize(polar(f32(k)*TURN,1.0,2.6*power(t,1.4)-1.5));
        let tint=varied(mix(yellow,accent(),0.45*t),0.28);
        trumpet(top*(0.64+0.355*t),dir,0.088*(1.0-0.55*t),0.0125,tint,Trumpet(1.05,5.0,0.2,3u,5u,0.2,tint));
    }
}

// String of pearls --------------------------------------------------------------------------

struct Thread {i:f32, a:f32, long:f32, out:f32}
fn thread_at(o:Thread,t:f32) -> vec3f {
    return polar(o.a+0.3*sin(5.0*t+o.i),0.03+0.17*sqrt(t)*o.out,1.0-o.long*t+0.05*sin(TAU*t));
}
fn pearls(phase:f32) {
    let count=count_at(n::COUNT);
    for(var i=0u;i<count+2u;i++) {
        var o=Thread(f32(i),phase+f32(i)*TURN,1.0,sqrt(f32(i+1u)/f32(count)));
        if i>0u {o.long=0.5+0.5*rand();}
        new_limb(thread_at(o,0.0),thread_at(o,1.0));
        begin_tube(12u,3u,base(),BARK);
        for(var j=0u;j<=12u;j++) {
            let t=f32(j)/12.0;
            mark(j,thread_at(o,t),thread_at(o,min(1.0,t+REACH))-thread_at(o,max(0.0,t-REACH)),0.0028);
        }
        let beads=floor(17.0*o.long+0.5);
        for(var k=0.0;k<beads;k+=1.0) {
            let dir=normalize(polar(k*TURN,0.9,-0.45));
            let r=number(n::WIDTH)*(0.72+0.2*rand());
            let tint=mix(base(),accent(),0.4*rand());
            bulb(thread_at(o,(k+0.3)/beads)+dir*(0.95*r),dir,r,1.05*r,varied(tint,0.28),8u,11u,FRUIT,PEARL,accent());
        }
    }
}

// Living stones -----------------------------------------------------------------------------

// The number of this surface in `flora_plan_own`.
const STONE=154u;

// One of the two fleshy leaves of a body, which grows along the angle `a` in the direction `s`.
fn stone_leaf(q:Piece,row:u32,column:u32) -> Sample {
    let at=spot(q,row,column);
    let i=q.b.z;
    let size=q.a.w;
    let x=cos(TAU*(at.u%1.0));
    let z=sin(TAU*(at.u%1.0));

    // The sides fill the first nine rows. The others cross the flat top.
    let side=row<9u;
    let bend=select(0.6975+(at.t-0.45)*1.588,1.55*at.t,side);
    let rim=power(cos(bend),0.62)*(0.88+0.1*sin(0.5*PI*min(1.0,2.2*at.t)));
    let y=0.032+select(0.88,1.0,q.b.y>0.0)*(0.36*(1.0-rim)+0.88*power(x,0.8)*rim);
    let pos=q.a.xyz+UP*(0.6*power(sin(bend),0.62)*number(n::WIDTH))+polar(q.b.x,q.b.y*y*size,0.0)
        +polar(q.b.x+0.5*PI,q.b.y*z*rim*size*0.95,0.0);

    let net=sin(9.0*x*rim+4.0*sin(5.0*z*rim+i))*sin(11.0*z*rim+3.0*sin(4.0*x+2.0*i));
    var c=mix(q.tip,q.colour,saturate((at.t-0.42)*6.0));
    if row>10u && row<20u {c=mix(c,ink(0x47190fu),0.78*saturate(2.4*net-0.1));}
    // The walls of the fissure are dark, so that the two halves stay readable.
    if x< -0.5 && row<11u {c*=0.45;}
    return Sample(pos,vec2f(at.u,at.t),c*select(1.32,0.85+0.7*at.t,side));
}
fn living_stones(phase:f32) {
    let w=number(n::WIDTH);
    for(var i=0u;i<count_at(n::COUNT);i++) {
        let size=w*(0.82+0.3*rand());
        let at=polar(phase+f32(i)*TURN,0.6*sqrt(f32(i)),0.02*rand());
        // Bodies in a clump split along roughly the same line.
        let a=0.75*either_way()+f32(i%2u)*PI;
        new_limb(at,at+UP*w);
        let face=varied(mix(mix(base(),ink(0xbd6238u),0.85),ink(0xd59a72u),0.4*rand()),0.28);
        let skin=mix(face,ink(0x8f7a60u),0.55);
        for(var s=-1.0;s<=1.0;s+=2.0) {
            closed_herb(STONE,20u,40u,PETAL,Herb(vec4f(at,size),vec4f(a,s,f32(i),0.0),vec4f(0.0),vec4f(0.0),face,skin,0.0));
        }
        if i!=0u && i!=3u {continue;}
        let top=at+UP*(0.71*w);
        let r=0.95*size;
        stem(at+UP*(0.3*w),top,0.13*size,0.1*size,mix(accent(),ink(0xf3e6b0u),0.7),7u);
        corolla(top,UP,r,accent(),Corolla(26.0,2u,0.3,0.72,0.0,ink(0xfff3b0u),phase),n::PETAL);
        ball(top+UP*(0.08*r),UP,0.13*r,0.13*r,ink(0xf3c22eu),4u,6u,FRUIT);
    }
}

// Jade plant --------------------------------------------------------------------------------

// A branch whose own branches are still to be drawn. `forks` is how many it has, and `fork` the
// next one.
struct Branch {at:vec3f, dir:vec3f, bend:vec3f, length:f32, r:f32, depth:u32, forks:u32, spin:f32, fork:u32}

fn branch_at(o:Branch,t:f32) -> vec3f {return o.at+o.dir*(o.length*t)+o.bend*sin(PI*t);}
fn branch(phase:f32,at:vec3f,dir:vec3f,length:f32,r:f32,depth:u32) -> Branch {
    var o=Branch(at,dir,polar(phase+r*900.0,0.12*length,0.0),length,r,depth,0u,0.0,0u);
    let woody=mix(ink(0x8d8168u),ink(0x6f8a4eu),select(select(0.0,0.25,depth==1u),0.6,depth==0u));
    let rows=select(4u,8u,depth>1u);
    let cols=select(6u,10u,depth>1u);
    begin_net(rows,cols,FRUIT,true);
    for(var j=0u;j<=rows;j++) {
        let t=f32(j)/f32(rows);
        next_hoop(j,branch_at(o,t),branch_at(o,min(1.0,t+REACH))-branch_at(o,max(0.0,t-REACH)));
        let foot=select(0.0,power(1.0-t,4.0),depth==3u);
        let wide=r*(1.0-0.3*t)*(1.0+0.45*foot)*(1.0+0.05*cos(16.0*t));
        for(var k=0u;k<cols;k++) {
            let a=TAU*f32(k)/f32(cols);
            knot(on_hoop(a,wide),woody*(0.92+0.08*cos(30.0*t+a)+0.06*sin(3.0*a)));
        }
    }
    if depth>0u {
        o.forks=select(3u,4u,depth==3u);
        o.spin=rand()*TAU;
    } else {
        jade_leaves(o);
    }
    return o;
}
// Opposite pairs of glossy leaves, each pair at right angles to the next.
fn jade_leaves(o:Branch) {
    let w=number(n::WIDTH);
    let side=normalize(cross(o.dir,polar(1.1,1.0,0.2)));
    let other=cross(o.dir,side);
    for(var k=0u;k<5u;k++) {
        let t=f32(k+1u)/5.0;
        for(var s=-1.0;s<=1.0;s+=2.0) {
            let out=normalize(select(other,side,k%2u==1u)*s+o.dir*(0.28+0.75*t));
            let red=varied(mix(base(),accent(),0.03+0.05*rand()),0.28);
            pulp(branch_at(o,0.45+0.58*t),out,o.dir,red,Pulp(w*1.95*(1.05-0.4*t*t*t),w*0.72*(1.05-0.3*t),0.3*w,0.0,
                accent(),vec3f(0.0)),n::PAD);
        }
    }
}
const MOST_BRANCHES=4u;
fn jade(phase:f32) {
    new_limb(vec3f(0.0),UP);
    var open:array<Branch,MOST_BRANCHES>;
    open[0]=branch(phase,vec3f(0.0),normalize(vec3f(0.05,1.0,0.0)),0.22,0.062,3u);
    var deep=1u;
    while deep>0u {
        let o=open[deep-1u];
        if o.fork==o.forks {deep--; continue;}
        open[deep-1u].fork++;

        let first=o.depth==3u;
        let a=o.spin+f32(o.fork)*TAU/f32(o.forks)+0.3*either_way();
        var out=o.dir+polar(a,select(0.75,0.85,first),0.0);
        out.y=max(out.y*select(1.0,0.9,first),0.28);
        let joint=select(1.0,0.94-0.14*f32(o.fork%3u),o.fork>0u);
        let length=o.length*(0.7+0.22*rand());
        open[deep]=branch(phase,branch_at(o,joint),normalize(out),length,o.r*select(0.6,0.62,first),o.depth-1u);
        deep++;
    }
}

// Aeonium -----------------------------------------------------------------------------------

// The trunk, or a branch from `foot` that rises to the height `top` and reaches `out`.
struct Shoot {trunk:bool, a:f32, foot:vec3f, out:f32, top:f32}
fn shoot_at(o:Shoot,t:f32) -> vec3f {
    if o.trunk {return polar(o.a,0.05*sin(3.0*t),0.3*t);}
    let r=o.foot.x*cos(o.a)*(1.0-t)+o.out*(1.0-power(1.0-t,2.2));
    return polar(o.a,r,mix(o.foot.y,o.top,power(t,1.25)));
}
// A stem with the scars of fallen leaves.
fn scarred(o:Shoot,cols:u32) {
    let skin=ink(0x8b7a66u);
    begin_net(10u,cols,FRUIT,true);
    for(var j=0u;j<=10u;j++) {
        let t=f32(j)/10.0;
        next_hoop(j,shoot_at(o,t),shoot_at(o,min(1.0,t+REACH))-shoot_at(o,max(0.0,t-REACH)));
        let r=select(0.024-0.006*t,0.036*(1.0-0.15*t)*(1.0+0.5*power(1.0-t,5.0)),o.trunk);
        for(var k=0u;k<cols;k++) {
            let a=TAU*f32(k)/f32(cols);
            knot(on_hoop(a,r),skin*(0.93+0.12*cos(64.0*t)+0.1*cos(5.0*a+32.0*t)));
        }
    }
}
fn aeonium(phase:f32) {
    let trunk=Shoot(true,phase,vec3f(0.0),0.0,0.0);
    new_limb(vec3f(0.0),shoot_at(trunk,1.0));
    scarred(trunk,10u);
    let leaves=u32(1.2*number(n::COUNT)+0.5);
    for(var j=0u;j<6u;j++) {
        let k=f32(j);
        let main=j==0u;
        let size=select(0.27,0.33,main)*(0.9+0.16*rand());
        let foot=shoot_at(trunk,select(0.5+0.09*k,1.0,main));
        let o=Shoot(false,phase+k*TURN,foot,select(0.27+0.045*k,0.03,main),0.9-0.075*k);
        let at=shoot_at(o,1.0);
        new_limb(foot,at);
        scarred(o,8u);

        // A flat rosette of many tightly overlapping spoon-shaped leaves.
        let axis=normalize(polar(o.a,select(0.28,0.056,main),1.0));
        let side=polar(o.a+0.5*PI,1.0,0.0);
        let front=normalize(cross(side,axis));
        for(var i=0u;i<leaves;i++) {
            let t=f32(i)/f32(leaves);
            let q=f32(i)*TURN+k;
            let dir=normalize((front*cos(q)+side*sin(q))*(1.0-0.55*t*t)+axis*(1.15*power(t,2.2)-0.12));
            let length=size*(1.0-0.78*power(t,1.25))*(1.0+0.05*either_way());
            pulp(at+axis*(0.03*t),dir,axis,mix(base(),accent(),0.72*power(saturate(3.0*(t-0.66)),1.4)),
                Pulp(length,size*number(n::WIDTH)*2.3*(1.0-0.45*t),0.03*size,0.0,vec3f(0.0),vec3f(0.0)),n::SPOON);
        }
    }
}

fn grow_succulents() {
    if begin_layout()==0u {return;}
    let phase=TAU*rand();
    let f=count_at(n::FORM);
    switch f {
        case CENTURY,VICTORIA,BLUE_AGAVE,VERA,ZEBRA,SNOWBALL,CHICKS:{rosettes(phase,f);}
        case AEONIUM:{aeonium(phase);}
        case JADE:{jade(phase);}
        case PEARLS:{pearls(phase);}
        default:{living_stones(phase);}
    }
    end_layout();
}
