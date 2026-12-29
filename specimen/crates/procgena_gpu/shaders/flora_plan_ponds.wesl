// Places plants of ponds: two pondweeds, water-milfoil, water starwort, two water-lilies and
// frogbit. After ProcThreeTree 2.31.0, plants/countries/uk-pond.js. See flora/LICENSE-TreeGen.
//
// The height of these plants includes the part under water. This draws random numbers in the
// same order as ProcThreeTree, so that equal seeds give equal plants.
import package::flora_common::p;
import package::surface::{PI, UP, unit};
import package::flora_plan_data::{word, number, colour_at, rand, vary, around, Piece, Sample};
import package::flora_plants_plan::{TAU, TURN};
import package::flora_plan_brush::{begin_layout, begin_stem, end_layout, radial, shift, tube, bead, bead_as, blade,
    blade_twisted, blade_with, Whim, RIBBED, own, Own, count_at, buds, gone_over, fade, leaf_colour, petal_colour, core_colour,
    drift as wind};
import package::flora_plan_values::ponds as n;

// Forms, in the order of plan-uk-pond.mjs.
const BROAD=0u;
const MILFOIL=1u;
const STARWORT=2u;
const CRISP=3u;
const FRINGED=4u;
const CUP=5u;
const FROGBIT=6u;
fn is(form:u32) -> bool {return count_at(n::FORM)==form;}

fn stalk_colour() -> vec3f {return mix(leaf_colour(),colour_at(n::STALK_TINT),0.47);}
fn some() -> f32 {return vary(0.46);}
// How far a stem leans to the side for each unit of height.
fn drift() -> f32 {return p.lean+wind();}
fn at(base:vec3f,a:f32,reach:f32,rise:f32) -> vec3f {return shift(base,radial(a),reach,rise);}
fn stem(a:vec3f,b:vec3f,r:f32) {stem_as(a,b,r,stalk_colour());}
fn stem_as(a:vec3f,b:vec3f,r:f32,colour:vec3f) {tube(a,b,r,0.8*r,colour,5u);}

// A floating leaf ---------------------------------------------------------------------------

// The number of this surface in `flora_plan_own`.
const LILY_PAD=151u;

// A round leaf with a slit, from one side of the slit around to the other. a: the end of its
// stalk, and its length. b: its direction, width and slope.
fn lily_pad(q:Piece,row:u32,column:u32) -> Sample {
    let t=0.002+0.998*f32(row)/f32(q.data&255u);
    let a=q.b.x;
    let cup=is(CUP);
    let fringed=is(FRINGED);
    let angle=(PI-select(0.065,0.15,cup))*(1.0-2.0*f32(column)/f32((q.data>>8u)&255u));
    let lobe=cos(10.0*angle);
    let edge=1.0+0.02*sin(9.0*angle+a);
    let x=sin(angle)*edge*t;
    let z=(cos(angle)+select(0.28,0.46,cup))*edge*t;
    let ripple=select(0.03,0.082,fringed)*sin(angle*7.0+a);
    var pos=q.a.xyz+radial(a)*(z*q.a.w)+radial(a+0.5*PI)*(x*q.b.y);
    pos.y+=q.a.w*(q.b.z*x+t*(0.26-0.23*t+ripple*t));

    let vein=select(0.0,0.22,column%8u==0u)*(1.0-0.67*t);
    var colour=q.colour*(0.78+0.29*t+0.035*lobe+vein+0.07*sin(6.0*z+a));
    if fringed && sin(18.0*x+a)*cos(13.0*z)>0.74 {colour=mix(colour,colour_at(n::BLOTCH),0.45);}
    // The middle of the leaf picture.
    return Sample(pos,vec2f(0.5+0.449438*x,0.38764+0.382022*z),colour);
}

fn pad(base:vec3f,a:f32,scale:f32) {
    let colour=leaf_colour()*vary(0.86);
    let slope=(rand()-0.5)*0.35;
    own(LILY_PAD,8u,80u,false,Own(vec4f(base,number(n::BLADE_LENGTH)*scale),
        vec4f(a,number(n::BLADE_WIDTH)*scale,slope,0.0),vec4f(0.0),vec4f(0.0),colour,vec3f(0.0),0.0));
}

// Plants with floating leaves ---------------------------------------------------------------

