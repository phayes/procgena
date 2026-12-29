// How plants that are described by a plan pass from the host to the two stages that draw
// them. `flora_plants_plan` places every piece of the plant in one invocation, in the order
// in which ProcThreeTree draws random numbers. `flora_plan_surfaces` then turns the pieces
// into triangles, each on its own.
//
// `plan` holds the plan of one plant as words. `src/flora/plans.rs` writes it, and the
// constants below name the words of each kind of record. A pointer is the index of the first
// word of another record, and 0 stands for none. Colours are linear.
import package::flora_common::{p, rng};
import package::surface::{UP, unit};

@group(0) @binding(6) var<storage,read> plan:array<u32>;
@group(0) @binding(1) var<storage,read_write> pieces:array<Piece>;
@group(0) @binding(7) var<storage,read_write> stems:Stems;

fn word(at:u32) -> u32 {return plan[at];}
fn number(at:u32) -> f32 {return bitcast<f32>(plan[at]);}
fn numbers(at:u32) -> vec4f {return vec4f(number(at),number(at+1u),number(at+2u),number(at+3u));}
fn colour_at(at:u32) -> vec3f {return vec3f(number(at),number(at+1u),number(at+2u));}

// The plant, from word 0 on.
const PLANT_HEIGHT=0u;
const PLANT_SPREAD=1u;
const PLANT_STEMS=2u;
const PLANT_FLAGS=3u;
const PLANT_STATURE=4u;
const PLANT_UNEVEN=5u;
const PLANT_GIRTH=6u;
const PLANT_FINE=7u;
const PLANT_ROOT=8u;
const PLANT_SPLAY=9u;
const PLANT_BOW=10u;
const PLANT_CURL=11u;
const PLANT_WAVE=12u;
const PLANT_CREEP=13u;
const PLANT_ARCH=14u;
const PLANT_STEPS=15u;
const PLANT_SIDES=16u;
const PLANT_STERILE=17u;
const PLANT_STEM_COLOUR=18u;
const PLANT_PETAL_COLOUR=21u;
const PLANT_LEAF_COLOUR=24u;
const PLANT_BASAL=27u;
const PLANT_BASAL_COUNT=28u;
const PLANT_LEAVES=29u;
const PLANT_LEAVES_COUNT=30u;
const PLANT_ARMS=31u;
const PLANT_HEAD=32u;
const PLANT_ARM_HEAD=33u;
const PLANT_DRIFT=34u;
const PLANT_TIERS=35u;
const PLANT_CORE_COLOUR=36u;
const PLANT_FADE=39u;
const PLANT_HEADS=40u;
const PLANT_SHOOTS=41u;
// Bits of `PLANT_FLAGS`: all flowers are closed, leaves have a picture of their own, and
// drooping leaves come to rest on the ground. The next ones say that the plant is ripe, dried
// up, lush, which gives grasses more leaves and fewer flowers, sparse, or in full flower. The
// pieces of a `MEASURED` plant can have any size: the plant is scaled to its height at the end,
// and its texture has four quarters for the four materials instead of only the last one. A
// `STRETCHED` plant is placed with the spread of its species, and `stretched` widens and leans it.
const IN_BUD=1u;
const LEAF_PICTURE=2u;
const RESTS=4u;
const RIPE=8u;
const DRY=16u;
const LUSH=32u;
const SPARSE=64u;
const PEAK=128u;
const MEASURED=256u;
// The skin of a cactus takes most of its texture, and the four materials a strip above it.
const CACTUS=512u;
const STRETCHED=1024u;
// The plant is at its stage because of its day of the year.
const DATED=2048u;
// It is also dormant on that day.
const DORMANT=4096u;

const TIERS_N=0u;
const TIERS_SIZE=1u;
const TIERS_HEIGHT=2u;
const TIERS_PAIRS=3u;
const TIERS_GAP=4u;
const TIERS_FOOT=5u;
const TIERS_REACH=6u;
const TIERS_DARK=7u;
const TIERS_LEAF=8u;
const TIERS_LEAFY=9u;
const TIERS_ROSETTE=10u;
const TIERS_RUNNERS=11u;
const TIERS_SHOOTS=12u;
const TIERS_COLLAR=13u;
const TIERS_SIDE=14u;
const TIERS_FACING=15u;
// In the top tier, then in the others.
const TIERS_CLOSED=16u;
const TIERS_LIFT=18u;
const TIERS_FLOWER=20u;

