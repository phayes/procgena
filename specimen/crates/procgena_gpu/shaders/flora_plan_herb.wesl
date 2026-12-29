// What the herbs of measured plans draw with: sheets, stalks, balls, hairs and flowers. Lengths
// are in metres, and the plant is scaled to its height afterwards. After ProcThreeTree 2.31.0,
// nature/{brush,parts,organs,new-zealand-alpine}.js. See flora/LICENSE-TreeGen.
//
// Each of these notes down one or more pieces, and draws random numbers in the order of the
// original. `herb_sample` later finds the points of each piece.
import package::flora_common::p;
import package::surface::{PI, UP, unit};
import package::flora_plan_data as d;
import package::flora_plan_data::{rand, vary, around, state, word, number, Piece, Sample, STEP};
import package::flora_plants_plan::{put, limb, STEM, BLADE, FLOWER, TAU, TURN};
import package::flora_plan_brush::{begin_layout, begin_stem, power};
import package::flora_plan_looks::look_width;
import package::flora_plan_herb_shapes::{Shape, shape_of, relief, paint, ball_shape, ball_paint};

// Values ------------------------------------------------------------------------------------

// The linear colour of a hexadecimal sRGB number such as 0x7fa24a.
fn ink(rgb:u32) -> vec3f {
    let c=vec3f(vec3u(rgb>>16u,rgb>>8u,rgb)&vec3u(255u))/255.0;
    return select(pow((c+0.055)/1.055,vec3f(2.4)),c/12.92,c<vec3f(0.04045));
}
// A pale colour, made brighter and cooler. Without this the shaded side of petals and felt
// looks beige.
fn lit(c:vec3f) -> vec3f {
    let bright=max(c.x,max(c.y,c.z));
    let pale=saturate((min(c.x,min(c.y,c.z))/max(bright,1e-4)-0.45)/0.35);
    return c*(1.0+vec3f(0.12,0.2,0.38)*pale);
}
// The felt on leaves, and the cooler one on their backs.
fn felt() -> vec3f {return lit(ink(0xdfe5dfu));}
fn back() -> vec3f {return ink(0xbfdaf0u)*1.25;}

fn polar(a:f32,r:f32,y:f32) -> vec3f {return vec3f(cos(a)*r,y,sin(a)*r);}
// A random number from -1 to 1.
fn either_way() -> f32 {return 2.0*rand()-1.0;}
// A colour that is up to `k` brighter or darker.
fn varied(c:vec3f,k:f32) -> vec3f {return c*vary(2.0*k);}

// Starts a leaf or stalk, which bends as one with everything on it.
var<private> limbs:u32;
fn new_limb(foot:vec3f,tip:vec3f) {
    begin_stem(limbs,foot,tip);
    limbs++;
}

// Pieces ------------------------------------------------------------------------------------

// The numbers of these surfaces in `flora_plan_own`, from `FIRST_HERB` to `LAST_HERB`.
const FIRST_HERB=160u;
const LAST_HERB=167u;
const SHEET=160u;
const STALK=161u;
const BALL=162u;
const HAIR=163u;
const STAMEN=164u;
const RAY=165u;
const FLORET=166u;
const COROLLA=167u;

// The four materials.
const BARK=0u;
const LEAF=1u;
const PETAL=2u;
const FRUIT=3u;

// The numbers of one surface. What they mean is in the code of each.
// Each surface also gets the random state of that moment.
struct Herb {a:vec4f, b:vec4f, c:vec4f, d:vec4f, colour:vec3f, tip:vec3f, extra:f32}
fn herb(surface:u32,rows:u32,cols:u32,material:u32,o:Herb) {
    var kinds=array<u32,4>(STEM,BLADE,FLOWER,FLOWER);
    put(Piece(o.a,o.b,o.c,o.d,o.colour,rows|(cols<<8u)|(material<<16u)|(surface<<24u),
        d::OWN,limb,kinds[material],state,o.tip,o.extra));
}
// The same for a surface whose first and last column are one edge.
fn closed_herb(surface:u32,rows:u32,cols:u32,material:u32,o:Herb) {
    var kinds=array<u32,4>(STEM,BLADE,FLOWER,FLOWER);
    put(Piece(o.a,o.b,o.c,o.d,o.colour,d::rows_word(rows)|(cols<<8u)|(material<<16u)|d::CLOSED|(surface<<24u),
        d::OWN,limb,kinds[material],state,o.tip,o.extra));
}

