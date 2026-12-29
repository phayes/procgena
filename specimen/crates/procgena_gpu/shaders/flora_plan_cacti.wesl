// Places cacti: columns, barrels, cushions and prickly pears. After ProcThreeTree 2.31.0,
// nature/{arid,organs,cactus-skin}.js. See flora/LICENSE-TreeGen.
//
// The skin of a cactus has a texture of its own, `flora_cactus_skin`, with the ribs and the
// cushions from which the spines grow, the areoles. The table `COAT` says how many there are and
// how far apart. The stems follow the same numbers, so that every cluster of spines stands on an
// areole of the texture.
import package::flora_common::p;
import package::surface::{PI, UP, unit};
import package::flora_plan_data::{number, rand, around, Piece, Sample};
import package::flora_plants_plan::{TAU, TURN};
import package::flora_plan_brush::{begin_layout, end_layout, power, count_at};
import package::flora_plan_herb::{ink, polar, either_way, varied, new_limb, stem, ball, next_hoop, on_hoop, hoop_middle,
    herb, closed_herb, Herb, spot, BARK, FRUIT};
import package::flora_plan_growth::{base, accent, golden, begin_tube, mark, mark_with, mark_of, link_marks, REACH,
    begin_thread, begin_net, knot, needle, needle_across, trumpet, Trumpet, corolla, Corolla, bloom, Bloom};
import package::flora_plan_values::cacti as n;

// Forms, in the order of plan-cacti.mjs.
const SAGUARO=0u;
const PIPE=1u;
const CEREUS=2u;
const WOOL=3u;
const TORCH=4u;
const MANDACARU=5u;
const PACHYCLADUS=6u;
const THOUARSII=7u;
const NESIOTICUS=8u;
const BARREL=9u;
const FISHHOOK=10u;
const GLOBOSE=11u;
const MELOCACTUS=12u;
const FINGER=13u;
const PEAR=14u;
const EARS=15u;
const BEAVERTAIL=16u;
const GALAPAGEIA=17u;
fn form() -> u32 {return count_at(n::FORM);}

// The skin ----------------------------------------------------------------------------------

// Numbers of the table `COAT`, which plan-cacti.mjs describes.
const RIBS=0u;
const GAP=1u;
const PERIOD=2u;
const FOOT=3u;
const PALE=4u;
fn coat(i:u32) -> f32 {return number(n::COAT+i);}

// The numbers of these surfaces in `flora_plan_own`.
const PLEATED=155u;
const PAD=156u;
const COMB=157u;

// Where a point is in the texture. `uv` is its place on its own surface. For the skin that is how
// many areoles it is along the stem, and its share of the way around.
fn cactus_place(q:Piece,material:u32,uv:vec2f) -> vec2f {
    let surface=q.data>>24u;
    if surface==PLEATED || surface==PAD {return vec2f(uv.x/coat(PERIOD),0.875*(0.02+0.96*uv.y));}
    return vec2f((f32(material)+0.06+0.88*uv.x)/4.0,0.875+0.125*(0.08+0.84*uv.y));
}

// The vertex colour that gives the skin the colour `c`. `dark` darkens it, and `cork` is how far
// it has turned into brown bark, from 0 to 1. The texture already has the usual colour of the
// skin, and a vertex can only make that darker.
fn tinted(c:vec3f,dark:f32,cork:f32) -> vec3f {
    let body=mix(base(),ink(0xc4c8bbu),coat(PALE));
    let red=clamp(1.2*body.x,0.62,1.0);
    let bark=ink(0x7d6d57u);
    let lit=min(1.0,body.x/red/bark.x);
    var foot=lit*bark/body*vec3f(red,1.0,1.0);
    foot.y=min(1.0,max(foot.y,0.6*foot.x));
    foot.z=min(1.0,max(foot.z,0.62*foot.x));
    let skin=min(vec3f(1.6),c/max(vec3f(0.004),body))*vec3f(red,1.0,1.0);
    return min(vec3f(1.0),mix(skin,foot,cork)*dark);
}
// The height up to which the skin is corky, and how corky it is at the most.
fn cork_height() -> f32 {return coat(FOOT)*(0.4+1.5*p.weathering);}
fn cork_share() -> f32 {return min(1.0,2.5*p.weathering);}

// Pleated stems -----------------------------------------------------------------------------

// The line along the middle of a stem. It leaves `foot` along the angle `a`, by `bow` at first and
// by `run` and `curve` further on, and sways from side to side. It rises by `high`.
struct Line {foot:vec3f, a:f32, bow:f32, fade:f32, run:f32, curve:f32, sway:f32, swing:f32, high:f32, climb:f32}
fn line_at(o:Line,t:f32) -> vec3f {
    var rise=t;
    if o.climb!=1.0 {rise=power(t,o.climb);}
    let out=o.bow*(1.0-power(1.0-t,o.fade))+o.run*t+o.curve*t*t+o.sway*sin(o.swing*t);
    return o.foot+polar(o.a,out,o.high*rise);
}

