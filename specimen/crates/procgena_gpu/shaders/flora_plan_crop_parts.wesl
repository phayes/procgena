// What the layouts of crops draw with: stems, tendrils, fruit, pods and leaves with veins. After
// ProcThreeTree 2.31.0, plants/{crop-surfaces,crop-geometry}.js. See flora/LICENSE-TreeGen.
//
// Each of these notes down one or more pieces, and draws random numbers in the order of the
// original. `crop_sample` later finds the points of each piece. Lengths are fractions of the
// plant's height. The tables come from flora/tools/plan-crops.mjs.
import package::flora_common::p;
import package::surface::{PI, UP, unit};
import package::flora_plan_data as d;
import package::flora_plan_data::{number, rand, vary, around, Piece, Sample};
import package::flora_plants_plan::{put, limb, STEM, BLADE, FLOWER, TAU};
import package::flora_plan_brush::{blade, power, radial, buds, dry, leaf_colour, petal_colour};
import package::flora_plan_herb::{ink, next_hoop, on_hoop};

// The numbers of these surfaces in `flora_plan_own`.
const FIRST_CROP=192u;
const CROP_STEM=192u;
const TENDRIL=193u;
const PRODUCE=194u;
const CROP_LEAF=195u;
const HEAD_LEAF=196u;
const POD=197u;
const LAST_CROP=197u;

const ZERO=vec3f(0.0);
const PALE=vec3f(0.708376,0.846873,0.287441);

// Colours -----------------------------------------------------------------------------------

// The colours of the leaves and of the fruit, flowers or grain at the plant's stage. Set by
// `begin_crop`.
var<private> green:vec3f;
var<private> yield_colour:vec3f;
fn begin_crop() {
    green=mix(leaf_colour(),ink(0xcba052u),select(0.0,0.13,buds()));
    yield_colour=mix(petal_colour(),green,select(0.0,0.82,buds()));
    yield_colour=mix(yield_colour,ink(0xd5af77u),select(0.0,0.72,dry()));
}
// How wide the crop stands at its usual spread.
fn stand() -> f32 {return number(d::PLANT_SPREAD);}

// Pieces ------------------------------------------------------------------------------------

struct Crop {a:vec4f, b:vec4f, c:vec4f, d:vec4f, colour:vec3f, extra:f32}
fn crop_piece(surface:u32,rows:u32,cols:u32,panel:u32,class_of:u32,closed:bool,o:Crop) {
    put(Piece(o.a,o.b,o.c,o.d,o.colour,rows|(cols<<8u)|(panel<<16u)|(surface<<24u)|select(0u,d::CLOSED,closed),
        d::OWN,limb,class_of,0u,vec3f(0.0),o.extra));
}

// A straight tube, and a ball, whose shading has no seam.
fn tube(a:vec3f,b:vec3f,r0:f32,r1:f32,colour:vec3f,sides:u32) {
    put(Piece(vec4f(a,r0),vec4f(b,r1),vec4f(b,0.0),vec4f(b,0.0),colour,2u|(sides<<8u)|(1u<<16u)|d::CLOSED,
        d::TUBE,limb,STEM,0u,vec3f(0.0),0.0));
}
fn bead(at:vec3f,axis:vec3f,width:f32,height:f32,colour:vec3f,sides:u32,rows:u32) {
    put(Piece(vec4f(at,width),vec4f(axis,height),vec4f(0.0),vec4f(0.0),colour,sides|(rows<<8u)|d::CLOSED,
        d::BEAD,limb,FLOWER,0u,vec3f(0.0),0.0));
}

// Stems and tendrils ------------------------------------------------------------------------

// A line from `start` to `end`, whose middle is moved by `bow`.
struct Arc {start:vec3f, end:vec3f, bow:vec3f}
fn along(o:Arc,t:f32) -> vec3f {return mix(o.start,o.end,t)+o.bow*(4.0*t*(1.0-t));}
fn heading(o:Arc,t:f32,ahead:f32) -> vec3f {return unit(along(o,t+ahead)-along(o,t));}

