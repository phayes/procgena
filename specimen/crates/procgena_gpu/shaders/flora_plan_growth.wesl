// What the layouts of measured plants draw with, besides the parts of `flora_plan_herb`: leaves
// whose shape is a table in the plan, tubes along any path, and small flowers. Lengths are in
// metres of any size, and the plant is scaled to its height afterwards. After ProcThreeTree
// 2.31.0, nature/{brush,parts}.js. See flora/LICENSE-TreeGen.
//
// Each of these notes down one or more pieces. They draw random numbers in the same order as
// ProcThreeTree, so that equal seeds give equal plants. `growth_sample` later finds the points
// of each piece. The tables come from flora/tools/plan-growth.mjs, and `look` is a number of
// `flora_plan_looks`.
import package::flora_common::p;
import package::surface::{PI, UP, unit};
import package::flora_plan_data as d;
import package::flora_plan_data::{rand, around, state, number, Piece, Sample, pieces};
import package::flora_plants_plan::{put, next, limb, BLADE, TAU, TURN};
import package::flora_plan_brush::{turned, power};
import package::flora_plan_herb::{polar, either_way, varied, herb, closed_herb, Herb, Spot, spot, next_hoop, on_hoop,
    sheet_point, sheet_light, ball, HAIR, BARK, LEAF, PETAL, FRUIT};
import package::flora_plan_herb_shapes::Shape;
import package::flora_plan_looks::{look_paint, look_rim, look_radius, look_skin, look_bark, PLAIN};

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
const STRAP=26u;
const NEEDLE=27u;
const THREAD=28u;
const COROLLA_PETAL=29u;
const LAST_GROWTH=29u;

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

