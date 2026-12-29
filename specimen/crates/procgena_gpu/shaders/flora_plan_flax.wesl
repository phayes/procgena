// Places the two flaxes of New Zealand, harakeke and wharariki: flat fans of folded leaves below
// tall stalks with flowers or pods. After ProcThreeTree 2.31.0, nature/new-zealand-scrub.js. See
// flora/LICENSE-TreeGen.
import package::flora_common::p;
import package::surface::{PI, UP, unit};
import package::flora_plan_data::{number, rand, Piece, Sample};
import package::flora_plants_plan::{TAU, TURN};
import package::flora_plan_brush::{begin_layout, end_layout, power, count_at, turned};
import package::flora_plan_herb::{ink, polar, either_way, varied, new_limb, herb, closed_herb, Herb, Spot, spot,
    next_hoop, on_hoop, Curve, LEAN, QUAD, along, stalk_offset, draw_stalk, stem, ball, BARK, LEAF, PETAL, FRUIT};
import package::flora_plan_values::flax as n;

fn base() -> vec3f {return p.leaf_colour;}
fn accent() -> vec3f {return p.tip_colour;}
// Harakeke is the larger of the two.
fn large() -> bool {return count_at(n::FORM)==0u;}

// The numbers of these surfaces in `flora_plan_own`.
const SWORD=183u;
const BLADE=184u;
const TUBE=185u;

fn flax_sample(q:Piece,row:u32,column:u32) -> Sample {
    let at=spot(q,row,column);
    switch q.data>>24u {
        case SWORD:{return sword(q,at);}
        case BLADE:{return blade_sample(q,at);}
        default:{return tube_sample(q,at);}
    }
}

// Leaves ------------------------------------------------------------------------------------

// A sword leaf, folded into a keel at its foot and open towards its point. a: its foot and
// length. b: the plane of its fan, the side of the fan it is on, its slope from upright, and how
// much it bends. c: half its width, its twist, and the power of the bend. d: the colour of its
// sheath. tip: the colour of its margin.
fn sword(q:Piece,at:Spot) -> Sample {
    let t=at.t;
    let rows=f32(q.data&255u);
    let out=polar(q.b.x,q.b.y,0.0);

    // The middle of the leaf at this row.
    var middle=q.a.xyz;
    for(var k=1u;k<=at.row;k++) {
        let m=q.b.z+q.b.w*power((f32(k)-0.5)/rows,q.c.z);
        middle+=out*(q.a.w/rows*sin(m));
        middle.y=max(0.012,middle.y+q.a.w/rows*cos(m));
    }

    let slope=q.b.z+q.b.w*power(t,q.c.z);
    let over=UP*sin(slope)-out*cos(slope);
    let side=polar(q.b.x+0.5*PI,q.b.y,0.0);
    let roll=q.c.y*t;
    let across=side*cos(roll)+over*sin(roll);
    let face=over*cos(roll)-side*sin(roll);

    var w=0.62+0.38*sin(0.5*PI*t/0.62);
    if t>=0.62 {w=max(0.015,1.0-power((t-0.62)/0.38,1.75));}
    w*=q.c.x;
    var columns=array<f32,7>(-1.0,-0.93,-0.5,0.0,0.5,0.93,1.0);
    let x=columns[at.column];
    let open=1.38-1.12*min(1.0,1.9*t);
    let pos=middle+across*(x*w*cos(open))+face*(abs(x)*w*sin(open));

    var c=q.colour;
    if t<0.22 {c=mix(c,q.d.xyz,0.75*(1.0-t/0.22));}
    if t>0.94 {c=mix(c,q.tip,0.7);}
    if abs(x)==1.0 {c=mix(c,q.tip,0.85);}
    return Sample(pos,vec2f(at.u,t),c*(0.66+0.4*sqrt(t))*select(1.0,1.14,at.column==3u));
}

