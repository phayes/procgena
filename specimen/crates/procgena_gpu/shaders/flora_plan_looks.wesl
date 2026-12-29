// Markings and lobes of the leaves, petals, fruit and stalks that `flora_plan_growth` draws. Each
// has a number, its `look`, and 0 is a plain one. `looks` in flora/tools/plan-growth.mjs has the
// same numbers. After ProcThreeTree 2.31.0, nature/. See flora/LICENSE-TreeGen.
import package::flora_common::p;
import package::surface::{PI, UP, unit};
import package::flora_plan_brush::power;
import package::flora_plan_herb::ink;

const PLAIN=0u;

const WHITE=vec3f(1.0,0.955973,0.871367);

// Leaves and petals -------------------------------------------------------------------------

const PALE_VEINS=1u;
const DOMED=2u;
const PEBBLED=3u;
const CHEVRON=4u;
const SPINY=5u;
const EVEN=6u;
const DEEP=7u;
const MIDRIB=8u;
const THALLUS=9u;
const STRIPE=10u;
const CHANNELLED=11u;
const GILT_TIP=12u;
const FLUSHED=13u;
const EMBER=14u;
const GILDED=15u;
const RED_EDGE=16u;
const GILT_STRIPES=17u;
const SPOTTED=18u;
const SPOTTED_ALL=19u;
const DEEPENING=20u;
const BANDED=21u;
const RED_FOOT=22u;
const RINGED=23u;
const POWDER_BANDS=24u;
const LIGHTER=25u;
const RISING=26u;
const GLOWING=27u;
const BRIGHT=28u;
const CROTON=29u;
const PALE_RIB=30u;
const WAX_TIP=31u;
const TOOTHED_RIM=32u;
const SCALLOPED_RIM=33u;
const PALE_FOOT=34u;
const GOLDEN_FOOT=35u;
const BLOTCHED=36u;
const EYED=37u;
const DARK_MIDDLE=38u;
const REDDENED=39u;
const THORNY=40u;
const SILVER_RIM=41u;
const PALE_HEART=42u;
const SPLASHED=43u;
const ARUM=44u;
const FELTED=45u;
const KNOTTED=46u;

