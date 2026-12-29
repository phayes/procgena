// What the layouts of measured plants draw with, besides the parts of `flora_plan_herb`: leaves
// whose shape is a table in the plan, tubes along any path, and small flowers. Lengths are in
// metres of any size, and the plant is scaled to its height afterwards. After ProcThreeTree
// 2.31.0, nature/{brush,parts}.js. See flora/LICENSE-TreeGen.
//
// Each of these notes down one or more pieces, and draws random numbers in the order of the
// original. `growth_sample` later finds the points of each piece. The tables come from
// flora/tools/plan-growth.mjs, and `look` is a number of `flora_plan_looks`.
import package::flora_common::p;
import package::surface::{PI, UP, unit};
import package::flora_plan_data as d;
import package::flora_plan_data::{rand, vary, around, state, word, number, colour_at, Piece, Sample, pieces, STEP};
import package::flora_plants_plan::{put, next, limb, BLADE, TAU, TURN};
import package::flora_plan_brush::{turned, power};
import package::flora_plan_herb::{polar, either_way, varied, herb, closed_herb, Herb, Spot, spot, next_hoop, on_hoop,
    sheet_point, sheet_light, HAIR, BARK, LEAF, PETAL, FRUIT};
import package::flora_plan_herb_shapes::Shape;
import package::flora_plan_looks::{look_paint, look_radius, look_skin, PLAIN};

// The numbers of these surfaces in `flora_plan_own`.
const FIRST_GROWTH=16u;
const SHAPED=16u;
const FAN=17u;
const TRACED=18u;
const STRAND=19u;
const BULB=20u;
const SAUCER=21u;
const SPECK=22u;
const NET=23u;
const FUNNEL=24u;
const MOUND=25u;
const LAST_GROWTH=25u;

fn base() -> vec3f {return p.leaf_colour;}
fn accent() -> vec3f {return p.tip_colour;}

// The angle of part `i` of a spiral in which each part turns by the golden angle. `i` times
// `TURN` is the same angle, but loses digits after a few hundred parts. Whole turns are left out,
// so the result is between 0 and `TAU`.
fn golden(i:u32) -> f32 {return f32(i*1640531527u)/4294967296.0*TAU;}

// The point at the angle `a` around `at`, `r` further out and `y` higher.
fn beyond(at:vec3f,a:f32,r:f32,y:f32) -> vec3f {return at+polar(a,r,y);}

// Leaves ------------------------------------------------------------------------------------

fn table_shape(at:u32) -> Shape {
    return Shape(u32(number(at)),u32(number(at+1u)),u32(number(at+2u)),number(at+3u),number(at+4u),number(at+5u),
        number(at+6u),number(at+7u),number(at+8u),number(at+9u),number(at+10u),number(at+11u),number(at+12u),
        number(at+13u),vec2f(number(at+14u),number(at+15u)),number(at+16u));
}
const TABLE_WAVE=10u;
const TABLE_LOOK=17u;

// How a sheet differs from others of its shape: a twist, a bend to the side, and the colour of
// its markings.
struct Turn {twist:f32, curve:f32, mark:vec3f}