fn water_flower(base:vec3f,a:f32,r:f32) {
    let cup=is(CUP);
    let core=core_colour();
    if buds() || gone_over() {
        // The fruit of yellow water-lily keeps the flat stigma.
        bead_as(at(base,a,0.0,r*0.37),UP,0.48*r,0.68*r,select(leaf_colour(),stalk_colour(),gone_over()),12u,8u,RIBBED);
        if cup && gone_over() {bead(at(base,a,0.0,r),UP,0.32*r,0.09*r,core,14u,4u);}
        return;
    }
    let tips=petal_colour();
    let count=count_at(n::COUNT);
    var width=0.36;
    if cup {width=0.62;}
    if is(FROGBIT) {width=0.63;}
    for(var j=0u;j<count;j++) {
        let angle=a+f32(j)*TAU/f32(count);
        if !cup {blade(base,UP,radial(angle+PI/f32(count)),r*0.56,r*0.12,-0.18*r,0.08*r,stalk_colour(),word(n::SEPAL));}
        blade_with(base,UP,radial(angle),r*(1.0+0.048*sin(angle)),r*width,
            r*select(0.26,1.04,cup)*(1.0+0.12*cos(3.0*angle)),-r*select(0.09,0.33,cup),select(core,tips,cup),
            word(n::PETAL),Whim(angle,0.11*sin(angle),true,tips));
    }

    // The stamens and, in yellow water-lily, the flat stigma with its rays.
    let centre=at(base,a,0.0,r*select(0.08,0.58,cup));
    if cup {bead(at(base,a,0.0,0.28*r),UP,0.32*r,0.32*r,core,16u,7u);}
    bead(centre,UP,0.255*r,0.18*r,core,16u,6u);
    for(var j=0u;j<select(9u,28u,cup);j++) {
        let b=a+TURN*f32(j);
        let point=at(centre,b,r*select(0.18,0.39,cup),r*(0.07+0.025*cos(b)));
        bead(point,unit(radial(b)*0.4+UP),0.057*r,r*select(0.14,0.32,cup),select(core,tips,cup),6u,4u);
    }
    if !cup {return;}
    let disk=at(centre,a,0.0,0.17*r);
    bead(disk,UP,0.31*r,0.081*r,tips,24u,4u);
    for(var j=0u;j<12u;j++) {
        blade(at(disk,a,0.0,0.081*r),UP,radial(a+f32(j)*PI/6.0),0.29*r,0.019*r,-0.045*r,0.013*r,core,word(n::FRILL));
    }
}

fn floating(root:vec3f,a:f32,i:u32) {
    let frogbit=is(FROGBIT);
    let cup=is(CUP);
    let phase=f32(i);
    var joint=root;
    if frogbit {
        // Its roots hang free in the water.
        for(var j=0u;j<7u;j++) {
            let long=0.11*some();
            blade_twisted(joint,UP,radial(a+f32(j)*TURN),long,0.006,-0.47*(0.45+0.55*rand()),-0.1,stalk_colour(),
                word(n::ROOT),0.42);
        }
    } else {
        joint=at(root,a+sin(phase*4.0),0.14*some(),0.28);
        joint.x+=drift()*joint.y;
        stem(root,joint,select(0.009,0.014,cup));
    }

    for(var j=0u;j<select(1u,5u,frogbit);j++) {
        let b=a+f32(j)*TURN+sin(7.0*phase)*1.1;
        var reach=0.23;
        if frogbit {reach=0.21*some();}
        var top=at(joint,b,reach,number(n::STATURE)-joint.y+0.05*(rand()-0.5));
        top.x+=drift()*(top.y-joint.y);
        stem(joint,top,select(0.007,0.011,cup));
        pad(top,b,some());
    }

    // Only some of the leaf stalks have flowers beside them.
    var every=2u;
    if is(FRINGED) {every=3u;}
    if cup {every=5u;}
    if i%every!=0u {return;}
    let node=select(joint,root,cup);
    for(var j=0u;j<select(2u,1u,cup || frogbit);j++) {
        let b=a+select(PI,0.91,cup)+f32(j)*1.65;
        var point=at(node,b,select(0.21,0.062,frogbit),0.89-node.y-0.08*rand()-0.073*f32(j));
        point.x+=drift()*(point.y-node.y);
        stem(node,point,select(0.009,0.015,cup));
        water_flower(point,b,number(n::SIZE)*(1.0-0.18*f32(j)));
    }
}

// The runner from a plant to the nearest one before it.
fn runner(near:vec3f,root:vec3f,a:f32) {
    var middle=mix(near,root,0.5)+radial(a+1.1)*0.072;
    middle.y+=0.037*sin(a);
    let r=select(0.009,0.036,is(CUP));
    stem(near,middle,r);
    stem(middle,root,r);
    bead(root,UP,r*1.36,r,stalk_colour(),8u,4u);
}

// Plants with leafy stems -------------------------------------------------------------------

