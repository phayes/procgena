// What the layouts of planned plants draw with: tubes, beads, blades, and surfaces of their
// own. Each notes down one piece. The names and the order of the numbers are those of
// ProcThreeTree 2.31.0, plants/surfaces.js. See flora/LICENSE-TreeGen.
//
// A layout is one way to build a plant, such as `flora_plan_nettles`. Its numbers, its colours
// and the shapes of its blades come from the plan of the species, see
// `procgena_flora::plan::Layout`. Lengths are fractions of the plant's height.
import package::flora_common::p;
import package::surface::{PI, UP, unit};
import package::flora_plan_data as d;
import package::flora_plan_data::{word, number, colour_at, state, rand, around, Piece, stems};
import package::flora_plants_plan::{put, next, limb, straight, attach, STEM, BLADE, FLOWER, FLOWER_STALK, TAU, TURN};

// Shapes of a bead, as in `flora_plan_surfaces`. `BALL` is plain.
const BALL=0u;
const CONE=1u;
const RIBBED=2u;
const PEAR=3u;
const LEMON=4u;
const ALMOND=5u;

// Whether a number of the plan that stands for yes or no is yes.
fn on(at:u32) -> bool {return number(at)!=0.0;}
fn count_at(at:u32) -> u32 {return u32(number(at));}
fn flag(bit:u32) -> bool {return (word(d::PLANT_FLAGS)&bit)!=0u;}
fn buds() -> bool {return flag(d::IN_BUD);}
fn ripe() -> bool {return flag(d::RIPE);}
fn dry() -> bool {return flag(d::DRY);}
// Whether the flowers have fallen, and left fruit or empty husks.
fn gone_over() -> bool {return ripe() || dry();}
fn fade() -> f32 {return number(d::PLANT_FADE);}
fn sparse() -> bool {return flag(d::SPARSE);}
fn peak() -> bool {return flag(d::PEAK);}
// How far the wind moves the tip of a stem, as a fraction of the height. `wind` is the plan's
// own number, for layouts where it doesn't depend on the spread.
fn drift() -> f32 {return wind()*p.spread;}
fn wind() -> f32 {return number(d::PLANT_DRIFT);}

fn leaf_colour() -> vec3f {return colour_at(d::PLANT_LEAF_COLOUR);}
fn petal_colour() -> vec3f {return colour_at(d::PLANT_PETAL_COLOUR);}
fn core_colour() -> vec3f {return colour_at(d::PLANT_CORE_COLOUR);}

// The direction at the angle `a` around the upright axis.
fn radial(a:f32) -> vec3f {return around(UP,a);}
// The point `at` moved by `reach` along `dir` and by `rise` upwards.
fn shift(at:vec3f,dir:vec3f,reach:f32,rise:f32) -> vec3f {return at+dir*reach+UP*rise;}
// The point `at` moved by `reach` in the level direction at the angle `a`, and by `rise` upwards.
fn beside(at:vec3f,a:f32,reach:f32,rise:f32) -> vec3f {return shift(at,radial(a),reach,rise);}
// The direction `v` turned by the angle `a` around a unit axis.
fn turned(v:vec3f,axis:vec3f,a:f32) -> vec3f {
    return v*cos(a)+cross(axis,v)*sin(a)+axis*(dot(axis,v)*(1.0-cos(a)));
}
// The part of a direction that is at right angles to `axis`, as a unit vector.
fn flattened(v:vec3f,axis:vec3f) -> vec3f {return unit(v-axis*dot(v,axis));}
// Powers of numbers that aren't negative.
fn power(x:f32,n:f32) -> f32 {return pow(max(x,0.0),n);}