const TIER_LEAF_LEN=0u;
const TIER_LEAF_WIDTH=1u;
const TIER_LEAF_PETIOLE=2u;
const TIER_LEAF_STAND=3u;
const TIER_LEAF_ARCH=4u;
const TIER_LEAF_SCALE=5u;
const TIER_LEAF_TAPER=6u;
const TIER_LEAF_GAIN=7u;
const TIER_LEAF_CORE=8u;
const TIER_LEAF_BLADE=9u;

const RIBBON_SHAPE=0u;
const RIBBON_FLARE=1u;
const RIBBON_FOLD=2u;
const RIBBON_RIPPLE=3u;
const RIBBON_SERRATION=4u;
const RIBBON_NOTCH=5u;
const RIBBON_ROWS=6u;
const RIBBON_COLS=7u;
const RIBBON_PANEL=8u;
const RIBBON_HAS_TIP=9u;
const RIBBON_TIP=10u;
const RIBBON_TEETH=13u;
const RIBBON_HAS_MARGIN=14u;
const RIBBON_MARGIN=15u;

const BASAL_N=0u;
const BASAL_CROWNS=1u;
const BASAL_FAN=2u;
const BASAL_RING=3u;
const BASAL_LIFT=4u;
const BASAL_LEAF=5u;
const BASAL_WORDS=6u;

const RANK_N=0u;
const RANK_WHORL=1u;
const RANK_FROM=2u;
const RANK_TO=3u;
const RANK_TAPER=4u;
const RANK_TWIST=5u;
const RANK_RANKED=6u;
const RANK_JITTER=7u;
const RANK_LEAF=8u;
const RANK_WORDS=9u;

const ARMS_N=0u;
const ARMS_FROM=1u;
const ARMS_TO=2u;
const ARMS_LEN=3u;
const ARMS_TAPER=4u;
const ARMS_RISE=5u;
const ARMS_PAIR=6u;
const ARMS_SIZE=7u;
const ARMS_LEAVES=8u;
const ARMS_LEAF=9u;

const LEAF_PETIOLE=0u;
const LEAF_UNEVEN=1u;
const LEAF_STAND=2u;
const LEAF_SCATTER=3u;
const LEAF_ARCH=4u;
const LEAF_GIRTH=5u;
const LEAF_STALK_COLOUR=6u;
const LEAF_FORM=9u;
const LEAF_LEN=10u;
const LEAF_PITCH=11u;
const LEAF_STIR=12u;
const LEAF_DROOP=13u;
const LEAF_ROLL=14u;
const LEAF_COLOUR=15u;
const LEAF_SHEET=18u;
const LEAF_WIDTH=19u;
const LEAF_LEAFLET=20u;
const LEAF_FAN=21u;
const LEAF_PAIRS=22u;
const LEAF_RANK=23u;
const LEAF_TERNATE=24u;
const LEAF_START=25u;
const LEAF_ANGLE=26u;
const LEAF_EVEN=27u;
const LEAF_BRANCH=28u;
const LEAF_INNER=29u;
const LEAF_RACHIS=30u;
const LEAF_RACHIS_COLOUR=31u;
const LEAF_STALK=34u;
// Values of `LEAF_FORM`.
const BLADE=0u;
const FAN=1u;
const COMPOUND=2u;

const SHEET_W=0u;
const SHEET_SHAPE=1u;
const SHEET_ROWS=2u;
const SHEET_COLS=3u;
const SHEET_FOLD=4u;
const SHEET_LOBES=5u;
const SHEET_DEPTH=6u;
const SHEET_SWEEP=7u;
const SHEET_TEETH=8u;
const SHEET_PANEL=9u;
const SHEET_RIPPLE=10u;
const SHEET_THICK=11u;
const SHEET_NOTCH=12u;
const SHEET_FRINGE=13u;
const SHEET_HAS_EDGE=14u;
const SHEET_EDGE=15u;
const SHEET_OUTLINE=18u;
const SHEET_POINTS=19u;
const SHEET_CUP=20u;
const SHEET_NERVE=21u;
const SHEET_PALMATE=22u;
const SHEET_WIDTH=23u;
const SHEET_WAVE=24u;
// The widest point of the outline, its lowest point and its height.
const SHEET_EXTENT=25u;
const SHEET_SHADE=28u;
const SHEET_SHADES=29u;