// A stem of `rows` pieces that narrows from the radius `r` to `tip`.
fn stem(start:vec3f,end:vec3f,r:f32,tip:f32,colour:vec3f,bow:vec3f,rows:u32) -> Arc {
    crop_piece(CROP_STEM,rows,6u,0u,STEM,true,Crop(vec4f(start,r),vec4f(end,tip),vec4f(bow,0.0),vec4f(0.0),colour,0.0));
    return Arc(start,end,bow);
}
// One that rises in the middle, with the usual number of pieces.
fn stalk(start:vec3f,end:vec3f,r:f32,tip:f32,colour:vec3f,rise:f32) -> Arc {
    return stem(start,end,r,tip,colour,UP*rise,5u);
}
// The stripes of the texture that a stem runs through, which stay clear of the leaf's veins.
fn stem_uv(row:u32,u:f32) -> vec2f {return vec2f(u,0.004+0.022*f32(row%2u));}

fn stem_sample(q:Piece,row:u32,rows:u32,u:f32) -> Sample {
    let o=Arc(q.a.xyz,q.b.xyz,q.c.xyz);
    let t=f32(row)/f32(rows);
    if u==0.0 {
        let next=along(o,f32(min(rows,row+1u))/f32(rows));
        next_hoop(row,along(o,t),next-along(o,f32(max(row,1u)-1u)/f32(rows)));
    }
    return Sample(on_hoop(TAU*u,mix(q.a.w,q.b.w,t)),stem_uv(row,u),q.colour);
}

// A coil of `rows` pieces. Each piece goes on by `step`, and the coil turns by `turn` there. It
// is `swing` wide and `lift` high, and its radius shrinks by `less` with every piece.
struct Coil {step:vec3f, swing:vec3f, lift:f32, turn:f32, r:f32, less:f32}
fn coil_point(start:vec3f,o:Coil,row:u32) -> vec3f {
    let m=f32(row);
    return start+o.step*m+o.swing*sin(o.turn*m)+UP*(o.lift*(1.0-cos(o.turn*m)));
}
fn tendril(start:vec3f,o:Coil,rows:u32) -> vec3f {
    crop_piece(TENDRIL,rows,4u,0u,STEM,true,Crop(vec4f(start,o.r),vec4f(o.step,o.less),vec4f(o.swing,o.turn),
        vec4f(o.lift,0.0,0.0,0.0),green,0.0));
    return coil_point(start,o,rows);
}
fn tendril_sample(q:Piece,row:u32,rows:u32,u:f32) -> Sample {
    let o=Coil(q.b.xyz,q.c.xyz,q.d.x,q.c.w,q.a.w,q.b.w);
    if u==0.0 {
        next_hoop(row,coil_point(q.a.xyz,o,row),
            coil_point(q.a.xyz,o,min(rows,row+1u))-coil_point(q.a.xyz,o,max(row,1u)-1u));
    }
    return Sample(on_hoop(TAU*u,o.r-o.less*f32(row)),stem_uv(row,u),q.colour);
}

// Fruit, roots and heads --------------------------------------------------------------------

const CABBAGE_HEAD=0u;
const BERRY=1u;
const EGGPLANT=2u;
const PEPPER=3u;
const CUCUMBER=4u;
const TOMATO=5u;
const SQUASH=6u;
const ONION=7u;
const MELON=8u;
const PUMPKIN=9u;
const ROOT=10u;

