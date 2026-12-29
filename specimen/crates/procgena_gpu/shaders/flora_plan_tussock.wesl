// Places the tussocks, sedges and rushes of New Zealand. After ProcThreeTree 2.31.0,
// plants/countries/new-zealand/scrub-models.js. See flora/LICENSE-TreeGen.
//
// This draws random numbers in the same order as ProcThreeTree, so that equal seeds give equal
// plants. Lengths are in metres on a plant of catalogue height, and `settled` turns them into
// fractions of the height.
import package::flora_common::p;
import package::surface::{PI, UP};
import package::flora_plan_data as d;
import package::flora_plan_data::{number, colour_at, rand, vary, ray, Piece, Sample};
import package::flora_plants_plan::{limb, put, attach, js_round, TAU, TURN, STEM, BLADE, FLOWER, FLOWER_STALK};
import package::flora_plan_brush::{begin_layout, end_layout, count_at, power, fade, leaf_colour, petal_colour};
import package::flora_plan_grass::{head_count, lush};
import package::flora_plan_values::tussock as n;

// Forms, in the order of plan-nz-tussocks.mjs.
const PINGAO=3u;
const OIOI=4u;
const PUKIO=5u;
const TOETOE=6u;
fn is(form:u32) -> bool {return count_at(n::FORM)==form;}

// Surfaces ---------------------------------------------------------------------------------

// The numbers of these surfaces in `flora_plan_own`.
const STRAP=129u;
const STALK=130u;
const JOINTED=131u;
const SEED=132u;
const TRUNK=133u;

fn material(rows:u32,cols:u32,panel:u32,surface:u32) -> u32 {return rows|(cols<<8u)|(panel<<16u)|(surface<<24u);}

// A point as a fraction of the height, in the wind. Nothing grows below the ground.
fn settled(at:vec3f) -> vec3f {
    let tall=number(n::TALL);
    let y=max(0.002,at.y)/tall;
    let side=p.spread/(number(d::PLANT_SPREAD)*tall);
    return vec3f(at.x*side+(p.lean+number(d::PLANT_DRIFT))*y,y,at.z*side);
}
fn along(at:vec3f,tilt:f32,a:f32,step:f32) -> vec3f {
    return at+step*vec3f(sin(tilt)*cos(a),cos(tilt),sin(tilt)*sin(a));
}

// A leaf. It starts at `base` in the direction `a` with a tilt from the vertical, and bends by
// `bend` more towards its tip.
struct Strap {
    base:vec3f, a:f32, tilt:f32, bend:f32, long:f32, half:f32,
    // How the bend grows along the leaf, how far its sides fold up, how far it is twisted, and
    // how far it turns sideways.
    power:f32, fold:f32, twist:f32, sway:f32,
    // How bright it is overall and at the foot. It narrows from `taper` on.
    light:f32, taper:f32, low:f32,
    foot:vec3f, tip:vec3f,
}
fn strap(base:vec3f,a:f32,tilt:f32,bend:f32,long:f32,half:f32,foot:vec3f,tip:vec3f) -> Strap {
    return Strap(base,a,tilt,bend,long,half,1.7,0.0,0.0,0.0,1.0,0.62,0.72,foot,tip);
}
fn draw_strap(s:Strap,rows:u32,cols:u32,panel:u32,class_of:u32) {
    put(Piece(vec4f(s.base,s.long),vec4f(s.a,s.tilt,s.bend,s.half),vec4f(s.power,s.fold,s.twist,s.sway),
        vec4f(s.light,s.taper,s.low,0.0),s.foot,material(rows,cols,panel,STRAP),d::OWN,limb,class_of,0u,s.tip,0.0));
}
// The middle of a leaf at the end of its first `count` rows.
fn strap_middle(s:Strap,rows:u32,count:u32) -> vec3f {
    var at=s.base;
    for(var j=1u;j<=count;j++) {
        let t=f32(j)/f32(rows);
        at=along(at,s.tilt+s.bend*power(t-0.5/f32(rows),s.power),s.a+s.sway*t,s.long/f32(rows));
        at.y=max(at.y,0.004);
    }
    return at;
}
fn strap_sample(q:Piece,row:u32,column:u32) -> Sample {
    let rows=q.data&255u;
    let cols=(q.data>>8u)&255u;
    let s=Strap(q.a.xyz,q.b.x,q.b.y,q.b.z,q.a.w,q.b.w,q.c.x,q.c.y,q.c.z,q.c.w,q.d.x,q.d.y,q.d.z,q.colour,q.tip);
    let t=f32(row)/f32(rows);
    let middle=strap_middle(s,rows,row);
    let tilt=s.tilt+s.bend*power(t,s.power);
    var a=s.a;
    if row>0u {a+=s.sway*t;}

    // Across the leaf, and the direction its upper face looks in.
    var half=s.half;
    if t<s.taper {
        half*=0.72+0.28*sin(0.5*PI*min(1.0,t*4.0));
    } else {
        half*=max(0.06,1.0-power((t-s.taper)/(1.0-s.taper),1.6));
    }
    let roll=s.twist*(0.4+t);
    let normal=vec3f(-cos(tilt)*cos(a),sin(tilt),-cos(tilt)*sin(a));
    let across=vec3f(-sin(a),0.0,cos(a))*cos(roll)+normal*sin(roll);
    let x=2.0*f32(column)/f32(cols)-1.0;
    let at=middle+across*(x*half)+normal*(s.fold*half*abs(x));

    var light=s.light*(s.low+(1.08-s.low)*sqrt(t));
    if cols>1u && column*2u==cols {light*=1.14;}
    return Sample(settled(at),vec2f(f32(column)/f32(cols),t),mix(s.foot,s.tip,power(t,1.3))*light);
}