fn fan(i:u32,phase:f32,margin:vec3f,sheath:vec3f,greens:array<vec3f,4>) {
    let big=large();
    let tints=greens;
    let a=phase+f32(i)*TURN;
    let q=sqrt((f32(i)+0.25)/f32(count_at(n::COUNT)));
    let root=polar(a,select(0.28,0.5,big)*q,0.0);
    let plane=a+select(0.5,1.2,i%3u==0u)*either_way();
    let leaves=select(8u,9u,big);
    for(var j=0u;j<leaves;j++) {
        let side=select(-1.0,1.0,j%2u==1u);
        let age=(f32(j)+0.5)/f32(leaves);
        // Outer fans lean away from the middle of the clump.
        var tilt=select(0.1+0.72*power(age,1.2),0.07+0.66*power(age,1.3),big)+0.05*either_way();
        tilt+=0.34*q*side*cos(a-plane);
        var old=false;
        if age>0.8 {old=rand()<0.3;}
        var bend=0.0;
        if !big {bend=0.6+1.3*age*(0.6+0.6*rand());}
        else if rand()<0.18 {bend=1.5+0.8*rand();}
        else {bend=0.12+0.5*age*rand();}

        let foot=root+polar(plane,side*0.02*age,0.0);
        let turn=plane+0.14*either_way();
        let long=select(1.2,2.25,big)*(1.0-0.28*age*age)*(0.86+0.2*rand());
        let half=select(0.029,0.047,big)*(0.85+0.25*rand());
        let tint=varied(select(tints[(i+j)%4u],ink(0xa98f5fu),old),0.35);
        let twist=select(0.7,0.5,big)*either_way();
        new_limb(foot,foot+polar(turn,side*sin(tilt)*long*0.5,cos(tilt)*long*0.5));
        herb(SWORD,select(10u,11u,big),6u,LEAF,Herb(vec4f(foot,long),vec4f(turn,side,tilt,bend),
            vec4f(half,twist,select(1.9,3.0,big),0.0),vec4f(sheath,0.0),tint,margin,0.0));
    }
}

// Half the width of a small blade at each row.
const BRACT=0u;
const PETAL_TIP=1u;
const STAMEN=2u;
fn blade_width(shape:u32,row:u32) -> f32 {
    var bract=array<f32,4>(0.6,1.0,0.7,0.05);
    var petal=array<f32,4>(1.0,0.8,0.08,0.0);
    var stamen=array<f32,4>(0.6,0.6,1.5,0.4);
    switch shape {
        case BRACT:{return bract[row];}
        case PETAL_TIP:{return petal[row];}
        default:{return stamen[row];}
    }
}
// A small flat blade along `dir`, whose colour runs to `tip`. `light` is its brightness at the
// foot and at the tip, and `roll` turns it around its length.
fn blade(at:vec3f,dir:vec3f,long:f32,half:f32,colour:vec3f,tip:vec3f,shape:u32,droop:f32,light:vec2f,roll:f32,material:u32) {
    var side=cross(dir,UP);
    if dot(side,side)<1e-4 {side=vec3f(1.0,0.0,0.0);}
    side=turned(normalize(side),dir,roll);
    herb(BLADE,select(3u,2u,shape==PETAL_TIP),1u,material,Herb(vec4f(at,long),vec4f(dir,half),vec4f(side,droop),
        vec4f(light,0.0,0.0),colour,tip,f32(shape)));
}
fn blade_sample(q:Piece,at:Spot) -> Sample {
    let t=at.t;
    let x=2.0*at.u-1.0;
    let w=q.b.w*blade_width(u32(q.extra),at.row);
    var pos=q.a.xyz+q.b.xyz*(q.a.w*t)+q.c.xyz*(x*w)+unit(cross(q.c.xyz,q.b.xyz))*(0.25*w*abs(x))-UP*(q.c.w*q.a.w*t*t);
    pos.y=max(0.004,pos.y);
    return Sample(pos,vec2f(at.u,t),mix(q.colour,q.tip,t)*mix(q.d.x,q.d.y,sqrt(t)));
}

// Stalks, pods and flowers ------------------------------------------------------------------

// Kinds of tube. The first three follow the curve of the same number as in `tube_curve`.
const FLOWER_STALK=0u;
const POD=1u;
const FLOWER=2u;
// The pods of wharariki hang down and twist like a corkscrew. b: the way they hang out, and where
// the twist starts. c.x: the length.
const TWISTED_POD=3u;