// A leaf or petal whose middle bends along an arc. The angles `foot` and `tip` run from `axis`:
// 0 stands along it, and half a turn hangs back. `shape` is a table from `sheet`.
fn shaped(at:vec3f,dir:vec3f,axis:vec3f,length:f32,width:f32,colour:vec3f,foot:f32,tip:f32,shape:u32) {
    shaped_as(at,dir,axis,length,width,colour,foot,tip,shape,Turn(0.0,0.0,vec3f(0.0)));
}
fn shaped_as(at:vec3f,dir:vec3f,axis:vec3f,length:f32,width:f32,colour:vec3f,foot:f32,tip:f32,shape:u32,turn:Turn) {
    let tint=varied(colour,0.2);
    var phase=0.0;
    if number(shape+TABLE_WAVE)>0.0 {phase=rand()*TAU;}
    herb(SHAPED,u32(number(shape)),u32(number(shape+1u)),u32(number(shape+2u)),Herb(vec4f(at,length),vec4f(dir,width),
        vec4f(axis,foot),vec4f(tip,turn.twist,turn.curve,phase),tint,turn.mark,f32(shape)));
}
// The same around the upright axis, at the angle `a`.
fn upright(at:vec3f,a:f32,length:f32,width:f32,colour:vec3f,foot:f32,tip:f32,shape:u32) {
    shaped(at,polar(a,1.0,0.0),UP,length,width,colour,foot,tip,shape);
}
fn shaped_sample(q:Piece,at:Spot) -> Sample {
    let table=u32(q.extra);
    let s=table_shape(table);
    let look=u32(number(table+TABLE_LOOK));
    let x=2.0*at.u-1.0;
    let pos=sheet_point(q,at,s,look,0.0);
    return Sample(pos,vec2f(at.u,at.t),look_paint(look,at.t,x,q.colour*sheet_light(s,at.t,x),q.tip));
}

// A leaf with lobes that spread from the end of its stalk, at the angle `a` around the upright
// axis. `tilt` is how far it leans over from upright. `shape` is a table from `fan`.
fn fan(at:vec3f,a:f32,r:f32,colour:vec3f,tilt:f32,shape:u32) {
    herb(FAN,u32(number(shape)),u32(number(shape+1u)),LEAF,Herb(vec4f(at,r),vec4f(a,tilt,0.0,0.0),vec4f(0.0),vec4f(0.0),
        varied(colour,0.2),vec3f(0.0),f32(shape)));
}
fn fan_sample(q:Piece,at:Spot) -> Sample {
    let table=u32(q.extra);
    let lobes=number(table+2u);
    let t=at.t;
    let x=2.0*at.u-1.0;
    let a=x*number(table+6u);
    let wave=abs(cos(0.5*x*lobes*PI+select(0.5*PI,0.0,u32(lobes)%2u==1u)));
    let shape=(1.0-number(table+3u)*(1.0-power(wave,number(table+12u))))
        *(1.0-(1.0-number(table+9u))*power(abs(x),1.6))
        *(1.0-number(table+5u)*(0.5+0.5*cos(x*lobes*number(table+4u)*PI)));
    let reach=q.a.w*t*(1.0-(1.0-shape)*power(t,0.7));
    let lean=polar(q.b.x,sin(q.b.y),cos(q.b.y));
    let normal=polar(q.b.x,-cos(q.b.y),sin(q.b.y));
    let rise=t*t*(2.0*number(table+8u)*(wave-0.5))-number(table+7u)*t*t+0.12*t;
    let pos=q.a.xyz+lean*(reach*cos(a))+polar(q.b.x+0.5*PI,1.0,0.0)*(reach*sin(a))+normal*(q.a.w*rise);
    let vein=select(0.0,0.09,wave>0.97);
    let light=mix(number(table+10u),number(table+11u),t)+vein*(1.0-t);
    return Sample(pos,vec2f(at.u,t),q.colour*light);
}

// Our own leaves ----------------------------------------------------------------------------