// A round stalk that bends like a leaf, through three or four rings. `at` holds the places of
// the second and the third ring, and `girth` the radius at each.
struct Curve {base:vec3f, a:f32, tilt:f32, bend:f32, long:f32, power:f32}
fn stalk(s:Curve,at:vec2f,girth:vec4f,foot:vec3f,colour:vec3f,tip:vec3f,rows:u32,sides:u32) {
    put(Piece(vec4f(s.base,s.power),vec4f(s.a,s.tilt,s.bend,s.long),girth,vec4f(at,foot.xy),
        colour,material(rows,sides,0u,STALK),d::OWN,limb,STEM,0u,tip,foot.z));
}
fn curve_ring(base:vec3f,s:Curve,girth:f32,t:f32,sway:f32,column:u32,sides:u32) -> vec3f {
    let tilt=s.tilt+s.bend*power(t,s.power);
    let a=s.a+sway*t;
    let q=TAU*f32(column)/f32(sides);
    let normal=vec3f(-cos(tilt)*cos(a),sin(tilt),-cos(tilt)*sin(a));
    return base+vec3f(-sin(a),0.0,cos(a))*(cos(q)*girth)+normal*(sin(q)*girth);
}
fn stalk_sample(q:Piece,row:u32,column:u32) -> Sample {
    let rows=q.data&255u;
    let sides=(q.data>>8u)&255u;
    let s=Curve(q.a.xyz,q.b.x,q.b.y,q.b.z,q.b.w,q.a.w);
    var places=array<f32,4>(0.0,q.d.x,q.d.y,1.0);
    places[rows]=1.0;
    var at=s.base;
    for(var j=1u;j<=row;j++) {
        let middle=0.5*(places[j]+places[j-1u]);
        at=along(at,s.tilt+s.bend*power(middle,s.power),s.a,s.long*(places[j]-places[j-1u]));
    }
    var colour=q.colour;
    if row==0u {colour=vec3f(q.d.zw,q.extra);}
    if row==rows {colour=q.tip;}
    var girth=q.c;
    let t=places[row];
    return Sample(settled(curve_ring(at,s,girth[row],t,0.0,column,sides)),vec2f(f32(column)/f32(sides),t),colour);
}

