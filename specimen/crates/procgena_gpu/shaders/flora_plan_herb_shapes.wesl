// The shapes and markings of the leaves, petals and balls of single herbs, for
// `flora_plan_herb`. After ProcThreeTree 2.31.0, nature/new-zealand-alpine.js. See
// flora/LICENSE-TreeGen.
import package::surface::PI;
import package::flora_plan_brush::power;
import package::flora_plan_herb::{ink, felt, BARK, LEAF, PETAL};

struct Shape {
    rows:u32, cols:u32, material:u32,
    // Where it is widest, how wide it is at the foot as a fraction of that, and how blunt the tip
    // is: 0.4 is round, and 1 is pointed.
    widest:f32, narrow:f32, tip:f32,
    // How the margins rise: with the square of the distance from the middle, and evenly.
    cup:f32, fold:f32,
    // How far the corners at the foot sweep back, and how close to the margin that starts.
    back:f32, corner:f32,
    // Height and number of the ripples along the margin.
    wave:f32, waves:f32,
    // How deep the teeth are, and how close to the margin they start.
    tooth:f32, bite:f32,
    // Brightness at the foot and at the tip, and how much paler the rib in the middle is.
    light:vec2f, rib:f32,
}

const BRACT=0u;
const BRACT_LONG=1u;
const BRACT_FULL=2u;
const SEPAL=3u;
const SEPAL_POINTED=4u;
const SEPAL_TINY=5u;
const SEPAL_BLUNT=6u;
const COLLAR=7u;
const CUP_PETAL=8u;
const CUP_PETAL_BACK=9u;
const RIBBED_LEAF=10u;
const STRAP=11u;
const TEPAL=12u;
const AMBER_BLADE=13u;
const IRIS_PETAL=14u;
const IRIS_SEPAL=15u;
const GROOVED_STRAP=16u;
const SATIN=17u;
const SATIN_BACK=18u;
const STALK_SCALE=19u;
const PLEATED=20u;
const BRONZE_LEAF=21u;
const BRONZE_PAIR=22u;
const GENTIAN_PETAL=23u;
const SCALLOPED=24u;
const LOWER_LIP=25u;
const UPPER_LIP=26u;
const RIMMED_LEAF=27u;
const SCALY=28u;
const WOOLLY=29u;

fn leaf(rows:u32,cols:u32) -> Shape {
    return Shape(rows,cols,LEAF,0.55,0.2,0.6,0.2,0.0,0.0,1.4,0.0,3.0,0.0,4.0,vec2f(0.8,1.06),0.16);
}
fn sepal(rows:u32,tip:f32) -> Shape {
    var s=leaf(rows,2u);
    s.material=BARK;
    s.tip=tip;
    s.rib=0.0;
    return s;
}
fn petal(rows:u32,cols:u32,narrow:f32,widest:f32,tip:f32,cup:f32,light:vec2f) -> Shape {
    var s=leaf(rows,cols);
    s.material=PETAL;
    s.narrow=narrow;
    s.widest=widest;
    s.tip=tip;
    s.cup=cup;
    s.light=light;
    s.rib=0.0;
    return s;
}
// A strap that is folded along its middle.
fn strap(rows:u32,cols:u32,narrow:f32,widest:f32,tip:f32,fold:f32) -> Shape {
    var s=leaf(rows,cols);
    s.narrow=narrow;
    s.widest=widest;
    s.tip=tip;
    s.cup=0.0;
    s.fold=fold;
    return s;
}