fn spike(top:vec3f,a:f32) {
    let r=number(n::SIZE);
    let count=count_at(n::COUNT);
    let milfoil=is(MILFOIL);
    let stalk=stalk_colour();
    let core=core_colour();
    let flower=select(select(petal_colour(),core,gone_over()),stalk,buds());
    let base=at(top,a,0.012,select(0.021,0.061,is(CRISP)));
    stem(top,base,0.002);
    stem_as(base,at(base,a,0.0,r*(1.0-1.0/f32(count))),0.0022,select(select(core,stalk,milfoil),leaf_colour(),buds()));
    for(var j=0u;j<count;j++) {
        let t=f32(j)/f32(count);
        let width=select(0.0028,0.0038,milfoil)*select(1.0,0.61,buds())*(1.0-0.23*t*t*t);
        for(var k=0u;k<4u;k++) {
            let b=a+f32(j)*0.78+f32(k)*0.5*PI;
            let point=at(base,b,width,r*t);
            bead(point,UP,width,width*1.15,flower,8u,5u);
            if milfoil {blade(point,UP,radial(b),0.003,0.0014,0.008,-0.002,stalk,word(n::FRILL));}
            if !buds() && !gone_over() && (!milfoil || j>3u) {
                bead(at(point,b,width*0.79,width*0.45),UP,0.44*width,0.58*width,core,5u,3u);
            }
        }
    }
}

// A leaf of water-milfoil: a midrib with pairs of threads.
fn feather(node:vec3f,a:f32,long:f32,lift:f32) {
    let tip=at(node,a,long*cos(lift),long*sin(lift));
    tube(node,tip,0.00094,0.00045,stalk_colour(),4u);
    for(var j=0u;j<13u;j++) {
        let t=f32(j+1u)/14.0;
        let point=mix(node,tip,t);
        let size=number(n::BLADE_WIDTH)*(1.1-0.68*t*t)*some();
        for(var side=-1.0;side<=1.0;side+=2.0) {
            blade_twisted(point,UP,radial(a+side*(1.01-0.38*t)),size,0.00072,size*(0.54+lift),-0.09*size,leaf_colour(),
                word(n::PINNA),side*0.7);
        }
    }
}

// The long leaf under water at the node `j` of a pondweed.
fn long_leaf(node:vec3f,a:f32,j:u32,t:f32) {
    let crisp=is(CRISP);
    let b=a+PI*f32(j)+0.15*f32(j)+rand()*0.32;
    let long=number(n::BLADE_LENGTH)*some()*select(1.63,1.0-0.49*t*t*t*t,crisp);
    let colour=leaf_colour()*some();
    let torsion=some()*sin(f32(j));
    blade_with(node,UP,radial(b),long,select(0.0022,number(n::BLADE_WIDTH),crisp),
        long*(0.1+select(0.61,0.34,crisp)*t),long*0.14,colour,word(n::LEAF),Whim(f32(j),torsion,false,vec3f(0.0)));
}

// A stem, which sways from side to side.
struct Shoot {root:vec3f, angle:f32, reach:f32, height:f32, sway:f32, bend:f32}
fn shoot_node(s:Shoot,t:f32) -> vec3f {
    if t==0.0 {return s.root;}
    var node=at(s.root,s.angle,s.reach*t,s.height*t)+radial(s.angle+s.bend)*(s.sway*sin(5.0*t)*(1.0-0.76*t));
    node.x+=drift()*s.height*t;
    return node;
}

// The side shoot of curled pondweed, with a winter bud at its end once the flowers fade.
fn side_shoot(root:vec3f,a:f32) {
    var s=Shoot(root,a,p.spread*0.36,0.33,0.0,0.0);
    s.sway=p.spread*0.14*some();
    s.bend=rand()*PI;
    for(var j=1u;j<=7u;j++) {
        let t=f32(j)/7.0;
        let node=shoot_node(s,t);
        stem(shoot_node(s,f32(j-1u)/7.0),node,0.0023);
        long_leaf(node,a,j,t);
    }
    if fade()==0.0 {return;}
    for(var j=0u;j<7u;j++) {
        blade(shoot_node(s,1.0),UP,radial(a+f32(j)*TURN),0.012,0.006,0.034,-0.009,core_colour(),word(n::WINTER_BUD));
    }
}

