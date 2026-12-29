// The surfaces that single layouts have for themselves, by number. The layout of each has the
// code that shapes it.
import package::flora_plan_data::{Piece, Sample};
import package::flora_plan_grass::{STRIP, strip_sample};
import package::flora_plan_tussock::{STRAP, STALK, JOINTED, SEED, TRUNK, tussock_sample};
import package::flora_plan_spires::{SPIRE_LEAF, SPIRE_BELL, spire_leaf, spire_bell};
import package::flora_plan_bulbs::{LILY_TEPAL, SNOW_TEPAL, BULB_BELL, MAY_LEAF, IRIS_FALL, bulb_sample};
import package::flora_plan_orchids::{PATTERNED, patterned};
import package::flora_plan_glades::{LOBED_FAN, GLADE_PETAL, SPUR, PASQUE_TEPAL, glade_sample};
import package::flora_plan_woodland::{VIOLET_LEAF, PARIS_LEAF, VINCA_PETAL, woodland_sample};
import package::flora_plan_fields::{RIBBED_LEAF, SCABIOUS_LIP, field_sample};
import package::flora_plan_ponds::{LILY_PAD, lily_pad};
import package::flora_plan_thicket::{SCRUB_LEAF, scrub_leaf_sample};
import package::flora_plan_cacti::{PLEATED, PAD, COMB, cactus_sample};
import package::flora_plan_succulents::{ROSETTE_LEAF, STONE, rosette_leaf, stone_leaf};
import package::flora_plan_herb::{FIRST_HERB, LAST_HERB, herb_sample};
import package::flora_plan_growth::{FIRST_GROWTH, LAST_GROWTH, growth_sample};
import package::flora_plan_flesh::{LAMINA, PULP_LEAF, flesh_sample};
import package::flora_plan_crop_parts::{FIRST_CROP, LAST_CROP, crop_sample};
import package::flora_plan_lilies::{DISH, KEELED, SPINE, STARLET, lily_sample};
import package::flora_plan_alpines::{WOOL_LOBE, MAT, FELT_BRACT, TUBER, alpine_sample};
import package::flora_plan_fronds::{LEAFLET, RIB, CROZIER, STUMP, KIDNEY_BLADE, frond_sample};
import package::flora_plan_flax::{SWORD, BLADE, TUBE, flax_sample};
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
import package::flora_plan_dated_woods::blood_leaf;
import package::flora_plan_dated_herbs::folded_leaf;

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
const BLOOD_LEAF=240u;
const FOLDED_LEAF=241u;

fn own_sample(q:Piece,row:u32,column:u32) -> Sample {
    let surface=q.data>>24u;
    if surface>=FIRST_HERB && surface<=LAST_HERB {return herb_sample(q,row,column);}
    if surface>=FIRST_GROWTH && surface<=LAST_GROWTH {return growth_sample(q,row,column);}
    if surface>=FIRST_CROP && surface<=LAST_CROP {return crop_sample(q,row,column);}
    if surface==LAMINA || surface==PULP_LEAF {return flesh_sample(q,row,column);}
    switch surface {
        case DISH,KEELED,SPINE,STARLET:{return lily_sample(q,row,column);}
        case WOOL_LOBE,MAT,FELT_BRACT,TUBER:{return alpine_sample(q,row,column);}
        case LEAFLET,RIB,CROZIER,STUMP,KIDNEY_BLADE:{return frond_sample(q,row,column);}
        case SWORD,BLADE,TUBE:{return flax_sample(q,row,column);}
        case NETTLE_LEAF:{return nettle_leaf(q,row,column);}
        case NETTLE_CALYX:{return nettle_calyx(q,row,column);}
        case NETTLE_LIP:{return nettle_lip(q,row,column);}
        case STRIP:{return strip_sample(q,row,column);}
        case STRAP,STALK,JOINTED,SEED,TRUNK:{return tussock_sample(q,row,column);}
        case SPIRE_LEAF:{return spire_leaf(q,row,column);}
        case SPIRE_BELL:{return spire_bell(q,row,column);}
        case LILY_TEPAL,SNOW_TEPAL,BULB_BELL,MAY_LEAF,IRIS_FALL:{return bulb_sample(q,row,column);}
        case PATTERNED:{return patterned(q,row,column);}
        case LOBED_FAN,GLADE_PETAL,SPUR,PASQUE_TEPAL:{return glade_sample(q,row,column);}
        case VIOLET_LEAF,PARIS_LEAF,VINCA_PETAL:{return woodland_sample(q,row,column);}
        case RIBBED_LEAF,SCABIOUS_LIP:{return field_sample(q,row,column);}
        case LILY_PAD:{return lily_pad(q,row,column);}
        case PLEATED,PAD,COMB:{return cactus_sample(q,row,column);}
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
        case ROSETTE_LEAF:{return rosette_leaf(q,row,column);}
        case STONE:{return stone_leaf(q,row,column);}
        case SCRUB_LEAF:{return scrub_leaf_sample(q,row,column);}
        case BLOOD_LEAF:{return blood_leaf(q,row,column);}
        case FOLDED_LEAF:{return folded_leaf(q,row,column);}
        default:{return Sample(q.a.xyz,vec2f(0.0),q.colour);}
    }
}