// A leafless wand with a dark sheath around each joint.
const JOINTS=6u;
fn wand(s:Curve,sway:f32,girth:f32,off:f32,colour:vec3f,band:vec3f) {
    put(Piece(vec4f(s.base,s.power),vec4f(s.a,s.tilt,s.bend,s.long),vec4f(sway,girth,off,0.0),vec4f(0.0),
        colour,material(4u*(JOINTS-1u)+1u,3u,0u,JOINTED),d::OWN,limb,STEM,0u,band,0.0));
}
struct Ring {t:f32, girth:f32, light:f32, banded:bool}
fn wand_ring(row:u32,off:f32,long:f32) -> Ring {
    if row==0u {return Ring(0.0,1.2,0.55,false);}
    if row==4u*(JOINTS-1u)+1u {return Ring(1.0,0.25,1.05,false);}
    let t=(f32((row-1u)/4u+1u)+off-0.4)/f32(JOINTS);
    let thin=1.0-0.62*t;
    let sheath=0.021/long;
    switch (row-1u)%4u {
        case 0u:{return Ring(t,thin,0.72+0.4*t,false);}
        case 1u:{return Ring(t+0.001,thin*1.55,0.8,true);}
        case 2u:{return Ring(t+sheath,thin*1.25,1.3,true);}
        default:{return Ring(t+sheath+0.001,thin*0.95,0.72+0.4*t,false);}
    }
}
fn wand_sample(q:Piece,row:u32,column:u32) -> Sample {
    let s=Curve(q.a.xyz,q.b.x,q.b.y,q.b.z,q.b.w,q.a.w);
    var at=s.base;
    var ring=wand_ring(0u,q.c.z,s.long);
    for(var j=1u;j<=row;j++) {
        let next=wand_ring(j,q.c.z,s.long);
        let tilt=s.tilt+s.bend*power(0.5*(next.t+ring.t),s.power);
        at=along(at,tilt,s.a+q.c.x*next.t,s.long*(next.t-ring.t));
        ring=next;
    }
    let pos=curve_ring(at,s,q.c.y*ring.girth,ring.t,q.c.x,column,3u);
    return Sample(settled(pos),vec2f(f32(column)/3.0,ring.t),select(q.colour,q.tip,ring.banded)*ring.light);
}

// A spikelet or seed, which is widest at `fat` of its length.
fn seed(at:vec3f,dir:vec3f,long:f32,girth:f32,fat:f32,colour:vec3f,tip:vec3f) {
    put(Piece(vec4f(at,long),vec4f(normalize(dir),girth),vec4f(fat,0.0,0.0,0.0),vec4f(0.0),
        colour,material(2u,3u,3u,SEED),d::OWN,limb,FLOWER,0u,tip,0.0));
}
fn seed_sample(q:Piece,row:u32,column:u32) -> Sample {
    let dir=q.b.xyz;
    var u=vec3f(-dir.z,0.0,dir.x);
    if length(u)<0.01 {u=vec3f(1.0,0.0,0.0);} else {u=normalize(u);}
    let v=vec3f(dir.y*u.z,dir.z*u.x-dir.x*u.z,-dir.y*u.x);
    var places=vec3f(0.0,q.c.x,1.0);
    var girths=vec3f(0.3,1.0,0.08);
    let t=places[row];
    let a=TAU*f32(column)/3.0;
    let at=q.a.xyz+dir*(q.a.w*t)+(u*cos(a)+v*sin(a))*(q.b.w*girths[row]);
    return Sample(settled(at),vec2f(f32(column)/3.0,t),mix(q.colour,q.tip,t)*(0.8+0.26*t));
}

// The trunk of pūkio, which is a mat of dead roots.
const TRUNK_HEIGHT=0.62;
fn trunk_sample(q:Piece,row:u32,column:u32) -> Sample {
    let t=f32(row)/14.0;
    let a=f32(column%40u)*TAU/40.0;
    let cord=0.5+0.5*sin(a*11.0+2.2*sin(3.0*t+a)+1.3*sin(9.0*t+4.0*a));
    var cap=1.0;
    if t>0.86 {
        let x=(t-0.86)/0.14;
        cap=sqrt(max(0.0004,1.0-x*x));
    }
    let low=1.0-t;
    let r=(0.2+0.05*low*low*low+0.035*t+0.022*cord+0.018*sin(2.0*a+3.0*t))*cap;
    let at=vec3f(r*cos(a),TRUNK_HEIGHT*t,r*sin(a));
    let uv=vec2f(f32((column*4u)%40u)/40.0,fract(f32(row*3u)/14.0));
    return Sample(settled(at),uv,mix(q.colour,q.tip,0.15+0.8*cord)*(0.55+0.35*t));
}

fn tussock_sample(q:Piece,row:u32,column:u32) -> Sample {
    switch q.data>>24u {
        case STRAP:{return strap_sample(q,row,column);}
        case STALK:{return stalk_sample(q,row,column);}
        case JOINTED:{return wand_sample(q,row,column);}
        case SEED:{return seed_sample(q,row,column);}
        default:{return trunk_sample(q,row,column);}
    }
}

