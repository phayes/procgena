// Turns the pieces of a planned plant into triangles, one invocation for each piece. After
// ProcThreeTree 2.31.0, plants/wild-organs.js and plants/wild-plan.js. See
// flora/LICENSE-TreeGen.
import package::flora_common::{p, draw, vertices, bounds, Vertex, tag, skin_tag};
import package::surface::{PI, UP, unit};
import nibe_gpu::bits::float::ordered::{encode_ordered_vec3f, decode_ordered_vec3f};
import package::flora_plan_data as d;
import package::flora_plan_data::{word, number, numbers, colour_at, plan_scale, state, rand, vary, around, plane,
    on_plane, stem_point, fit, fitted, fitted_normal, Fit, Plane, Piece, Sample, pieces, stems, STEP};
import package::flora_leaf_halves::{half_corner, row_corners};
import package::flora_plan_leaves::{begin_leaf, begin_half, half_size, crease};
import package::flora_plan_brush::{CONE, RIBBED, PEAR, LEMON, ALMOND};
import package::flora_plan_own::{own_sample, FOLDED_LEAF};
import package::flora_plan_cacti::cactus_place;
import package::flora_plants_surfaces::translucent;
import package::flora_order::{begin_piece, claim, counting, end_piece};

const TAU=6.28318530717959;

// The surface that `sample` computes: a grid of `rows` by `cols` quads.
const TUBE=1u;
const FLAT=2u;
const OUTLINE=3u;
const LATHE=4u;
const BALL=5u;
const SPATHE=6u;
const HOOD=7u;
const RIBBON=8u;
const BEAD=9u;
const OWN=10u;
struct Surface {
    kind:u32, rows:u32, cols:u32, panel:u32,
    // Middle, axis and direction at angle 0 of a round surface. Flat ones use `sheet_plane`.
    base:vec3f, size:f32, axis:vec3f, width:f32,
    // Colour at the foot and, for a tube, at the tip.
    colour:vec3f, r0:f32, end:vec3f, r1:f32,
    // The sheet record of a flat surface, or the profile of a lathe.
    data:u32,
    shade:u32, shades:u32,
}
var<private> surface:Surface;
var<private> sheet_plane:Plane;
var<private> piece:Piece;

// The points of the current tube.
const MOST_KNOTS=24u;
var<private> knots:array<vec3f,MOST_KNOTS>;
var<private> knot_count:u32;

// Three rows of samples, which is enough to find the normals of the middle one, and the
// normals of two rows.
const WIDEST=97u;
var<private> samples:array<array<Sample,WIDEST>,3>;
var<private> normals:array<array<vec3f,WIDEST>,2>;

// Tubes ------------------------------------------------------------------------------------

// A cubic between b and c whose speed follows the distances to a and d, as in three.js's
// centripetal CatmullRomCurve3.
fn spline(a:vec3f,b:vec3f,c:vec3f,e:vec3f,t:f32) -> vec3f {
    var step=vec3f(sqrt(distance(a,b)),sqrt(distance(b,c)),sqrt(distance(c,e)));
    if step.y<1e-4 {step.y=1.0;}
    if step.x<1e-4 {step.x=step.y;}
    if step.z<1e-4 {step.z=step.y;}
    let into=((b-a)/step.x-(c-a)/(step.x+step.y)+(c-b)/step.y)*step.y;
    let out=((c-b)/step.y-(e-b)/(step.y+step.z)+(e-c)/step.z)*step.y;
    return b+t*(into+t*(3.0*(c-b)-2.0*into-out+t*(2.0*(b-c)+into+out)));
}
fn along_knots(t:f32) -> vec3f {
    if knot_count==2u {return mix(knots[0],knots[1],t);}
    let last=knot_count-1u;
    let at=f32(last)*t;
    let i=min(u32(floor(at)),last-1u);
    let b=knots[i];
    let c=knots[i+1u];
    var a=2.0*b-c;
    if i>0u {a=knots[i-1u];}
    var e=2.0*c-b;
    if i+2u<knot_count {e=knots[i+2u];}
    return spline(a,b,c,e,at-f32(i));
}

// Each ring of a tube takes its first direction from the ring before, so that the tube
// doesn't twist.
var<private> ring_middle:vec3f;
var<private> ring_side:vec3f;
var<private> ring_across:vec3f;
fn next_ring(row:u32) {
    let t=f32(row)/f32(surface.rows);
    let dir=unit(along_knots(min(1.0,t+0.02))-along_knots(max(0.0,t-0.02)));
    if row==0u {ring_side=around(dir,0.0);}
    ring_side=unit(ring_side-dir*dot(ring_side,dir));
    ring_across=cross(dir,ring_side);
    ring_middle=along_knots(t);
}

// Markings ---------------------------------------------------------------------------------