// A toothed leaflet or lobed leaf of `flora_leaf_halves`. `shape` is a table from `toothed` or
// `lobed`. It starts at `at` along `dir`, and its tip has bent over by the angle `bend`. For
// `outer`, see `toothed_half`.
fn own_leaf(at:vec3f,dir:vec3f,size:f32,bend:f32,outer:f32,colour:vec3f,shape:u32) {
    put(Piece(vec4f(at,size),vec4f(dir,bend),vec4f(UP,outer),vec4f(0.0),colour,shape,d::LEAF,limb,BLADE,state,vec3f(0.0),0.0));
}
// Takes the place of `upright`, for a leaf with teeth. Its foot and its tip are where those of
// the sheet would be.
fn toothed_upright(at:vec3f,a:f32,length:f32,colour:vec3f,foot:f32,tip:f32,outer:f32,shape:u32) {
    let tint=varied(colour,0.2);
    // The chord of the arc, and the size of a leaf whose tip drops by the tangent of its angle.
    let half=0.5*(tip-foot);
    let chord=select(sin(half)/half,1.0,abs(half)<1e-3);
    own_leaf(at,polar(a,sin(foot),cos(foot)),length*chord*cos(half),2.0*half,outer,tint,shape);
}
// Takes the place of `fan`, for a leaf with lobes. `drop` is how far the tip of the middle lobe is
// below the plane that the leaf starts on, as a share of its length.
fn lobed_fan(at:vec3f,a:f32,r:f32,colour:vec3f,tilt:f32,drop:f32,shape:u32) {
    own_leaf(at,polar(a,sin(tilt),cos(tilt)),r,2.0*atan(drop),0.0,varied(colour,0.2),shape);
}

// Tubes and ribbons along a path ------------------------------------------------------------

// The pieces after that of a tube or ribbon hold the points on its middle, two in each. They
// aren't drawn.
var<private> first_mark:u32;

fn begin_marks(rows:u32) {
    first_mark=next;
    next+=(rows+2u)/2u;
}
// Notes down the middle of the ring or row `row` of the tube or ribbon that was begun last, and
// the direction in which it goes on from there. `r` is its radius.
fn mark(row:u32,middle:vec3f,ahead:vec3f,r:f32) {
    let at=first_mark+row/2u;
    if at>=arrayLength(&pieces) {return;}
    if row%2u==0u {
        pieces[at]=Piece(vec4f(middle,r),vec4f(ahead,0.0),vec4f(0.0),vec4f(0.0),vec3f(0.0),0u,0u,0u,0u,0u,vec3f(0.0),0.0);
    } else {
        pieces[at].c=vec4f(middle,r);
        pieces[at].d=vec4f(ahead,0.0);
    }
}
struct Mark {middle:vec3f, r:f32, ahead:vec3f}
fn mark_of(q:Piece,row:u32) -> Mark {
    let at=q.state+row/2u;
    if row%2u==0u {return Mark(pieces[at].a.xyz,pieces[at].a.w,pieces[at].b.xyz);}
    return Mark(pieces[at].c.xyz,pieces[at].c.w,pieces[at].d.xyz);
}

// Begins a tube of `rows` rings of squares. Call `mark` for each row from 0 to `rows`, with
// points at a distance of `REACH` along the path on both sides for the direction.
const REACH=0.001;
fn begin_tube(rows:u32,cols:u32,colour:vec3f,material:u32) {
    closed_herb(TRACED,rows,cols,material,Herb(vec4f(0.0),vec4f(0.0),vec4f(0.0),vec4f(0.0),colour,vec3f(0.0),0.0));
    link_marks(rows);
}
// Tells the last piece where its points are, which are the pieces after it.
fn link_marks(rows:u32) {
    if next<=arrayLength(&pieces) {pieces[next-1u].state=next;}
    begin_marks(rows);
}
fn traced_sample(q:Piece,at:Spot) -> Sample {
    let m=mark_of(q,at.row);
    if at.column==0u {next_hoop(at.row,m.middle,m.ahead);}
    return Sample(on_hoop(TAU*at.u,m.r),vec2f(at.u,at.t),q.colour*(0.78+0.26*at.t));
}