fn shape_of(id:u32) -> Shape {
    switch id {
        case BRACT:{return leaf(3u,2u);}
        case BRACT_LONG:{var s=leaf(4u,2u); s.tip=0.9; return s;}
        case BRACT_FULL:{var s=leaf(6u,4u); s.tip=0.8; return s;}
        case SEPAL:{return sepal(3u,0.6);}
        case SEPAL_POINTED:{return sepal(3u,1.0);}
        case SEPAL_TINY:{return sepal(2u,1.0);}
        case SEPAL_BLUNT:{return sepal(3u,0.8);}
        case COLLAR:{var s=leaf(9u,4u); s.narrow=0.5; s.widest=0.6; s.tip=0.45; s.tooth=0.2; s.cup=0.25; return s;}
        case CUP_PETAL:{return petal(8u,4u,0.2,0.7,0.46,0.2,vec2f(0.97,1.06));}
        case CUP_PETAL_BACK:{return petal(8u,4u,0.2,0.7,0.46,0.2,vec2f(0.96,1.04));}
        case RIBBED_LEAF:{
            var s=strap(14u,44u,0.66,0.36,0.66,0.22);
            s.cup=0.12; s.back=0.24; s.corner=2.0; s.wave=0.07; s.waves=1.4; s.light=vec2f(0.86,1.04); s.rib=0.0;
            return s;
        }
        case STRAP:{var s=strap(12u,4u,0.5,0.52,0.85,0.3); s.wave=0.12; s.waves=1.6; s.rib=0.22; return s;}
        case TEPAL:{var s=petal(5u,2u,0.4,0.45,0.9,0.2,vec2f(0.95,1.06)); s.fold=0.15; return s;}
        case AMBER_BLADE:{var s=strap(8u,2u,0.8,0.3,1.1,0.5); s.rib=0.0; return s;}
        case IRIS_PETAL:{return petal(5u,4u,0.25,0.62,0.45,0.25,vec2f(0.97,1.06));}
        case IRIS_SEPAL:{return petal(3u,2u,0.25,0.62,0.45,0.25,vec2f(0.97,1.06));}
        case GROOVED_STRAP:{var s=strap(12u,6u,0.95,0.2,1.0,0.42); s.light=vec2f(0.84,1.08); s.rib=0.2; return s;}
        case SATIN:{var s=strap(9u,8u,0.72,0.46,0.86,0.3); s.light=vec2f(0.94,1.1); s.rib=0.0; return s;}
        case SATIN_BACK:{var s=strap(9u,2u,0.72,0.46,0.86,0.3); s.light=vec2f(0.98,1.08); s.rib=0.0; return s;}
        case STALK_SCALE:{var s=leaf(4u,2u); s.narrow=0.8; s.tip=1.0; return s;}
        case PLEATED:{
            var s=strap(13u,60u,0.3,0.62,0.5,0.1);
            s.cup=0.05; s.wave=0.09; s.waves=1.5; s.light=vec2f(0.9,1.06); s.rib=0.0;
            return s;
        }
        case BRONZE_LEAF:{return strap(8u,4u,0.42,0.62,0.72,0.3);}
        case BRONZE_PAIR:{return strap(6u,4u,0.75,0.4,0.85,0.34);}
        case GENTIAN_PETAL:{return petal(6u,4u,0.4,0.66,0.44,0.3,vec2f(0.96,1.05));}
        case SCALLOPED:{
            var s=strap(18u,8u,0.45,0.5,0.5,0.14);
            s.cup=0.08; s.back=0.05; s.tooth=0.08; s.bite=6.0; s.wave=0.02; s.rib=0.12;
            return s;
        }
        case LOWER_LIP,UPPER_LIP:{return petal(5u,4u,0.42,0.68,0.36,0.15,vec2f(0.98,1.06));}
        case RIMMED_LEAF:{var s=leaf(6u,4u); s.narrow=0.32; s.widest=0.7; s.tip=0.55; s.cup=0.25; return s;}
        case SCALY:{
            var s=sepal(7u,0.72);
            s.cols=4u; s.narrow=0.75; s.widest=0.42; s.cup=-0.35; s.light=vec2f(0.8,1.1);
            return s;
        }
        default:{
            var s=leaf(3u,2u);
            s.narrow=0.62; s.widest=0.6; s.tip=0.42; s.cup=0.3; s.light=vec2f(0.78,1.1); s.rib=0.0;
            return s;
        }
    }
}

// How far a ribbed leaf stands up between its veins, from 0 to 1.
fn crest(ribs:f32,x:f32) -> f32 {return abs(sin(0.5*ribs*PI*(x+1.0)));}
// The slanting folds of a quilted leaf.
fn quilt(t:f32,x:f32) -> f32 {return sin(PI*(t*9.0-2.2*abs(x)));}
fn odd_groove(x:f32) -> f32 {return f32(u32(round(4.0*(x+1.0)))%2u);}

// How far the surface stands off its smooth shape, in half widths.
fn relief(id:u32,t:f32,x:f32) -> f32 {
    switch id {
        case CUP_PETAL_BACK:{return -0.035;}
        case RIBBED_LEAF:{return 0.05*power(crest(11.0,x),0.7)*sqrt(max(0.0,sin(PI*min(1.0,t*1.02+0.03))));}
        case SATIN:{return 0.03*odd_groove(x);}
        case SATIN_BACK:{return -0.05;}
        case PLEATED:{return 0.05*crest(15.0,x)*power(sin(PI*min(1.0,t+0.03)),0.4);}
        case SCALLOPED:{return 0.045*quilt(t,x)*sqrt(max(0.0,1.0-abs(x)))*min(1.0,4.0*abs(x)+0.2);}
        default:{return 0.0;}
    }
}