// `t` runs from foot to tip, `x` across, and `y` is the distance from the stalk of a sheet
// with an outline, or `t`. `column` counts the corners of the mesh across the surface.
fn marked(colour:vec3f,t:f32,x:f32,y:f32,column:u32) -> vec3f {
    var c=colour;
    for(var i=0u;i<surface.shades;i++) {
        let at=surface.shade+i*d::SHADE_WORDS;
        let mixes=word(at+d::SHADE_MIXES)!=0u;
        let ramp=numbers(at+d::SHADE_RAMP);
        let limits=numbers(at+d::SHADE_LIMITS);
        let s=numbers(at+d::SHADE_SCALE);
        let a=abs(x);
        var strength=number(at+d::SHADE_STRENGTH);
        var amount=dot(ramp,vec4f(1.0,t,a,t*t));
        if mixes {amount=saturate(amount);}

        var top=limits.y;
        var shown=true;
        switch word(at+d::SHADE_PATTERN) {
            case 1u:{shown=abs(cos(s.x*PI*x))>0.9;}
            case 2u:{shown=column%u32(s.x)==u32(s.y);}
            case 3u:{strength+=s.z*sin(s.x*t+s.y*x);}
            case 4u:{shown=sin(s.x*t+s.y*x)*cos(s.z*x+s.w*t)>0.34;}
            case 5u:{shown=sin(s.x*t+s.y*x)>0.1 && abs(sin(s.z*x))>0.3;}
            case 6u:{
                let u=3.1*x+1.7;
                let v=y*s.x/26.0;
                let n=sin(2.3*u+1.9*sin(1.3*v))+sin(1.7*v+2.1*sin(1.9*u));
                amount*=saturate(2.0*(n-0.35));
            }
            case 7u:{shown=abs(sin(s.x*atan2(x,y)))<s.y*(s.z-t)+s.w;}
            case 8u:{amount=s.z/strength+max(0.0,(max(a,1.05*t)-s.x)/s.y);}
            case 9u:{amount*=max(0.0,1.0-length(vec2f((t-s.x)/s.y,x/s.z)));}
            case 10u:{shown=x<0.0;}
            case 11u:{shown=abs(t-s.x+s.y*a)<s.z;}
            case 12u:{shown=t<s.x-s.y*x*x;}
            case 13u:{top+=s.x*cos(s.y*x);}
            default:{}
        }
        if !shown || t<=limits.x || t>=top || a<=limits.z || a>=limits.w {continue;}
        if mixes {
            c=mix(c,colour_at(at+d::SHADE_COLOUR),min(1.0,strength*amount));
        } else {
            c*=strength*amount;
        }
    }
    return c;
}

// Sheets -----------------------------------------------------------------------------------

// Half the width of a sheet at `t`, as a fraction of the widest point. The order is that of
// `procgena_flora::plan::Shape`.
fn half_width(shape:u32,t:f32) -> f32 {
    switch shape {
        case 0u:{return pow(max(0.0,sin(PI*pow(t,0.78))),0.95);}
        case 1u:{return pow(max(0.0,sin(PI*pow(t,0.9))),0.62);}
        case 2u:{return min(1.0,0.45+3.0*t)*sqrt(max(0.0,1.0-pow(t,4.0)));}
        case 3u:{return min(1.0,0.6+4.0*t)*pow(max(0.0,1.0-t*t),0.8);}
        case 4u:{
            if t<0.72 {return 0.2+0.8*pow(sin(0.5*PI*max(0.0,(t-0.25)/0.47)),1.6);}
            return sqrt(max(0.0,1.0-pow((t-0.72)/0.28,2.4)));
        }
        case 5u:{return (0.1+0.9*pow(t,0.8))*sqrt(max(0.0,1.0-pow(t,9.0)));}
        case 6u:{return 0.1+0.9*pow(t,0.8);}
        case 7u:{return (0.1+0.9*pow(t,0.7))*pow(max(0.0,1.0-pow(t,12.0)),0.4);}
        case 8u:{
            let x=2.0*t-1.0;
            return pow(max(0.0,1.0-x*x),0.4);
        }
        case 9u:{
            let foot=0.13+0.87*sin(0.5*PI*min(1.0,t/0.68));
            if t<0.68 {return foot;}
            return foot*sqrt(max(0.0,1.0-pow((t-0.68)/0.32,2.2)));
        }
        case 10u:{
            let foot=0.35+0.65*sin(0.5*PI*min(1.0,t/0.45));
            if t<0.45 {return foot;}
            return foot*pow(max(0.0,cos(0.5*PI*(t-0.45)/0.55)),0.7);
        }
        default:{return min(1.0,0.35+2.4*t)*sqrt(max(0.0,1.0-pow(t,7.0)));}
    }
}

// The cross-section of a fleshy leaf: flat above, with a keel below.
const KEEL=array<vec2f,7>(vec2f(-1.0,0.0),vec2f(0.0,0.12),vec2f(1.0,0.0),vec2f(0.55,-0.62),
    vec2f(0.0,-1.15),vec2f(-0.55,-0.62),vec2f(-1.0,0.0));

fn sheet_number(field:u32) -> f32 {return number(surface.data+field);}

fn flat_sample(row:u32,column:u32) -> Sample {
    let t=f32(row)/f32(surface.rows);
    let u=f32(column)/f32(surface.cols);
    let last=row==surface.rows;
    let length=sheet_plane.length;
    let shape=word(surface.data+d::SHEET_SHAPE);

    let thick=sheet_number(d::SHEET_THICK);
    if thick>0.0 {
        let w=surface.width*select(max(0.1,half_width(shape,t)),0.12,last);
        var keel=KEEL;
        let q=keel[column];
        var c=surface.colour*(0.82+0.24*t+select(0.0,0.08,q.y==0.0));
        if word(surface.data+d::SHEET_HAS_EDGE)!=0u {
            c=mix(c,colour_at(surface.data+d::SHEET_EDGE),0.8*max(0.0,3.4*t-2.4));
        }
        return Sample(on_plane(sheet_plane,q.x*w,length*t,q.y*w*thick),vec2f(0.15+0.1*u,0.06*t),c);
    }

    // Lobes, teeth and cuts change the width of alternate rows, or the end of alternate
    // columns.
    let x=2.0*u-1.0;
    var w=surface.width*max(select(0.06,0.02,last),half_width(shape,t));
    if shape==6u && last {w*=0.94;}
    let lobes=word(surface.data+d::SHEET_LOBES);
    if lobes>0u {
        w*=1.0-sheet_number(d::SHEET_DEPTH)*(0.5+0.5*cos(0.5*PI*f32(row%4u)))*min(1.0,6.0*t);
    } else if row%2u==1u {
        w*=1.0-sheet_number(d::SHEET_TEETH);
    }
    var y=length*t;
    if lobes>0u && t<0.98 {y+=sheet_number(d::SHEET_SWEEP)*abs(x)*w;}
    y-=length*sheet_number(d::SHEET_NOTCH)*pow(t,5.0)*pow(1.0-abs(x),1.4);
    if shape==6u {y-=length*0.13*t*x*x;}
    if column%2u==1u {y-=length*sheet_number(d::SHEET_FRINGE)*pow(t,8.0);}

    let lift=w*(2.0*sheet_number(d::SHEET_FOLD)*x*x+sheet_number(d::SHEET_RIPPLE)*sin(9.0*t+5.0*x));
    let pale=select(0.0,0.1,abs(x)<0.05 && surface.panel==0u);
    let c=marked(surface.colour*(0.8+0.24*t+pale),t,x,t,column);
    return Sample(on_plane(sheet_plane,x*w,y,lift),vec2f(u,0.04+0.92*t),c);
}