// How the radius of a stem changes along it: `ROUND` for a ball, `BLUNT` for a column with a round
// top, `JOINTED` for one with waists, and `KNOBBY` for the fingers of a cushion.
const ROUND=0u;
const BLUNT=1u;
const JOINTED=2u;
const KNOBBY=3u;
struct Stem {
    line:Line, r:f32, outline:u32,
    // How deep the furrows are, and how uneven the whole stem is.
    depth:f32, warp:f32,
    rows:u32, colour:vec3f, main:bool,
}
// Rings stand closer together on the round top.
fn stem_share(outline:u32,t:f32) -> f32 {
    if outline==ROUND {return t;}
    let top=select(0.93,0.903,outline==KNOBBY);
    return select(top+(1.0-top)*sin(2.5*PI*(t-0.8)),t*top/0.8,t<0.8);
}
fn stem_middle(o:Stem,t:f32) -> vec3f {
    if o.outline==ROUND {return UP*(o.line.high*(0.5-0.5*cos(PI*t)));}
    return line_at(o.line,stem_share(o.outline,t));
}
fn stem_radius(o:Stem,t:f32) -> f32 {
    if o.outline==ROUND {return o.r*power(max(0.02,sin(PI*t)),0.66);}
    let v=stem_share(o.outline,t);
    if o.outline==KNOBBY {
        let end=saturate((v-0.903)/0.097);
        return o.r*(0.91+0.09*sin(PI*v))*sqrt(max(0.0003,1.0-end*end));
    }
    let end=saturate((v-0.93)/0.07);
    return o.r*select(0.9+0.1*sin(PI*v),0.907-0.172*cos(8.0*PI*v),o.outline==JOINTED)*sqrt(max(0.0009,1.0-end*end));
}

// Slow swellings and lopsided bulges at `s` radii along the stem, at the angle `a`.
fn swelling(s:f32,a:f32,seed:f32,warp:f32) -> f32 {
    let girth=1.0+warp*(1.3*sin(0.83*s+seed)+0.9*sin(1.9*s+2.3*seed));
    let bulge=0.8*sin(a+1.1*s+seed)+0.6*sin(2.0*a-1.6*s+1.7*seed)+0.5*sin(3.0*a+2.3*s);
    return girth*(1.0+warp*bulge);
}
// The radius `f` of the way from one crest to the next, as a share of the usual one.
fn pleat(depth:f32,valley:f32,f:f32) -> f32 {
    // The fingers of a cushion are only fluted.
    if depth==0.0 {return 0.938+0.073*cos(TAU*f);}
    return 1.0-depth*power(valley,0.8);
}

// The rings of the stem that was drawn last. `tier` counts the areoles up to each.
const MOST_RINGS=48u;
struct Ring {middle:vec3f, r:f32, side:vec3f, tier:f32, across:vec3f}
var<private> rings:array<Ring,MOST_RINGS>;
var<private> stem_seed:f32;
var<private> first_tier:f32;

// Draws a stem with one column of vertices on every crest and in every furrow, and leaves its
// rings for `crest` and `areole`.
fn pleated(phase:f32,o:Stem) {
    // Measure the surface from ring to ring, over the round top as well.
    var run:array<f32,MOST_RINGS>;
    var wide=stem_radius(o,0.0);
    var at=stem_middle(o,0.0);
    var r=wide;
    for(var j=1u;j<=o.rows;j++) {
        let t=f32(j)/f32(o.rows);
        let next=stem_middle(o,t);
        let s=stem_radius(o,t);
        run[j]=run[j-1u]+length(vec2f(distance(next,at),s-r));
        wide=max(wide,s);
        at=next;
        r=s;
    }
    // Every stem starts at another areole, so that the scars of the skin don't line up.
    stem_seed=phase+wide*941.0+run[o.rows]*577.0;
    first_tier=floor(abs(sin(stem_seed)*7919.0))%coat(PERIOD);

    let toned=select(select(0.0,1.0,form()==PACHYCLADUS),select(3.0,2.0,o.main),form()==MANDACARU);
    closed_herb(PLEATED,o.rows,4u*u32(coat(RIBS)),FRUIT,Herb(vec4f(stem_seed,o.depth,o.warp,first_tier),
        vec4f(toned,0.0,0.0,0.0),vec4f(0.0),vec4f(0.0),o.colour,vec3f(0.0),0.0));
    link_marks(o.rows);
    for(var j=0u;j<=o.rows;j++) {
        let t=f32(j)/f32(o.rows);
        let middle=stem_middle(o,t);
        let ahead=stem_middle(o,min(1.0,t+REACH))-stem_middle(o,max(0.0,t-REACH));
        let radius=stem_radius(o,t);
        let tier=first_tier+run[j]/(coat(GAP)*wide);
        mark_with(j,middle,ahead,radius,tier);
        next_hoop(j,middle,ahead);
        rings[j]=Ring(middle,radius,on_hoop(0.0,1.0)-hoop_middle,tier,on_hoop(0.5*PI,1.0)-hoop_middle);
    }
}
fn pleated_sample(q:Piece,row:u32,column:u32) -> Sample {
    let at=spot(q,row,column);
    let m=mark_of(q,row);
    if column==0u {next_hoop(row,m.middle,m.ahead);}
    let seed=q.a.x;
    let t=at.t;
    let a=TAU*(at.u%1.0);
    let f=f32(column%4u)/4.0;
    let valley=1.0-abs(2.0*f-1.0);
    let s=(m.more-q.a.w)*coat(GAP);
    let pos=on_hoop(a,m.r*pleat(q.a.y,valley,f)*swelling(s,a,seed,q.a.z));

    // The foot turns to brown cork, higher up on some sides than on others.
    let ragged=0.2*sin(3.0*a+seed)+0.16*sin(5.0*a+9.0*pos.y+seed)+0.12*sin(31.0*pos.y+2.0*a);
    let cork=power(saturate(1.15-pos.y/cork_height()+ragged),1.3)*cork_share();
    var c=q.colour;
    switch u32(q.b.x) {
        case 1u:{c=mix(c,ink(0x79b7c4u),0.3*t);}
        case 2u:{c=mix(ink(0x7b7358u),c,saturate(4.0*t));}
        case 3u:{c=mix(ink(0x7b7358u),c,saturate(4.0*t+0.6));}
        default:{}
    }
    return Sample(pos,vec2f(m.more,at.u),tinted(c,(0.86+0.14*t)*(1.0-0.12*valley)*(1.0-0.12*cork),0.9*cork));
}