// a.w is its radius, and `tip` a second colour.
fn tube(kind:u32,k:Curve,colour:vec3f,tip:vec3f,rows:u32,cols:u32,material:u32) {
    closed_herb(TUBE,rows,cols,material,Herb(k.a,k.b,k.c,k.d,colour,tip,f32(kind)));
}
fn tube_offset(q:Piece,kind:u32,t:f32) -> vec3f {
    if kind==TWISTED_POD {
        return q.b.xyz*(0.05*sin(1.7*t)+0.012*sin(6.0*t+q.b.w))+UP*(0.02*sin(PI*t)-q.c.x*t);
    }
    return stalk_offset(select(LEAN,QUAD,kind==FLOWER),q.a,q.b,q.c,q.d,t);
}
fn tube_sample(q:Piece,at:Spot) -> Sample {
    let kind=u32(q.extra);
    let t=at.t;
    if at.column==0u {
        next_hoop(at.row,q.a.xyz+tube_offset(q,kind,t),tube_offset(q,kind,min(1.0,t+0.001))-tube_offset(q,kind,max(0.0,t-0.001)));
    }
    let a=TAU*at.u;
    var r=q.a.w;
    var c=q.colour*(0.78+0.26*t);
    switch kind {
        case FLOWER_STALK:{
            r*=1.1-0.78*t;
            c=mix(q.colour,q.tip,0.6*t)*(0.85+0.2*t);
        }
        case POD:{r*=power(sin(PI*min(0.995,0.12+0.88*t)),0.6)*(1.0+0.18*cos(3.0*a));}
        case TWISTED_POD:{r*=power(sin(PI*min(0.995,0.1+0.9*t)),0.55)*(1.0+0.32*cos(3.0*a+9.0*t));}
        default:{
            r*=0.42+0.75*sin(PI*(0.1+0.68*t));
            let big=large();
            let body=mix(q.tip,q.colour,select(min(1.0,0.25+t),t,big));
            c=mix(body,ink(0xf0912fu),select(0.1,0.3*t*t*t*t,big))*(0.86+0.2*t);
        }
    }
    return Sample(on_hoop(a,r),vec2f(at.u,t),c);
}

fn flower_stem(i:u32,phase:f32) {
    let big=large();
    let wood=ink(select(0x4d3a35u,0x3b2423u,big));
    let bloomy=ink(select(0x6a5468u,0x5a3a3cu,big));
    let a=phase+0.8+f32(i)*TURN;
    let q=(f32(i)+0.3)/select(4.0,6.0,big);
    let tall=select(1.75,3.7,big)*(1.0-0.24*q);
    let lean=select(0.35+0.5*q,0.16+0.42*q,big);
    let r=select(0.0095,0.017,big);
    let path=Curve(LEAN,vec4f(polar(a,select(0.28,0.5,big)*0.45*q,0.0),r),vec4f(polar(a,0.35*lean,tall),0.0),
        vec4f(polar(a,0.65*lean,0.0),0.0),vec4f(0.0));
    new_limb(path.a.xyz,along(path,1.0));
    tube(FLOWER_STALK,path,wood,bloomy,10u,7u,BARK);

    let arms=select(11u,15u,big);
    let face=a+0.4*either_way();
    for(var j=0u;j<arms;j++) {
        let u=f32(j)/f32(arms-1u);
        let low=select(0.5,0.6,big);
        let start=along(path,low+(1.0-low)*u*0.97);
        let s=face+select(-1.0,1.0,j%2u==1u)*(1.15+0.4*either_way())+0.5*PI;
        let reach=select(0.17,0.24,big)*(1.0-0.7*u)*(0.85+0.3*rand());
        let ahead=polar(s,reach,reach*select(0.2,0.42,big));
        let thick=r*0.42*(1.0-0.4*u);
        let arm=Curve(QUAD,vec4f(start,thick),vec4f(0.55*ahead-UP*(0.12*reach),0.0),vec4f(ahead,0.0),
            vec4f(r*0.22/thick,0.0,0.0,0.0));
        draw_stalk(arm,mix(wood,bloomy,0.4),3u,5u,BARK);

        // A dry papery bract sits below every second arm.
        if j%2u==0u {
            let colour=mix(wood,ink(0xa98f5fu),0.35);
            blade(start,normalize(polar(s,1.0,0.9)),select(0.05,0.09,big),select(0.008,0.014,big),colour,colour,BRACT,0.12,
                vec2f(0.72,1.08),0.0,LEAF);
        }

        let pods=i%2u==1u;
        let most=select(select(7.0,9.0,big),select(4.0,6.0,big),pods);
        for(var k=0u;f32(k)<most*(1.0-0.45*u);k++) {
            let foot=along(arm,0.25+0.75*(f32(k)+0.5)/most);
            let tip=normalize(polar(s+1.5*either_way(),0.55,1.0));
            let joint=foot+tip*select(0.01,0.014,big);
            stem(foot,joint,0.0022,0.0022,wood,3u);
            if pods {pod(joint,tip,s);}
            else {flower(joint,tip,s,5u*j>4u*(arms-1u) && k%2u==1u);}
        }
    }
    if big && i<5u {ball(along(path,1.0),UP,0.011,0.05,mix(wood,accent(),0.25),4u,6u,FRUIT);}
}