fn outline_sample(row:u32,column:u32) -> Sample {
    let t=f32(row)/f32(surface.rows);
    let length=sheet_plane.length;
    // One half of the outline is stored. The other mirrors it.
    let points=word(surface.data+d::SHEET_POINTS);
    let mirrored=column>=points;
    let index=select(column,2u*points-2u-column,mirrored);
    var q=colour_at(word(surface.data+d::SHEET_OUTLINE)+3u*index);
    if mirrored {q.x=-q.x;}

    let tooth=row==surface.rows && column%2u==1u;
    let s=t*select(1.0,1.0-sheet_number(d::SHEET_TEETH),tooth);
    let x=q.x*s*sheet_number(d::SHEET_WIDTH);
    let y=q.y*s;
    // The corners at the foot are in one place. Markings that depend on the direction still
    // need the side that each corner belongs to.
    let side=select(y,select(1e-6,-1e-6,q.y<0.0),row==0u);
    let c=marked(surface.colour*(0.88+0.16*t+sheet_number(d::SHEET_NERVE)*q.z),t,x,side,column);
    let lift=1.6*sheet_number(d::SHEET_CUP)*x*x+sheet_number(d::SHEET_WAVE)*t*t*sin(1.7*f32(column));

    let extent=colour_at(surface.data+d::SHEET_EXTENT);
    var uv=vec2f(0.5+0.46*q.x*s/extent.x,(q.y*s-extent.y)/extent.z);
    if word(surface.data+d::SHEET_PALMATE)!=0u {uv=vec2f(f32(column)/f32(surface.cols),0.45+0.02*t);}
    return Sample(on_plane(sheet_plane,x*length,y*length,lift*length),uv,c);
}

// A leaf that is folded along an arched midrib. `sheet_plane` holds its rise as the pitch, its
// arch as the droop and its twist as the roll.
fn ribbon_sample(row:u32,column:u32) -> Sample {
    let t=f32(row)/f32(surface.rows);
    let u=f32(column)/f32(surface.cols);
    var x=2.0*u-1.0;
    // A pale margin is a narrow rim, whatever the number of columns.
    let margin=word(surface.data+d::RIBBON_HAS_MARGIN)!=0u;
    if margin && abs(x)==0.5 {x*=1.36;}
    let b=sheet_plane;
    let phase=surface.size;

    // Half the width here, which teeth take from every second row, or in the shape of a saw.
    var tooth=select(1.0,1.0-number(surface.data+d::RIBBON_SERRATION),row%2u==1u);
    let teeth=number(surface.data+d::RIBBON_TEETH);
    if teeth>0.0 {tooth=1.0-0.16*(1.0-fract(teeth*f32(row)/f32(surface.rows)));}
    let shape=number(surface.data+d::RIBBON_SHAPE);
    // A strap, with the same width at its ends, has the shape 0.
    var blunt=1.0;
    if shape>0.0 {blunt=pow(max(0.0,sin(PI*t)),shape);}
    let half=surface.width*(0.022+blunt*(1.0+number(surface.data+d::RIBBON_FLARE)*(t-0.5)))*tooth;

    let waves=sin(12.0*t+phase+6.0*x)+0.41*sin(27.0*t+13.0*x);
    let lift=number(surface.data+d::RIBBON_FOLD)*x*x+number(surface.data+d::RIBBON_RIPPLE)*waves*t;
    let twist=b.roll*t*t;
    let notch=number(surface.data+d::RIBBON_NOTCH);
    let out=b.length*(t-notch*pow(t,6.0)*(1.0-x*x));
    let pos=b.base+b.dir*out+b.axis*(b.pitch*t+4.0*b.droop*t*(1.0-t))
        +b.across*(x*half*cos(twist))+b.axis*(half*(lift+x*sin(twist)));

    let light=(0.65+0.48*sqrt(t))*(1.0-0.11*abs(x)+0.045*sin(12.0*x+phase+6.0*t));
    var c=surface.colour*light;
    if margin && abs(x)>0.9 {c=mix(c,colour_at(surface.data+d::RIBBON_MARGIN),0.92);}
    let tipped=piece.kind==d::RIBBON && piece.d.w>0.0;
    if tipped || word(surface.data+d::RIBBON_HAS_TIP)!=0u {
        var tip=piece.tip;
        if !tipped {tip=colour_at(surface.data+d::RIBBON_TIP);}
        c=mix(c,tip,min(1.0,1.3*pow(t,1.4)));
    }
    if surface.panel==1u && notch>0.0 && t>0.86 && abs(x)<0.45 {c*=0.46;}
    return Sample(pos,vec2f(u,t),c);
}

// Round surfaces ---------------------------------------------------------------------------

fn round_sample(row:u32,column:u32) -> Sample {
    let t=f32(row)/f32(surface.rows);
    let u=f32(column)/f32(surface.cols);
    if surface.kind==TUBE {
        let r=mix(surface.r0,surface.r1,t);
        let pos=ring_middle+ring_side*(r*cos(TAU*u))+ring_across*(r*sin(TAU*u));
        return Sample(pos,vec2f(u,0.01+0.02*t),mix(surface.colour,surface.end,t));
    }

    var rise:f32;
    var r:f32;
    var c=surface.colour;
    if surface.kind==BALL {
        let a=PI*(t-0.5);
        rise=surface.r1*sin(a);
        r=max(0.02*surface.r0,surface.r0*cos(a));
        c*=0.8+0.3*t;
    } else {
        rise=surface.size*number(surface.data+2u*row);
        r=surface.size*number(surface.data+2u*row+1u);
        c=marked(c,t,u,t,column);
    }
    return Sample(surface.base+surface.axis*rise+around(surface.axis,TAU*u)*r,vec2f(u,0.1+0.8*t),c);
}