// Areoles -----------------------------------------------------------------------------------

// A place where spines grow: the way out of the skin, the way along the rib and across it, the
// share of the stem below it, and its numbers around and along the stem.
struct Areole {at:vec3f, out:vec3f, along:vec3f, side:vec3f, t:f32, k:u32, j:u32, there:bool}

// The point on the crest of the rib `k` in the ring `j`, from the middle of the ring.
fn crest(o:Stem,k:u32,j:u32) -> vec3f {
    let a=TAU*f32(k)/coat(RIBS);
    let q=rings[j];
    let r=q.r*pleat(o.depth,0.0,0.0)*swelling((q.tier-first_tier)*coat(GAP),a,stem_seed,o.warp);
    return (q.side*cos(a)+q.across*sin(a))*r;
}
// The areoles of the rib `k` that carry spines, one after the other. There are `tiers` between the
// shares `low` and `high` of the stem, and each moves to the nearest areole of the skin.
var<private> last_site:f32;
fn areole(o:Stem,k:u32,j:u32,tiers:u32,low:f32,high:f32) -> Areole {
    var spot:Areole;
    if j==0u {last_site=-1e9;}
    let odd=select(0.0,0.5,k%2u==1u);
    let end=f32(o.rows);
    let share=(low+(high-low)*(f32(j)+odd)/f32(tiers))*end;
    let near=u32(share);
    let wanted=mix(rings[near].tier,rings[near+1u].tier,share-f32(near));
    let site=max(last_site+1.0,floor(wanted-odd+0.5));
    last_site=site;

    var i=0u;
    while i<o.rows-1u && rings[i+1u].tier<site+odd {i++;}
    let x=(site+odd-rings[i].tier)/(rings[i+1u].tier-rings[i].tier);
    if x<0.0 || f32(i)+x>0.995*end {return spot;}
    let lower=crest(o,k,i);
    let upper=crest(o,k,i+1u);
    var out=mix(lower,upper,x);
    if dot(out,out)<1e-9 {return spot;}
    spot.at=mix(rings[i].middle,rings[i+1u].middle,x)+out;
    spot.along=normalize(rings[i+1u].middle-rings[i].middle+upper-lower);
    out-=spot.along*dot(out,spot.along);
    spot.out=normalize(out);
    spot.side=normalize(cross(spot.along,spot.out));
    spot.t=(f32(i)+x)/end;
    spot.k=k;
    spot.j=j;
    spot.there=true;
    return spot;
}
// A star of `count` spines around an areole, each leaning out of the stem by `lean`.
fn spines(o:Areole,count:u32,length:f32,width:f32,colour:vec3f,lean:f32,spin:f32) {
    for(var i=0u;i<count;i++) {
        let q=spin+f32(i)*TAU/f32(count)+0.7*f32(o.k)+0.5*either_way();
        let dir=normalize(o.along*cos(q)+o.side*sin(q)+o.out*(lean*(0.7+0.6*rand())));
        let long=length*(0.72+0.5*rand());
        needle_across(o.at,dir,long,width,varied(colour,0.5),cross(dir,o.out));
    }
}

// Columns -----------------------------------------------------------------------------------

// The spines of a column: how deep its furrows are, how many areoles with spines each rib has,
// how many spines each of those, how long they are in radii, and their colour.
struct Coat {depth:f32, tiers:u32, stars:u32, reach:f32, spine:vec3f}
fn coat_of(f:u32) -> Coat {
    switch f {
        case SAGUARO:{return Coat(0.2,26u,7u,0.34,ink(0xb9a07cu));}
        case PIPE:{return Coat(0.2,20u,5u,0.42,ink(0x4a3a2cu));}
        case CEREUS:{return Coat(0.32,20u,6u,0.5,ink(0x6e5a48u));}
        case WOOL:{return Coat(0.12,23u,0u,0.0,ink(0xece8dfu));}
        case TORCH:{return Coat(0.1,26u,7u,0.8,ink(0xfbfaf2u));}
        case MANDACARU:{return Coat(0.42,24u,8u,0.75,ink(0xa3854fu));}
        case PACHYCLADUS:{return Coat(0.28,24u,8u,0.55,ink(0xe2b04au));}
        case THOUARSII:{return Coat(0.2,20u,6u,0.4,ink(0x5d4a34u));}
        default:{return Coat(0.16,24u,8u,0.62,ink(0xe6c574u));}
    }
}
// Which stem of the plant a column is.
const TRUNK=0u;
const ARM=1u;
const TWIG=2u;