// Where a surface is sampled, from the piece.
struct Spot {t:f32, u:f32, row:u32, column:u32}

// Sheets ------------------------------------------------------------------------------------

// A leaf or petal whose middle bends along an arc. The angles `foot` and `tip` run from
// `axis`: 0 stands along it, and half a turn hangs back. `shape` is one of those in
// `flora_plan_herb_shapes`.
fn sheet(at:vec3f,dir:vec3f,axis:vec3f,length:f32,width:f32,colour:vec3f,foot:f32,tip:f32,shape:u32) {
    sheet_with(at,dir,axis,length,width,colour,foot,tip,shape,0.0,0.0,vec3f(0.0));
}
// The same with a twist, a bend to the side, and a colour for the markings of the shape.
fn sheet_with(at:vec3f,dir:vec3f,axis:vec3f,length:f32,width:f32,colour:vec3f,foot:f32,tip:f32,shape:u32,
    twist:f32,curve:f32,mark:vec3f) {
    let s=shape_of(shape);
    let tint=varied(colour,0.2);
    var phase=0.0;
    if s.wave>0.0 {phase=rand()*TAU;}
    herb(SHEET,s.rows,s.cols,s.material,Herb(vec4f(at,length),vec4f(dir,width),vec4f(axis,foot),
        vec4f(tip,twist,curve,phase),tint,mark,f32(shape)));
}
fn upright_sheet(at:vec3f,a:f32,length:f32,width:f32,colour:vec3f,foot:f32,tip:f32,shape:u32) {
    sheet(at,polar(a,1.0,0.0),UP,length,width,colour,foot,tip,shape);
}

fn sheet_sample(q:Piece,at:Spot) -> Sample {
    let id=u32(q.extra);
    let s=shape_of(id);
    let x=2.0*at.u-1.0;
    let pos=sheet_point(q,at,s,0u,relief(id,at.t,x));
    return Sample(pos,vec2f(at.u,at.t),paint(id,at.t,x,q.colour*sheet_light(s,at.t,x),q.tip,at.column));
}

// The point of a sheet with the shape `s`, for a piece with the numbers of `sheet_with`. `look`
// is a number of `flora_plan_looks`, which can give it lobes. `raised` is how far it stands
// off its smooth shape, in half widths.
fn sheet_point(q:Piece,at:Spot,s:Shape,look:u32,raised:f32) -> vec3f {
    let x=2.0*at.u-1.0;
    let edge=abs(x);
    let foot=q.c.w;
    let bend=select(q.d.x-foot,0.01,abs(q.d.x-foot)<0.01);
    let side=unit(cross(q.b.xyz,q.c.xyz));

    // Half the width. Rows stand closer together towards a round tip.
    let v=1.0-power(1.0-at.t,select(1.15,1.4,s.tip<0.8));
    let r=max(0.0,(v-s.widest)/(1.0-s.widest));
    var w=power(1.0-r*r,s.tip);
    if v<s.widest {w=s.narrow+(1.0-s.narrow)*sin(0.5*PI*(v/s.widest));}
    if look>0u {w*=look_width(look,v);}
    if s.tooth>0.0 && at.row%2u==1u {w*=1.0-s.tooth*power(edge,s.bite);}
    w=max(0.012,w)*q.b.w;

    let a=foot+bend*v;
    let run=(cos(foot)-cos(a))/bend;
    let rise=(sin(a)-sin(foot))/bend;
    let roll=q.d.y*v;
    let lift=w*(s.cup*x*x+s.fold*edge+x*sin(roll))+s.wave*q.b.w*x*x*sin(s.waves*TAU*v+q.d.w+x)
        +raised*q.b.w;
    // The corners at the foot sweep back behind the stalk.
    let behind=-s.back*q.a.w*power(edge,s.corner)*(1.0-v)*(1.0-v)*(1.0-v);
    return q.a.xyz+q.b.xyz*(q.a.w*run+behind*sin(foot)-lift*cos(a))
        +q.c.xyz*(q.a.w*rise+behind*cos(foot)+lift*sin(a))
        +side*(x*w*cos(roll)+q.d.z*q.a.w*v*v);
}
// How bright it is there.
fn sheet_light(s:Shape,t:f32,x:f32) -> f32 {
    return s.light.x+(s.light.y-s.light.x)*sqrt(t)+s.rib*(power(1.0-abs(x),6.0)-0.2);
}