// A ball that stops just short of its poles.
fn bead_sample(row:u32,column:u32) -> Sample {
    let u=f32(column)/f32(surface.cols);
    let a=PI*((f32(row)+0.016)/(f32(surface.rows)+0.032)-0.5);
    let z=sin(a);
    var r=surface.r0*cos(a);
    switch surface.data {
        // A cone, which is knobbly, and narrower on top.
        case CONE:{r*=1.0-0.29*z+0.061*cos(6.0*TAU*u+14.0*a);}
        case RIBBED:{r*=1.0+0.14*cos(8.0*TAU*u)-0.11*z*z;}
        case PEAR:{r*=(1.0+0.36*z-0.109*cos(4.0*z))*(1.0+0.19*z);}
        case LEMON:{r*=1.0-0.115*z*z+0.032*cos(9.0*TAU*u);}
        case ALMOND:{r*=0.87+0.1*cos(2.0*TAU*u)-0.16*z*z;}
        default:{}
    }
    let t=f32(row)/f32(surface.rows);
    let pos=surface.base+surface.axis*(z*surface.r1)+around(surface.axis,TAU*u)*r;
    return Sample(pos,vec2f(u,t),surface.colour*(0.74+0.4*t));
}

// The pulpit of a jack-in-the-pulpit: a tube whose rim rolls outwards at the front, and a
// hood that rises from its back and folds over the opening.
const PULPIT_PALE=vec3f(0.485149940,0.623960392,0.238397574);
const PULPIT_TALL=0.07;
const PULPIT_WIDE=0.019;
const HOOD_LENGTH=0.135;
fn hood_bend() -> f32 {return select(2.25,2.7,(word(d::PLANT_FLAGS)&d::IN_BUD)!=0u);}

fn spathe_sample(row:u32,column:u32) -> Sample {
    let t=f32(row)/f32(surface.rows);
    let u=f32(column)/f32(surface.cols);
    let front=0.5-0.5*cos(TAU*u);
    let lip=max(0.0,(t-0.82)/0.18);
    let radius=surface.size*PULPIT_WIDE*(0.5+0.5*pow(t,0.8)+0.45*lip*lip*front);
    let side=-cross(surface.axis,UP);
    let rise=surface.size*(PULPIT_TALL*t-0.004*pow(lip,3.0)*front);
    let pos=surface.base+UP*rise-surface.axis*(radius*cos(TAU*u))+side*(radius*sin(TAU*u));
    let c=mix(PULPIT_PALE,surface.colour,select(0.0,0.55,column%4u==2u));
    return Sample(pos,vec2f(u,t),c*(0.85+0.2*t));
}

fn hood_sample(row:u32,column:u32) -> Sample {
    let t=f32(row)/f32(surface.rows);
    let u=f32(column)/f32(surface.cols);
    // The back of the hood, one step at a time.
    var spine=vec2f(-PULPIT_WIDE,0.97*PULPIT_TALL);
    let bend=hood_bend();
    for(var j=0u;j<row;j++) {
        let e=bend*pow((f32(j)+0.5)/f32(surface.rows),0.95);
        spine+=vec2f(sin(e),cos(e))*(HOOD_LENGTH/f32(surface.rows));
    }

    // Each row is part of a circle that opens forwards.
    let e=bend*pow(t,0.95);
    let half=1.75*pow(max(0.0,1.0-pow(t,1.7)),0.9)+0.02;
    let radius=PULPIT_WIDE*(1.0+0.45*sin(PI*min(1.0,1.15*t)));
    let phi=(2.0*u-1.0)*half;
    let side=-cross(surface.axis,UP);
    let inward=surface.axis*cos(e)-UP*sin(e);
    let at=surface.axis*spine.x+UP*spine.y+side*(radius*sin(phi))+inward*(radius*(1.0-cos(phi)));
    let stripe=select(PULPIT_PALE,surface.colour,column%2u==1u)*(0.85+0.2*t);
    return Sample(surface.base+at*surface.size,vec2f(u,t),mix(stripe,surface.colour,0.4+0.6*t));
}

// The mesh ---------------------------------------------------------------------------------

fn fill_row(row:u32) {
    if surface.kind==TUBE {next_ring(row);}
    for(var i=0u;i<=surface.cols;i++) {
        var v:Sample;
        switch surface.kind {
            case FLAT:{v=flat_sample(row,i);}
            case OUTLINE:{v=outline_sample(row,i);}
            case SPATHE:{v=spathe_sample(row,i);}
            case HOOD:{v=hood_sample(row,i);}
            case RIBBON:{v=ribbon_sample(row,i);}
            case BEAD:{v=bead_sample(row,i);}
            case OWN:{v=own_sample(piece,row,i);}
            default:{v=round_sample(row,i);}
        }
        // Drooping leaves come to rest on the ground instead of growing through it.
        if v.pos.y<0.0 && (word(d::PLANT_FLAGS)&d::RESTS)!=0u {v.pos.y*=0.04;}
        if is_measured {v.pos=fitted(v.pos,final_fit);}
        if d::is_stretched() {v.pos=d::stretched(v.pos);}
        samples[row%3u][i]=v;
    }
}

// Twice the area of a triangle, along its normal.
fn face(a:vec3f,b:vec3f,c:vec3f) -> vec3f {return cross(c-b,a-b);}

fn fill_normals(row:u32) {
    let above=(row+2u)%3u;
    let here=row%3u;
    let below=(row+1u)%3u;
    for(var i=0u;i<=surface.cols;i++) {
        let at=samples[here][i].pos;
        var n=vec3f(0.0);
        if row>0u {
            let b=samples[above][i].pos;
            if i>0u {
                let a=samples[above][i-1u].pos;
                n+=face(a,b,at)+face(a,at,samples[here][i-1u].pos);
            }
            if i<surface.cols {n+=face(b,samples[here][i+1u].pos,at);}
        }
        if row<surface.rows {
            let e=samples[below][i].pos;
            if i>0u {n+=face(samples[here][i-1u].pos,at,e);}
            if i<surface.cols {
                let c=samples[below][i+1u].pos;
                n+=face(at,samples[here][i+1u].pos,c)+face(at,c,e);
            }
        }
        normals[row%2u][i]=unit(n);
    }

    // Both edges of a closed surface are in the same place.
    if is_closed {
        let seam=unit(normals[row%2u][0]+normals[row%2u][surface.cols]);
        normals[row%2u][0]=seam;
        normals[row%2u][surface.cols]=seam;
    }
}