// A column of the radius `r`. `size` is about its height as a share of that of the trunk.
fn column(phase:f32,line:Line,r:f32,rank:u32,size:f32) {
    let f=form();
    let s=coat_of(f);
    let main=rank==TRUNK;
    new_limb(line_at(line,0.0),line_at(line,1.0));
    var c=varied(base(),0.2);
    if f==NESIOTICUS {c=mix(c,ink(0x8a6b3fu),select(0.6,0.25,main));}
    c=mix(c,ink(0xc4c8bbu),coat(PALE));

    var rows=20.0;
    if f==SAGUARO {rows=select(17.0,24.0,main);}
    else if f==NESIOTICUS {rows=14.0;}
    else if f==CEREUS || f==MANDACARU {rows=15.0;}
    // Short stems need fewer rings. One of the lava cactus has a size of exactly 0.7.
    let coarse=floor(rows*select(1.0,0.7,size<0.6999)+0.5);
    let o=Stem(line,r,select(BLUNT,JOINTED,f==THOUARSII),s.depth,0.038,u32(1.5*coarse+0.5),c,main);
    pleated(phase,o);

    let high=select(0.94,0.99,f==WOOL || f==TORCH || f==NESIOTICUS);
    for(var k=0u;k<u32(coat(RIBS));k++) {
        for(var j=0u;j<s.tiers;j++) {
            let spot=areole(o,k,j,s.tiers,0.02,high);
            if !spot.there {continue;}
            if f==WOOL {hairs(spot,r,s.spine); continue;}
            var long=r*s.reach;
            if f==TORCH {long*=0.75+0.5*spot.t;}
            spines(spot,s.stars,long,r*select(0.055,0.05,f==TORCH),s.spine,select(0.7,0.75,f==TORCH),1.3*f32(j));
            // White wool sits below the golden spines near the crown.
            if f==PACHYCLADUS && spot.t>0.6 {needle_across(spot.at,spot.out,0.2*r,0.2*r,ink(0xf4efe0u),spot.side);}
        }
    }
    if f==TORCH {torch_flowers(phase,line,r);}
    if f==CEREUS && rank!=TWIG {
        for(var i=0u;i<2u;i++) {
            let a=phase+f32(i)*TURN+900.0*r;
            let at=line_at(line,0.62+0.26*rand())+polar(a,1.35*r,0.0);
            ball(at,normalize(polar(a,0.9,0.3)),0.6*r,0.72*r,varied(accent(),0.28),6u,9u,FRUIT);
        }
    }
    if f==SAGUARO && main {saguaro_flowers(phase);}
}
// Long hair hangs down the stem and thickens towards the crown.
fn hairs(o:Areole,r:f32,colour:vec3f) {
    for(var i=0u;i<select(5u,7u,o.t>0.45);i++) {
        let long=r*(0.85+0.85*o.t)*(0.7+0.6*rand());
        let lean=0.9*either_way();
        let curl=either_way();
        let grey=0.35*rand()*(1.1-o.t);
        begin_thread(3u,0.06*r,varied(mix(colour,ink(0xb9b2a2u),grey),0.15),o.side);
        for(var j=0u;j<=3u;j++) {
            let t=f32(j)/3.0;
            let away=r*(0.16+0.06*f32(i))*sin(0.6*PI*min(1.0,1.6*t));
            let rise=select(0.18,0.36,o.t>0.9)*sin(0.5*PI*min(1.0,2.2*t))-0.98*t;
            mark(j,o.at+o.out*away+o.side*(long*(0.45*lean*t+0.1*curl*sin(5.0*t)))+UP*(long*rise),UP,0.0);
        }
    }
}
fn torch_flowers(phase:f32,line:Line,r:f32) {
    for(var i=0u;i<4u;i++) {
        let a=phase+f32(i)*TURN+700.0*r;
        let t=0.7+0.22*rand();
        let dir=normalize(polar(a,1.0,0.12+0.2*either_way()));
        let tint=mix(accent(),ink(0x8d1f3fu),0.45);
        trumpet(line_at(line,t)+polar(a,0.6*r,0.0),dir,1.9*r,0.24*r,tint,Trumpet(1.15,5.0,0.0,5u,6u,0.15,tint));
    }
}
// Buds and open flowers crowd the crown of the main stem.
fn saguaro_flowers(phase:f32) {
    let w=number(n::WIDTH);
    for(var i=0u;i<9u;i++) {
        let a=f32(i)*TURN;
        let odd=f32(i%2u);
        let at=polar(a,w*(0.42+0.3*odd),0.985-0.01*odd);
        let axis=normalize(polar(a,0.7,1.0));
        let tip=at+axis*(0.42*w);
        stem(at,tip,0.1*w,0.14*w,mix(base(),accent(),0.25),6u);
        if i%3u>0u {
            ball(tip,axis,0.15*w,0.2*w,mix(base(),accent(),0.35),4u,6u,FRUIT);
        } else {
            corolla(tip,axis,0.46*w,accent(),Corolla(9.0,1u,0.35,0.62,0.0,ink(0xf0d37au),phase),n::PETAL);
            ball(tip+axis*(0.46*w*0.085),axis,0.0598*w,0.0598*w,ink(0xefc75cu),4u,6u,FRUIT);
        }
    }
}

