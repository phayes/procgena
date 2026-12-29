// What the plants of `flora_plan_dated_herbs` know about their day of the year, and what is left
// of them from the year before. After ProcThreeTree 2.31.0, plants/herb.js. See
// flora/LICENSE-TreeGen.
import package::flora_common::p;
import package::surface::UP;
import package::flora_plan_data as d;
import package::flora_plan_data::{word, number, colour_at, rand, ray};
import package::flora_plan_brush::{tube, blade, count_at, on, leaf_colour};
import package::flora_plan_herb::ink;
import package::flora_plan_herb_heads::{golden, tall, twig};
import package::flora_plan_values::herbs as n;

// The habits of `flora_plan_herbs`, in the order of plan-herbs.mjs.
const TUFT=1u;
const GINGER=4u;
const MARSH=6u;
// Forms that differ here.
const JUNE=4u;
const PAD=0u;

fn day() -> f32 {return number(n::DAY);}
// How far flowers are open, from 0 to 1.
fn opened() -> f32 {return number(n::OPENED);}
fn is_open() -> bool {return opened()>0.0;}
fn budding() -> bool {return on(n::BUDDING);}
fn resting() -> bool {return on(n::RESTING);}
// Whether there are buds, flowers or seed heads.
fn showing() -> bool {return budding() || is_open() || on(n::SEEDED);}
// Whether there are only seed heads.
fn spent() -> bool {return !is_open() && on(n::SEEDED);}
// Whether the plant has died back and lost its leaves.
fn leafless() -> bool {return resting() && !on(n::EVERGREEN);}
// Whether this is a plant of open ground without open flowers. These have simpler heads then.
fn shut() -> bool {return on(n::OPEN_GROUND) && !is_open();}

// One metre of the plant as it stands today. Lengths are otherwise in metres on a plant of
// catalogue height, so short new shoots don't shrink what is measured with this.
fn metre() -> f32 {return tall()/p.height;}

// The first leaves of a tickseed.
fn grow_first_leaves() {
    let size=min(1.0,p.height/0.28)*metre();
    for(var i=0u;i<18u;i++) {
        let k=0.003*f32(i);
        blade(vec3f(0.0),UP,ray(golden(i)+number(n::START)),size*(0.08+k),size*0.016,size*(0.075-k),size*0.024,
            leaf_colour(),word(n::BASAL));
    }
}

// The leaves at the foot of a beardtongue, which turn red for the winter on some.
fn grow_winter_rosette() {
    let red=resting() && on(n::REDDENS);
    let size=metre()*select(1.0,1.6,red);
    var colour=ink(0x507b38u);
    if resting() {colour=ink(0x783946u);}
    if red {colour=ink(0x932745u);}
    for(var i=0u;i<16u;i++) {
        blade(vec3f(0.0),UP,ray(golden(i)+number(n::START)),size*(0.105+0.035*sin(f32(i))),size*select(0.024,0.036,red),
            size*select(0.025,0.05,red),size*0.014,colour*(0.85+0.025*f32(i)),word(n::BASIC));
    }
}

// What stays on the ground of a plant that dies back altogether. Some leave only a bulb or a
// rhizome below it.
fn grow_litter() {
    let size=metre();
    let dry=colour_at(n::DRY);
    let shape=word(n::BASIC);
    let pad=count_at(n::HABIT)==MARSH && count_at(n::FORM)==PAD;
    if pad || on(n::BULB) {
        let deep=select(-0.05,-0.08,pad)*size;
        let a=select(0.0,6.28*rand(),pad);
        blade(UP*deep,UP,ray(a),0.012*size,0.004*size,0.002*size,0.0,select(dry,ink(0x463626u),pad),shape);
        return;
    }
    for(var i=0u;i<9u;i++) {
        blade(vec3f(0.0),UP,ray(golden(i)),(0.045+0.04*rand())*size,0.009*size,0.024*size,0.018*size,dry,shape);
    }
}

// Last year's stems: short stubble after a cut, or else dead leaves and stems.
fn grow_old_stems(cut:bool) {
    let size=metre();
    let tuft=count_at(n::HABIT)==TUFT;
    let left=number(select(n::THATCH,n::STUBBLE,cut));
    let most=select(select(7.0,14.0,cut),select(164.0,176.0,cut),tuft);
    let dry=select(colour_at(n::DRY),ink(0xc5a575u),cut);
    let start=number(n::START);
    let width=select(0.046,min(0.115,0.12*tall()),tuft);
    for(var i=0u;i<u32(ceil(most*left));i++) {
        let out=ray(golden(i)+start);
        let f=sqrt(fract(0.618*f32(i)));
        let base=out*(f*width);
        var rise=tall()*left*(0.8-0.5*f);
        var reach=tall()*(0.05+0.18*f)*sqrt(left);
        if cut {
            rise=0.043+0.039*(1.0-f)+0.018*sin(f32(i)*13.0+start);
            reach=0.024;
        }
        if !tuft {
            tube(base*size,(base+out*reach+UP*rise)*size,0.003*size,0.002*size,dry,4u);
            continue;
        }
        let long=length(vec2f(reach,rise))*select(0.25+0.38*f,0.2+0.36*f,cut);
        blade(base*size,UP,out,long*size,0.0024*size,rise*size,select(0.44*rise,0.0,cut)*size,dry,word(n::STUB));
    }
}

// The scales of the buds that wait in the middle of cut stems.
fn grow_bud_scales() {
    let size=metre();
    let width=select(0.032,0.068,count_at(n::HABIT)==TUFT);
    for(var i=0u;i<17u;i++) {
        let out=ray(golden(i)+number(n::START));
        let f=sqrt(f32(i)/17.0);
        blade(out*(f*width*size),UP,out,0.03*size,0.009*size,(0.052-0.022*f)*size,0.012*size,
            select(ink(0x938544u),ink(0x755533u),i%3u!=0u),word(n::SCALE));
    }
}

// Draws what is there besides the shoots of this year. Returns true if there are none of these.
fn grow_remains() -> bool {
    if on(n::ROSETTED) && on(n::RINGED) {
        grow_first_leaves();
        return true;
    }
    let cut=on(n::STUBBLE);
    if on(n::CAPSULES) {
        grow_winter_rosette();
        if resting() && cut {return true;}
    }
    let gone=on(n::COLLAPSES) && (on(n::OPEN_GROUND) || on(n::WOODLAND));
    if resting() && (gone || (on(n::BULB) && !showing())) {
        grow_litter();
        return true;
    }
    let june=count_at(n::HABIT)==TUFT && count_at(n::FORM)==JUNE;
    if cut || (on(n::THATCH) && !resting() && !june) {grow_old_stems(cut);}
    if cut && resting() {
        grow_bud_scales();
        return true;
    }
    return false;
}