fn tube(a:vec3f,b:vec3f,r0:f32,r1:f32,colour:vec3f,sides:u32) {
    straight(a,b,r0,r1,colour,sides,STEM);
}
fn bead(at:vec3f,axis:vec3f,width:f32,height:f32,colour:vec3f,sides:u32,rows:u32) {
    bead_as(at,axis,width,height,colour,sides,rows,BALL);
}
fn bead_as(at:vec3f,axis:vec3f,width:f32,height:f32,colour:vec3f,sides:u32,rows:u32,shape:u32) {
    put(Piece(vec4f(at,width),vec4f(axis,height),vec4f(0.0),vec4f(0.0),colour,sides|(rows<<8u)|(shape<<16u),
        d::BEAD,limb,FLOWER,0u,vec3f(0.0),0.0));
}
// The seeds of a flower that is over: a ring of `count` beads around `axis`, which point along
// it. `reach` is the radius of the ring.
fn seed_ring(at:vec3f,axis:vec3f,count:u32,reach:f32,width:f32,height:f32,colour:vec3f,shape:u32) {
    for(var k=0u;k<count;k++) {
        bead_as(at+around(axis,f32(k)*TAU/f32(count))*reach,axis,width,height,colour,5u,3u,shape);
    }
}

// How a single blade differs from others of its shape.
struct Whim {
    // Where its ripples start, and how far it is twisted.
    phase:f32, torsion:f32,
    // Its tip has the colour `tip` if this is set.
    tipped:bool, tip:vec3f,
}
// A leaf or petal. `shape` is a ribbon record, `width` is half the width in the middle, and
// `axis` points to its upper side.
fn blade(at:vec3f,axis:vec3f,dir:vec3f,length:f32,width:f32,rise:f32,arch:f32,colour:vec3f,shape:u32) {
    blade_with(at,axis,dir,length,width,rise,arch,colour,shape,Whim(0.0,0.0,false,vec3f(0.0)));
}
fn blade_twisted(at:vec3f,axis:vec3f,dir:vec3f,length:f32,width:f32,rise:f32,arch:f32,colour:vec3f,shape:u32,torsion:f32) {
    blade_with(at,axis,dir,length,width,rise,arch,colour,shape,Whim(0.0,torsion,false,vec3f(0.0)));
}
fn blade_tipped(at:vec3f,axis:vec3f,dir:vec3f,length:f32,width:f32,rise:f32,arch:f32,colour:vec3f,shape:u32,tip:vec3f) {
    blade_with(at,axis,dir,length,width,rise,arch,colour,shape,Whim(0.0,0.0,true,tip));
}
fn blade_with(at:vec3f,axis:vec3f,dir:vec3f,length:f32,width:f32,rise:f32,arch:f32,colour:vec3f,shape:u32,whim:Whim) {
    let class_of=select(BLADE,FLOWER,word(shape+d::RIBBON_PANEL)!=0u);
    put(Piece(vec4f(at,length),vec4f(dir,width),vec4f(axis,rise),vec4f(arch,whim.torsion,whim.phase,f32(whim.tipped)),
        colour,shape,d::RIBBON,limb,class_of,0u,whim.tip,0.0));
}

// A surface that `flora_plan_own` draws. `petal` picks its material: petal or leaf tissue. The
// other numbers mean what its code says.
struct Own {a:vec4f, b:vec4f, c:vec4f, d:vec4f, colour:vec3f, tip:vec3f, extra:f32}
fn own(surface:u32,rows:u32,cols:u32,petal:bool,o:Own) {own_in(surface,rows,cols,select(0u,1u,petal),o);}
// The same with any of the four materials: leaf tissue, petal, spotted petal, and plain.
fn own_in(surface:u32,rows:u32,cols:u32,panel:u32,o:Own) {
    put(Piece(o.a,o.b,o.c,o.d,o.colour,rows|(cols<<8u)|(panel<<16u)|(surface<<24u),
        d::OWN,limb,select(BLADE,FLOWER,panel>0u),0u,o.tip,o.extra));
}

// Starts a plant. Returns the number of its stems.
fn begin_layout() -> u32 {
    state=p.seed;
    next=0u;
    return word(d::PLANT_STEMS);
}
// Starts the stem `i`, which bends as one with everything on it.
fn begin_stem(i:u32,foot:vec3f,tip:vec3f) {
    limb=i;
    attach(foot,tip);
}
fn end_layout() {stems.pieces=next;}