// Set while a measured plant is drawn, with its final size, and for each closed surface.
var<private> is_measured:bool;
var<private> final_fit:Fit;
var<private> is_closed:bool;

var<private> lowest:vec3f;
var<private> highest:vec3f;

fn corner(index:u32,row:u32,i:u32) {
    if index>=arrayLength(&vertices) {return;}
    let v=samples[row%3u][i];
    let pos=v.pos*plan_scale();
    lowest=min(lowest,pos);
    highest=max(highest,pos);

    // The texture holds four plain materials in its last quarter, each with a margin.
    var uv=v.uv;
    if surface.panel==0u && (word(d::PLANT_FLAGS)&d::LEAF_PICTURE)!=0u {uv.y*=0.025;}
    // The picture of a leaf is in the place of leaf tissue.
    let panel=select(surface.panel,0u,surface.panel==d::PICTURE);
    let tile=vec2f(f32(panel%2u),f32(panel/2u));
    if is_measured {
        uv=0.5*(tile+0.024+0.952*v.uv);
        if (word(d::PLANT_FLAGS)&d::CACTUS)!=0u {uv=cactus_place(piece,surface.panel,v.uv);}
        vertices[index]=Vertex(pos,2u,normals[row%2u][i],piece.limb,v.colour,2u,uv,skin_tag);
        return;
    }
    uv=0.5+0.25*(tile+0.055+0.89*uv);

    // The petals of stretched plants, which are grasses and crops, let no light through.
    let petal=uv.x>=0.75 && uv.y<=0.75 && !d::is_stretched();
    let c=select(v.colour,translucent(v.colour),petal);
    vertices[index]=Vertex(pos,2u,normals[row%2u][i],piece.limb,c,2u,uv,skin_tag);
}

// Draws `surface`. This is all the code of every surface, and the Metal compiler repeats it for
// each call. So the functions below only describe a surface, and few places draw it.
fn draw_surface() {
    let rows=surface.rows;
    let cols=surface.cols;
    var next=claim(rows*cols*6u);
    if counting {return;}
    for(var filled=0u;filled<=rows+1u;filled++) {
        if filled<=rows {fill_row(filled);}
        if filled==0u {continue;}

        // The normals of a row need the rows on both sides of it.
        let j=filled-1u;
        fill_normals(j);
        for(var i=1u;i<=cols && j>0u;i++) {
            corner(next,j-1u,i-1u);
            corner(next+1u,j-1u,i);
            corner(next+2u,j,i);
            corner(next+3u,j-1u,i-1u);
            corner(next+4u,j,i);
            corner(next+5u,j,i-1u);
            next+=6u;
        }
    }
}

// Shapes -----------------------------------------------------------------------------------

// Each of these describes a surface for `draw_surface`.

fn set_tube(r0:f32,r1:f32,colour:vec3f,end:vec3f,sides:u32,steps:u32) {
    surface=Surface(TUBE,steps,sides,0u,vec3f(0.0),1.0,UP,0.0,colour,r0,end,r1,0u,0u,0u);
}
fn set_ball(at:vec3f,axis:vec3f,w:f32,h:f32,colour:vec3f,sides:u32,rows:u32,panel:u32) {
    surface=Surface(BALL,rows,sides,panel,at,1.0,axis,0.0,colour,w,colour,h,0u,0u,0u);
}
fn set_sheet(sheet:u32,at:Plane,width:f32,colour:vec3f) {
    sheet_plane=at;
    let kind=select(FLAT,OUTLINE,word(sheet+d::SHEET_OUTLINE)!=0u);
    surface=Surface(kind,word(sheet+d::SHEET_ROWS),word(sheet+d::SHEET_COLS),word(sheet+d::SHEET_PANEL),
        at.base,1.0,at.axis,width,colour,0.0,colour,0.0,sheet,word(sheet+d::SHEET_SHADE),word(sheet+d::SHEET_SHADES));
}

fn set_ribbon(record:u32,at:vec3f,dir:vec3f,axis:vec3f,length:f32,width:f32,rise:f32,arch:f32,twist:f32,phase:f32,colour:vec3f) {
    sheet_plane=plane(at,dir,axis,length,rise,arch,twist);
    surface=Surface(RIBBON,word(record+d::RIBBON_ROWS),word(record+d::RIBBON_COLS),word(record+d::RIBBON_PANEL),
        at,phase,axis,width,colour,0.0,colour,0.0,record,0u,0u);
}

// Flowers ----------------------------------------------------------------------------------

// The middle of a flower, or of one copy of a group.
struct Place {
    // `own` is the number for `Spread::Own`.
    base:vec3f, spin:f32,
    axis:vec3f, r:f32, own:f32,
    // The direction in which the copy of the group points outwards.
    out:vec3f,
}
// One copy of a part.
struct Copy {
    shown:bool, number:u32,
    base:vec3f, lift:f32,
    // Outwards, a quarter turn further, and along the axis.
    out:vec3f, beside:vec3f, up:vec3f,
    axis:vec3f,
    spread:vec4f,
    colour:vec3f,
    // A colour to mix in once the brightness is known, and how much of it.
    late:vec4f,
}
// The colour of a copy whose brightness is multiplied by `gain`.
fn tinted(c:Copy,gain:f32) -> vec3f {return mix(c.colour*gain,c.late.xyz,c.late.w);}

// Values of `procgena_flora::plan::PartKind`.
const PART_STRIP=0u;
const PART_LATHE=1u;
const PART_BALL=2u;
const PART_TUBE=3u;
const PART_GROUP=4u;
const PART_SKIP=5u;
const PART_RIBBON=6u;
const PART_BEAD=7u;