const SHADE_PATTERN=0u;
const SHADE_MIXES=1u;
const SHADE_COLOUR=2u;
const SHADE_RAMP=5u;
const SHADE_STRENGTH=9u;
const SHADE_LIMITS=10u;
const SHADE_SCALE=14u;
const SHADE_WORDS=18u;

const FLOWER_R=0u;
// The parts of an open flower and of a closed one: a pointer, their number, and how many
// random numbers they use.
const FLOWER_OPEN=1u;
const FLOWER_CLOSED=4u;

const HEAD_TYPE=0u;
const HEAD_N=1u;
const HEAD_ARMS=2u;
const HEAD_LEN=3u;
const HEAD_REACH=4u;
const HEAD_GIRTH=5u;
const HEAD_STALK_GIRTH=6u;
const HEAD_RISE=7u;
const HEAD_BUD_RISE=8u;
const HEAD_TILT=9u;
const HEAD_TILTED=10u;
const HEAD_FROM=11u;
const HEAD_WHORL=12u;
const HEAD_EVEN=13u;
const HEAD_ONE_SIDED=14u;
const HEAD_BUDS=15u;
const HEAD_CLOSED=16u;
const HEAD_TAPER=17u;
const HEAD_SHRINK=18u;
const HEAD_NOD=19u;
const HEAD_FACE=20u;
const HEAD_CROOK=21u;
const HEAD_LEAN=22u;
const HEAD_CROOK_COLOUR=23u;
const HEAD_COLOUR=26u;
const HEAD_STAGGER=29u;
const HEAD_DEPTH=30u;
const HEAD_LIFT=31u;
const HEAD_DOME=32u;
const HEAD_CLUSTER=33u;
const HEAD_BULGE=34u;
const HEAD_BULGES=35u;
const HEAD_LOW=36u;
const HEAD_PACK=37u;
const HEAD_LOOSE=38u;
const HEAD_SAG=39u;
const HEAD_UP=40u;
const HEAD_HUB=41u;
const HEAD_STALKLESS=42u;
const HEAD_BRACTS=43u;
const HEAD_BRACT=44u;
const HEAD_OPEN=45u;
const HEAD_FLAT=46u;
const HEAD_RADIATE=47u;
const HEAD_RADIATE_SHEET=48u;
const HEAD_STIR=49u;
const HEAD_FALL=50u;
const HEAD_BARE=51u;
const HEAD_STATIONS=52u;
const HEAD_STATIONS_COUNT=53u;
const HEAD_FLOWER=54u;

const PART_KIND=0u;
const PART_N=1u;
const PART_FRAME=2u;
const PART_ANGLE=3u;
const PART_STEP=4u;
const PART_SPREAD=5u;
const PART_OFFSET=6u;
const PART_SPAN=7u;
const PART_FLAT=8u;
// Numbers that differ between copies are pointers to the four factors of an `Amount`.
const PART_AT=9u;
const PART_LIFT=13u;
const PART_HAS_DIR=14u;
const PART_DIR=15u;
const PART_HAS_AXIS=19u;
const PART_AXIS=20u;
const PART_LEN=24u;
const PART_W=25u;
const PART_PITCH=26u;
const PART_DROOP=27u;
const PART_ROLL=28u;
const PART_RANDOM=29u;
// Each random factor is a smallest value and a range.
const PART_VARY_LIFT=30u;
const PART_VARY_LEN=32u;
const PART_VARY_TINT=34u;
const PART_STIR=36u;
const PART_CHANCE=37u;
const PART_SHEET=38u;
const PART_LIST=39u;
const PART_LIST_COUNT=40u;
const PART_RADII=41u;
const PART_SIDES=43u;
const PART_ROWS=44u;
const PART_PANEL=45u;
const PART_SHADE=46u;
const PART_SHADES=47u;
const PART_COLOUR=48u;
const PART_MIX=51u;
const PART_MIX_AMOUNT=54u;
const PART_END=56u;
const PART_ACCENT=59u;
const PART_ACCENT_COLOUR=60u;
const PART_PARTS=63u;
const PART_PARTS_COUNT=64u;
const PART_RISE=65u;
const PART_ARCH=66u;
const PART_LATE=67u;
const PART_CONE=68u;
const PART_WORDS=69u;
// Bits of `PART_RANDOM`: what each copy draws a random number for, in this order.
const RANDOM_CHANCE=1u;
const RANDOM_LIFT=2u;
const RANDOM_MIX=4u;
const RANDOM_LEN=8u;
const RANDOM_TINT=16u;
const RANDOM_STIR=32u;
// Repeats the numbers of the part before it, instead of drawing new ones.
const RANDOM_AGAIN=64u;