// `r` is its radius and `h` half its length. Roots and onions are only drawn above the ground.
fn produce(at:vec3f,axis:vec3f,r:f32,h:f32,colour:vec3f,style:u32) {
    var cols=24u;
    var rows=18u;
    switch style {
        case MELON:{cols=48u; rows=26u;}
        case PUMPKIN:{cols=72u; rows=26u;}
        case BERRY,PEPPER,CABBAGE_HEAD:{cols=32u;}
        default:{}
    }
    crop_piece(PRODUCE,rows,cols,3u,FLOWER,true,Crop(vec4f(at,r),vec4f(axis,h),vec4f(0.0),vec4f(0.0),colour,f32(style)));
    if style!=BERRY {return;}

    // Pale seeds in the dimples of the skin.
    for(var j=1u;j<8u;j++) {
        let z=sin(PI*((f32(j)+0.5)/9.0-0.5));
        for(var i=0u;i<12u;i++) {
            let side=around(axis,(f32(i)+select(0.5,0.0,j%2u==1u))*PI/6.0);
            bead(at+axis*(h*z)+side*(produce_width(BERRY,z,sqrt(1.0-z*z))*r*(1.0-0.016*cos(4.0*z))),axis,0.03*r,0.052*r,ink(0xf2d890u),3u,2u);
        }
    }
}
// Its radius as a share of the usual one, at the height `z`, from -1 to 1, where a round ball has
// the radius `r`.
fn produce_width(style:u32,z:f32,r:f32) -> f32 {
    switch style {
        case BERRY:{return power(r,1.18)*(1.0+0.39*z);}
        case EGGPLANT:{return r*(0.91-0.34*z+0.13*cos(PI*(z+0.45)));}
        case PEPPER:{return power(r,0.55)*(1.0+0.13*z);}
        case CUCUMBER:{return power(r,0.57);}
        case TOMATO:{return power(r,0.85);}
        case SQUASH:{return power(r,0.76)*(1.0-0.25*z);}
        case ONION:{return r*(1.0-0.21*z)+0.13*power(z,5.0);}
        default:{return r;}
    }
}
// The number of its ribs, their depth, how far its ends are drawn in, and how uneven it is.
fn produce_ribs(style:u32) -> vec4f {
    switch style {
        case PUMPKIN:{return vec4f(12.0,0.085,0.19,0.05);}
        case TOMATO:{return vec4f(7.0,0.043,0.16,0.03);}
        case PEPPER:{return vec4f(4.0,0.13,0.135,0.05);}
        case SQUASH:{return vec4f(9.0,0.037,0.0,0.04);}
        case ONION:{return vec4f(14.0,0.012,0.0,0.02);}
        case BERRY:{return vec4f(6.0,0.016,0.0,0.0);}
        case MELON:{return vec4f(0.0,0.0,0.0,0.022);}
        case EGGPLANT:{return vec4f(0.0,0.0,0.0,0.03);}
        case CUCUMBER:{return vec4f(0.0,0.0,0.0,0.05);}
        case ROOT:{return vec4f(0.0,0.0,0.0,0.04);}
        default:{return vec4f(0.0);}
    }
}
fn produce_sample(q:Piece,row:u32,rows:u32,u:f32) -> Sample {
    let style=u32(q.extra);
    let r=q.a.w;
    let h=q.b.w;
    let ribs=produce_ribs(style);
    let buried=style==ROOT || style==ONION;

    // The height on it, from the ground on if it is in the soil.
    let v=(f32(row)+0.002)/(f32(rows)+0.004);
    var start=-0.5*PI;
    if buried {start=asin((-q.a.y-0.001)/h);}
    let high=mix(start,0.5*PI,v);
    let z=sin(high);
    let up=max(z,0.0);

    // Ribs, and dents that depend on where the fruit is.
    let own=47.0*q.a.x+31.0*q.a.z+19.0*q.a.y;
    let a=TAU*u;
    var wave=cos(ribs.x*a+0.13*sin(4.0*z));
    if style==PUMPKIN {
        wave=1.7*sqrt(max(0.0,0.5+0.5*wave))-0.9+0.22*sin(3.0*a+own)+0.16*sin(5.0*a-own);
    }
    let dent=ribs.w*(sin(2.0*a+own)*cos(2.1*z+own)+0.6*sin(3.0*a-1.7*own+3.0*z));
    let reach=r*produce_width(style,z,max(0.0,cos(high)))*(1.0+ribs.y*wave+dent);
    let rise=h*z*(1.0-ribs.z*power(abs(z),10.0)+0.42*ribs.z*wave*power(abs(z),4.0));
    var pos=q.a.xyz+q.b.xyz*rise+around(q.b.xyz,a)*reach;
    if style==CUCUMBER || style==SQUASH {pos+=around(q.b.xyz,own)*(0.12*h*(1.0-z*z));}

    var c=q.colour*((0.86+0.16*z)*(1.0+1.4*wave*ribs.y+dent));
    if buried {
        let bare=saturate(1.53*pos.y/h);
        c*=0.72+0.4*bare+0.03*sin(28.0*a+v);
        c=mix(c,ink(0x6d5135u),0.62*power(1.0-bare,3.0));
    }
    // The side that lies on the soil stays yellow.
    if style==MELON || style==PUMPKIN || style==SQUASH || style==CUCUMBER {
        let under=saturate(4.0*((q.a.y-pos.y)/r-0.6-0.09*sin(3.0*a+own)));
        c=mix(c,ink(0xe6cf82u),select(0.4,0.8,style==MELON)*under);
    }
    switch style {
        case TOMATO,PEPPER:{c=mix(c,PALE,0.09*power(up,6.0));}
        case EGGPLANT:{c=mix(c,PALE,0.3*power(up,14.0));}
        case ONION:{c=mix(c,PALE,0.7*power(up,3.0));}
        case BERRY:{c=mix(c,PALE,0.5*power(up,9.0));}
        default:{}
    }

    // The picture of the skin repeats in mirrored pairs around fruit with ribs, and berries.
    var across=u;
    if style==PUMPKIN || style==BERRY {
        across=1.0-abs(1.0-(u*select(4.0,6.0,style==PUMPKIN))%2.0);
    }
    return Sample(pos,vec2f(across,v),c);
}