// Leaves -----------------------------------------------------------------------------------

var<private> leaf_count:u32;
var<private> phase:f32;

// How many there are of something that a plant of the usual density has `count` of.
fn many(count:f32) -> u32 {return u32(js_round(count*p.density*select(1.0,1.25,lush())+1e-4));}
fn shade_count() -> u32 {return select(count_at(n::SHADES),1u,fade()>0.0);}
fn shade_foot(k:u32) -> vec3f {
    if k<count_at(n::LEAFY) {return leaf_colour();}
    return colour_at(n::SHADE0_FOOT+6u*k);
}
fn shade_tip(k:u32) -> vec3f {
    if k<count_at(n::TIPPED) {return petal_colour();}
    if fade()>0.0 {return colour_at(n::DRY_TIP);}
    return colour_at(n::SHADE0_TIP+6u*k);
}

// The angle of the leaf `i`, each a golden angle after the one before. It stays within one full
// turn, so that it is as exact for the thousandth leaf as for the first.
fn turned(i:u32) -> f32 {return f32(i*1640531527u)*(TAU/4294967296.0);}

// A clump of leaves around `middle`, or the skirt of old ones. They lean by `lean` towards the
// direction `lee`. `first` is the limb of the first leaf.
fn clump(count:u32,middle:vec3f,lean:f32,lee:f32,old:bool,first:u32) {
    // The numbers of the skirt have the same order as those of the living leaves.
    let field=select(0u,n::OLD_BEND_LEAST-n::LEAF_BEND_LEAST,old);
    let shades=select(shade_count(),count_at(n::SHADES_OLD),old);
    for(var i=0u;i<count;i++) {
        limb=min(first+i,leaf_count-1u);
        let q=(f32(i)+rand())/f32(count);
        let a=phase+turned(i)+0.5*(rand()-0.5);
        let r=number(field+n::LEAF_ROOT)*sqrt(q)*(0.7+0.5*rand());
        var long=mix(number(field+n::LEAF_LENGTH_LEAST),number(field+n::LEAF_LENGTH_MOST),rand());
        var worn=false;
        if !old {worn=rand()<number(n::LEAF_SHARE)*(0.3+1.6*q);}
        let k=min(u32(rand()*f32(shades)),shades-1u);
        var foot=colour_at(n::WITHERED);
        var tip=foot;
        if old {
            foot=colour_at(n::OLD0_FOOT+6u*k);
            tip=colour_at(n::OLD0_TIP+6u*k);
        } else if !worn {
            foot=shade_foot(k);
            tip=shade_tip(k);
        }

        var tilt=mix(number(field+n::LEAF_TILT_LEAST),number(field+n::LEAF_TILT_MOST),power(q,number(field+n::LEAF_SPREAD)));
        tilt+=0.12*(rand()-0.5);
        if worn {
            tilt+=0.3;
            long*=0.8;
        }
        tilt+=lean*cos(a-lee);
        let bend=mix(number(field+n::LEAF_BEND_LEAST),number(field+n::LEAF_BEND_MOST),rand())*(0.55+0.6*q);
        var s=strap(middle+ray(a)*r,a,tilt,bend,long,number(field+n::LEAF_HALF)*(0.75+0.5*rand()),foot,tip);
        s.power=number(field+n::LEAF_POWER);
        s.fold=number(field+n::LEAF_FOLD);
        s.twist=number(field+n::LEAF_TWIST)*(2.0*rand()-1.0);
        s.sway=0.5*(rand()-0.5);
        s.light=vary(0.75);
        s.taper=number(field+n::LEAF_TAPER);
        s.low=number(field+n::LEAF_LOW);

        let rows=count_at(field+n::LEAF_ROWS);
        attach(settled(s.base),settled(strap_middle(s,rows,rows)));
        draw_strap(s,rows,count_at(field+n::LEAF_COLS),0u,BLADE);
    }
}

// Flower stems -----------------------------------------------------------------------------