// Stalks ------------------------------------------------------------------------------------

// The curves that a stalk can follow, by number. Their numbers are in `stalk_offset`.
const BOW=0u;
const LEAN=1u;
const SPEAR=2u;
const CURL=3u;
const SWAY=4u;
const FLOWER_CORE=5u;
const QUAD=6u;
struct Curve {kind:u32, a:vec4f, b:vec4f, c:vec4f, d:vec4f}

// The point of a curve at `t`, from its foot at `a`.
fn stalk_offset(kind:u32,a:vec4f,b:vec4f,c:vec4f,d:vec4f,t:f32) -> vec3f {
    switch kind {
        // From a, by the vector b, with its middle raised by b.w.
        case BOW:{return b.xyz*t+UP*(b.w*sin(PI*t));}
        // By the vector b, and out along c with the square of t. The tip hangs by d.z.
        case LEAN,FLOWER_CORE:{return b.xyz*t+c.xyz*(t*t)-UP*(d.z*7.0*max(0.0,t-0.86));}
        // Outwards along b by c.x*t^1.2, and up by c.y.
        case SPEAR:{return b.xyz*(c.x*pow(max(t,0.0),1.2))+UP*(c.y*t);}
        // Outwards by c.x, in a direction that turns from the angle b.x by b.y.
        case CURL:{return polar(b.x+b.y*t,c.x*t,c.y*t);}
        // A quadratic curve by the vector c, with b as its middle control point.
        case QUAD:{return b.xyz*(2.0*t*(1.0-t))+c.xyz*(t*t);}
        // From side to side along b by c.x, and up by c.y.
        default:{return b.xyz*(c.x*sin(3.0*t))+UP*(c.y*t);}
    }
}
fn along(k:Curve,t:f32) -> vec3f {return k.a.xyz+stalk_offset(k.kind,k.a,k.b,k.c,k.d,t);}

// Its radius is a.w at the foot. d holds how much of that is left at the tip, how much it swells
// at the very foot, and how far the tip hangs.
fn draw_stalk(k:Curve,colour:vec3f,rows:u32,cols:u32,material:u32) {
    closed_herb(STALK,rows,cols,material,Herb(k.a,k.b,k.c,k.d,colour,vec3f(0.0),f32(k.kind)));
}

// A stalk that bows upwards by `bow` times its length.
fn petiole(foot:vec3f,tip:vec3f,r:f32,colour:vec3f,bow:f32,taper:f32,rows:u32,cols:u32) -> Curve {
    return sheathed(foot,tip,r,colour,bow,taper,rows,cols,0.0);
}
fn sheathed(foot:vec3f,tip:vec3f,r:f32,colour:vec3f,bow:f32,taper:f32,rows:u32,cols:u32,sheath:f32) -> Curve {
    let k=Curve(BOW,vec4f(foot,r),vec4f(tip-foot,bow*distance(foot,tip)),vec4f(0.0),vec4f(taper,sheath,0.0,0.0));
    draw_stalk(k,colour,rows,cols,FRUIT);
    return k;
}
// A straight piece of stem.
fn stem(a:vec3f,b:vec3f,r:f32,s:f32,colour:vec3f,cols:u32) {
    draw_stalk(Curve(BOW,vec4f(a,r),vec4f(b-a,0.0),vec4f(0.0),vec4f(s/r,0.0,0.0,0.0)),colour,1u,cols,BARK);
}

