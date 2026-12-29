// Broad leaves whose rows follow their side veins, and thick leaves with a round back, for the
// layouts of measured plants. After ProcThreeTree 2.31.0, nature/organs.js. See
// flora/LICENSE-TreeGen. Their tables come from flora/tools/plan-flesh.mjs.
import package::surface::{PI, UP, unit};
import package::flora_plan_data::{number, rand, Piece, Sample};
import package::flora_plants_plan::TAU;
import package::flora_plan_brush::power;
import package::flora_plan_herb::{ink, varied, herb, closed_herb, Herb, Spot, spot};
import package::flora_plan_growth::accent;

// The numbers of these surfaces in `flora_plan_own`.
const LAMINA=30u;
const PULP_LEAF=31u;

// Broad leaves ------------------------------------------------------------------------------

const LAMINA_OUTLINE=3u;
const LAMINA_DROOP=8u;
const LAMINA_FOLD=9u;
const LAMINA_QUILT=10u;
const LAMINA_WAVE=11u;
const LAMINA_WAVES=12u;
const LAMINA_BUNCHED=13u;
const LAMINA_LOOK=14u;
const LAMINA_VEINED=15u;

// Markings of these leaves.
const FLECKED=1u;
const VELVET=2u;
const SILVERED=3u;
const PALE_RIBS=4u;
const NETTED=5u;

// A broad leaf from `at` along `dir`, of this length without its basal lobes. `vein` is the
// colour of its midrib, and `shape` a table from `lamina`.
fn lamina(at:vec3f,dir:vec3f,length:f32,colour:vec3f,vein:vec3f,shape:u32) {
    let tint=varied(colour,0.22);
    let swing=rand()*TAU;
    herb(LAMINA,u32(number(shape)),u32(number(shape+1u)),u32(number(shape+2u)),Herb(vec4f(at,length),vec4f(dir,swing),
        vec4f(0.0),vec4f(0.0),tint,vein,f32(shape)));
}

// The margin at `t`, forward and sideways from the stalk, in leaf lengths.
fn margin(table:u32,t:f32) -> vec2f {
    let a=number(table+LAMINA_OUTLINE+1u);
    let b=number(table+LAMINA_OUTLINE+2u);
    let c=number(table+LAMINA_OUTLINE+3u);
    let d=number(table+LAMINA_OUTLINE+4u);
    if number(table+LAMINA_OUTLINE)==0.0 {
        return vec2f(t+0.06*(1.0-t)*min(1.0,5.0*t),a*power(sin(PI*power(t,b)),c));
    }
    // A heart, whose lobes run from the notch beside the stalk to the outer edge.
    if t<0.3 {
        let turn=t/0.3*PI*0.94;
        let middle=0.5*(d+0.93*b);
        let r=0.5*(0.93*b-d);
        return vec2f(0.12*power(t/0.3,3.0)-a*power(sin(turn),0.8)*(1.0-0.18*cos(turn)),middle-r*cos(turn));
    }
    let s=(t-0.3)/0.7;
    return vec2f(0.12+0.88*power(s,0.92),
        b*(0.97+0.25*s*(1.0-s))*power(1.0-power(s,1.5/c+0.35),0.62+0.36*c));
}
fn lamina_sample(q:Piece,at:Spot) -> Sample {
    let table=u32(q.extra);
    let bunched=number(table+LAMINA_BUNCHED)>0.0;
    var t=at.t;
    if bunched {
        // Rows close up around every side vein, which keeps the painted veins thin.
        var steps=array<f32,3>(0.0,-0.74,0.74);
        t=(f32(at.row)+steps[at.row%3u])/number(table);
    }
    let x=2.0*at.u-1.0;
    let edge=abs(x);
    let s=select(1.0,-1.0,x<0.0);
    var middle=t;
    if bunched {middle=t-0.16*power(sin(PI*t),0.8);}
    if number(table+LAMINA_OUTLINE)>0.0 {middle=power((t-0.16)/0.84,1.15);}

    let end=margin(table,t);
    let y=middle+(end.x-middle)*edge;
    let w=end.y*edge;
    let far=max(0.0,y);
    let z=number(table+LAMINA_FOLD)*w*(1.0-0.9*w)-number(table+LAMINA_DROOP)*(far*far+0.55*w*w)
        +number(table+LAMINA_WAVE)*w*edge*sin(number(table+LAMINA_WAVES)*TAU*t+q.b.w+select(0.0,1.3,s>0.0))
        +number(table+LAMINA_QUILT)*sin(PI*min(1.0,1.1*edge))*select(-1.0,1.0,at.row%2u==1u);
    let side=unit(cross(q.b.xyz,UP));
    let over=unit(cross(side,q.b.xyz));
    let pos=q.a.xyz+(q.b.xyz*y+side*(s*w)+over*z)*q.a.w;

    var c=q.colour*(0.93+0.1*cos(9.0*t+2.0*x)-0.05*edge);
    if number(table+LAMINA_VEINED)>0.0 && edge<0.03 {c=mix(c,q.tip,0.8);}
    return Sample(pos,vec2f(at.u,at.t),lamina_paint(u32(number(table+LAMINA_LOOK)),x,at.row,c,q.tip));
}
fn lamina_paint(look:u32,x:f32,row:u32,c:vec3f,vein:vec3f) -> vec3f {
    let edge=abs(x);
    let rib=edge<0.03;
    let j=f32(row);
    switch look {
        // Cream flecks run out from the midrib between the side veins.
        case FLECKED:{
            if rib {return mix(c,accent(),0.75);}
            if edge>=0.75 {return c;}
            let fleck=sin(2.6*j+3.0*x)*cos(1.3*j+9.0*edge)+0.35;
            return mix(c,accent(),saturate(1.3*fleck)*0.8*(1.0-0.85*edge));
        }
        case VELVET:{
            if rib {return mix(c,vein,0.92);}
            let body=mix(c,ink(0x3f8a48u),0.35);
            return mix(body,vein,select(0.0,0.85*(1.0-0.45*edge),row%4u==0u));
        }
        // Silver patches fill the spaces between the green side veins.
        case SILVERED:{
            if row%4u==0u || edge<=0.12 || edge>=0.88 {return c;}
            return mix(c,accent(),0.62*(0.6+0.4*sin(2.3*j+6.0*x)));
        }
        case PALE_RIBS:{return mix(c,accent(),select(0.0,0.42*(1.0-edge),row%4u==0u));}
        case NETTED:{
            if rib {return mix(c,accent(),0.6);}
            return select(c,accent(),row%3u==0u && edge<0.95);
        }
        default:{return c;}
    }
}

