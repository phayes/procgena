// The surfaces that single layouts have for themselves, by number. The layout of each has the
// code that shapes it.
import package::flora_plan_data::{Piece, Sample};
import package::flora_plan_nettles::{nettle_leaf, nettle_calyx, nettle_lip};
import package::flora_plan_towers::fan_leaf;
import package::flora_plan_composites::painted_ray;
import package::flora_plan_rosettes::{lobed_leaf, ligule, ligule_band};
import package::flora_plan_vines::vine_leaf;
import package::flora_plan_compass::compass_sample;
import package::flora_plan_mist::heart_leaf;
import package::flora_plan_sunny::round_leaf;
import package::flora_plan_campions::{nettle_blade, bell};
import package::flora_plan_allotment::rhubarb_leaf;

const NETTLE_LEAF=1u;
const NETTLE_CALYX=2u;
const NETTLE_LIP=3u;
const FAN_LEAF=4u;
const PAINTED_RAY=5u;
const LOBED_LEAF=6u;
const LIGULE=7u;
const LIGULE_BAND=8u;
const VINE_LEAF=9u;
const COMPASS_LEAF=10u;
const HEART_LEAF=11u;
const ROUND_LEAF=12u;
const NETTLE_BLADE=13u;
const BELL=14u;
const RHUBARB_LEAF=15u;

fn own_sample(q:Piece,row:u32,column:u32) -> Sample {
    switch q.data>>24u {
        case NETTLE_LEAF:{return nettle_leaf(q,row,column);}
        case NETTLE_CALYX:{return nettle_calyx(q,row,column);}
        case NETTLE_LIP:{return nettle_lip(q,row,column);}
        case FAN_LEAF:{return fan_leaf(q,row,column);}
        case PAINTED_RAY:{return painted_ray(q,row,column);}
        case LOBED_LEAF:{return lobed_leaf(q,row,column);}
        case LIGULE:{return ligule(q,row,column);}
        case LIGULE_BAND:{return ligule_band(q,row,column);}
        case VINE_LEAF:{return vine_leaf(q,row,column);}
        case COMPASS_LEAF:{return compass_sample(q,row,column);}
        case HEART_LEAF:{return heart_leaf(q,row,column);}
        case ROUND_LEAF:{return round_leaf(q,row,column);}
        case NETTLE_BLADE:{return nettle_blade(q,row,column);}
        case BELL:{return bell(q,row,column);}
        case RHUBARB_LEAF:{return rhubarb_leaf(q,row,column);}
        default:{return Sample(q.a.xyz,vec2f(0.0),q.colour);}
    }
}