// Grass stems with airy panicles.
fn grow_panicles() {
    let stem=colour_at(n::STALK);
    let grain=colour_at(n::GRAIN);
    let girth=number(n::PANICLE_GIRTH);
    let droop=number(n::PANICLE_DROOP);
    let tiers=count_at(n::PANICLE_TIERS);
    let each=count_at(n::PANICLE_EACH);
    let grains=count_at(n::PANICLE_GRAINS);
    let among=number(n::PANICLE_AMONG);
    for(var i=0u;i<head_count();i++) {
        limb=leaf_count+i;
        let az=phase+1.0+f32(i)*TURN;
        var tilt=number(n::PANICLE_TILT);
        if among>0.0 {
            tilt+=number(n::PANICLE_TILTS)*sqrt(f32(i)/among);
        } else {
            tilt+=number(n::PANICLE_TILTS)*rand();
        }
        let long=number(n::PANICLE_TALL)+0.2*rand();
        let bend=number(n::PANICLE_BEND);
        let foot=ray(az)*number(n::PANICLE_FOOT);
        stalk(Curve(foot,az,tilt,bend,long,2.0),vec2f(0.35,0.7),girth*vec4f(1.5,1.3,1.0,0.5),stem*0.8,stem,grain,3u,3u);

        // Follow the same curve again to seat each branch on the stem.
        let first=1.0-number(n::PANICLE_LENGTH)/long;
        var at=foot;
        var j=0u;
        for(var step=0u;step<48u;step++) {
            let t=(f32(step)+0.5)/48.0;
            at=along(at,tilt+bend*t*t,az,long/48.0);
            while j<tiers && first+(1.0-first)*f32(j)/f32(tiers)<=f32(step+1u)/48.0 {
                let u=f32(j)/f32(tiers);
                for(var m=0u;m<each;m++) {
                    let a=az+f32(j)*TURN+f32(m)*TAU/f32(each)+rand();
                    let reach=number(n::PANICLE_OPEN)*(1.0-0.72*u)*vary(0.8);
                    var branch=strap(at,a,0.45+0.35*rand(),droop,reach,girth*0.45,stem,grain);
                    branch.taper=0.9;
                    draw_strap(branch,2u,1u,3u,FLOWER_STALK);
                    let end=strap_middle(branch,2u,2u);
                    for(var q=0u;q<grains;q++) {
                        let site=mix(at,end,1.0-f32(q)*0.27);
                        let x=cos(a)+0.8*(rand()-0.5);
                        let z=sin(a)+0.8*(rand()-0.5);
                        seed(site,vec3f(x,1.1-droop,z),number(n::PANICLE_GRAIN)*vary(0.5),number(n::PANICLE_WIDE),0.4,grain,grain);
                    }
                }
                j++;
            }
        }
        attach(settled(foot),settled(at));
    }
}

// Tufts on creeping stems. Dark flower heads wind up their stalks between long leafy bracts.
fn grow_pingao() {
    let tufts=max(1u,many(15.0));
    let leaves=count_at(n::LEAF_N);
    for(var i=0u;i<tufts;i++) {
        let a=phase+f32(i)*TURN;
        let r=0.4*sqrt((f32(i)+0.1)/f32(tufts));
        let middle=ray(a)*r;
        clump(leaves,middle,number(n::LEAF_LEAN)*r,a,false,i*leaves);
        if i>=head_count() {continue;}

        limb=leaf_count+i;
        let h=0.52+0.16*rand();
        let tilt=0.06+0.75*r;
        let head=0.17+0.05*rand();
        let stem=colour_at(n::STALK);
        stalk(Curve(middle,a,tilt,0.0,h+head,1.7),vec2f(0.6,1.0),vec4f(0.003,0.0028,0.0016,0.0),stem*0.7,stem,stem,2u,4u);
        attach(settled(middle),settled(along(middle,tilt,a,h+head)));
        for(var j=0u;j<17u;j++) {
            // A small round tuft of florets that point every way.
            let t=(f32(j)+0.3*rand())/17.0;
            let q=a+f32(j)*1.15+0.35*rand();
            let size=1.0-0.35*t;
            let knot=along(middle,tilt,a,h+head*t)+ray(q)*(0.0068*size);
            for(var l=0u;l<10u;l++) {
                let e=q+(f32(l%5u)-2.0)*0.62;
                let lift=-0.35+0.28*f32(l)+0.3*rand();
                seed(knot+UP*(0.0012*(f32(l)-4.0)),vec3f(cos(e),lift,sin(e)),0.0125*size*(0.75+0.5*rand()),0.0027,0.55,
                    colour_at(n::GRAIN),select(colour_at(n::CHAFF),colour_at(n::GRAIN_TIP),l%3u>0u));
            }
            if j%2u==1u {continue;}
            let k=(i+j)%shade_count();
            let lean=0.4+0.3*rand();
            let bend=0.7+0.9*rand();
            var bract=strap(knot,q,lean,bend,(0.24-0.13*t)*(0.7+0.6*rand()),0.0021,shade_foot(k),shade_tip(k));
            bract.taper=0.2;
            draw_strap(bract,6u,1u,0u,BLADE);
        }
    }
}