// Leaves ------------------------------------------------------------------------------------

const LEAF_KIND=0u;
const LEAF_A=1u;
const LEAF_B=2u;
const LEAF_HALF=3u;
const LEAF_ROWS=4u;
const LEAF_COLS=5u;
const LEAF_LOBES=6u;
const LEAF_CUT=7u;
// Values of `LEAF_KIND`.
const PLAIN_LEAF=0u;
const BERRY_LEAF=1u;
const BEET_LEAF=2u;
const CABBAGE_LEAF=3u;
const LETTUCE_LEAF=4u;
const SQUASH_LEAF=5u;
const CUCUMBER_LEAF=6u;
const MELON_LEAF=7u;

// A broad leaf from `at` along the level direction `dir`. Its tip is `rise` higher, and its middle
// is raised by `arch`. `width` is half its width, and `shape` a table from `cropLeaf`.
fn broad(at:vec3f,dir:vec3f,length:f32,width:f32,rise:f32,arch:f32,shape:u32) {
    broad_in(at,dir,length,width,rise,arch,shape,green);
}
fn broad_in(at:vec3f,dir:vec3f,length:f32,width:f32,rise:f32,arch:f32,shape:u32,colour:vec3f) {
    let tint=colour*vary(0.64);
    crop_piece(CROP_LEAF,u32(number(shape+LEAF_ROWS)),u32(number(shape+LEAF_COLS)),0u,BLADE,false,
        Crop(vec4f(at,length),vec4f(dir,width),vec4f(rise,arch,TAU*rand(),0.0),vec4f(0.0),tint,f32(shape)));
}
fn leaf_sample(q:Piece,row:u32,rows:u32,u:f32) -> Sample {
    if u32(number(u32(q.extra)+LEAF_KIND))>=SQUASH_LEAF {return palmate_sample(q,row,rows,u);}
    let shape=u32(q.extra);
    let kind=u32(number(shape+LEAF_KIND));
    let length=q.a.w;
    let width=q.b.w;
    let phase=q.c.z;
    let long=number(shape+LEAF_A);
    let blunt=number(shape+LEAF_B);
    let x=2.0*u-1.0;
    let a=abs(x);
    let salad=kind==LETTUCE_LEAF;
    let soft_rib=salad || kind==CABBAGE_LEAF;

    // Half the width. Rows stand closer together towards a blunt tip.
    var v=f32(row)/f32(rows);
    if blunt<0.47 {v=1.0-power(1.0-v,1.6);}
    let peak=power(long/(long+blunt),long)*power(blunt/(long+blunt),blunt);
    let edge=0.012+power(v,long)*power(1.0-v,blunt)/peak;
    let lobes=number(shape+LEAF_LOBES);
    var tooth=0.0;
    if lobes>0.0 {tooth=power(abs(cos(PI*lobes*v+0.2*x)),1.4);}
    let span=edge*width*number(shape+LEAF_HALF)*(1.0-power(a,1.6)*tooth*number(shape+LEAF_CUT));

    // Long, soft waves, which are strongest on lettuce.
    var soft=0.32;
    switch kind {
        case LETTUCE_LEAF:{soft=1.0;}
        case CABBAGE_LEAF:{soft=0.45;}
        case BEET_LEAF:{soft=0.6;}
        default:{}
    }
    let wave=sin(9.0*v+phase+1.5*x)+0.4*sin(15.0*v-2.0*x-phase);
    let roll=0.16*sin(phase+2.0*v);
    var cup=0.17;
    if salad {cup=0.3;} else if kind==CABBAGE_LEAF {cup=0.34;}
    var pos=q.a.xyz+q.b.xyz*(length*v)+unit(cross(q.b.xyz,UP))*(x*span);
    pos.y+=q.c.x*v+4.0*q.c.y*v*(1.0-v)+span*(cup*x*x+roll*x)+0.17*width*soft*wave*a*a*edge;
    if salad {
        // A loose frill around the whole edge.
        pos.y+=0.27*width*power(a,2.4)*edge*sin(14.0*v*sign(x)+3.0*x+phase);
        pos.y+=0.17*width*power(v,5.0)*sin(6.5*x+2.0*phase);
        pos+=q.b.xyz*(0.09*width*power(v,5.0)*cos(6.5*x+phase));
    }

    // Veins and a midrib.
    let vein=cos(TAU*(v*select(5.0,8.0,kind==BERRY_LEAF)-1.64*a+0.18*x));
    var c=q.colour*((0.7+0.4*v)*(0.97+0.03*vein+0.05*soft*wave*a));
    let rib=exp(-a*select(23.0,13.0,soft_rib))*(1.0-0.8*v);
    var strength=vec2f(select(0.29,0.62,soft_rib),0.065);
    var veins=PALE;
    if kind==BEET_LEAF {
        strength=vec2f(0.94,0.33);
        veins=ink(0xae1934u);
    }
    c=mix(c,veins,strength.x*rib+strength.y*power(vein,12.0)*a);
    return Sample(pos,vec2f(u,v),c);
}