fn has_random(part:u32,what:u32) -> bool {return (word(part+d::PART_RANDOM)&what)!=0u;}
// The random factor at `field`, or 1 if the part doesn't have that one.
fn factor(part:u32,what:u32,field:u32) -> f32 {
    if !has_random(part,what) {return 1.0;}
    return number(part+field)+number(part+field+1u)*rand();
}
// A number that differs between copies.
fn amount(field:u32,c:Copy) -> f32 {return dot(numbers(word(field)),c.spread);}
// A vector in the directions of a copy, with a fourth number for straight up.
fn local(field:u32,c:Copy) -> vec3f {
    return c.out*amount(field,c)+c.beside*amount(field+1u,c)+c.up*amount(field+2u,c)+UP*amount(field+3u,c);
}

// Turns the angle of a copy into directions. See `procgena_flora::plan::Frame`.
fn aim(c:ptr<function,Copy>,frame:u32,angle:f32,place:Place) {
    (*c).up=place.axis;
    switch frame {
        case 2u,3u:{
            let right=unit(cross(place.axis,select(UP,vec3f(0.3,1.0,0.2),frame==3u)));
            let top=unit(cross(right,place.axis));
            (*c).out=top*cos(angle)+right*sin(angle);
            (*c).beside=right*cos(angle)-top*sin(angle);
        }
        case 4u:{
            (*c).up=UP;
            (*c).out=d::ray(angle+place.spin);
            (*c).beside=d::ray(angle+place.spin+0.5*PI);
        }
        case 5u:{
            (*c).out=place.out;
            (*c).beside=cross(place.axis,place.out);
        }
        default:{
            let a=angle+select(0.0,place.spin,frame==0u);
            (*c).out=around(place.axis,a);
            (*c).beside=around(place.axis,a+0.5*PI);
        }
    }
}

// The numbers `1, p, q, s` of `procgena_flora::plan::Spread`.
fn spread_of(part:u32,k:u32,place:Place) -> vec4f {
    let u=(f32(k)+number(part+d::PART_OFFSET))/f32(word(part+d::PART_N));
    let bend=number(part+d::PART_FLAT);
    switch word(part+d::PART_SPREAD) {
        case 1u:{
            let y=1.0-number(part+d::PART_SPAN)*u;
            return vec4f(1.0,y,sqrt(max(0.0,1.0-bend*y*y)),max(0.0,y));
        }
        case 2u:{return vec4f(1.0,place.own,0.0,0.0);}
        default:{return vec4f(1.0,u,sqrt(u),sqrt(max(0.0,1.0-bend*u)));}
    }
}

fn copy_of(part:u32,k:u32,place:Place) -> Copy {
    var c:Copy;
    c.number=k;
    c.spread=spread_of(part,k,place);
    c.shown=true;
    if has_random(part,d::RANDOM_CHANCE) {c.shown=rand()>1.0-number(part+d::PART_CHANCE);}
    aim(&c,word(part+d::PART_FRAME),number(part+d::PART_ANGLE)+f32(k)*number(part+d::PART_STEP),place);

    // Where it is. Only the tip of a tube is raised.
    c.lift=amount(part+d::PART_LIFT,c)*factor(part,d::RANDOM_LIFT,d::PART_VARY_LIFT);
    c.base=place.base+place.r*local(part+d::PART_AT,c);
    if word(part+d::PART_KIND)!=PART_TUBE {c.base+=c.up*(place.r*c.lift);}
    c.axis=c.up;
    if word(part+d::PART_HAS_AXIS)==1u {c.axis=unit(local(part+d::PART_AXIS,c));}

    let every=word(part+d::PART_ACCENT);
    c.colour=colour_at(part+select(d::PART_COLOUR,d::PART_ACCENT_COLOUR,every>0u && k%max(every,1u)==0u));
    var mixed=number(part+d::PART_MIX_AMOUNT);
    if has_random(part,d::RANDOM_MIX) {mixed+=number(part+d::PART_MIX_AMOUNT+1u)*rand();}
    if word(part+d::PART_LATE)!=0u {
        c.late=vec4f(colour_at(part+d::PART_MIX),mixed);
    } else {
        c.colour=mix(c.colour,colour_at(part+d::PART_MIX),mixed);
    }
    return c;
}

fn set_strip(part:u32,c:Copy,r:f32) {
    var dir=c.out;
    if word(part+d::PART_HAS_DIR)!=0u {dir=unit(local(part+d::PART_DIR,c));}
    var axis=c.axis;
    if word(part+d::PART_HAS_AXIS)==2u {axis=select(UP,vec3f(1.0,0.0,0.0),abs(dir.y)>0.9);}

    let length=r*amount(part+d::PART_LEN,c)*factor(part,d::RANDOM_LEN,d::PART_VARY_LEN);
    let colour=tinted(c,factor(part,d::RANDOM_TINT,d::PART_VARY_TINT));
    var pitch=amount(part+d::PART_PITCH,c);
    if has_random(part,d::RANDOM_STIR) {pitch+=(rand()-0.5)*number(part+d::PART_STIR);}
    let sheet=word(part+d::PART_SHEET);
    let at=plane(c.base,dir,axis,length,pitch,amount(part+d::PART_DROOP,c),number(part+d::PART_ROLL));
    let fixed=amount(part+d::PART_W,c);
    set_sheet(sheet,at,select(r*number(sheet+d::SHEET_W),fixed,fixed>0.0),colour);
}

