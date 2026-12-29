// Broad leaves whose rows follow their side veins, and thick leaves with a round back, for the
// layouts of measured plants. After ProcThreeTree 2.31.0, nature/organs.js. See
// flora/LICENSE-TreeGen. Their tables come from flora/tools/plan-flesh.mjs.
import package::surface::{PI, UP, unit};
import package::flora_plan_data::{number, rand, state, Piece, Sample, STEP};
import package::flora_plants_plan::TAU;
import package::flora_plan_brush::power;
import package::flora_plan_herb::{ink, varied, herb, closed_herb, Herb, Spot, spot};
import package::flora_plan_growth::{base, accent};

// The numbers of these surfaces in `flora_plan_own`.
const LAMINA=30u;
const PULP_LEAF=31u;

// Broad leaves ------------------------------------------------------------------------------

const LAMINA_OUTLINE=3u;
const LAMINA_DROOP=9u;
const LAMINA_FOLD=10u;
const LAMINA_QUILT=11u;
const LAMINA_WAVE=12u;
const LAMINA_WAVES=13u;
const LAMINA_BUNCHED=14u;
const LAMINA_LOOK=15u;
const LAMINA_VEINED=16u;
const LAMINA_SWEEP=17u;

// Outlines of these leaves.
const OVAL=0u;
const HEART=1u;
const LOPSIDED=2u;
const EGG=3u;
const LANCE=4u;
const HOOD=5u;
const EARED=6u;
const PALMATE=7u;

// Markings of these leaves.
const FLECKED=1u;
const VELVET=2u;
const SILVERED=3u;
const PALE_RIBS=4u;
const NETTED=5u;
const QUILTED=6u;
const RED_RIM=7u;
const RIBBED=8u;
const FAINT_RIBS=9u;
const PANELLED=10u;
const WAXY=11u;
const HOODED=12u;
const PAINTED=13u;
const JEWELLED=14u;
const FELT=15u;
// Patches that need the random state, see `marbled`.
const MARBLED=16u;

// A broad leaf from `at` along `dir`, of this length without its basal lobes. `vein` is the
// colour of its midrib, and `shape` a table from `lamina`.
fn lamina(at:vec3f,dir:vec3f,length:f32,colour:vec3f,vein:vec3f,shape:u32) {
    lamina_as(at,dir,length,colour,vein,shape,1.0);
}
// The same for a leaf whose halves differ. `hand` is 1 or -1, for the side of the wide half. The
// result is for `lamina_point`.
struct Lamina {at:vec4f, dir:vec4f, face:vec3f, table:u32, hand:f32}
fn lamina_as(at:vec3f,dir:vec3f,length:f32,colour:vec3f,vein:vec3f,shape:u32,hand:f32) -> Lamina {
    return new_lamina(at,dir,UP,length,colour,vein,shape,hand);
}
// The same for a leaf whose upper side turns to `face` instead of upwards.
fn lamina_facing(at:vec3f,dir:vec3f,face:vec3f,length:f32,colour:vec3f,vein:vec3f,shape:u32) {
    new_lamina(at,dir,face,length,colour,vein,shape,1.0);
}
fn new_lamina(at:vec3f,dir:vec3f,face:vec3f,length:f32,colour:vec3f,vein:vec3f,shape:u32,hand:f32) -> Lamina {
    let tint=varied(colour,0.22);
    let swing=rand()*TAU;
    herb(LAMINA,u32(number(shape)),u32(number(shape+1u)),u32(number(shape+2u)),Herb(vec4f(at,length),vec4f(dir,swing),
        vec4f(face,hand),vec4f(0.0),tint,vein,f32(shape)));
    return Lamina(vec4f(at,length),vec4f(dir,swing),face,shape,hand);
}