// A leaf whose veins spread from its stalk, each in the middle of a lobe.
fn palmate_sample(q:Piece,row:u32,rows:u32,u:f32) -> Sample {
    let shape=u32(q.extra);
    let melon=u32(number(shape+LEAF_KIND))==MELON_LEAF;
    let lobes=number(shape+LEAF_LOBES);
    let phase=q.c.z;
    let v=(f32(row)+0.01)/(f32(rows)+0.01);
    let t=2.0*u-1.0;
    let a=t*select(2.65,2.32,melon);

    // The outline. The lobes of a melon leaf have side lobes of their own.
    let wave=0.5+0.5*cos(t*lobes*PI);
    var edge=1.0-number(shape+LEAF_CUT)*power(1.0-wave,select(2.26,1.9,melon));
    if melon {
        edge*=(1.0-0.36*(0.5-0.5*cos(3.0*t*lobes*PI))*(0.35+0.65*wave))*(1.0-0.42*t*t);
    } else {
        edge*=(1.0-0.52*t*t)*(0.982+0.018*cos(23.0*a+phase));
    }
    let reach=edge*v;

    var pos=q.a.xyz+q.b.xyz*(cos(a)*q.a.w*reach)+unit(cross(q.b.xyz,UP))*(1.26*sin(a)*q.b.w*reach);
    let roll=0.113*sin(phase+2.0*v)*sin(a);
    pos.y+=q.c.x*reach*select(0.6,0.2,melon)+q.c.y*select(1.4,0.9,melon)*reach*(1.0-reach)
        +q.b.w*reach*(roll+0.11*(0.5-wave)*v+0.05*sin(5.0*a+phase)*v);
    let c=q.colour*(0.67+0.39*v+0.046*wave);
    return Sample(pos,vec2f(u,v),mix(c,PALE,power(wave,14.0)*(0.24-0.13*v)));
}