// Describes one copy of a part, for `draw_surface`. Returns false if there is nothing to draw.
fn set_copy(part:u32,c:Copy,r:f32) -> bool {
    let sides=word(part+d::PART_SIDES);
    let rows=word(part+d::PART_ROWS);
    switch word(part+d::PART_KIND) {
        case PART_STRIP:{set_strip(part,c,r);}
        case PART_LATHE:{
            let colour=tinted(c,factor(part,d::RANDOM_TINT,d::PART_VARY_TINT));
            surface=Surface(LATHE,rows,sides,word(part+d::PART_PANEL),c.base,r,c.axis,0.0,colour,0.0,colour,0.0,
                word(part+d::PART_LIST),word(part+d::PART_SHADE),word(part+d::PART_SHADES));
        }
        case PART_BALL,PART_BEAD:{
            let w=r*amount(part+d::PART_W,c);
            let h=r*amount(part+d::PART_LEN,c)*factor(part,d::RANDOM_LEN,d::PART_VARY_LEN);
            let colour=tinted(c,factor(part,d::RANDOM_TINT,d::PART_VARY_TINT));
            if word(part+d::PART_KIND)==PART_BALL {
                set_ball(c.base,c.axis,w,h,colour,sides,rows,word(part+d::PART_PANEL));
            } else {
                surface=Surface(BEAD,rows,sides,3u,c.base,1.0,c.axis,0.0,colour,w,colour,h,
                    word(part+d::PART_CONE),0u,0u);
            }
        }
        case PART_RIBBON:{
            let length=r*amount(part+d::PART_LEN,c)*factor(part,d::RANDOM_LEN,d::PART_VARY_LEN);
            let colour=tinted(c,factor(part,d::RANDOM_TINT,d::PART_VARY_TINT));
            set_ribbon(word(part+d::PART_SHEET),c.base,c.out,c.axis,length,r*amount(part+d::PART_W,c),
                r*amount(part+d::PART_RISE,c),r*amount(part+d::PART_ARCH,c),0.0,0.0,colour);
        }
        case PART_TUBE:{
            let list=word(part+d::PART_LIST);
            knot_count=word(part+d::PART_LIST_COUNT);
            for(var i=0u;i<knot_count;i++) {
                let raised=c.lift*f32(i)/f32(knot_count-1u);
                knots[i]=c.base+r*(local(list+4u*i,c)+c.up*raised);
            }
            let gain=factor(part,d::RANDOM_TINT,d::PART_VARY_TINT);
            set_tube(r*number(part+d::PART_RADII),r*number(part+d::PART_RADII+1u),tinted(c,gain),
                colour_at(part+d::PART_END)*gain,sides,rows);
        }
        default:{return false;}
    }
    return true;
}

// The random numbers that the last part started with.
var<private> repeated:u32;

// Runs before the copies of a part. Returns the state to go on with after them, for a part
// that repeats the numbers of the one before.
fn enter(part:u32) -> u32 {
    let after=state;
    if has_random(part,d::RANDOM_AGAIN) {state=repeated;}
    repeated=state;
    return after;
}

fn draw_flower() {
    let flower=piece.data;
    let list=flower+select(d::FLOWER_CLOSED,d::FLOWER_OPEN,piece.d.x>0.0);
    let place=Place(piece.a.xyz,piece.a.w,piece.b.xyz,piece.b.w,piece.d.y,vec3f(0.0));
    state=piece.state;
    for(var i=0u;i<word(list+1u);i++) {
        let part=word(list)+i*d::PART_WORDS;
        let n=word(part+d::PART_N);
        if word(part+d::PART_KIND)==PART_SKIP {
            state+=n*STEP;
            continue;
        }
        let after=enter(part);
        let group=word(part+d::PART_KIND)==PART_GROUP;
        for(var k=0u;k<n;k++) {
            let whole=copy_of(part,k,place);
            if !whole.shown {continue;}
            // The parts of a group have no random numbers of their own.
            let inner=Place(whole.base,place.spin,whole.axis,place.r,place.own,whole.out);
            for(var m=0u;m<select(1u,word(part+d::PART_PARTS_COUNT),group);m++) {
                let child=select(part,word(part+d::PART_PARTS)+m*d::PART_WORDS,group);
                for(var q=0u;q<select(1u,word(child+d::PART_N),group);q++) {
                    var c=whole;
                    if group {c=copy_of(child,q,inner);}
                    if set_copy(child,c,place.r) {draw_surface();}
                }
            }
        }
        if has_random(part,d::RANDOM_AGAIN) {state=after;}
    }
}

// Pieces -----------------------------------------------------------------------------------

// Grows the bounds of the plant by those of the piece.
fn widen_bounds() {
    if highest.x<lowest.x {return;}
    let low=encode_ordered_vec3f(-lowest);
    let high=encode_ordered_vec3f(highest);
    for(var j=0u;j<3u;j++) {
        atomicMax(&bounds.extrema[j],low[j]);
        atomicMax(&bounds.extrema[j+3u],high[j]);
    }
}

// A toothed or lobed leaf of our own. It has normals of its own.
fn draw_leaf() {
    let halves=begin_leaf(piece);
    let half=half_size();
    let corners=row_corners(half);
    let start=claim(halves*half.rows*corners);
    if counting {return;}
    for(var h=0u;h<halves;h++) {
        begin_half(h);
        let first=start+h*half.rows*corners;
        for(var i=0u;i<half.rows;i++) {
            for(var m=0u;m<corners;m++) {
                let index=first+i*corners+m;
                if index>=arrayLength(&vertices) {return;}
                let v=half_corner(half,crease,i,m);
                var pos=v.pos*plan_scale();
                var normal=v.normal;
                var uv=0.5+0.25*(0.055+0.89*v.uv);
                if is_measured {
                    pos=fitted(v.pos,final_fit);
                    normal=fitted_normal(v.normal,final_fit);
                    uv=0.5*(vec2f(1.0,0.0)+0.024+0.952*v.uv);
                } else if d::is_stretched() {
                    pos=d::stretched(v.pos)*plan_scale();
                    normal=d::stretched_normal(v.normal);
                }
                lowest=min(lowest,pos);
                highest=max(highest,pos);
                vertices[index]=Vertex(pos,2u,normal,piece.limb,v.colour,2u,uv,skin_tag);
            }
        }
    }
}
fn measure_leaf() {
    let halves=begin_leaf(piece);
    let half=half_size();
    for(var h=0u;h<halves;h++) {
        begin_half(h);
        for(var i=0u;i<half.rows;i++) {
            for(var m=0u;m<row_corners(half);m++) {
                let at=half_corner(half,crease,i,m).pos;
                lowest=min(lowest,at);
                highest=max(highest,at);
            }
        }
    }
}