// The piece that was noted down last. Right after one of these three, it is for `on_shaped`.
fn last_piece() -> Piece {return pieces[min(next,arrayLength(&pieces))-1u];}
// The point of that leaf or petal at `x` across it, from -1 to 1, and `t` of the way to its tip.
// It must not have teeth.
fn on_shaped(q:Piece,x:f32,t:f32) -> vec3f {
    return sheet_point(q,Spot(t,0.5*x+0.5,0u,0u),table_shape(u32(q.extra)),0u,0.0);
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

// A blade whose midrib curves on its own: along `dir` by `length`, up `axis` by `rise`, and
// raised in the middle by `arch`. `shape` is a table from `strap`.
struct Sway {curve:f32, twist:f32, mark:vec3f}
const STILL=Sway(0.0,0.0,vec3f(0.0));
fn strap(at:vec3f,dir:vec3f,axis:vec3f,length:f32,rise:f32,width:f32,colour:vec3f,arch:f32,shape:u32,o:Sway) {
    herb(STRAP,u32(number(shape)),u32(number(shape+1u)),u32(number(shape+2u)),Herb(vec4f(at,length),vec4f(dir,width),
        vec4f(axis,rise),vec4f(arch,o.curve,o.twist,0.0),varied(colour,0.2),o.mark,f32(shape)));
}
// The same around the upright axis at the angle `a`, with its length along the slope `pitch`.
fn ray(at:vec3f,a:f32,length:f32,pitch:f32,width:f32,colour:vec3f,arch:f32,shape:u32,o:Sway) {
    let level=length/sqrt(1.0+pitch*pitch);
    strap(at,polar(a,1.0,0.0),UP,level,level*pitch,width,colour,arch,shape,o);
}
fn strap_sample(q:Piece,at:Spot) -> Sample {
    let table=u32(q.extra);
    let t=at.t;
    let x=2.0*at.u-1.0;
    let edge=abs(x);
    let side=unit(cross(q.b.xyz,q.c.xyz));
    let over=unit(cross(side,q.b.xyz));

    let look=u32(number(table+7u));
    let w=q.b.w*(0.012+power(sin(PI*t),number(table+4u))*(1.0+number(table+5u)*(t-0.5)))*look_rim(look,t,x);
    let turn=t*q.d.z;
    let lift=number(table+3u)*x*x+x*sin(turn)+number(table+6u)*sin(17.0*t+5.0*x)*edge;
    let pos=q.a.xyz+q.b.xyz*(q.a.w*t)+q.c.xyz*(q.c.w*t+4.0*q.d.x*t*(1.0-t))+side*(q.d.y*t*t+x*w*cos(turn))+over*(w*lift);

    var ridge=0.0;
    if u32(number(table+2u))==LEAF && number(table+1u)>=6.0 {ridge=0.11*power(1.0-edge,12.0);}
    let light=(0.59+0.54*sqrt(t))*(1.0-0.095*edge+ridge+0.05*cos(7.0*x+6.0*t));
    return Sample(pos,vec2f(at.u,t),look_paint(look,t,x,q.colour*light,q.tip));
}

// A leaf on a thin arching stalk, with `pairs` leaflets and one at the end. `size` is the length
// of a leaflet and `width` half its width. `shape` is a table from `strap`.
struct Pinnate {pairs:u32, sag:f32, splay:f32, stalk:vec3f}
fn pinnate_at(at:vec3f,lift:vec3f,length:f32,sag:f32,t:f32) -> vec3f {return at+lift*(length*t)-UP*(sag*length*t*t);}
fn pinnate(at:vec3f,a:f32,length:f32,pitch:f32,size:f32,width:f32,colour:vec3f,shape:u32,o:Pinnate) {
    let level=1.0/sqrt(1.0+pitch*pitch);
    let lift=polar(a,level,level*pitch);
    begin_tube(3u,3u,o.stalk,FRUIT);
    for(var j=0u;j<=3u;j++) {
        let t=f32(j)/3.0;
        let ahead=pinnate_at(at,lift,length,o.sag,min(1.0,t+REACH))-pinnate_at(at,lift,length,o.sag,max(0.0,t-REACH));
        mark(j,pinnate_at(at,lift,length,o.sag,t),ahead,0.04*size*(1.0-0.6*t));
    }
    for(var i=0u;i<o.pairs;i++) {
        let foot=pinnate_at(at,lift,length,o.sag,0.32+0.6*f32(i)/max(1.0,f32(o.pairs)-0.5));
        for(var s=-1.0;s<=1.0;s+=2.0) {
            let long=size*(0.85+0.2*rand());
            let slope=0.4*pitch+0.15*either_way();
            leaflet(foot,a+s*o.splay,long,slope,width,varied(colour,0.3),shape,s);
        }
    }
    leaflet(pinnate_at(at,lift,length,o.sag,0.97),a,size,0.4*pitch-0.1,width,varied(colour,0.3),shape,0.0);
}
// The table is from `strap`, or from `toothed` for a leaflet of our own. Those start with 0
// instead of a number of rows. For `outer`, see `toothed_half`.
fn leaflet(at:vec3f,a:f32,length:f32,pitch:f32,width:f32,colour:vec3f,shape:u32,outer:f32) {
    // A blade arches by a tenth of the length that it covers from above.
    let level=length/sqrt(1.0+pitch*pitch);
    if number(shape)>0.0 {ray(at,a,length,pitch,width,colour,0.1*level,shape,STILL); return;}
    let dir=normalize(polar(a,1.0,pitch+0.4));
    let chord=polar(a,1.0,pitch);
    let bend=acos(clamp(dot(dir,normalize(chord)),-1.0,1.0));
    own_leaf(at,dir,length*cos(bend),2.0*bend,outer,varied(colour,0.2),shape);
}

// Our own leaves ----------------------------------------------------------------------------

// A toothed leaflet or lobed leaf of `flora_leaf_halves`. `shape` is a table from `toothed` or
// `lobed`. It starts at `at` along `dir`, and its tip has bent over by the angle `bend`. For
// `outer`, see `toothed_half`.
fn own_leaf(at:vec3f,dir:vec3f,size:f32,bend:f32,outer:f32,colour:vec3f,shape:u32) {
    put(Piece(vec4f(at,size),vec4f(dir,bend),vec4f(UP,outer),vec4f(0.0),colour,shape,d::LEAF,limb,BLADE,state,vec3f(0.0),0.0));
}
// The same for a leaf whose tip is `length` further along the level direction `side` and `rise` higher
// than its foot, and whose middle is `arch` above the line between them.
fn arched_leaf(at:vec3f,side:vec3f,length:f32,rise:f32,arch:f32,outer:f32,colour:vec3f,shape:u32) {
    // The slopes of its middle at the foot and at the tip.
    let first=atan2(rise+4.0*arch,length);
    let last=atan2(rise-4.0*arch,length);
    let chord=sqrt(length*length+rise*rise);
    own_leaf(at,side*cos(first)+UP*sin(first),chord*cos(0.5*(first-last)),first-last,outer,colour,shape);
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
fn mark(row:u32,middle:vec3f,ahead:vec3f,r:f32) {mark_with(row,middle,ahead,r,0.0);}
// The same with one more number for the surface, which it finds as `Mark::more`.
fn mark_with(row:u32,middle:vec3f,ahead:vec3f,r:f32,more:f32) {
    let at=first_mark+row/2u;
    if at>=arrayLength(&pieces) {return;}
    if row%2u==0u {
        pieces[at]=Piece(vec4f(middle,r),vec4f(ahead,more),vec4f(0.0),vec4f(0.0),vec3f(0.0),0u,0u,0u,0u,0u,vec3f(0.0),0.0);
    } else {
        pieces[at].c=vec4f(middle,r);
        pieces[at].d=vec4f(ahead,more);
    }
}
struct Mark {middle:vec3f, r:f32, ahead:vec3f, more:f32}
fn mark_of(q:Piece,row:u32) -> Mark {
    let at=q.state+row/2u;
    if row%2u==0u {return Mark(pieces[at].a.xyz,pieces[at].a.w,pieces[at].b.xyz,pieces[at].b.w);}
    return Mark(pieces[at].c.xyz,pieces[at].c.w,pieces[at].d.xyz,pieces[at].d.w);
}

// Begins a tube of `rows` rings of squares. Call `mark` for each row from 0 to `rows`, with
// points at a distance of `REACH` along the path on both sides for the direction.
const REACH=0.001;
fn begin_tube(rows:u32,cols:u32,colour:vec3f,material:u32) {
    begin_tube_as(rows,cols,colour,material,PLAIN,vec3f(0.0));
}
// The same with markings. `look` is a number of `look_bark`, and `paint` the colour for them.
fn begin_tube_as(rows:u32,cols:u32,colour:vec3f,material:u32,look:u32,paint:vec3f) {
    closed_herb(TRACED,rows,cols,material,Herb(vec4f(0.0),vec4f(0.0),vec4f(0.0),vec4f(0.0),colour,paint,f32(look)));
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
    return Sample(on_hoop(TAU*at.u,m.r),vec2f(at.u,at.t),look_bark(u32(q.extra),at.t,TAU*(at.u%1.0),q.colour,q.tip));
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

// A spine: one flat, straight ribbon that narrows almost to a point.
fn needle(at:vec3f,dir:vec3f,length:f32,width:f32,colour:vec3f) {needle_across(at,dir,length,width,colour,cross(dir,UP));}
// The same with the direction of its width, which can have any length.
fn needle_across(at:vec3f,dir:vec3f,length:f32,width:f32,colour:vec3f,across:vec3f) {
    var side=across;
    if dot(side,side)<1e-6 {side=vec3f(1.0,0.0,0.0);}
    herb(NEEDLE,1u,1u,BARK,Herb(vec4f(at,width),vec4f(at+dir*length,0.0),vec4f(normalize(side),0.0),vec4f(0.0),colour,
        vec3f(0.0),0.0));
}
fn needle_sample(q:Piece,at:Spot) -> Sample {
    let pos=mix(q.a.xyz,q.b.xyz,at.t)+q.c.xyz*((at.u-0.5)*q.a.w*(1.0-0.92*at.t));
    return Sample(pos,vec2f(at.u,at.t),q.colour*(0.86+0.3*at.t));
}

// Begins a soft thread of `rows` squares. Call `mark` for each row, with any direction. `side` is
// the direction of its width, and can have any length.
fn begin_thread(rows:u32,width:f32,colour:vec3f,side:vec3f) {
    herb(THREAD,rows,1u,FRUIT,Herb(vec4f(normalize(side),width),vec4f(0.0),vec4f(0.0),vec4f(0.0),colour,vec3f(0.0),0.0));
    link_marks(rows);
}
fn thread_sample(q:Piece,at:Spot) -> Sample {
    let m=mark_of(q,at.row);
    return Sample(m.middle+q.a.xyz*((at.u-0.5)*q.a.w*(1.0-0.75*at.t)),vec2f(at.u,at.t),q.colour*(0.86+0.22*at.t));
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

// A ball that is only `depth` times as thick in one direction as in the other.
fn flat_ball(at:vec3f,axis:vec3f,w:f32,h:f32,depth:f32,colour:vec3f,rows:u32,cols:u32,material:u32) {
    begin_net(rows,cols,material,true);
    for(var j=0u;j<=rows;j++) {
        let t=f32(j)/f32(rows);
        let high=PI*(t-0.5);
        let r=w*max(0.004,cos(high));
        for(var i=0u;i<cols;i++) {
            let a=TAU*f32(i)/f32(cols);
            knot(at+axis*(h*sin(high))+around(axis,0.0)*(cos(a)*r)+around(axis,0.5*PI)*(sin(a)*r*depth),
                colour*(0.79+0.31*t));
        }
    }
}

// The point on the flat faces of an upright `bulb`, measured from its middle. `y` is its height, from
// -1 at the foot to 1 at the top, and `a` its angle for `polar`. The other arguments are those that
// drew the bulb, whose look must not depend on the angle.
fn on_bulb(y:f32,a:f32,w:f32,h:f32,rows:u32,cols:u32,look:u32) -> vec3f {
    let row=(asin(y)/PI+0.5)*f32(rows);
    // `around` starts elsewhere than `polar`, and runs the other way.
    let column=fract(-a/TAU-0.25)*f32(cols);
    let left=around(UP,TAU*floor(column)/f32(cols));
    let right=around(UP,TAU*(floor(column)+1.0)/f32(cols));
    let out=mix(left,right,fract(column));
    return mix(out*bulb_ring(floor(row),w,rows,look)+UP*(h*bulb_height(floor(row),rows)),
        out*bulb_ring(floor(row)+1.0,w,rows,look)+UP*(h*bulb_height(floor(row)+1.0,rows)),fract(row));
}
fn bulb_height(row:f32,rows:u32) -> f32 {return sin(PI*(row/f32(rows)-0.5));}
fn bulb_ring(row:f32,w:f32,rows:u32,look:u32) -> f32 {
    return w*max(0.004,cos(PI*(row/f32(rows)-0.5)))*look_radius(look,bulb_height(row,rows),0.0,vec3f(0.0));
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
    petals_marked(at,axis,r,colour,spin,o,shape,vec3f(0.0));
}
// The same with a colour for the markings of the shape.
fn petals_marked(at:vec3f,axis:vec3f,r:f32,colour:vec3f,spin:f32,o:Ring,shape:u32,mark:vec3f) {
    for(var i=0u;i<o.n;i++) {
        let a=spin+(f32(i)+select(0.0,0.5,o.ring%2u==1u))*TAU/f32(o.n)+0.05*either_way();
        let dir=around(axis,a);
        let length=r*o.length*(0.96+0.08*rand());
        let tip=o.tip+0.07*either_way();
        shaped_as(at+axis*(0.012*r*f32(o.ring))+dir*(0.02*r),dir,axis,length,r*o.width,colour,o.foot,tip,shape,
            Turn(0.0,0.0,mark));
    }
}
// A smooth flower of `layers` whorls with up to `petals` petals each, whose inner ones stand
// steeper. `inner` is the size of the innermost whorl, and `dome` how far it is raised, as shares
// of `r`. `shape` is a table from `corolla`.
struct Corolla {petals:f32, layers:u32, cup:f32, inner:f32, dome:f32, throat:vec3f, spin:f32}
fn corolla(at:vec3f,axis:vec3f,r:f32,colour:vec3f,o:Corolla,shape:u32) {
    for(var l=0u;l<o.layers;l++) {
        let k=f32(l)/f32(max(1u,o.layers-1u));
        let n=u32(max(3.0,floor(o.petals*(1.0-0.35*k)+0.5)));
        let size=r*(1.0-(1.0-o.inner)*k);
        for(var i=0u;i<n;i++) {
            let a=o.spin+(f32(i)+0.5*f32(l%2u)+0.06*either_way())*TAU/f32(n)+0.13*f32(l);
            herb(COROLLA_PETAL,u32(number(shape)),u32(number(shape+1u)),PETAL,Herb(vec4f(at,r),vec4f(around(axis,a),size),
                vec4f(axis,o.cup+k*(1.25-0.55*o.cup)),vec4f(o.throat,(0.015*f32(l)+o.dome*k)*r),varied(colour,0.14),
                vec3f(f32(i),0.0,0.0),f32(shape)));
        }
    }
}
fn corolla_petal(q:Piece,at:Spot) -> Sample {
    let table=u32(q.extra);
    let t=at.t;
    let x=2.0*at.u-1.0;
    let size=q.b.w;
    let lift=q.c.w;
    let bowl=number(table+10u);
    let reach=size/sqrt(1.0+0.55*lift*lift);

    let blunt=max(number(table+9u),sqrt(max(0.0,1.0-power(t,number(table+3u)))));
    let w=size*number(table+2u)*(0.06+1.12*power(t,number(table+4u))*blunt);
    let rise=size*(lift*(power(t,0.75+bowl)-1.6*number(table+5u)*t*t*t)+number(table+6u)*x*x*(0.4+w/size));
    let wave=number(table+8u)*size*t*t*sin(9.0*x+7.0*t+2.1*q.tip.x)*abs(x);
    let out=number(table+7u)*q.a.w
        +reach*(t+(sin(0.6*PI*t)-t)*min(1.0,bowl))*(1.0-(0.1+0.12*bowl)*x*x*t);
    let pos=q.a.xyz+q.b.xyz*out+cross(q.c.xyz,q.b.xyz)*(x*w)+q.c.xyz*(rise+wave+q.d.w);
    return Sample(pos,vec2f(at.u,t),mix(q.d.xyz,q.colour,saturate(3.2*t-0.12))*(0.94+0.12*t-0.05*x*x));
}

// A flower with a tube that sags by `sag` and opens into `lobes` short lobes, whose length is
// `cut`. `r` is about its radius, `flare` how wide it opens, and `tip` the colour there.
struct Trumpet {flare:f32, lobes:f32, sag:f32, rows:u32, cols:u32, cut:f32, tip:vec3f}
fn trumpet(at:vec3f,dir:vec3f,length:f32,r:f32,colour:vec3f,o:Trumpet) {
    begin_net(o.rows,o.cols,PETAL,true);
    for(var j=0u;j<=o.rows;j++) {
        let t=f32(j)/f32(o.rows);
        let ahead=min(1.0,t+REACH);
        let behind=max(0.0,t-REACH);
        next_hoop(j,at+dir*(length*t)-UP*(o.sag*length*t*t),
            dir*(ahead-behind)-UP*(o.sag*(ahead*ahead-behind*behind)));
        let mouth=saturate((t-0.7)/0.3);
        let width=r*(0.3+0.62*sin(0.5*PI*min(1.0,1.7*t))+(o.flare-0.9)*power(mouth,1.6));
        let c=mix(colour,o.tip,saturate(3.0*t-1.6))*(0.86+0.2*t);
        for(var i=0u;i<o.cols;i++) {
            let a=TAU*f32(i)/f32(o.cols);
            knot(on_hoop(a,width)+dir*(o.cut*r*cos(o.lobes*a)*mouth),c);
        }
    }
}

// A simple open flower with a round heart. Its petals are straps, with a table for `shape`, and
// stand up by `cup`. Every one of its `layers` is smaller and steeper than the one below. With
// `filled`, stamens stand around the heart.
struct Bloom {petals:f32, layers:u32, cup:f32, spread:f32, heart:vec3f, phase:f32, filled:bool}
fn bloom(at:vec3f,axis:vec3f,r:f32,colour:vec3f,o:Bloom,shape:u32) {
    for(var l=0u;l<o.layers;l++) {
        let k=f32(l)/f32(o.layers);
        let n=max(3.0,floor(o.petals*(1.0-0.35*k)+0.5));
        for(var i=0u;i<u32(n);i++) {
            let a=o.phase+(f32(i)+0.04*either_way())*TAU/n+f32(l)*TURN;
            let reach=r*(1.0-0.73*k)*(0.97+0.055*either_way());
            let rise=(o.cup+0.74*k+0.065*either_way())*r;
            let twist=0.28*either_way();
            strap(at+axis*(0.13*k*r),around(axis,a),axis,reach*o.spread,rise,reach*min(0.67,4.25/n),colour*(1.0-0.28*k),
                r*(0.095-0.32*k),shape,Sway(0.0,twist,vec3f(0.0)));
        }
    }
    ball(at+axis*(r*(0.18+0.16*o.cup)),axis,0.235*r/(1.0+0.55*o.cup),0.18*r,o.heart,4u,8u,FRUIT);
    ball(at,axis,0.09*r,0.09*r,base(),3u,5u,BARK);
    if !o.filled {return;}
    for(var i=0u;i<16u;i++) {
        let foot=at+around(axis,f32(i)*TURN)*(0.22*r*sqrt(f32(i)/16.0))+axis*(r*(0.34+0.1*rand()));
        ball(foot,UP,0.043*r,0.061*r,varied(o.heart,0.28),3u,4u,FRUIT);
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
        case STRAP:{return strap_sample(q,at);}
        case NEEDLE:{return needle_sample(q,at);}
        case THREAD:{return thread_sample(q,at);}
        case COROLLA_PETAL:{return corolla_petal(q,at);}
        default:{return speck_sample(q,at);}
    }
}