fn columns(phase:f32) {
    let f=form();
    let w=number(n::WIDTH);
    let count=count_at(n::COUNT);
    switch f {
        case NESIOTICUS:{
            for(var i=0u;i<count;i++) {
                let u=f32(i)/f32(count);
                let r=0.089+0.608*u;
                let rise=(1.0-0.778*u)*(0.83+0.144*either_way());
                let a=phase+f32(i)*TURN;
                let line=Line(polar(a,0.27*r,0.0),a,0.0,1.0,0.73*r,0.0,0.0,0.0,rise,1.36);
                column(phase,line,w*(1.0+0.169*either_way()),select(ARM,TRUNK,u<0.418),1.0-0.45*u);
            }
        }
        case THOUARSII:{candelabra(phase,w,count);}
        case MANDACARU,PACHYCLADUS,CEREUS:{branched(phase,w,count);}
        case SAGUARO:{
            column(phase,Line(vec3f(0.0),0.0,0.0,1.0,0.0,0.0,0.013,5.0,1.0,1.0),1.12*w,TRUNK,1.0);
            for(var i=0u;i<count;i++) {
                let foot=0.26+0.105*f32(i)+0.04*either_way();
                let span=0.176+0.069*rand();
                let long=(0.87-foot)*(0.69+0.35*rand());
                let line=Line(UP*foot,f32(i)*TURN+phase,span,5.0,0.034,0.0,0.013,5.0,long,1.7);
                column(phase,line,w*(0.62+0.2*rand()),ARM,0.75);
            }
        }
        default:{
            // Many stems from one foot, higher in the middle.
            for(var i=0u;i<count;i++) {
                let r=sqrt(f32(i)/f32(count));
                let a=f32(i)*TURN+phase;
                let pipe=f==PIPE;
                var high=1.0;
                if i>0u {high=0.99-r*select(0.24,0.3,pipe)+0.188*either_way();}
                let foot=polar(a,r*w*sqrt(f32(count))*select(0.91,0.62,pipe),0.0);
                var line=Line(foot,a,0.0,1.0,0.1*r,0.02,0.0,0.0,high,1.0);
                if pipe {line=Line(foot,a,0.27*r,3.2,0.02,0.0,0.0,0.0,high,1.18);}
                column(phase,line,w*(1.0+0.17*either_way()),select(ARM,TRUNK,i==0u),1.0);
            }
        }
    }
}
fn candelabra(phase:f32,w:f32,count:u32) {
    let trunk=Line(vec3f(0.0),phase,0.0,1.0,0.0,0.0,0.024,4.0,1.0,1.0);
    column(phase,trunk,w,TRUNK,1.0);
    for(var i=0u;i<count;i++) {
        let a=phase+TURN*f32(i);
        let t=0.183+0.444*f32(i)/f32(count);
        let high=(0.98-t)*(0.651+0.214*rand());
        let arm=Line(line_at(trunk,t),a,0.194,2.74,0.0,0.0,0.0,0.0,high,1.0);
        column(phase,arm,0.712*w,ARM,0.8);
        if i%2u==1u {continue;}
        column(phase,Line(line_at(arm,0.484),a+1.19,0.099,3.0,0.0,0.0,0.0,0.0,0.446*high,1.0),0.544*w,TWIG,0.5);
        ball(line_at(arm,0.814)+polar(a,0.701*w,0.0),UP,0.272*w,0.48*w,accent(),7u,11u,FRUIT);
    }
}
// Arms leave the trunk at a joint, then turn up parallel to it.
fn branched(phase:f32,w:f32,count:u32) {
    let f=form();
    let trunk=Line(vec3f(0.0),0.0,0.0,1.0,0.0,0.0,0.018,4.0,1.0,1.0);
    column(phase,trunk,w*select(1.0,1.15,f==MANDACARU),TRUNK,1.0);
    var reach=0.21;
    if f==PACHYCLADUS {reach=0.25;} else if f==CEREUS {reach=0.27;}
    for(var i=0u;i<count;i++) {
        let a=f32(i)*TURN+phase;
        let start=select(0.13,0.1,f==CEREUS)+select(0.49,0.36,f==CEREUS)*f32(i)/f32(count);
        let r=reach*(0.72+0.42*rand());
        let rise=(0.98-start)*(0.58+0.4*rand());
        let arm=Line(line_at(trunk,start),a,r,3.4,0.03,0.0,0.0,0.0,rise,1.3);
        column(phase,arm,0.78*w,ARM,0.85);
        if i%2u==0u {
            column(phase,Line(line_at(arm,0.44),a+0.96,0.13,3.0,0.0,0.0,0.0,0.0,0.45*rise,1.0),0.6*w,TWIG,0.5);
        }
        if i%3u>0u || f==CEREUS {continue;}
        if f==PACHYCLADUS {
            ball(line_at(arm,0.894)+polar(a,0.71*w,0.0),UP,0.421*w,0.61*w,accent(),7u,11u,FRUIT);
            continue;
        }
        // Almost a unit vector.
        let axis=polar(a,0.85,0.52);
        let at=line_at(arm,0.9)+polar(a,0.5*w,0.0);
        let tint=mix(base(),accent(),0.25);
        trumpet(at,axis,2.0*w,0.24*w,tint,Trumpet(1.3,5.0,0.0,6u,10u,0.0,tint));
        corolla(at+axis*(1.85*w),axis,1.25*w,accent(),Corolla(12.0,2u,0.4,0.8,0.0,ink(0xf4efc4u),phase),n::PETAL);
    }
}

// Barrels -----------------------------------------------------------------------------------