// Each ring of a stalk takes its first direction from the ring before, so that the stalk
// doesn't twist.
var<private> hoop_middle:vec3f;
var<private> hoop_side:vec3f;
var<private> hoop_across:vec3f;
fn next_hoop(row:u32,middle:vec3f,ahead:vec3f) {
    var axis=UP;
    if dot(ahead,ahead)>0.0 {axis=normalize(ahead);}
    hoop_middle=middle;
    if row==0u || abs(dot(axis,hoop_side))>0.998 {hoop_side=around(axis,0.0);}
    else {hoop_side=unit(hoop_side-axis*dot(axis,hoop_side));}
    hoop_across=cross(axis,hoop_side);
}
fn on_hoop(a:f32,r:f32) -> vec3f {return hoop_middle+hoop_side*(cos(a)*r)+hoop_across*(sin(a)*r);}

fn stalk_sample(q:Piece,at:Spot) -> Sample {
    let kind=u32(q.extra);
    let t=at.t;
    if at.column==0u {
        let ahead=stalk_offset(kind,q.a,q.b,q.c,q.d,min(1.0,t+0.001))-stalk_offset(kind,q.a,q.b,q.c,q.d,max(0.0,t-0.001));
        next_hoop(at.row,q.a.xyz+stalk_offset(kind,q.a,q.b,q.c,q.d,t),ahead);
    }
    var r=q.a.w*(1.0-(1.0-q.d.x)*t)*(1.0+q.d.y*power(1.0-t,5.0));
    if kind==FLOWER_CORE {r=q.a.w*sqrt(max(0.02,1.0-t*t*t*t));}
    return Sample(on_hoop(TAU*at.u,r),vec2f(at.u,t),q.colour*(0.78+0.26*t));
}

// Balls -------------------------------------------------------------------------------------

// `w` is its radius and `h` half its height along the axis.
fn ball(at:vec3f,axis:vec3f,w:f32,h:f32,colour:vec3f,rows:u32,cols:u32,material:u32) {
    ball_as(at,axis,w,h,colour,rows,cols,material,0u,vec3f(0.0));
}
// `shape` is a number of `ball_shape` and `ball_paint`, and `mark` the colour for its markings.
fn ball_as(at:vec3f,axis:vec3f,w:f32,h:f32,colour:vec3f,rows:u32,cols:u32,material:u32,shape:u32,mark:vec3f) {
    closed_herb(BALL,rows,cols,material,Herb(vec4f(at,w),vec4f(axis,h),vec4f(0.0),vec4f(0.0),colour,mark,f32(shape)));
}
fn ball_sample(q:Piece,at:Spot) -> Sample {
    let shape=u32(q.extra);
    let a=TAU*(at.u%1.0);
    let high=PI*(at.t-0.5);
    let z=sin(high);
    let r=q.a.w*max(0.004,cos(high))*ball_shape(shape,z,a);
    let pos=q.a.xyz+q.b.xyz*(q.b.w*z)+around(q.b.xyz,a)*r;
    return Sample(pos,vec2f(at.u,at.t),ball_paint(shape,at.t,a,q.colour,q.tip));
}

// Hairs -------------------------------------------------------------------------------------

// A ribbon of one or two pieces from `a` through `m` to `b`, which narrows by `taper`.
fn hair(a:vec3f,m:vec3f,b:vec3f,width:f32,colour:vec3f,rows:u32,taper:f32,material:u32) {
    var side=cross(b-a,UP);
    if dot(side,side)<1e-9 {side=vec3f(1.0,0.0,0.0);}
    herb(HAIR,rows,1u,material,Herb(vec4f(a,width),vec4f(b,taper),vec4f(m,0.0),vec4f(normalize(side),0.0),colour,
        vec3f(0.0),0.0));
}
fn straight_hair(a:vec3f,b:vec3f,width:f32,colour:vec3f,taper:f32,material:u32) {
    hair(a,0.5*(a+b),b,width,colour,1u,taper,material);
}
fn hair_sample(q:Piece,at:Spot) -> Sample {
    var middle=q.a.xyz;
    if at.t==1.0 {middle=q.b.xyz;} else if at.row>0u {middle=q.c.xyz;}
    let pos=middle+q.d.xyz*((at.u-0.5)*q.a.w*(1.0-q.b.w*at.t*at.t));
    return Sample(pos,vec2f(at.u,at.t),q.colour*(0.86+0.2*at.t));
}

// Flowers -----------------------------------------------------------------------------------