// A cupped leaf that wraps around a cabbage's head at the angle `a`. `r` is the radius of the
// head, and `reach` how far the leaf folds over its top. The middle of the head is `HEAD_RISE`
// above the ground.
const HEAD_RISE=0.485;
fn head_leaf(a:f32,r:f32,reach:f32,colour:vec3f) {
    crop_piece(HEAD_LEAF,16u,12u,0u,BLADE,false,Crop(vec4f(radial(a),a),vec4f(radial(a+0.5*PI),r),vec4f(reach,0.0,0.0,0.0),
        vec4f(0.0),colour,0.0));
}
fn head_leaf_sample(q:Piece,row:u32,rows:u32,u:f32) -> Sample {
    let t=1.0-power(1.0-f32(row)/f32(rows),1.5);
    let x=2.0*u-1.0;
    let high=-1.15+t*(1.95+q.c.x);
    let wide=1.25*power(0.06+0.94*t,0.42)*sqrt(max(0.0,1.0-power(t,4.0)));
    let a=x*wide;
    let r=q.b.w*(1.0+0.035*x*x+0.015*power(t,6.0)+0.012*sin(5.0*x+7.0*t+q.a.w));
    let spine=q.a.xyz*cos(high)+UP*sin(high);
    let pos=spine*(cos(a)*r)+q.b.xyz*(sin(a)*r)+UP*HEAD_RISE;

    let vein=power(cos(TAU*(4.5*t-1.5*abs(x))),10.0);
    let c=q.colour*(0.8+0.24*t+0.06*x*x);
    return Sample(pos,vec2f(u,t),mix(c,PALE,0.75*exp(-12.0*abs(x))*(1.0-0.6*t)+0.16*vein*(1.0-0.5*abs(x))));
}

// Pods and flowers --------------------------------------------------------------------------

const POD_FLAT=0u;
const POD_SEEDS=1u;
const POD_BEND=2u;
const POD_BEAK=3u;
const POD_FULL=4u;

// A pod along `dir`, whose seeds show, with a beak at its tip. It bends away from `face`. `shape`
// is a table from `pod`.
fn pod(at:vec3f,dir:vec3f,face:vec3f,length:f32,r:f32,colour:vec3f,shape:u32) {
    crop_piece(POD,12u,8u,3u,FLOWER,true,Crop(vec4f(at,length),vec4f(dir,r),vec4f(face,0.0),vec4f(0.0),colour,f32(shape)));
}
fn pod_sample(q:Piece,row:u32,rows:u32,u:f32) -> Sample {
    let shape=u32(q.extra);
    let across=unit(cross(q.b.xyz,q.c.xyz));
    let normal=unit(cross(across,q.b.xyz));
    let beak=number(shape+POD_BEAK);
    let v=f32(row)/f32(rows);
    let s=min(1.0,v/(1.0-beak));
    let body=power(sin(PI*power(s,0.9)),number(shape+POD_FULL))*(1.0+0.1*cos(TAU*number(shape+POD_SEEDS)*s-PI));
    let r=q.b.w*max(select(0.2,1.26*(1.0-v)+0.03,v>1.0-beak),body);

    let middle=q.a.xyz+q.b.xyz*(q.a.w*v)+normal*(4.0*q.a.w*number(shape+POD_BEND)*v*(1.0-v));
    let a=TAU*u;
    let pos=middle+across*(cos(a)*r)+normal*(sin(a)*r*number(shape+POD_FLAT));
    return Sample(pos,vec2f(u,v),q.colour*(0.84+0.14*body+0.1*abs(cos(a))));
}

// A small open flower with five petals of the ribbon record `petal`, and a yellow middle.
fn blossom(at:vec3f,axis:vec3f,size:f32,colour:vec3f,petal:u32) {
    for(var i=0u;i<5u;i++) {
        blade(at,axis,around(axis,0.4*PI*f32(i)),size,0.36*size,0.16*size,0.09*size,colour,petal);
    }
    bead(at,axis,0.26*size,0.22*size,ink(0xefb537u),7u,4u);
}

// The points of all these surfaces ----------------------------------------------------------

fn crop_sample(q:Piece,row:u32,column:u32) -> Sample {
    let rows=q.data&255u;
    let u=f32(column)/f32((q.data>>8u)&255u);
    switch q.data>>24u {
        case CROP_STEM:{return stem_sample(q,row,rows,u);}
        case TENDRIL:{return tendril_sample(q,row,rows,u);}
        case PRODUCE:{return produce_sample(q,row,rows,u);}
        case HEAD_LEAF:{return head_leaf_sample(q,row,rows,u);}
        case POD:{return pod_sample(q,row,rows,u);}
        default:{return leaf_sample(q,row,rows,u);}
    }
}