// The floating rosette of water starwort.
fn rosette(top:vec3f,a:f32) {
    let count=count_at(n::COUNT);
    for(var j=0u;j<count;j++) {
        for(var side=0u;side<2u;side++) {
            let b=a+f32(j)*1.36+f32(side)*PI;
            let long=number(n::BLADE_LENGTH)*(1.0-f32(j)*0.13)*some()*select(1.0,0.73,buds());
            blade(top,UP,radial(b),long,number(n::BLADE_WIDTH)*long/number(n::BLADE_LENGTH),0.016*f32(j)+0.023*sin(b),
                0.007,leaf_colour()*some(),word(n::ROSETTE));
            if j==2u {
                let flower=at(top,b,0.016,0.027);
                tube(top,flower,0.002,0.001,stalk_colour(),4u);
                let colour=select(select(petal_colour(),core_colour(),gone_over()),leaf_colour(),buds());
                bead(flower,UP,number(n::SIZE),0.008,colour,9u,5u);
            }
        }
    }
}

// The floating leaves of broad-leaved pondweed, below the top of a stem.
fn floating_leaves(top:vec3f,below:vec3f,a:f32) {
    for(var j=0u;j<6u;j++) {
        let b=a+TURN*f32(j)+0.36*rand();
        let node=mix(top,below,f32(j)/6.0);
        let joint=at(node,b,0.033+0.029*rand(),top.y-node.y-0.005);
        stem(node,joint,0.0016);
        let base=at(joint,b,0.008,0.005+0.008*(rand()-0.5));
        tube(joint,base,0.002,0.002,stalk_colour()*1.47,6u);
        let long=number(n::BLADE_LENGTH)*some();
        let width=number(n::BLADE_WIDTH)*some();
        blade_twisted(base,UP,radial(b),long,width,0.012*sin(b),0.004,leaf_colour()*some(),word(n::FLOAT),0.19*cos(b));
    }
}

fn shoot(root:vec3f,a:f32,i:u32) {
    let broad=is(BROAD);
    let star=is(STARWORT);
    let crisp=is(CRISP);
    let nodes=count_at(n::NODES);
    var range=select(0.0,0.12,i>0u);
    if star {range=0.034;}
    if broad {range=0.01;}
    var s=Shoot(root,a,p.spread*0.061,0.0,0.0,0.0);
    s.height=number(n::STATURE)-rand()*range;
    s.sway=p.spread*select(0.14,0.102,star)*some();
    s.bend=rand()*PI;
    let top=shoot_node(s,1.0);
    begin_stem(i,root,top);

    var last=root;
    for(var j=1u;j<=nodes;j++) {
        let t=f32(j)/f32(nodes);
        let node=shoot_node(s,t);
        last=shoot_node(s,f32(j-1u)/f32(nodes));
        stem(last,node,select(0.0023,0.006,star));
        if is(MILFOIL) {
            for(var k=0u;k<4u;k++) {
                let long=number(n::BLADE_LENGTH)*some();
                feather(node,a+0.51*f32(j)+f32(k)*0.5*PI,long,0.1+0.82*t*t*t*t+0.21*rand());
            }
        } else if star && j<nodes {
            for(var side=0u;side<2u;side++) {
                blade(node,UP,radial(a+f32(j)*0.5*PI+f32(side)*PI),0.123,0.013,0.045+0.027*sin(f32(j)),0.025,leaf_colour(),
                    word(n::PAIR));
            }
        } else if crisp || (broad && j+2u<nodes) {
            if crisp && j==9u {side_shoot(node,a+PI);}
            long_leaf(node,a,j,t);
        }
    }
    if star {
        rosette(top,a);
        return;
    }
    if broad {floating_leaves(top,last,a);}
    spike(top,a);
}

// The plants of a colony that new runners can start from. Later plants only join these.
const MOST_ROOTS=64u;
var<private> roots:array<vec3f,MOST_ROOTS>;
fn nearest_root(root:vec3f,count:u32) -> vec3f {
    var best=roots[0];
    for(var i=1u;i<min(count,MOST_ROOTS);i++) {
        if distance(root,roots[i])<=distance(root,best) {best=roots[i];}
    }
    return best;
}

fn grow_ponds() {
    let count=begin_layout();
    if count==0u {return;}
    let phase=rand()*TAU;
    for(var i=0u;i<count;i++) {
        let a=phase+TURN*f32(i)+0.24*rand();
        var root=radial(a)*(p.spread*sqrt((f32(i)+0.14)/f32(count))*number(n::EXTENT));
        if count_at(n::FORM)<FRINGED {
            shoot(root,a,i);
            continue;
        }
        // Frogbit floats just under the surface. The water-lilies root in the ground.
        if is(FROGBIT) {
            root.y=0.49;
            root.x+=drift()*root.y;
        }
        begin_stem(i,root,vec3f(root.x,number(n::STATURE),root.z));
        if i>0u {runner(nearest_root(root,i),root,a);}
        if i<MOST_ROOTS {roots[i]=root;}
        floating(root,a,i);
    }
    end_layout();
}