// Sharp ribs carry overlapping spines on their crests.
fn globe(phase:f32) {
    let f=form();
    let w=number(n::WIDTH);
    let gold=f==BARREL;
    let hooked=f==FISHHOOK;
    let lily=f==GLOBOSE;
    var spine=ink(0xc9a273u);
    var pale=ink(0xe8dcc0u);
    if gold {spine=ink(0xf6cd4bu); pale=ink(0xffe9a0u);}
    else if hooked {spine=ink(0xb5533au); pale=ink(0xd9b08cu);}
    else if lily {spine=ink(0xa5825au);}
    let depth=select(select(0.2,0.13,lily),0.17,gold);
    let line=Line(vec3f(0.0),0.0,0.0,1.0,0.0,0.0,0.0,0.0,select(1.0,0.72,lily),1.0);
    let o=Stem(line,w,ROUND,depth,0.018,select(36u,33u,gold),varied(base(),0.28),true);
    new_limb(vec3f(0.0),UP*line.high);
    pleated(phase,o);

    let width=w*select(0.017,0.022,gold);
    let tiers=select(select(11u,13u,hooked),16u,gold);
    for(var k=0u;k<u32(coat(RIBS));k++) {
        for(var j=0u;j<tiers;j++) {
            let spot=areole(o,k,j,tiers,0.1,select(0.955,0.92,lily));
            if !spot.there {continue;}
            if gold {
                let long=w*(0.2+0.06*spot.t);
                spines(spot,11u,long,width,spine,0.55,f32(j));
                needle_across(spot.at,normalize(spot.out-spot.along*0.45),1.15*long,1.4*width,pale,spot.side);
            } else if hooked {
                spines(spot,10u,0.17*w,0.8*width,pale,0.35,f32(j));
                hook(spot,w,spine);
            } else {
                spines(spot,9u,w*select(0.2,0.09,lily),width*select(1.25,0.8,lily),spine,0.6,f32(j));
            }
        }
    }
    if f==MELOCACTUS {cephalium(phase,w); return;}
    if gold || hooked {
        // Young areoles form a felted crown.
        let felt=select(ink(0xe3c79fu),pale,gold);
        for(var i=0u;i<90u;i++) {
            let r=sqrt(f32(i)/90.0);
            let a=golden(i);
            needle(polar(a,0.24*w*r,1.0-0.012*r),normalize(polar(a,0.75*r,1.0)),0.1*w,0.045*w,varied(felt,0.28));
        }
    }
    if hooked {
        for(var i=0u;i<7u;i++) {
            let a=f32(i)*TURN+phase;
            corolla(polar(a,0.3*w,0.965),normalize(polar(a,0.35,1.0)),0.2*w,accent(),
                Corolla(11.0,2u,0.9,0.75,0.0,ink(0xa3301cu),phase),n::PETAL);
        }
    } else if lily {
        for(var i=0u;i<3u;i++) {lily_flower(phase,2.2*f32(i)+phase,0.44-0.05*f32(i),w);}
    }
}
// The heavy central spine turns back on itself at the tip.
fn hook(o:Areole,w:f32,colour:vec3f) {
    let reach=w*(0.24+0.05*either_way());
    begin_thread(4u,0.034*w,varied(colour,0.28),o.side);
    for(var j=0u;j<=4u;j++) {
        let t=f32(j)/4.0;
        mark(j,o.at+o.out*(reach*sin(2.3*t))+o.along*(reach*(0.38*t-0.62*t*t*t*t)),UP,0.0);
    }
}
// A felted white cylinder on the top, crossed by dense red-brown bristles, with small flowers.
fn cephalium(phase:f32,w:f32) {
    let top=0.95;
    let high=0.3;
    begin_net(10u,20u,FRUIT,true);
    for(var j=0u;j<=10u;j++) {
        let t=f32(j)/10.0;
        let crown=j>=7u;
        next_hoop(j,UP*(top+high*select(t/0.7,1.0,crown)),UP);
        let end=(t-0.7)/0.3;
        let r=0.42*w*select(1.0,sqrt(max(0.0004,1.0-end*end)),crown);
        for(var k=0u;k<20u;k++) {
            let a=TAU*f32(k)/20.0;
            let c=mix(ink(0xefe3d2u),accent(),0.18+0.2*(0.5+0.5*sin(9.0*a+23.0*t)));
            knot(on_hoop(a,r),c*(0.74+0.3*t));
        }
    }
    for(var i=0u;i<420u;i++) {
        let t=f32(i)/420.0;
        let a=golden(i);
        var at=polar(a,0.415*w,top+high*t/0.62);
        var dir=polar(a,0.9,0.55);
        if t>=0.62 {
            let r=sqrt((t-0.62)/0.38);
            at=polar(a,0.41*w*r,top+high);
            dir=polar(a,0.5*r,1.0);
        }
        let long=w*(0.075+0.04*rand());
        needle(at,normalize(dir),long,0.02*w,varied(mix(accent(),ink(0x8e3a26u),0.6*rand()),0.28));
    }
    for(var i=0u;i<9u;i++) {
        let a=phase+f32(i)*TURN;
        let at=polar(a,0.3*w*sqrt((f32(i)+0.5)/9.0),top+0.98*high);
        let pink=ink(0xe85a94u);
        trumpet(at,normalize(polar(a,0.25,1.0)),0.17*w,0.035*w,pink,Trumpet(1.6,5.0,0.0,4u,6u,0.5,pink));
    }
}
// A long, hairy tube rises from the side of the ball and flares at the end.
fn lily_tube(a:f32,high:f32,w:f32,t:f32) -> vec3f {
    return polar(a,w*(0.66+0.62*t+0.1*sin(PI*t)),0.52+high*power(t,1.25));
}
fn lily_flower(phase:f32,a:f32,high:f32,w:f32) {
    let end=lily_tube(a,high,w,1.0);
    let axis=normalize(end-lily_tube(a,high,w,0.9));
    let skin=mix(ink(0x7d8257u),accent(),0.12);
    begin_net(8u,8u,FRUIT,true);
    for(var j=0u;j<=8u;j++) {
        let t=f32(j)/8.0;
        next_hoop(j,lily_tube(a,high,w,t),lily_tube(a,high,w,min(1.0,t+REACH))-lily_tube(a,high,w,max(0.0,t-REACH)));
        let c=mix(skin,accent(),0.6*t*t*t)*(0.86+0.2*t);
        for(var k=0u;k<8u;k++) {knot(on_hoop(TAU*f32(k)/8.0,w*(0.062+0.07*power(t,2.2))),c);}
    }
    for(var k=0u;k<26u;k++) {
        let t=0.08+0.84*f32(k)/26.0;
        let out=normalize(polar(f32(k)*TURN,1.0,0.35));
        needle(lily_tube(a,high,w,t)+out*(w*(0.055+0.07*power(t,2.2))),normalize(out+axis*0.8),0.09*w,0.03*w,
            varied(ink(0xa89a7cu),0.28));
    }
    corolla(end-axis*(0.03*w),axis,0.5*w,accent(),Corolla(12.0,2u,0.42,0.78,0.0,ink(0xfff1eeu),phase),n::PETAL);
    for(var k=0u;k<12u;k++) {
        needle(end,normalize(axis+polar(f32(k)*TURN,0.24,0.0)),0.2*w,0.022*w,ink(0xf4e07au));
    }
}