fn pod(joint:vec3f,tip:vec3f,s:f32) {
    let big=large();
    let long=select(0.13,0.075,big)*(0.8+0.4*rand());
    let colour=mix(ink(select(0x3c2a1eu,0x2a1c18u,big)),ink(0x8f9a45u),select(0.35,0.1,big)*rand());
    if big {
        tube(POD,Curve(LEAN,vec4f(joint,0.0098),vec4f(tip*long,0.0),vec4f(0.0),vec4f(0.0)),colour,vec3f(0.0),4u,6u,FRUIT);
        return;
    }
    let spin=TAU*rand();
    tube(TWISTED_POD,Curve(LEAN,vec4f(joint,0.0088),vec4f(polar(s+either_way(),1.0,0.0),spin),vec4f(long,0.0,0.0,0.0),vec4f(0.0)),
        colour,vec3f(0.0),7u,6u,FRUIT);
}

fn flower(joint:vec3f,tip:vec3f,s:f32,young:bool) {
    let big=large();
    let rust=ink(select(0xc0622cu,0x8e2416u,big));
    let orange=ink(0xf0912fu);
    let long=select(0.036,0.046,big)*(0.85+0.3*rand());
    let nod=normalize(tip+polar(s,0.35,0.0));
    let k=Curve(QUAD,vec4f(joint,select(0.0066,0.0082,big)*select(1.0,0.75,young)),vec4f(tip*(0.45*long),0.0),
        vec4f(tip*(0.6*long)+nod*(long*select(0.4,0.1,young)),0.0),vec4f(0.0));
    tube(FLOWER,k,select(ink(0x8f9a45u),accent(),big),rust,3u,6u,PETAL);
    if young {return;}

    // Recurved petal tips, then the long stamens with orange pollen.
    for(var h=0u;h<3u;h++) {
        let g=s+f32(h)*2.1;
        let petal=select(ink(0xb7b84au),orange,big);
        blade(along(k,0.94),normalize(polar(g,0.8,0.0)+tip*0.6),long*0.26,0.0034,petal,petal,PETAL_TIP,0.3,vec2f(0.95,1.1),0.0,PETAL);
        blade(along(k,0.9),normalize(nod+polar(g+1.0,0.24,0.0)+tip*0.4),long*0.5,0.0016,select(ink(0xa03c2au),rust,big),orange,
            STAMEN,0.0,vec2f(1.0,1.15),f32(h),PETAL);
    }
}

fn grow_flax() {
    begin_layout();
    let phase=rand()*TAU;
    let big=large();
    let margin=ink(select(0x7d5a22u,0x7e3517u,big));
    let sheath=ink(select(0xa7a05cu,0xa08a5cu,big));
    var greens=array<vec3f,4>(base(),ink(0x7f9b3cu),ink(0x93a848u),ink(0x668a35u));
    if big {greens=array<vec3f,4>(base(),ink(0x58733au),ink(0x7c8d57u),ink(0x6b8060u));}
    for(var i=0u;i<count_at(n::COUNT);i++) {fan(i,phase,margin,sheath,greens);}
    for(var i=0u;i<select(4u,6u,big);i++) {flower_stem(i,phase);}
    end_layout();
}