// Finds the bounds of a piece of a measured plant, before the plant has its size.
fn measure_piece(id:u32) {
    if id>=min(stems.pieces,arrayLength(&pieces)) {return;}
    piece=pieces[id];
    lowest=vec3f(1e30);
    highest=vec3f(-1e30);
    if piece.kind==d::LEAF {
        measure_leaf();
        widen_bounds();
    }
    if piece.kind!=d::OWN {return;}
    for(var row=0u;row<=d::own_rows(piece);row++) {
        for(var i=0u;i<=((piece.data>>8u)&255u);i++) {
            let at=own_sample(piece,row,i).pos;
            lowest=min(lowest,at);
            highest=max(highest,at);
        }
    }
    widen_bounds();
}

// Turns the bounds of a measured plant into its final size, and starts them again.
fn fit_plant() {
    let low=-decode_ordered_vec3f(vec3u(atomicLoad(&bounds.extrema[0]),atomicLoad(&bounds.extrema[1]),
        atomicLoad(&bounds.extrema[2])));
    let high=decode_ordered_vec3f(vec3u(atomicLoad(&bounds.extrema[3]),atomicLoad(&bounds.extrema[4]),
        atomicLoad(&bounds.extrema[5])));
    for(var j=0u;j<6u;j++) {atomicStore(&bounds.extrema[j],0u);}

    let up=p.height/max(1e-5,high.y-low.y);
    let wide=up*p.spread*number(d::PLANT_SPREAD);
    stems.list[0].root=vec3f(0.5*(low.x+high.x),low.y,0.5*(low.z+high.z));
    stems.list[0].out=vec3f(wide,up,wide);

    // Fit the limbs to the final size too, so that they still bend at the same places.
    let size=fit();
    for(var i=1u;i<=p.axis_count;i++) {
        var b=draw.bones[i];
        if b.kind==0u {continue;}
        let end=fitted(b.origin+b.tangent*b.rest,size);
        b.origin=fitted(b.origin,size);
        b.local=b.origin;
        b.inverse=-b.origin;
        b.rest=distance(b.origin,end);
        b.tangent=unit(end-b.origin);
        draw.bones[i]=b;
    }
}

// Draws a piece, or only counts its vertices, see `flora_order`.
fn draw_piece(id:u32) {
    if id>=min(stems.pieces,arrayLength(&pieces)) {return;}
    begin_piece(id);
    piece=pieces[id];
    lowest=vec3f(1e30);
    highest=vec3f(-1e30);
    is_measured=d::measured();
    if is_measured {final_fit=fit();}
    tag(piece.class_of,(piece.limb<<16u)|(id&0xffffu),piece.limb+1u,1.0);

    var is_surface=true;
    switch piece.kind {
        case d::STEM:{
            let stem=stems.list[piece.data];
            let steps=word(d::PLANT_STEPS);
            knot_count=steps+1u;
            for(var i=0u;i<=steps;i++) {knots[i]=stem_point(stem,f32(i)/f32(steps));}
            set_tube(piece.a.x,piece.a.y,piece.colour,piece.colour,word(d::PLANT_SIDES),steps);
        }
        case d::TUBE:{
            knots[0]=piece.a.xyz;
            knots[1]=piece.b.xyz;
            knots[2]=piece.c.xyz;
            knots[3]=piece.d.xyz;
            knot_count=piece.data&255u;
            is_closed=(piece.data&d::CLOSED)!=0u;
            set_tube(piece.a.w,piece.b.w,piece.colour,piece.colour,(piece.data>>8u)&255u,(piece.data>>16u)&127u);
        }
        case d::SHEET:{
            let at=plane(piece.a.xyz,piece.b.xyz,piece.c.xyz,piece.a.w,piece.c.w,piece.d.x,piece.d.y);
            set_sheet(piece.data,at,piece.b.w,piece.colour);
        }
        case d::RIBBON:{
            set_ribbon(piece.data,piece.a.xyz,piece.b.xyz,piece.c.xyz,piece.a.w,piece.b.w,piece.c.w,piece.d.x,
                piece.d.y,piece.d.z,piece.colour);
        }
        case d::BEAD:{
            is_closed=(piece.data&d::CLOSED)!=0u;
            surface=Surface(BEAD,(piece.data>>8u)&255u,piece.data&255u,3u,piece.a.xyz,1.0,piece.b.xyz,0.0,
                piece.colour,piece.a.w,piece.colour,piece.b.w,(piece.data>>16u)&127u,0u,0u);
        }
        case d::OWN:{
            is_closed=(piece.data&d::CLOSED)!=0u;
            let panel=select((piece.data>>16u)&3u,d::PICTURE,(piece.data>>24u)==FOLDED_LEAF);
            surface=Surface(OWN,d::own_rows(piece),(piece.data>>8u)&255u,panel,piece.a.xyz,1.0,UP,0.0,
                piece.colour,0.0,piece.colour,0.0,0u,0u,0u);
        }
        case d::LEAF:{
            draw_leaf();
            is_surface=false;
        }
        case d::FLOWER:{
            draw_flower();
            is_surface=false;
        }
        case d::KNOB:{set_ball(piece.a.xyz,piece.b.xyz,piece.a.w,piece.a.w,piece.colour,6u,3u,1u);}
        case d::SPATHE:{
            surface=Surface(SPATHE,12u,24u,1u,piece.a.xyz,piece.a.w,piece.b.xyz,0.0,piece.colour,0.0,piece.colour,0.0,0u,0u,0u);
        }
        case d::HOOD:{
            surface=Surface(HOOD,18u,14u,1u,piece.a.xyz,piece.a.w,piece.b.xyz,0.0,piece.colour,0.0,piece.colour,0.0,0u,0u,0u);
        }
        default:{is_surface=false;}
    }
    if is_surface {draw_surface();}
    end_piece(id);
    widen_bounds();
}