// Stamens that stand inside the petals.
fn stamens(at:vec3f,axis:vec3f,n:u32,r:f32,h:f32,colour:vec3f,anther:vec3f,width:f32,inner:f32) {
    stamens_within(at,axis,n,r,h,colour,anther,width,inner,0.9);
}
// The same, where the outermost ones reach `outer` times as far as `r`.
fn stamens_within(at:vec3f,axis:vec3f,n:u32,r:f32,h:f32,colour:vec3f,anther:vec3f,width:f32,inner:f32,outer:f32) {
    for(var i=0u;i<n;i++) {
        let k=sqrt((f32(i)+0.5)/f32(n));
        let a=f32(i)*TURN;
        let out=around(axis,a);
        let reach=r*(inner+(outer-inner)*k)*(0.92+0.16*rand());
        let top=at+out*reach+axis*(h*(1.0-0.35*k*k)*(0.9+0.2*rand()));
        herb(STAMEN,2u,1u,PETAL,Herb(vec4f(at+out*(r*inner*k),width),vec4f(top,0.0),vec4f(around(axis,a+0.5*PI),0.0),
            vec4f(0.0),colour,anther,0.0));
    }
}
fn stamen_sample(q:Piece,at:Spot) -> Sample {
    var widths=array<f32,3>(0.6,0.45,1.15);
    var steps=array<f32,3>(0.0,0.7,1.0);
    let pos=mix(q.a.xyz,q.b.xyz,steps[at.row])+q.c.xyz*((at.u-0.5)*2.0*q.a.w*widths[at.row]);
    return Sample(pos,vec2f(at.u,at.t),select(q.colour,q.tip,at.row==2u));
}

struct Daisy {
    rays:u32, width:f32, tint:vec3f,
    // Colours of the florets in the middle, of what is below them, and of the bracts.
    disc:vec3f, heart:vec3f, bract:vec3f,
    size:f32, dome:f32, florets:u32, rise:f32, droop:f32,
    rows:u32, cols:u32,
    // Whether every second ray is shorter.
    layered:bool,
}
fn daisy(at:vec3f,axis:vec3f,r:f32,o:Daisy) {
    let q=r*o.size;
    let spin=rand()*TAU;
    ball(at-axis*(0.1*r),axis,q*1.02,r*0.2,o.bract,4u,9u,BARK);
    for(var i=0u;i<o.rays;i++) {
        let a=spin+((f32(i)+0.3*either_way())*TAU)/f32(o.rays);
        let odd=i%2u==1u;
        let long=(r-0.8*q)*(0.93+0.1*rand())*select(1.0,0.84,o.layered && odd);
        let lift=o.rise+select(0.035,0.0,odd)+0.06*either_way();
        let roll=0.35*either_way();
        herb(RAY,o.rows,o.cols,PETAL,Herb(vec4f(at,r),vec4f(around(axis,a),o.width*r),vec4f(axis,long),
            vec4f(lift,roll,q,o.droop),varied(o.tint,0.12),vec3f(0.0),0.0));
    }
    ball(at+axis*(0.02*r),axis,q,r*o.dome,o.heart,5u,10u,FRUIT);
    for(var i=0u;i<o.florets;i++) {
        let k=sqrt((f32(i)+0.5)/f32(o.florets));
        let foot=at+around(axis,f32(i)*TURN)*(q*0.96*k)+axis*(r*(0.02+o.dome*sqrt(max(0.0,1.0-k*k*0.94))));
        closed_herb(FLORET,1u,5u,PETAL,Herb(vec4f(foot,q),vec4f(axis,r),vec4f(0.0),vec4f(0.0),
            o.disc,o.heart,0.0));
        // Each point of the rim has its own brightness.
        state+=6u*STEP;
    }
}
fn ray_sample(q:Piece,at:Spot) -> Sample {
    let x=2.0*at.u-1.0;
    let t=at.t;
    let last=t==1.0;
    let r=q.a.w;
    let w=q.b.w*(0.42+0.58*sin(PI*min(1.0,0.12+0.6*t)))*select(1.0,0.62,last);
    let run=0.8*q.d.z+q.c.w*t-select(0.0,0.05*r*x*x,last);
    let pos=q.a.xyz+q.b.xyz*run+cross(q.c.xyz,q.b.xyz)*(x*w)
        +q.c.xyz*(r*(q.d.x*t-q.d.w*t*t+0.02)+w*(0.25*x*x+q.d.y*x*t));
    return Sample(pos,vec2f(at.u,t),q.colour*(0.93+0.12*t));
}
fn floret_sample(q:Piece,at:Spot) -> Sample {
    let rim=at.row==1u;
    let pos=q.a.xyz+around(q.b.xyz,-TAU*(at.u%1.0))*(q.a.w*select(0.02,0.15,rim))+q.b.xyz*(q.b.w*select(0.0,0.06,rim));
    if !rim {return Sample(pos,vec2f(at.u,0.0),q.tip*0.7);}
    state=q.state+at.column*STEP;
    return Sample(pos,vec2f(at.u,1.0),q.colour*(0.9+0.25*rand()));
}