// Leafless wands, with small spikelets at the last joints of most.
fn grow_oioi() {
    for(var i=0u;i<leaf_count;i++) {
        limb=i;
        let q=(f32(i)+rand())/f32(leaf_count);
        let a=phase+f32(i)*TURN;
        let r=0.29*sqrt(q)*(0.75+0.4*rand());
        let h=(1.02-0.2*q)*(0.82+0.3*rand());
        let tilt=0.03+0.26*q*(0.5+rand());
        var bend=rand();
        bend=0.15+0.75*bend*rand()+0.3*q;
        let rusty=rand();
        let colour=mix(shade_foot(i%4u),colour_at(n::STALK),0.35*rusty*rusty);
        let girth=0.002*(0.85+0.4*rand());
        let off=0.6*rand();
        let sway=0.4*(rand()-0.5);
        let foot=ray(a)*r;
        wand(Curve(foot,a,tilt,bend,h,1.8),sway,girth,off,colour,colour_at(n::BAND));

        let flowers=i%5u<=head_count();
        var at=foot;
        for(var j=0u;j<14u;j++) {
            let t=(f32(j)+0.5)/14.0;
            at=along(at,tilt+bend*power(t,1.8),a+sway*t,h/14.0);
            if !flowers || j<9u {continue;}
            if rand()<0.2 {continue;}
            let e=f32(i)*2.0+f32(j)*TURN;
            for(var l=0u;l<2u;l++) {
                let dir=ray(e+f32(l))*0.9+UP;
                seed(at+UP*(0.012*f32(l)),dir,0.013,0.0026,0.4,petal_colour(),colour_at(n::GRAIN_TIP));
            }
        }
        attach(settled(foot),settled(at));
    }
}

// A fountain of narrow leaves on a trunk of matted dead roots.
fn grow_pukio() {
    let root=colour_at(n::ROOT);
    let fibre=colour_at(n::FIBRE);
    limb=leaf_count-1u;
    attach(vec3f(0.0),settled(UP*TRUNK_HEIGHT));
    put(Piece(vec4f(0.0),vec4f(0.0),vec4f(0.0),vec4f(0.0),root,material(14u,40u,0u,TRUNK),d::OWN,limb,STEM,0u,fibre,0.0));

    // Loose roots and old leaf bases hang down the sides.
    for(var i=0u;i<190u;i++) {
        let a=f32(i)*TURN;
        let y=TRUNK_HEIGHT*(0.35+0.6*rand());
        let tilt=2.4+0.3*rand();
        var s=strap(ray(a)*0.235+UP*y,a,tilt,0.62,y*(0.5+0.6*rand()),0.0035,
            select(root,fibre,i%3u>0u),select(colour_at(n::FRAYED),fibre,i%4u>0u));
        s.light=vary(0.8);
        s.twist=rand()-0.5;
        draw_strap(s,4u,1u,0u,BLADE);
    }
    let old=many(number(n::OLD_N));
    clump(old,UP*number(n::OLD_UP),0.0,0.0,true,0u);
    clump(many(number(n::LEAF_N)),UP*number(n::LEAF_UP),0.0,0.0,false,old);

    // Long flower stems droop out between the leaves.
    let stem=colour_at(n::STALK);
    for(var i=0u;i<head_count();i++) {
        limb=leaf_count+i;
        let a=phase+f32(i)*TURN;
        let tilt=0.15+0.5*rand();
        let long=0.85+0.25*rand();
        let foot=ray(a)*0.1+UP*number(n::LEAF_UP);
        stalk(Curve(foot,a,tilt,1.7,long,1.35),vec2f(0.4,0.7),vec4f(0.0016,0.0014,0.0011,0.0005),stem,stem,stem,3u,3u);
        var at=foot;
        for(var j=0u;j<24u;j++) {
            let th=tilt+1.7*power((f32(j)+0.5)/24.0,1.35);
            at=along(at,th,a,long/24.0);
            if j<12u {continue;}
            for(var l=0u;l<2u;l++) {
                let dir=ray(a)*sin(th)+ray(f32(j)*TURN+f32(l)*PI)*0.6+UP*(cos(th)+0.3);
                seed(at,dir,0.017,0.0032,0.4,colour_at(n::GRAIN),colour_at(n::GRAIN_TIP));
            }
        }
        attach(settled(foot),settled(at));
    }
}