// Cushions ----------------------------------------------------------------------------------

// Radiating combs of pale spines on a cushion of fingers.
fn cushion(phase:f32) {
    let w=number(n::WIDTH);
    let count=count_at(n::COUNT);
    for(var i=0u;i<count;i++) {
        let a=f32(i)*TURN+phase;
        let reach=sqrt(f32(i)/f32(count));
        var high=1.0;
        if i>0u {high=0.99-0.53*reach+0.188*either_way();}
        let r=w*(1.0+0.17*either_way());
        let line=Line(polar(a,reach*w*sqrt(f32(count))*0.91,0.0),a,0.0,1.0,0.32*reach,0.026,0.0,0.0,high,1.0);
        let o=Stem(line,r,KNOBBY,0.0,0.038,44u,varied(base(),0.28),true);
        new_limb(line_at(line,0.0),line_at(line,1.0));
        pleated(phase,o);
        for(var k=0u;k<u32(coat(RIBS));k++) {
            for(var j=0u;j<15u;j++) {
                let spot=areole(o,k,j,15u,0.05,0.95);
                if !spot.there {continue;}
                let long=r*(0.35+0.11*rand());
                for(var z=0u;z<12u;z++) {
                    let q=f32(z)*TURN+f32(j);
                    herb(COMB,1u,1u,BARK,Herb(vec4f(spot.at,long),
                        vec4f(spot.side*cos(q)+spot.along*sin(q)+spot.out*0.36,0.0),
                        vec4f(spot.along*cos(q)-spot.side*sin(q),0.0),vec4f(0.0),accent(),vec3f(0.0),0.0));
                }
            }
        }
    }
}
fn comb_sample(q:Piece,row:u32,column:u32) -> Sample {
    let at=spot(q,row,column);
    let pos=q.a.xyz+(q.b.xyz*at.t+q.c.xyz*((at.u-0.5)*(0.21-0.2*at.t)))*q.a.w;
    return Sample(pos,vec2f(at.u,at.t),q.colour*(0.78+0.86*at.t));
}

// Prickly pears -----------------------------------------------------------------------------