// The width of a leaf at `v` of its length, as a share of what its shape gives.
fn look_width(look:u32,v:f32) -> f32 {
    return 1.0;
}
// The same for a strap, at `x` across it.
fn look_rim(look:u32,t:f32,x:f32) -> f32 {
    if abs(x)<=0.9 {return 1.0;}
    switch look {
        // Every second of its nine rows stands out.
        case TOOTHED_RIM:{return 1.0+0.1*(floor(9.0*t+0.5)%2.0);}
        case SCALLOPED_RIM:{return 1.0+0.035*cos(32.0*PI*t);}
        case KNOTTED:{return 1.0+0.059*cos(22.0*PI*t);}
        default:{return 1.0;}
    }
}
// Its colour `c` with the markings at `t` of the way to the tip and `x` across, from -1 to 1.
// `mark` is the colour that the plant gave for them.
fn look_paint(look:u32,t:f32,x:f32,c:vec3f,mark:vec3f) -> vec3f {
    switch look {
        case PALE_VEINS:{return mix(c,mark,0.16*max(0.0,cos(24.0*t-7.0*abs(x))));}
        case DOMED:{return c*(1.0+0.07*cos(22.0*t-8.0*abs(x)));}
        case PEBBLED:{return mix(c,WHITE,0.1*(0.5+0.5*cos(40.0*t)*cos(17.0*x)));}
        case CHEVRON:{return mix(c,mark,max(0.0,1.0-9.0*abs(t-0.62+0.24*abs(x))));}
        case MIDRIB:{return c*select(1.0,1.35,abs(x)<0.04);}
        case STRIPE:{return mix(c,mark,select(0.0,0.455,abs(x)<0.061));}
        // A dark groove along the middle, and an edge in the marking's colour.
        case THALLUS:{return mix(c*(1.02-0.24*max(0.0,1.0-5.0*abs(x))),mark,0.4*power(abs(x),3.0));}
        // These two are the marking's colour all over.
        case EVEN:{return mark*(0.95+0.2*t);}
        case DEEP:{return mark*(0.86+0.25*t);}
        // Only the very edge is pale.
        case SPINY:{return mix(c,mark,select(0.0,0.55,abs(x)==1.0));}
        // Ribs along the leaf, which is brighter at its foot.
        case CHANNELLED:{return c*(0.97+0.062*cos(13.0*x)+0.17*(1.0-t));}
        // The marking's colour on the tip, along the margins, or on the outer half.
        case GILT_TIP:{return mix(c,mark,saturate(2.4*t-1.54));}
        case FLUSHED:{return mix(1.05*c,mark,0.55*saturate(2.2*t-1.25)+select(0.0,0.25,abs(x)>0.9));}
        case GILDED:{return mix(c,mark,0.75*saturate(1.8*t-0.8));}
        case RED_EDGE:{return mix(1.08*c,mark,select(0.15*t,0.4,abs(x)>0.9));}
        // Orange towards the tip, the more the higher the first number of `mark`.
        case EMBER:{return mix(1.08*c,ink(0xd9632au),0.35*t*mark.x);}
        // Stripes of the marking's colour along the petal, which join at its foot.
        case GILT_STRIPES:{
            return mix(c,mark,0.036+0.596*power(1.0-t,3.0)+0.243*power(cos(25.0*x+5.0*t),5.0));
        }
        // Spots on the half near the foot, or all over.
        case SPOTTED,SPOTTED_ALL:{
            let spot=sin(30.0*t+5.0*x)*sin(10.0*x-7.0*t)>0.5;
            return mix(c,mark,select(0.0,0.918,spot && (t<0.57 || look==SPOTTED_ALL)));
        }
        case DEEPENING:{return mix(c,mark,0.672*t);}
        // Bands across the leaf.
        case BANDED:{return mix(c,mark,select(0.014,0.517,cos(44.0*t+0.88*x)>0.498));}
        // Bands of silver powder with uneven edges. The first number of `mark` differs from leaf to
        // leaf.
        case POWDER_BANDS:{
            return mix(0.86*c,ink(0xe4ece6u),0.72*saturate(1.5*cos(31.42*t+0.7*sin(3.0*x+mark.x))+0.2));
        }
        case LIGHTER:{return c*(1.06+0.1*t);}
        case RISING:{return c*(0.86+0.24*t);}
        // These two are the marking's colour all over, and the first is orange at its foot.
        case GLOWING:{return mix(mark,ink(0xff7a3cu),0.22*(1.0-t))*(0.95+0.14*t-0.06*abs(x));}
        case BRIGHT:{return mark*(0.92+0.2*t);}
        // Bold side veins, midrib and edges in the marking's colour.
        case CROTON:{
            let edge=abs(x);
            let vein=power(cos((t-0.16*edge)*9.0*PI),2.0);
            return mix(1.05*c,mark,select(select(0.75*vein*(1.0-0.5*edge),0.55,edge>0.9),0.95,edge<0.05));
        }
        case PALE_RIB:{return c*select(1.0,1.3,abs(x)<0.05);}
        case WAX_TIP:{return mix(c,mark,0.35*power(abs(x),6.0))*(1.02+0.08*t);}
        case TOOTHED_RIM:{return mix(c,ink(0xc8b277u),select(0.0,0.35,abs(x)>0.9));}
        case SCALLOPED_RIM:{
            let green=1.05*mix(c,ink(0x5c9a3au),0.55);
            return mix(green,ink(0x3d4a22u),select(0.0,0.4,abs(x)<0.04));
        }
        // The marking's colour at the foot of a petal, across its lower half, or along its middle.
        case PALE_FOOT:{return mix(c,mark,max(0.0,0.9-1.25*t));}
        case GOLDEN_FOOT:{return mix(c,mark,max(0.0,0.8-1.7*t));}
        case BLOTCHED:{return mix(c,mark,select(0.0,0.85,t>0.1 && t<0.42 && abs(x)<0.8));}
        case DARK_MIDDLE:{return mix(c,mark,select(0.0,0.35*(1.0-t),abs(x)<0.4));}
        // The marking's colour grows stronger towards the margin and the tip.
        case REDDENED:{return mix(c,mark,0.24+0.56*max(power(abs(x),3.0),power(t,5.0)));}
        case THORNY:{return mix(c,mark,select(0.0,0.45,abs(x)==1.0));}
        case SILVER_RIM:{return mix(c,mark,0.55*power(abs(x),4.0));}
        case PALE_HEART:{return mix(c,mark,max(0.0,0.45-t)+select(0.0,0.15,abs(x)<0.2));}
        // Round pink freckles of many sizes between the green veins. The first two numbers of
        // `mark` differ from leaf to leaf. The third is the lower, the more of them there are.
        case SPLASHED:{
            let pink=mix(p.tip_colour,ink(0xffc2d6u),0.35);
            let along=33.0*(t+0.03*sin(9.0*x+mark.y));
            let across=10.0*(x+0.08*sin(11.0*t+mark.x));
            let spot=sin(along+mark.x)+sin(across-0.5*along+mark.y)+sin(mark.x+mark.y-across-0.5*along)
                +0.7*sin(7.0*t+3.0*x+mark.y);
            let vein=abs(x)<0.1 || abs(sin(16.0*t-5.5*abs(x)))<0.17;
            return mix(c,pink,select(select(0.1,0.92,spot>mark.z),0.05,vein));
        }
        // A broad midrib in the marking's colour, and faint side veins.
        case ARUM:{
            if abs(x)<0.09 {return mix(c,mark,0.75);}
            return c*(1.0+0.07*cos(40.0*t-14.0*abs(x)));
        }
        // Cream edges and a few cream spots.
        case KNOTTED:{
            let spot=sin(49.0*t+13.7*x)*cos(36.0*x+71.0*t)>0.67;
            return mix(c,ink(0xe0dcb9u),select(select(0.0,0.67,spot),0.65,abs(x)>0.93));
        }
        // Lighter edges and ribs along a woolly leaf.
        case FELTED:{return c*(1.0+0.2*power(abs(x),5.0)+0.15*power(abs(cos(13.0*x)),16.0));}
        // A yellow eye on a patch of the marking's colour.
        case EYED:{
            if abs(x)<0.2 && t>0.3 && t<0.7 {return ink(0xf3cf35u);}
            return mix(c,mark,select(0.0,0.62-0.4*abs(x),t<0.85));
        }
        case RED_FOOT:{return mix(c,mark,0.735*power(1.0-t,3.0));}
        // Lines of the marking's colour along a bract.
        case RINGED:{return select(1.1*c,mix(c,mark,0.72),abs(cos(7.0*x))<0.45);}
        default:{return c;}
    }
}

