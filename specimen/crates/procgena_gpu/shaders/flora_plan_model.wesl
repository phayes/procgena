// What the shaders of plants with a layout of their own have in common: the measurements in the
// plan, and functions that put down one piece each. Lengths are fractions of the plant's
// height. After ProcThreeTree 2.31.0, plants/surfaces.js. See flora/LICENSE-TreeGen.
//
// Call `begin_model` first and `end_model` last. Between them, set `limb` before the pieces of
// each stem, leaf or flower head that bends as one.
import package::flora_common::p;
import package::surface::{UP, unit};
import package::flora_plan_data as d;
import package::flora_plan_data::{word, number, colour_at, state, around, Piece, stems};
import package::flora_plants_plan::{next, limb, put, straight, ribbon};

// Values of `MODEL_VARIANT`.
const SPARSE=1u;
const LUSH=2u;
const DRY=3u;
const SHORT=5u;
const SEEDED=6u;
const WINDSWEPT=7u;
const BUDS=8u;
const PEAK=9u;
const FADED=10u;
const YOUNG=11u;
const RIPE=12u;

var<private> model:u32;
fn begin_model() {
    state=p.seed;
    next=0u;
    limb=0u;
    model=word(d::PLANT_MODEL);
}
fn end_model() {stems.pieces=next;}

fn form() -> u32 {return word(model+d::MODEL_FORM);}
fn variant() -> u32 {return word(model+d::MODEL_VARIANT);}
fn stem_count() -> u32 {return word(model+d::MODEL_STEMS);}
fn head_count() -> u32 {return word(model+d::MODEL_HEADS);}
// How far the plant has turned to straw.
fn faded() -> f32 {return number(d::PLANT_FADE);}

fn leaf_colour() -> vec3f {return colour_at(model+d::MODEL_LEAF);}
fn tip_colour() -> vec3f {return colour_at(model+d::MODEL_TIPS);}
// Entry `i` of the lists in the plan.
fn measure(i:u32) -> f32 {return number(word(model+d::MODEL_NUMBERS)+i);}
fn hue(i:u32) -> vec3f {return colour_at(word(model+d::MODEL_COLOURS)+3u*i);}
fn outline(i:u32) -> u32 {return word(word(model+d::MODEL_RIBBONS)+i);}

// The level direction at the angle `a`.
fn way(a:f32) -> vec3f {return around(UP,a);}

// Pieces -----------------------------------------------------------------------------------

// A straight tube from `a` to `b`.
fn rod(a:vec3f,b:vec3f,r0:f32,r1:f32,colour:vec3f,sides:u32,class_of:u32) {
    straight(a,b,r0,r1,colour,sides,class_of);
}

// A leaf or petal with the outline `shape`, an entry of the plan's ribbons. It reaches `length`
// along `dir` while it rises by `rise` along `axis`. Its middle is `arch` higher than that.
fn blade(base:vec3f,axis:vec3f,dir:vec3f,length:f32,width:f32,rise:f32,arch:f32,twist:f32,phase:f32,
    colour:vec3f,shape:u32,class_of:u32) {
    ribbon(base,dir,axis,length,width,rise,arch,twist,phase,colour,outline(shape),class_of);
}

// An egg with the radius `width` that is twice as long as `height`. `kind` is one of `BEAD_`.
fn bead(at:vec3f,axis:vec3f,width:f32,height:f32,colour:vec3f,sides:u32,rows:u32,kind:u32,class_of:u32) {
    put(Piece(vec4f(at,width),vec4f(axis,height),vec4f(0.0),vec4f(0.0),colour,sides|(rows<<8u)|(kind<<16u),
        d::BEAD,limb,class_of,0u));
}

// Flat ribbons through two or three points, each with half the width there.
fn strip2(a:vec3f,b:vec3f,wa:f32,wb:f32,across:vec3f,colour:vec3f,class_of:u32) {
    put(Piece(vec4f(a,wa),vec4f(b,wb),vec4f(0.0),vec4f(across,0.0),colour,2u,d::STRIP,limb,class_of,0u));
}
fn strip3(a:vec3f,b:vec3f,c:vec3f,wa:f32,wb:f32,wc:f32,across:vec3f,colour:vec3f,class_of:u32) {
    put(Piece(vec4f(a,wa),vec4f(b,wb),vec4f(c,wc),vec4f(across,0.0),colour,3u,d::STRIP,limb,class_of,0u));
}

// Measurements ------------------------------------------------------------------------------

// The first entries of the numbers of a grass. The height is that of the species catalogue, for
// lengths that are given in metres. The numbers of each layout follow.
const GRASS_SIZE=0u;
const GRASS_RISE=1u;
const GRASS_ARCH=2u;
const GRASS_PANICLE=3u;
const GRASS_HEIGHT=4u;
const GRASS_OWN=5u;
// The same for plants with single stems.
const FLOWER_COUNT=0u;
const FLOWER_SIZE=1u;
const FLOWER_LEAF=2u;
const FLOWER_WIDTH=3u;
const FLOWER_STATURE=4u;
const FLOWER_HEIGHT=5u;
const FLOWER_OWN=6u;