// Begins a flat ribbon of `rows` squares from `first` to `last`, which narrows by `taper`. Call
// `mark` for each row, with any direction. `tilt` turns it around its length.
fn begin_strand(rows:u32,width:f32,colour:vec3f,taper:f32,material:u32,first:vec3f,last:vec3f,tilt:f32) {
    herb(STRAND,rows,1u,material,Herb(vec4f(ribbon_side(first,last,tilt),width),vec4f(taper,0.0,0.0,0.0),vec4f(0.0),
        vec4f(0.0),colour,vec3f(0.0),0.0));
    link_marks(rows);
}
fn strand_sample(q:Piece,at:Spot) -> Sample {
    let m=mark_of(q,at.row);
    let pos=m.middle+q.a.xyz*((at.u-0.5)*q.a.w*(1.0-q.b.x*at.t*at.t));
    return Sample(pos,vec2f(at.u,at.t),q.colour*(0.86+0.2*at.t));
}
fn ribbon_side(first:vec3f,last:vec3f,tilt:f32) -> vec3f {
    var side=cross(last-first,UP);
    if dot(side,side)<1e-9 {side=vec3f(1.0,0.0,0.0);}
    side=normalize(side);
    if tilt==0.0 {return side;}
    return turned(side,normalize(last-first),tilt);
}
// A `hair` of `rows` squares, one or two, which is turned by `tilt` around its length.
fn tilted_hair(a:vec3f,m:vec3f,b:vec3f,width:f32,colour:vec3f,rows:u32,taper:f32,material:u32,tilt:f32) {
    herb(HAIR,rows,1u,material,Herb(vec4f(a,width),vec4f(b,taper),vec4f(m,0.0),vec4f(ribbon_side(a,b,tilt),0.0),
        colour,vec3f(0.0),0.0));
}

// Surfaces given point by point -------------------------------------------------------------

// Begins a small surface of `rows` by `cols` squares. Call `knot` for each of its corners after
// it, row by row. If it is `closed`, its last column is the first one again, and has no knots.
var<private> next_knot:u32;
fn begin_net(rows:u32,cols:u32,material:u32,closed:bool) {
    let o=Herb(vec4f(0.0),vec4f(0.0),vec4f(0.0),vec4f(0.0),vec3f(0.0),vec3f(0.0),0.0);
    if closed {closed_herb(NET,rows,cols,material,o);} else {herb(NET,rows,cols,material,o);}
    if next<=arrayLength(&pieces) {pieces[next-1u].state=next;}
    next_knot=2u*next;
    next+=((rows+1u)*(cols+select(1u,0u,closed))+1u)/2u;
}
fn knot(pos:vec3f,colour:vec3f) {
    let at=next_knot/2u;
    let second=next_knot%2u==1u;
    next_knot++;
    if at>=arrayLength(&pieces) {return;}
    if second {
        pieces[at].c=vec4f(pos,0.0);
        pieces[at].d=vec4f(colour,0.0);
    } else {
        pieces[at]=Piece(vec4f(pos,0.0),vec4f(colour,0.0),vec4f(0.0),vec4f(0.0),vec3f(0.0),0u,0u,0u,0u,0u,vec3f(0.0),0.0);
    }
}
fn net_sample(q:Piece,at:Spot) -> Sample {
    let cols=(q.data>>8u)&255u;
    let closed=(q.data&d::CLOSED)!=0u;
    let index=at.row*(cols+select(1u,0u,closed))+select(at.column,at.column%cols,closed);
    let o=pieces[q.state+index/2u];
    if index%2u==0u {return Sample(o.a.xyz,vec2f(at.u,at.t),o.b.xyz);}
    return Sample(o.c.xyz,vec2f(at.u,at.t),o.d.xyz);
}

// A domed carpet of the radius `r` and the height `h`, with an uneven surface and outline.
struct Mound {r:f32, h:f32, bumps:f32, edge:f32, phase:f32}
fn mound(m:Mound,colour:vec3f,rows:u32,cols:u32) {
    closed_herb(MOUND,rows,cols,FRUIT,Herb(vec4f(m.r,m.h,m.bumps,m.edge),vec4f(m.phase,0.0,0.0,0.0),vec4f(0.0),vec4f(0.0),
        colour,vec3f(0.0),0.0));
}
// The point on it at the angle `a`, at the share `q` of its radius.
fn on_mound(m:Mound,a:f32,q:f32) -> vec3f {
    let s=m.phase;
    let rough=sin(5.3*q*cos(a)+s)*cos(4.1*q*sin(a)+2.0*s)+0.5*sin(9.7*q*cos(a-1.0)+3.0*s);
    let reach=m.r*(1.0+m.edge*sin(3.0*a+s)+0.6*m.edge*cos(5.0*a+2.0*s));
    return polar(a,q*reach,m.h*power(1.0-power(q,3.2),0.8)*(1.0+3.0*m.bumps*rough));
}
fn mound_sample(q:Piece,at:Spot) -> Sample {
    let m=Mound(q.a.x,q.a.y,q.a.z,q.a.w,q.b.x);
    return Sample(on_mound(m,TAU*(at.u%1.0),1.0-at.t),vec2f(at.u,at.t),q.colour*(0.6+0.4*at.t));
}