// A soft shadow along the margin, which separates petals that overlap.
fn rimmed(t:f32,x:f32,c:vec3f) -> vec3f {return c*(1.0-0.17*x*x*x*x-0.1*(1.0-t)*(1.0-t)*(1.0-t));}
fn lipped(t:f32,x:f32,c:vec3f,most:f32) -> vec3f {
    return mix(rimmed(t,x,c),ink(0xf3d64au),max(0.0,most-2.4*t));
}

// The colour with its markings. `mark` is the colour that the plant gave for them.
fn paint(id:u32,t:f32,x:f32,c:vec3f,mark:vec3f,column:u32) -> vec3f {
    let edge=abs(x);
    switch id {
        case CUP_PETAL:{
            let shaded=rimmed(t,x,c)*(1.0-0.05*abs(sin(9.0*x))*(1.0-t));
            return mix(shaded,ink(0xf1ec7au),0.7*max(0.0,1.0-3.4*t));
        }
        case RIBBED_LEAF:{
            return mix(c,mark,select(0.0,0.6*(1.0-t),edge<0.03))*(0.72+0.36*power(crest(11.0,x),0.6));
        }
        // `mark.x` is how orange the blade is.
        case AMBER_BLADE:{return mix(c,ink(0xdc8a2cu),mark.x*(select(0.12,0.55,edge<0.1)+0.62*t*t*t));}
        case SATIN:{return mix(c,ink(0xdde3d6u),0.12+0.26*odd_groove(x)+select(0.0,0.5,edge>0.95));}
        case PLEATED:{
            let ridge=crest(15.0,x);
            return mix(c,mark,0.16*ridge+select(0.0,0.3,edge>0.96 || t==1.0))*(0.7+0.4*ridge);
        }
        case BRONZE_LEAF,BRONZE_PAIR:{return mix(c,ink(0x9a5a34u),0.12+0.35*x*x*x*x+0.45*t*t*t*t);}
        case GENTIAN_PETAL:{return mix(rimmed(t,x,c),ink(0xc4d768u),0.85*max(0.0,1.0-1.9*t));}
        case SCALLOPED:{return c*(0.94+0.16*quilt(t,x));}
        case LOWER_LIP:{return lipped(t,x,c,0.9);}
        case UPPER_LIP:{return lipped(t,x,c,0.55);}
        case RIMMED_LEAF:{return mix(c,felt(),select(0.0,0.5,edge>0.9 && t>0.3));}
        case SCALY:{
            // Dark veins and brown tips.
            let pale=mix(c,ink(0xe9d6b4u),0.6*max(0.0,1.0-2.0*t));
            var vein=select(0.06,0.4,edge>0.95);
            if edge<0.05 {vein=0.62;}
            return mix(pale,ink(0x3b211du),vein*min(1.0,2.0*t)+0.5*t*t*t*t);
        }
        default:{return c;}
    }
}

// Balls -------------------------------------------------------------------------------------

const PLAIN=0u;
const LILY_BUD=1u;
const CAPSULE=2u;
const FLUTED_BUD=3u;
const DARK_BASE=4u;
const FLOWER_SPIKE=5u;
const WARM_HEART=6u;
const KNOBBLY=7u;

// Its radius as a fraction of the usual one. `z` runs from -1 at the foot to 1 at the top.
fn ball_shape(id:u32,z:f32,a:f32) -> f32 {
    switch id {
        case CAPSULE:{return 1.0+0.08*cos(3.0*a);}
        case FLUTED_BUD:{return 1.0+0.08*cos(5.0*a);}
        case FLOWER_SPIKE:{return 1.0+0.2*sin(4.0*a+13.0*z);}
        case KNOBBLY:{return 1.0+0.12*cos(5.0*a+3.0*z);}
        default:{return 1.0;}
    }
}
fn ball_paint(id:u32,t:f32,a:f32,c:vec3f,mark:vec3f) -> vec3f {
    switch id {
        case LILY_BUD:{return mix(c*(0.95+0.06*t),mark,0.4*max(0.0,1.0-4.0*t));}
        case DARK_BASE:{return c*(0.68+0.5*t);}
        case FLOWER_SPIKE:{return c*(0.72+0.36*(0.5+0.5*sin(5.0*a+25.0*t))+0.1*t);}
        case WARM_HEART:{return mix(mark,c,saturate(2.4*t-0.5));}
        default:{return c*(0.79+0.31*t);}
    }
}