fn silk(k:u32) -> vec3f {
    if k==0u {return petal_colour();}
    return colour_at(n::SILK1+3u*(k-1u));
}

// Tall stems that bow at the top. All of the plume hangs from one side.
fn grow_toetoe() {
    let living=many(number(n::LEAF_N));
    clump(living,vec3f(0.0),0.0,0.0,false,0u);
    clump(many(number(n::OLD_N)),vec3f(0.0),0.0,0.0,true,living);

    let count=head_count();
    let stem=colour_at(n::STALK);
    for(var i=0u;i<count;i++) {
        limb=leaf_count+i;
        let a=phase+0.4+f32(i)*TURN;
        let q=sqrt((f32(i)+0.5)/f32(count));
        let h=2.25*(0.86+0.2*rand())-0.18*q;
        let tilt=0.03+0.24*q;
        let bend=0.1+0.08*rand();
        let foot=ray(a)*(0.16*q);
        let culm=Curve(foot,a,tilt,bend,h,1.7);
        stalk(culm,vec2f(0.3,0.6),vec4f(0.0048,0.0044,0.0038,0.0026),colour_at(n::BAND)*0.7,stem,stem,3u,5u);
        var at=foot;
        var places=array<f32,4>(0.0,0.3,0.6,1.0);
        for(var j=1u;j<4u;j++) {
            at=along(at,tilt+bend*power(0.5*(places[j]+places[j-1u]),1.7),a,h*(places[j]-places[j-1u]));
        }

        // The head turns away from the clump and a little down the wind.
        let b=a+0.5*sin(phase+0.6-a)+0.3*(rand()-0.5);
        let span=0.6+0.16*rand();
        let start_tilt=tilt+bend;
        let over=1.35+0.35*rand();
        stalk(Curve(at,b,start_tilt,over,span,1.3),vec2f(0.35,0.7),vec4f(0.0026,0.002,0.0014,0.0007),stem,stem,stem,3u,4u);
        for(var j=0u;j<26u;j++) {
            let t=(f32(j)+0.5)/26.0;
            let th=start_tilt+over*power(t,1.3);
            at=along(at,th,b,span/26.0);

            // Branches rise with the stalk, fall over its outer side and hang.
            let reach=(0.13+0.2*sin(PI*min(1.0,0.18+0.9*t)))*(1.0-0.35*t);
            for(var l=0u;l<12u;l++) {
                let c=b+1.5*(rand()-0.5)*(1.0-0.3*t);
                let light=vary(0.35);
                let start=min(1.9,th*0.75+0.35*rand()+0.1);
                let fall=2.95-start-0.3*rand();
                let long=reach*(0.55+0.7*rand());
                let half=0.0028*(0.7+0.6*rand());
                var hair=strap(at,c,start,fall,long,half,colour_at(n::CHAFF),silk(l%4u));
                if l%4u>0u {hair.foot=silk((l+j)%4u);}
                hair.power=0.75;
                hair.taper=0.45;
                hair.twist=2.4*(rand()-0.5);
                hair.sway=0.8*(rand()-0.5);
                hair.light=light;
                hair.low=0.8;
                draw_strap(hair,5u,1u,1u,FLOWER);
            }
        }
        attach(settled(foot),settled(at));
    }
}

fn grow_tussock() {
    leaf_count=begin_layout();
    if leaf_count==0u {return;}
    phase=rand()*TAU;
    switch count_at(n::FORM) {
        case PINGAO:{grow_pingao();}
        case OIOI:{grow_oioi();}
        case PUKIO:{grow_pukio();}
        case TOETOE:{grow_toetoe();}
        default:{
            clump(many(number(n::LEAF_N)),vec3f(0.0),number(n::LEAF_LEAN),phase,false,0u);
            grow_panicles();
        }
    }
    end_layout();
}