// Shares of its radius that cover a mound evenly, the steep rim as well as the top. Call
// `begin_cover` once for its radius and height, and then `covering` for each of `n` places.
var<private> slope:array<f32,65>;
fn begin_cover(r:f32,h:f32) {
    slope[0]=0.0;
    for(var i=0u;i<64u;i++) {
        let a=f32(i)/64.0;
        let b=f32(i+1u)/64.0;
        let drop=h*(power(1.0-power(a,3.2),0.8)-power(1.0-power(b,3.2),0.8));
        slope[i+1u]=slope[i]+(a+b)*length(vec2f(r*(b-a),drop));
    }
}
fn covering(i:u32,n:u32) -> f32 {
    let goal=(f32(i)+0.4)/f32(n)*slope[64];
    var k=1u;
    while k<64u && slope[k]<goal {k++;}
    return (f32(k-1u)+(goal-slope[k-1u])/(slope[k]-slope[k-1u]))/64.0;
}

// Balls and small flowers -------------------------------------------------------------------

// A flower whose petals have grown into a funnel, with a star of five rays.
fn funnel(at:vec3f,axis:vec3f,length:f32,r:f32,colour:vec3f,throat:vec3f,star:vec3f) {
    closed_herb(FUNNEL,11u,20u,PETAL,Herb(vec4f(at,r),vec4f(axis,length),vec4f(throat,0.0),vec4f(0.0),colour,star,0.0));
}
fn funnel_sample(q:Piece,at:Spot) -> Sample {
    let a=TAU*(at.u%1.0);
    let t=at.t;
    let rays=power(cos(5.0*a),3.0);
    let flare=0.09+0.2*t+0.71*power(t,3.2);
    let pos=q.a.xyz+around(q.b.xyz,a)*(q.a.w*flare*(1.0+0.035*power(t,4.0)*cos(5.0*a)))
        +q.b.xyz*(q.b.w*(power(t,0.86)-0.1*power(t,6.0)));
    let c=mix(mix(q.c.xyz,q.colour,saturate((t-0.2)*2.4)),q.tip,0.75*rays*t);
    return Sample(pos,vec2f(at.u,t),c*(0.93+0.09*t));
}

// A ball with markings. `w` is its radius and `h` half its height along `axis`.
fn bulb(at:vec3f,axis:vec3f,w:f32,h:f32,colour:vec3f,rows:u32,cols:u32,material:u32,look:u32,mark:vec3f) {
    closed_herb(BULB,rows,cols,material,Herb(vec4f(at,w),vec4f(axis,h),vec4f(0.0),vec4f(0.0),colour,mark,f32(look)));
}
fn bulb_sample(q:Piece,at:Spot) -> Sample {
    let look=u32(q.extra);
    let a=TAU*(at.u%1.0);
    let high=PI*(at.t-0.5);
    let z=sin(high);
    let r=q.a.w*max(0.004,cos(high))*look_radius(look,z,a,q.tip);
    let pos=q.a.xyz+q.b.xyz*(q.b.w*z)+around(q.b.xyz,a)*r;
    return Sample(pos,vec2f(at.u,at.t),look_skin(look,at.t,a,q.colour,q.tip));
}