// One piece of the plant, with lengths in metres on a plant of catalogue height.
//
// STEM: the stem number `data`. a: radius at the foot, at the tip.
// TUBE: passes through the first points of a, b, c and d; their number, the sides and the
//   steps are the bytes of `data`. a.w and b.w: radius at the foot and at the tip.
// SHEET: the leaf or petal of the record `data`. a: where it starts, and its length. b: the
//   way it grows, and its width. c: its upper side, and its pitch. d: droop and roll.
// FLOWER: the record `data`. a: its middle, and the angle it is turned by. b: its axis, and
//   its radius. d.x: 1 if it is open. d.y: its own number, see `Spread::Own` of
//   `procgena_flora::plan`. `state` holds its random numbers.
// KNOB: a small ball. a: its middle, and its radius. b: its axis.
// SPATHE and HOOD: the two halves of a pulpit. a: its foot, and its size. b: the way it faces.
// RIBBON: a leaf of the ribbon record `data`. a: where it starts, and its length. b: the way
//   it grows, and its width. c: its upper side, and how far its tip rises. d: how high its
//   middle arches, how far it is twisted, and where its ripples start. d.w: 1 if it has the
//   colour `tip` at its tip.
// BEAD: a: its middle, and its radius. b: its axis, and half its length. The sides, the rows
//   and the shape, one of those of `flora_plan_brush`, are the bytes of `data`.
// OWN: a surface that one layout has for itself. The rows, the columns, the material and the
//   number of the surface in `flora_plan_own` are the bytes of `data`. More than 255 rows need
//   `rows_word`. A measured plant has nothing but these and leaves.
// LEAF: a toothed or lobed leaf of `flora_plan_leaves`, with the shape at `data`. a: where it
//   starts, and its size. b: the way it grows, and how far it bends over. c: its upper side,
//   and the way that its foot faces.
// Pieces of the kind 0 aren't drawn. They hold points of the piece before them.
struct Piece {
    a:vec4f, b:vec4f, c:vec4f, d:vec4f,
    colour:vec3f, data:u32,
    kind:u32,
    // The stem or basal leaf that carries the piece, which bends as one.
    limb:u32,
    // What the piece is, as a class of `flora_rig`.
    class_of:u32,
    state:u32,
    tip:vec3f, extra:f32,
}
// Set in the `data` of a `TUBE`, `BEAD` or `OWN` piece whose first and last column are one edge, so
// that its shading has no seam there.
const CLOSED=0x800000u;
// The material of a surface that shows the whole picture of a leaf, on plants with one. Only
// `FOLDED_LEAF` of `flora_plan_own` has it.
const PICTURE=4u;
// The number of rows of an `OWN` piece, which can have up to 8191. `rows_word` gives the bits of
// `data` for it. The high ones are above the material, which has two bits.
fn rows_word(rows:u32) -> u32 {return (rows&255u)|((rows>>8u)<<18u);}
fn own_rows(q:Piece) -> u32 {return (q.data&255u)|((q.data>>10u)&0x1f00u);}
const STEM=1u;
const TUBE=2u;
const SHEET=3u;
const FLOWER=4u;
const KNOB=5u;
const SPATHE=6u;
const HOOD=7u;
const RIBBON=8u;
const BEAD=9u;
const OWN=10u;
const LEAF=11u;

// One point of a surface, with its place in the picture of its material.
struct Sample {pos:vec3f, uv:vec2f, colour:vec3f}

struct Stem {
    root:vec3f, reach:f32,
    out:vec3f, bow:f32,
    side:vec3f, height:f32,
    index:f32,
}
struct Stems {
    pieces:u32,
    list:array<Stem>,
}