// Round parts -------------------------------------------------------------------------------

const DRUPELET=1u;
const STRAWBERRY=2u;
const STRIPED=3u;
const SHADED=4u;
const TUFT=5u;
const TAPERED=6u;
const LINT=7u;
const BLOOMY=8u;
const GLOSSY=9u;
const FLUTED=10u;
const MOSSY=11u;
const SWOLLEN=12u;
const CAPSULE=13u;
const COBBLE=14u;
const PEARL=15u;
const GROOVED=16u;
const PLEATED=17u;
const ONE_TONE=18u;
const BUD=19u;
const SPADIX=20u;
const FLOAT=21u;
const DROP=22u;
const FROSTED=23u;

// The radius of a ball at the angle `a` and the height `z`, from -1 to 1, as a share of the
// usual one. `mark` is the colour that the plant gave for its markings. For `LINT` and `COBBLE`
// it is a number that differs from ball to ball.
fn look_radius(look:u32,z:f32,a:f32,mark:vec3f) -> f32 {
    switch look {
        case STRAWBERRY:{return 0.9+0.36*z;}
        case FLUTED:{return (1.0+0.119*cos(10.0*a))*(1.0+0.19*z);}
        case MOSSY:{return 1.0-0.28*z;}
        // The swollen stems of orchids.
        case GROOVED:{return (1.0-0.32*z)*(1.0+0.05*cos(6.0*a));}
        case PLEATED:{return 1.0+0.06*cos(5.0*a);}
        case BUD:{return 1.0-0.35*z;}
        case FLOAT:{return 1.0-0.3*z;}
        case SWOLLEN:{return 1.0+0.15*z;}
        case CAPSULE:{return 1.0-0.25*z;}
        case COBBLE:{return 1.0+0.07*cos(2.0*a+mark.x)+0.05*cos(3.0*a-mark.x);}
        case TUFT:{return 1.0+0.12*z;}
        case TAPERED:{return 1.0-0.18*z;}
        case LINT:{return 1.0+0.12*sin(3.0*a+5.0*z+mark.x)+0.09*sin(5.0*a-11.0*z);}
        default:{return 1.0;}
    }
}
// Its colour at `t` of the way from its foot to its top.
fn look_skin(look:u32,t:f32,a:f32,c:vec3f,mark:vec3f) -> vec3f {
    switch look {
        case DRUPELET:{return mix(c*(0.82+0.3*t),mark,0.3*t*t);}
        case STRAWBERRY:{return c*(0.86+0.24*t);}
        // Veins that glow through a pale skin.
        case STRIPED:{return mix(c*(0.86+0.22*t),WHITE,select(0.0,0.28,cos(8.0*a)>0.5));}
        case SHADED:{return c*(0.75+0.4*t);}
        case ONE_TONE:{return c;}
        case DROP:{return c*(0.85+0.3*t);}
        case FROSTED:{return mix(c,mark,0.28*t)*(0.9+0.2*t);}
        // Packed flowers in ten rings, each turned against the next.
        case SPADIX:{return c*(1.02+0.1*cos(5.0*a+floor(10.0*t+0.5)*PI));}
        case GROOVED:{return c*(0.94+0.1*t+0.07*cos(6.0*a));}
        // One pale line from the foot to the top.
        case PEARL:{return mix(c,mark,select(0.0,0.4,cos(a)>0.9))*(0.94+0.1*t);}
        // Coils of old growth circle the knob, darker towards its foot.
        case COBBLE:{return c*(0.58+0.46*power(t,0.6)+0.045*cos(34.0*t+a));}
        case TUFT:{return c*(0.94+0.06*t);}
        case LINT:{return c*(0.9+0.1*t);}
        // Overlapping leaf tips that lose their green towards the top.
        case MOSSY:{return mix(c*(0.72+0.35*t),mark,0.75*t*t);}
        // A soft gleam on one side.
        case GLOSSY:{return mix(c,mark,0.35*power(cos(a),6.0)*sin(PI*t));}
        case BLOOMY:{return mix(c,mark,0.22*t)*(0.8+0.3*t);}
        default:{return c*(0.79+0.31*t);}
    }
}

// Stalks ------------------------------------------------------------------------------------

const CULM=1u;

// The colour of a stalk at `t` of its length and the angle `a` around it.
fn look_bark(look:u32,t:f32,a:f32,c:vec3f,mark:vec3f) -> vec3f {
    // A shiny cane, with stripes in the marking's colour.
    if look==CULM {return select(c,mark,cos(4.0*a)>0.7)*(0.86+0.15*t+0.09*cos(3.0*a+2.0*t));}
    return c*(0.78+0.26*t);
}