// A flat pad that grows from `foot`, leans over by `tilt` at the angle `a`, and carries `depth`
// generations of pads. `side` counts the pads that are already on it.
struct Paddle {foot:vec3f, a:f32, tilt:f32, size:f32, depth:u32, side:u32}
struct Oval {centre:vec3f, r:f32, axis:vec3f, h:f32, side:vec3f, lump:f32, face:vec3f}
fn oval_of(o:Paddle) -> Oval {
    let h=select(0.245,0.29,form()==BEAVERTAIL)*o.size;
    let axis=polar(o.a,sin(o.tilt),cos(o.tilt));
    return Oval(o.foot+axis*(0.82*h),number(n::WIDTH)*o.size,axis,h,polar(o.a,cos(o.tilt),-sin(o.tilt)),
        9.0*o.a+37.0*o.size,polar(o.a+0.5*PI,1.0,0.0));
}
// The point on the pad at the height `t`, from -PI/2 to PI/2, and the angle `u` around it.
fn on_oval(o:Oval,t:f32,u:f32) -> vec3f {
    let z=sin(t);
    let r=o.r*cos(t)*(1.0+0.17*z)*(1.0+0.025*sin(2.0*u+2.6*z+o.lump)+0.02*sin(3.0*u-4.0*z+o.lump));
    return o.centre+o.axis*(o.h*z)+o.side*(r*cos(u))+o.face*(0.235*r*sin(u));
}
fn pad_sample(q:Piece,row:u32,column:u32) -> Sample {
    let at=spot(q,row,column);
    let o=Oval(q.a.xyz,q.a.w,q.b.xyz,q.b.w,q.c.xyz,q.c.w,q.d.xyz);
    let t=3.135*(at.t-0.5);
    let u=TAU*(at.u%1.0);
    let pos=on_oval(o,t,u);
    let cork=saturate(1.1-pos.y/cork_height()+0.25*sin(5.0*u+11.0*pos.y))*cork_share();
    // Rows of areoles lie 0.318 apart, or 0.2 on the dense coat. Two rows make one gap of the skin.
    let tier=q.d.w+t/select(0.636,0.4,form()==EARS);
    return Sample(pos,vec2f(tier,at.u),tinted(q.colour,0.82+0.18*at.t,0.8*cork));
}
fn draw_pad(o:Paddle) {
    let q=oval_of(o);
    // Each pad shows another part of the skin.
    let first=40.0+floor(abs(sin(57.0*o.a+91.0*o.size))*coat(PERIOD));
    closed_herb(PAD,20u,28u,FRUIT,Herb(vec4f(q.centre,q.r),vec4f(q.axis,q.h),vec4f(q.side,q.lump),vec4f(q.face,first),
        varied(base(),0.28),vec3f(0.0),0.0));
    if form()==EARS {tufts(q);} else {
        for(var j=0u;j<7u;j++) {
            for(var k=0u;k<10u;k++) {
                // The fourth row is the one in the middle.
                let theta=(f32(k)+select(0.5,0.0,j%2u==1u))*TAU/10.0;
                ball(on_oval(q,(f32(j)-3.0)*0.318,theta),UP,0.028*q.r,0.038*q.r,ink(0xeed499u),3u,4u,FRUIT);
            }
        }
    }
}
// Tight diagonal rows of soft golden tufts.
fn tufts(q:Oval) {
    for(var j=0u;j<13u;j++) {
        let row=f32(j)-6.0;
        for(var k=0u;k<18u;k++) {
            let halves=2u*k+j%2u;
            let theta=f32(halves)*TAU/36.0;
            let at=on_oval(q,0.2*row,theta);
            let out=normalize(q.face*select(-1.0,1.0,halves<=18u)+q.side*(0.5*cos(theta)));
            for(var i=0u;i<5u;i++) {
                let turn=2.1*f32(i)+f32(k)+row;
                let dir=normalize(out+q.side*(0.75*cos(turn))+q.axis*(0.75*sin(turn)));
                needle(at-dir*(0.012*q.r),dir,0.12*q.r,0.085*q.r,varied(ink(0xf0cf62u),0.28));
            }
        }
    }
}
// The flower or fruit at the top of a pad without others.
fn pad_head(phase:f32,o:Paddle) {
    let q=oval_of(o);
    let yellow=ink(0xe9af32u);
    switch form() {
        case GALAPAGEIA:{
            if rand()>=0.38 {return;}
            bloom(on_oval(q,1.49,0.0),q.axis,0.384*q.r,accent(),Bloom(9.0,1u,0.617,1.0,yellow,phase,false),n::SMALL_RAY);
        }
        case BEAVERTAIL:{
            bloom(on_oval(q,1.48,0.0),q.axis,0.7*q.r,accent(),Bloom(10.0,2u,0.53,1.0,yellow,phase,true),n::RAY);
        }
        case PEAR:{
            if rand()<=0.33 {return;}
            ball(on_oval(q,1.48,0.0),q.axis,0.26*q.r,0.43*q.r,accent(),7u,11u,FRUIT);
        }
        default:{}
    }
}
const MOST_PADS=4u;
fn pads(phase:f32,first:Paddle) {
    var open:array<Paddle,MOST_PADS>;
    open[0]=first;
    new_limb(first.foot,first.foot+oval_of(first).axis);
    draw_pad(first);
    var deep=1u;
    while deep>0u {
        let o=open[deep-1u];
        if o.depth==0u {pad_head(phase,o); deep--; continue;}
        if o.side==2u {deep--; continue;}
        open[deep-1u].side++;
        if o.depth==1u && rand()<0.3 {continue;}

        let s=select(1.0,-1.0,o.side==0u);
        let foot=on_oval(oval_of(o),0.91+0.2*rand(),select(PI,0.0,o.side==1u));
        let a=o.a+0.58*either_way();
        let next=Paddle(foot,a,0.49*o.tilt+s*(0.36+0.34*rand()),0.79*o.size,o.depth-1u,0u);
        open[deep]=next;
        deep++;
        draw_pad(next);
    }
}
fn trunk_at(phase:f32,t:f32) -> vec3f {return polar(phase,0.051*sin(4.0*t),1.26*t);}
fn prickly_pear(phase:f32) {
    let f=form();
    if f!=GALAPAGEIA {
        for(var i=0u;i<select(3u,1u,f==EARS);i++) {
            pads(phase,Paddle(vec3f(0.0),phase+f32(i)*TURN,select(0.05,0.76,i>0u),1.0-0.11*f32(i),
                select(2u,1u,f==BEAVERTAIL),0u));
        }
        return;
    }
    // A tree with a barked trunk.
    let bark=ink(0x76513bu);
    new_limb(vec3f(0.0),trunk_at(phase,1.0));
    begin_net(17u,23u,BARK,true);
    for(var j=0u;j<=17u;j++) {
        let t=f32(j)/17.0;
        next_hoop(j,trunk_at(phase,t),trunk_at(phase,min(1.0,t+REACH))-trunk_at(phase,max(0.0,t-REACH)));
        for(var k=0u;k<23u;k++) {
            let a=TAU*f32(k)/23.0;
            knot(on_hoop(a,0.162-0.067*t),bark*(0.764+0.216*sin(19.0*a+1.75*sin(9.0*t))+0.183*cos(31.0*t+3.0*a)));
        }
    }
    let count=count_at(n::COUNT);
    for(var i=0u;i<count;i++) {
        let a=phase+f32(i)*TURN;
        let t=(f32(i)+0.5)/f32(count);
        let at=trunk_at(phase,0.631+0.369*t);
        let tip=at+polar(a,0.353*(1.0-t),0.194);
        stem(at,tip,0.081,0.059,bark,7u);
        pads(phase,Paddle(tip,a,0.946-0.874*t,0.963,2u,0u));
    }
}

fn cactus_sample(q:Piece,row:u32,column:u32) -> Sample {
    switch q.data>>24u {
        case PLEATED:{return pleated_sample(q,row,column);}
        case PAD:{return pad_sample(q,row,column);}
        default:{return comb_sample(q,row,column);}
    }
}
fn grow_cacti() {
    if begin_layout()==0u {return;}
    let phase=TAU*rand();
    switch form() {
        case BARREL,FISHHOOK,GLOBOSE,MELOCACTUS:{globe(phase);}
        case FINGER:{cushion(phase);}
        case PEAR,EARS,BEAVERTAIL,GALAPAGEIA:{prickly_pear(phase);}
        default:{columns(phase);}
    }
    end_layout();
}