// The point of a stem at `t`, from 0 on the ground to 1 at the tip.
fn stem_point(s:Stem,t:f32) -> vec3f {
    let wave=number(PLANT_WAVE)*s.height*sin(7.0*t+s.index);
    var at=s.root+s.out*(s.reach*pow(max(t,0.0),number(PLANT_CURL)))+s.side*(s.bow*sin(3.14159265359*t)+wave);

    // An arched stem gains its height early, and a creeping one late.
    var rise=t;
    let arch=number(PLANT_ARCH);
    let creep=number(PLANT_CREEP);
    if arch!=0.0 {
        rise=t*(1.0+arch-arch*t);
    } else if creep!=0.0 {
        rise=0.04*t;
        if t>=creep {rise=0.04*creep+(1.0-0.04*creep)*pow((t-creep)/(1.0-creep),1.5);}
    }
    at.y=s.height*rise;
    at.x+=p.lean*at.y+number(PLANT_DRIFT)*number(PLANT_HEIGHT)*t*t;
    return at;
}

// Metres of the finished plant for each metre in the plan.
fn plan_scale() -> f32 {return select(p.height/number(PLANT_HEIGHT),1.0,measured());}
fn measured() -> bool {return (word(PLANT_FLAGS)&MEASURED)!=0u;}

fn is_stretched() -> bool {return (word(PLANT_FLAGS)&STRETCHED)!=0u;}
// Where a point of a stretched plant ends up, both as fractions of the height. Its
// `PLANT_STATURE` is how tall it is at its stage, as a share of a grown plant.
fn stretched(at:vec3f) -> vec3f {
    let wide=p.spread/number(PLANT_SPREAD);
    let high=at.y*number(PLANT_STATURE);
    return vec3f(at.x*wide+(p.lean+number(PLANT_DRIFT))*high,high,at.z*wide);
}
// The normal of a surface after its points went through `stretched`.
fn stretched_normal(normal:vec3f) -> vec3f {
    let wide=p.spread/number(PLANT_SPREAD);
    var n=normal/vec3f(wide,number(PLANT_STATURE),wide);
    n.y-=n.x*(p.lean+number(PLANT_DRIFT));
    return unit(n);
}

// How a measured plant gets its final size: `centre` moves to the origin, and everything is
// scaled after that. `scale_plan` leaves both in the first record of `stems`.
struct Fit {centre:vec3f, scale:vec3f}
fn fit() -> Fit {return Fit(stems.list[0].root,stems.list[0].out);}
fn fitted(at:vec3f,f:Fit) -> vec3f {
    var q=(at-f.centre)*f.scale;
    q.x+=q.y*p.lean;
    return q;
}
// The normal of a surface after its points went through `fitted`.
fn fitted_normal(normal:vec3f,f:Fit) -> vec3f {
    var n=normal/f.scale;
    n.y-=n.x*p.lean;
    return unit(n);
}

const STEP=0x6d2b79f5u;
var<private> state:u32;
fn rand() -> f32 {var s=state; let v=rng(&s); state=s; return v;}
// A factor of up to half of `range` below or above 1.
fn vary(range:f32) -> f32 {return 1.0+(rand()-0.5)*range*p.variation;}

fn ray(a:f32) -> vec3f {return vec3f(cos(a),0.0,sin(a));}
// The direction at the angle `a` around an axis.
fn around(axis:vec3f,a:f32) -> vec3f {
    let u=unit(cross(axis,select(UP,vec3f(1.0,0.0,0.0),abs(axis.x)<0.9)));
    return u*cos(a)+cross(axis,u)*sin(a);
}

// A leaf plane that starts at `base` at an angle of `pitch` to the plane across `axis`, and
// bends down by `droop` over its length.
struct Plane {
    base:vec3f, dir:vec3f, axis:vec3f, across:vec3f,
    length:f32, pitch:f32, droop:f32, roll:f32,
}
fn plane(base:vec3f,dir:vec3f,axis:vec3f,length:f32,pitch:f32,droop:f32,roll:f32) -> Plane {
    return Plane(base,dir,axis,unit(cross(dir,axis)),length,pitch,droop,roll);
}
// The point `x` across the plane and `y` along it, raised by `lift`.
fn on_plane(b:Plane,x:f32,y:f32,lift:f32) -> vec3f {
    // An arc: its chord has half the turn, and is as long as the arc for a small turn.
    let turned=b.droop/b.length*y;
    let half=0.5*turned;
    let chord=y*select(sin(half)/half,1.0,abs(half)<1e-3);
    let slope=b.pitch-half;
    let e=b.pitch-turned;
    let normal=-b.dir*sin(e)+b.axis*cos(e);
    return b.base+b.dir*(chord*cos(slope))+b.axis*(chord*sin(slope))
        +b.across*(x*cos(b.roll)-lift*sin(b.roll))+normal*(lift*cos(b.roll)+x*sin(b.roll));
}