// The margin at `t`, forward and sideways from the stalk, in leaf lengths. `wide` is set on the
// wide half of a leaf whose halves differ.
fn margin(table:u32,t:f32,wide:bool) -> vec2f {
    let a=number(table+LAMINA_OUTLINE+1u);
    let b=number(table+LAMINA_OUTLINE+2u);
    let c=number(table+LAMINA_OUTLINE+3u);
    let d=number(table+LAMINA_OUTLINE+4u);
    let shoulder=number(table+LAMINA_OUTLINE+5u);
    let outline=u32(number(table+LAMINA_OUTLINE));
    if outline==OVAL {
        return vec2f(t+0.06*(1.0-t)*min(1.0,5.0*t),a*power(sin(PI*power(t,b)),c)*(1.0+d*cos(44.0*t)));
    }
    if outline==PALMATE {
        // Five lobes with an open gap at the stalk. The edge runs around from there to the tip.
        let q=2.72*power(1.0-t,0.95);
        let c=cos(0.62*q);
        let r=(0.62+0.38*c*c)*(1.0-a+a*cos(5.7*q));
        return vec2f(r*cos(q),max(0.0,0.92*r*sin(q)));
    }
    if outline==EARED {
        if t<0.2 {return vec2f(-0.36*power(5.0*t,1.4),0.06+2.5*t);}
        let u=(t-0.2)/0.8;
        return vec2f(1.36*power(u,0.95)-0.36,
            max(0.01,0.56*power(1.0-power(u,1.2),0.62)*(1.0+0.11*cos(8.0*PI*u)*(1.0-0.6*u))));
    }
    if outline>=EGG {
        let w=a*power(sin(PI*power(min(1.0,d+(1.0-d)*t),b)),c);
        switch outline {
            case EGG:{return vec2f(t+shoulder*(1.0-t),w);}
            case LANCE:{return vec2f(t+shoulder*(1.0-t)*min(1.0,4.0*t),w);}
            default:{return vec2f(t+shoulder,w*(1.0-0.25*t));}
        }
    }
    if outline==LOPSIDED {
        // The wide half has a round ear at its foot.
        let ear=select(0.05,0.3,wide);
        return vec2f((1.0+ear)*power(t,0.92)-ear*(1.0-t)*min(1.0,6.0*t),select(0.2,0.42,wide)*power(sin(PI*power(t,0.62)),0.66));
    }
    // A heart, whose lobes run from the notch beside the stalk to the outer edge.
    if t<0.3 {
        let turn=t/0.3*PI*0.94;
        let middle=0.5*(d+0.93*b);
        let r=0.5*(0.93*b-d);
        return vec2f(shoulder*power(t/0.3,3.0)-a*power(sin(turn),0.8)*(1.0-0.18*cos(turn)),middle-r*cos(turn));
    }
    let s=(t-0.3)/0.7;
    return vec2f(shoulder+(1.0-shoulder)*power(s,0.92),
        b*(0.97+0.25*s*(1.0-s))*power(1.0-power(s,1.5/c+0.35),0.62+0.36*c));
}
// The place on the midrib from which the row at `t` runs to the margin.
fn on_midrib(table:u32,t:f32) -> f32 {
    let sweep=number(table+LAMINA_SWEEP);
    if sweep>0.0 {return t-sweep*power(sin(PI*t),0.8);}
    switch u32(number(table+LAMINA_OUTLINE)) {
        case HEART:{return power((t-0.16)/0.84,1.15);}
        case LOPSIDED:{return power(t,1.15);}
        case EARED:{return max(0.0,(t-0.14)/0.86);}
        case PALMATE:{return power((t-0.3)/0.7,1.1);}
        default:{return t;}
    }
}
// The point of a leaf at `x` across, from -1 to 1, in the row at `t`. Every second row is raised:
// use 1 for `row` to find a place on the finished surface.
fn lamina_point(o:Lamina,x:f32,t:f32,row:u32) -> vec3f {
    let table=o.table;
    let edge=abs(x);
    let s=select(1.0,-1.0,x<0.0);
    let middle=on_midrib(table,t);
    let end=margin(table,t,s==o.hand);
    let y=middle+(end.x-middle)*edge;
    let w=end.y*edge;
    let far=max(0.0,y);
    let z=number(table+LAMINA_FOLD)*w*(1.0-0.9*w)-number(table+LAMINA_DROOP)*(far*far+0.55*w*w)
        +number(table+LAMINA_WAVE)*w*edge*sin(number(table+LAMINA_WAVES)*TAU*t+o.dir.w+select(0.0,1.3,s>0.0))
        +number(table+LAMINA_QUILT)*sin(PI*min(1.0,1.1*edge))*select(-1.0,1.0,row%2u==1u);
    let side=unit(cross(o.dir.xyz,o.face));
    let over=unit(cross(side,o.dir.xyz));
    return o.at.xyz+(o.dir.xyz*y+side*(s*w)+over*z)*o.at.w;
}
fn lamina_sample(q:Piece,at:Spot) -> Sample {
    let table=u32(q.extra);
    var t=at.t;
    let nearer=number(table+LAMINA_BUNCHED);
    if nearer>0.0 {
        // Rows close up around every side vein, which keeps the painted veins thin.
        var steps=array<f32,3>(0.0,-nearer,nearer);
        t=(f32(at.row)+steps[at.row%3u])/number(table);
    }
    let x=2.0*at.u-1.0;
    let edge=abs(x);
    let pos=lamina_point(Lamina(q.a,q.b,q.c.xyz,table,q.c.w),x,t,at.row);

    var c=q.colour*(0.93+0.1*cos(9.0*t+2.0*x)-0.05*edge);
    if number(table+LAMINA_VEINED)>0.0 && edge<0.03 {c=mix(c,q.tip,0.8);}
    let look=u32(number(table+LAMINA_LOOK));
    if look==MARBLED {return Sample(pos,vec2f(at.u,at.t),marbled(q,at,c));}
    return Sample(pos,vec2f(at.u,at.t),lamina_paint(look,t,x,at.row,c,q.tip));
}
// Uneven patches of the second colour of the plant. `q.tip.x` says how strong they are. Just before
// the colour of this leaf, 84 random numbers must have been drawn for them.
fn marbled(q:Piece,at:Spot,c:vec3f) -> vec3f {
    let first=q.state-87u*STEP;
    state=first+(7u*at.row+at.column)*STEP;
    let fine=rand();
    state=first+(7u*(at.row/2u)+select(0u,6u,2u*at.column>((q.data>>8u)&255u)))*STEP;
    let coarse=rand();
    return mix(c,accent(),0.85*saturate(2.6*(1.7*q.tip.x*(0.65*fine+0.35*coarse)-0.62)));
}
fn lamina_paint(look:u32,t:f32,x:f32,row:u32,c:vec3f,vein:vec3f) -> vec3f {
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
        case QUILTED:{return c*select(1.16,1.0,row%2u==1u);}
        // The very edge has some of the colour `vein`.
        case RED_RIM:{return mix(c,vein,select(0.0,0.5,edge>0.95));}
        case RIBBED,FAINT_RIBS:{
            return mix(c,vein,select(0.0,select(0.16,0.45,look==RIBBED)*(1.0-edge),row%3u==0u));
        }
        // Panels in the colour `vein` between green veins, inside a green margin.
        case PANELLED:{
            if edge>0.96 || rib {return 0.8*base();}
            return mix(vein,base(),select(0.03,0.95-0.25*edge,row%3u==0u));
        }
        case WAXY:{return c*(1.12-0.14*edge);}
        // The colour `vein` all over, with a green foot.
        case HOODED:{
            return mix(1.3*vein,ink(0xa9c97fu),0.55*saturate(1.0-6.0*t)+select(0.0,0.18,rib));
        }
        // Red veins on dark velvet, between a pale middle and a lighter margin.
        case PAINTED:{
            let red=ink(0xd8404au);
            let pale=mix(base(),ink(0x7fd06au),0.45);
            let dark=mix(0.5*base(),ink(0x0b4a22u),0.6);
            if rib {return mix(pale,red,0.3);}
            if row%3u==0u && edge<0.95 {return red;}
            if edge<0.25 {return pale;}
            return select(mix(c,dark,0.35),dark,edge<0.75);
        }
        case JEWELLED:{
            if rib {return mix(c,accent(),0.9);}
            return mix(c,accent(),select(0.0,0.72*(1.0-0.75*edge),row%3u==0u));
        }
        case FELT:{
            if edge>0.95 {return mix(c,ink(0xe3e6cfu),0.6);}
            return c*select(1.0,1.1,rib);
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
const SICKLE=3u;
const PADDLE=4u;
const THORN=5u;
const FINGER=6u;
const SPATULA=7u;
const WEDGE=8u;
const SCALLOP=9u;
const CRENATE=10u;
// Markings of thick leaves.
const BRACT=1u;
const BLUSH=2u;
const LIGHT_TIP=3u;
const PALE_RIM=4u;
const POWDERED=5u;
const SPOTTED_RIM=6u;
const PALE_BACK=7u;
const LIGHT_RIM=8u;
const RIMMED=9u;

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
        case SICKLE:{return (1.02-0.25*y)*sqrt(max(0.0,1.0-power(y,2.6)));}
        case PADDLE:{return (0.8+0.35*sin(PI*min(1.0,1.25*y)))*sqrt(max(0.0,1.0-power(y,2.4)));}
        case THORN:{return 0.98*power(1.0-y,0.8)+0.02;}
        case FINGER:{return min(1.0,0.45+3.0*y)*sqrt(max(0.0,1.0-power(y,8.0)));}
        case SPATULA:{return (0.3+0.76*power(y,0.9))*sqrt(max(0.0,1.0-power(y,5.0)));}
        case WEDGE:{return 1.2*power(y,0.8)*sqrt(max(0.0,1.0-power(y,5.0)));}
        // These two have scalloped edges.
        case SCALLOP:{
            return 1.12*power(y,0.55)*sqrt(max(0.0,1.0-power(y,4.0)))*(1.0+select(0.0,0.09*cos(28.0*y),y>0.35));
        }
        case CRENATE:{return (0.34+0.72*power(y,1.1))*sqrt(max(0.0,1.0-power(y,5.0)))*(1.0+0.075*cos(38.0*y));}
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

    let look=u32(number(table+PULP_LOOK));
    let bend=number(table+PULP_BEND)+select(0.0,q.d.x,look==POWDERED || look==RIMMED);
    let middle=q.a.xyz+q.b.xyz*(length*y)+(over*bend+side*q.d.w)*(length*y*y);
    let pos=middle+side*(x*w*width)+over*(min(3.0*w,1.0)*depth*s+number(table+PULP_KEEL)*width*w*x*x);
    let c=q.colour*(0.86+0.16*y+0.12*s);
    return Sample(pos,vec2f(at.u,at.t),pulp_paint(look,y,x,s,c,q.tip,q.d.xyz));
}
// `y` runs along the leaf, `x` across it from -1 to 1, and `s` from its round back at -1 to its face.
fn pulp_paint(look:u32,y:f32,x:f32,s:f32,c:vec3f,mark:vec3f,marks:vec3f) -> vec3f {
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
        // Lighter towards the end, with sides in the colour `marks` and a tip in the colour `mark`.
        case PALE_RIM:{
            if y>0.95 {return mix(c,mark,0.35);}
            return mix(c*(0.62+0.5*y),marks,select(0.0,0.45*y,abs(x)>0.6));
        }
        // Pale scales, most of them near the foot and along the edges. `marks.x` is how far this
        // leaf bends, on top of the bend that its table gives.
        case POWDERED:{return mix(c,mark,0.22*(1.0-y)+select(0.0,0.2,abs(x)>0.9));}
        // Spots in the colour `mark` line the outer half of the edge.
        case SPOTTED_RIM:{
            if abs(x)<=0.9 || y<=0.45 {return 1.12*c;}
            return mix(c,mark,select(0.25,0.92,cos(44.0*y)>-0.35 || y>0.93));
        }
        case PALE_BACK:{return mix(c,ink(0xc9c3b0u),select(0.0,0.5,s< -0.2));}
        case LIGHT_RIM:{return mix(c,ink(0x8f9b45u),select(0.0,0.4,abs(x)>0.95));}
        // An edge in the colour `mark`. `marks.x` is the bend, as for `POWDERED`.
        case RIMMED:{return mix(c,mark,select(select(0.0,0.4,abs(x)>0.8),1.0,abs(x)>0.93));}
        default:{return c;}
    }
}

fn flesh_sample(q:Piece,row:u32,column:u32) -> Sample {
    let at=spot(q,row,column);
    if q.data>>24u==LAMINA {return lamina_sample(q,at);}
    return pulp_sample(q,at);
}