// A small open star or saucer. `cup` is how deep it is, and `depth` that of the gaps between its
// points.
struct Saucer {points:u32, cup:f32, depth:f32, angle:f32, heart:vec3f}
fn saucer(at:vec3f,axis:vec3f,r:f32,colour:vec3f,o:Saucer) {
    closed_herb(SAUCER,2u,2u*o.points,PETAL,Herb(vec4f(at,r),vec4f(axis,o.angle),vec4f(o.cup,o.depth,0.0,0.0),vec4f(0.0),
        colour,o.heart,0.0));
}
fn saucer_sample(q:Piece,at:Spot) -> Sample {
    var share=0.03;
    var c=q.tip;
    if at.row==1u {
        share=0.5;
        c=mix(q.tip,q.colour,0.72);
    } else if at.row==2u {
        share=select(1.0,1.0-q.c.y,at.column%2u==1u);
        c=q.colour*1.05;
    }
    let pos=q.a.xyz+around(q.b.xyz,q.b.w+TAU*(at.u%1.0))*(q.a.w*share)+q.b.xyz*(q.a.w*q.c.x*at.t*at.t);
    return Sample(pos,vec2f(at.u,at.t),c);
}

// The simplest flower: one ring around a sunk middle.
fn speck(at:vec3f,axis:vec3f,r:f32,colour:vec3f,heart:vec3f,angle:f32) {
    closed_herb(SPECK,1u,5u,PETAL,Herb(vec4f(at,r),vec4f(axis,angle),vec4f(0.0),vec4f(0.0),colour,heart,0.0));
}
fn speck_sample(q:Piece,at:Spot) -> Sample {
    let rim=at.row==1u;
    let reach=q.a.w*select(0.02,1.0,rim);
    let pos=q.a.xyz+around(q.b.xyz,q.b.w-TAU*(at.u%1.0))*reach+q.b.xyz*(q.a.w*select(0.0,0.35,rim));
    return Sample(pos,vec2f(at.u,at.t),select(q.tip,q.colour,rim));
}

// One ring of `n` petals of a flower of the radius `r`. The angles `foot` and `tip`, the length
// and the width are those of a sheet, as shares of `r`. `ring` counts the rings from outside.
struct Ring {n:u32, foot:f32, tip:f32, length:f32, width:f32, ring:u32}
fn petals(at:vec3f,axis:vec3f,r:f32,colour:vec3f,spin:f32,o:Ring,shape:u32) {
    for(var i=0u;i<o.n;i++) {
        let a=spin+(f32(i)+select(0.0,0.5,o.ring%2u==1u))*TAU/f32(o.n)+0.05*either_way();
        let dir=around(axis,a);
        let length=r*o.length*(0.96+0.08*rand());
        let tip=o.tip+0.07*either_way();
        shaped(at+axis*(0.012*r*f32(o.ring))+dir*(0.02*r),dir,axis,length,r*o.width,colour,o.foot,tip,shape);
    }
}
// The small ball on which a flower sits. `size` is its radius as a share of `r`.
fn receptacle(at:vec3f,axis:vec3f,r:f32,size:f32,colour:vec3f) {
    bulb(at-axis*(0.35*size*r),axis,r*size,r*size,colour,3u,6u,BARK,PLAIN,vec3f(0.0));
}

// The points of all these surfaces ----------------------------------------------------------

fn growth_sample(q:Piece,row:u32,column:u32) -> Sample {
    let at=spot(q,row,column);
    switch q.data>>24u {
        case SHAPED:{return shaped_sample(q,at);}
        case FAN:{return fan_sample(q,at);}
        case TRACED:{return traced_sample(q,at);}
        case STRAND:{return strand_sample(q,at);}
        case BULB:{return bulb_sample(q,at);}
        case SAUCER:{return saucer_sample(q,at);}
        case NET:{return net_sample(q,at);}
        case FUNNEL:{return funnel_sample(q,at);}
        case MOUND:{return mound_sample(q,at);}
        default:{return speck_sample(q,at);}
    }
}