// Thick leaves ------------------------------------------------------------------------------

const PULP_OUTLINE=3u;
const PULP_NECK=4u;
const PULP_KEEL=5u;
const PULP_BEND=6u;
const PULP_LOOK=7u;

// Outlines of thick leaves.
const CLAW=1u;
const SPOON=2u;
// Markings of thick leaves.
const BRACT=1u;
const BLUSH=2u;
const LIGHT_TIP=3u;

// A thick leaf from `at` along `dir`, whose flat side faces `face`. `thick` is how deep it is, and
// `arc` how far it bends to the side. `shape` is a table from `pulp`. What `mark` and `marks`
// mean is in `pulp_paint`.
struct Pulp {length:f32, width:f32, thick:f32, arc:f32, mark:vec3f, marks:vec3f}
fn pulp(at:vec3f,dir:vec3f,face:vec3f,colour:vec3f,o:Pulp,shape:u32) {
    closed_herb(PULP_LEAF,u32(number(shape)),u32(number(shape+1u)),u32(number(shape+2u)),Herb(vec4f(at,o.length),
        vec4f(dir,o.width),vec4f(face,o.thick),vec4f(o.marks,o.arc),varied(colour,0.3),o.mark,f32(shape)));
}
fn pulp_width(outline:u32,y:f32) -> f32 {
    switch outline {
        case CLAW:{return (0.62+0.5*sin(PI*min(1.0,1.5*y)))*power(1.0-y,0.75);}
        case SPOON:{return (0.24+0.78*power(y,1.4))*sqrt(max(0.0,1.0-power(y,9.0)));}
        default:{return 1.16*power(y,0.62)*sqrt(max(0.0,1.0-power(y,4.0)));}
    }
}
fn pulp_sample(q:Piece,at:Spot) -> Sample {
    let table=u32(q.extra);
    let length=q.a.w;
    let width=q.b.w;
    let side=unit(cross(q.b.xyz,q.c.xyz));
    let over=unit(cross(side,q.b.xyz));

    // Rows close up towards both ends, where the outline turns quickly.
    let first=0.5-0.5*cos(0.08*PI);
    let y=0.5-0.5*cos(PI*(0.08+0.92*at.t))-first*(1.0-at.t);
    let a=TAU*(at.u%1.0);
    let x=cos(a);
    let s=sin(a);
    let neck=select(number(table+PULP_NECK)*(1.0-y)*(1.0-y),0.0,at.t==1.0);
    let w=max(neck,pulp_width(u32(number(table+PULP_OUTLINE)),select(y,1.0,at.t==1.0)))+0.004;
    let depth=q.c.w*(0.25+0.75*sqrt(min(1.0,w)))*select(1.0,0.55,s>0.0);

    let middle=q.a.xyz+q.b.xyz*(length*y)+(over*number(table+PULP_BEND)+side*q.d.w)*(length*y*y);
    let pos=middle+side*(x*w*width)+over*(min(3.0*w,1.0)*depth*s+number(table+PULP_KEEL)*width*w*x*x);
    let c=q.colour*(0.86+0.16*y+0.12*s);
    return Sample(pos,vec2f(at.u,at.t),pulp_paint(u32(number(table+PULP_LOOK)),y,x,c,q.tip,q.d.xyz));
}
fn pulp_paint(look:u32,y:f32,x:f32,c:vec3f,mark:vec3f,marks:vec3f) -> vec3f {
    switch look {
        // The bract of a heliconia, with an edge in the colour `mark` on its upper side. `marks`
        // holds which side that is, how wide the edge is, and whether the whole tip has its
        // colour.
        case BRACT:{
            let tip=select(0.7*saturate(7.0*(y-0.88)),saturate(4.0*(y-0.62)),marks.z>0.0);
            return mix(accent()*(0.95+0.12*y),mark,1.6*marks.y*saturate(2.4*(x*marks.x-0.55))+tip);
        }
        // The edges have a little of the colour `mark`.
        case BLUSH:{return mix(c,mark,select(0.0,0.22,abs(x)>0.9 && y>0.3));}
        case LIGHT_TIP:{return c*(0.86+0.3*y);}
        default:{return c;}
    }
}

fn flesh_sample(q:Piece,row:u32,column:u32) -> Sample {
    let at=spot(q,row,column);
    if q.data>>24u==LAMINA {return lamina_sample(q,at);}
    return pulp_sample(q,at);
}