// A flower whose petals are joined, with the shape `corolla_shape`. Its colours run from the
// throat over the middle to the rim.
struct Lobes {cut:f32, blunt:f32, depth:f32, curl:f32, bell:f32, tube:f32, rows:u32, seg:u32, vein:bool}
fn corolla_shape(shape:u32) -> Lobes {
    switch shape {
        case 0u:{return Lobes(0.32,0.55,0.16,0.0,1.0,0.05,3u,4u,false);}
        // The harebell, open and nodding.
        case 1u:{return Lobes(0.68,0.72,0.52,0.34,0.95,0.13,7u,6u,true);}
        default:{return Lobes(0.68,0.72,1.1,0.0,0.95,0.13,7u,6u,true);}
    }
}
fn corolla(at:vec3f,axis:vec3f,r:f32,shape:u32,throat:vec3f,middle:vec3f,rim:vec3f) {
    let s=corolla_shape(shape);
    let spin=rand()*TAU;
    closed_herb(COROLLA,s.rows,5u*s.seg,PETAL,Herb(vec4f(at,r),vec4f(axis,spin),vec4f(throat,0.0),vec4f(0.0),middle,rim,
        f32(shape)));
}
fn corolla_sample(q:Piece,at:Spot) -> Sample {
    let s=corolla_shape(u32(q.extra));
    let t=at.t;
    let u=at.u%1.0;
    let w=abs(sin(2.5*u*TAU));
    let edge=1.0-s.cut*(1.0-power(w,s.blunt))*power(min(1.0,t*1.05),1.5);
    let reach=q.a.w*(s.tube+(1.0-s.tube)*power(t,s.bell))*edge;
    let pos=q.a.xyz+around(q.b.xyz,q.b.w+u*TAU)*reach
        +q.b.xyz*(q.a.w*s.depth*(power(t,0.7)-s.curl*t*t*t)-q.a.w*0.05*(1.0-w)*t);
    var c=mix(q.colour,q.tip,(t-0.42)/0.58);
    if t<0.42 {c=mix(q.c.xyz,q.colour,t/0.42);}
    if s.vein && at.column%s.seg==s.seg/2u && t>0.1 && t<0.95 {c=mix(c,ink(0x8f9be0u),0.42);}
    return Sample(pos,vec2f(at.u,t),c*(0.95+0.08*t));
}

// The points of all these surfaces ----------------------------------------------------------

fn spot(q:Piece,row:u32,column:u32) -> Spot {
    return Spot(f32(row)/f32(d::own_rows(q)),f32(column)/f32((q.data>>8u)&255u),row,column);
}
fn herb_sample(q:Piece,row:u32,column:u32) -> Sample {
    let at=spot(q,row,column);
    switch q.data>>24u {
        case SHEET:{return sheet_sample(q,at);}
        case STALK:{return stalk_sample(q,at);}
        case BALL:{return ball_sample(q,at);}
        case HAIR:{return hair_sample(q,at);}
        case STAMEN:{return stamen_sample(q,at);}
        case RAY:{return ray_sample(q,at);}
        case FLORET:{return floret_sample(q,at);}
        case COROLLA:{return corolla_sample(q,at);}
        default:{return Sample(q.a.xyz,vec2f(0.0),q.colour);}
    }
}
