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
import package::flora_plan_herb::{FIRST_HERB, LAST_HERB, herb_sample};
import package::flora_plan_lilies::{DISH, KEELED, SPINE, STARLET, lily_sample};
import package::flora_plan_alpines::{WOOL_LOBE, MAT, FELT_BRACT, TUBER, alpine_sample};
import package::flora_plan_fronds::{LEAFLET, RIB, CROZIER, STUMP, KIDNEY_BLADE, frond_sample};
import package::flora_plan_flax::{SWORD, BLADE, TUBE, flax_sample};
import package::flora_plan_nettles::{nettle_leaf, nettle_calyx, nettle_lip};

const NETTLE_LEAF=1u;
const NETTLE_CALYX=2u;
const NETTLE_LIP=3u;

fn own_sample(q:Piece,row:u32,column:u32) -> Sample {
    let surface=q.data>>24u;
    if surface>=FIRST_HERB && surface<=LAST_HERB {return herb_sample(q,row,column);}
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
        default:{return Sample(q.a.xyz,vec2f(0.0),q.colour);}
    }
}
