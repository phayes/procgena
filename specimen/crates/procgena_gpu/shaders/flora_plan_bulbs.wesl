// Places flowers with bulbs and rhizomes. After ProcThreeTree 2.31.0,
// plants/countries/cz-bulbs.js. See flora/LICENSE-TreeGen.
//
// This draws random numbers in the same order as ProcThreeTree, so that equal seeds give equal
// plants.
import package::flora_common::p;
import package::surface::{PI, UP, unit};
import package::flora_plan_data::{word, number, colour_at, rand, vary, around, Piece, Sample};
import package::flora_plants_plan::{TAU, TURN};
import package::flora_plan_brush::{begin_layout, begin_stem, end_layout, radial, shift, power, tube, bead, bead_as, blade,
    blade_tipped, blade_twisted, blade_with, own_in, Own, Whim, ALMOND, RIBBED, count_at, buds, dry, drift, leaf_colour,
    petal_colour, core_colour};
import package::flora_plan_values::bulbs as n;

// Forms, in the order of plan-cz-bulbs.mjs.
const MARTAGON=0u;
const SNOWFLAKE=1u;
const GAGEA=2u;
const VALLEY=3u;
const MAY_LILY=4u;
const SEAL=5u;
const IRIS=6u;
const DRUMSTICK=7u;
const ANTHERICUM=8u;
fn is(form:u32) -> bool {return count_at(n::FORM)==form;}

fn stalk_colour() -> vec3f {return mix(leaf_colour(),colour_at(n::STALK_TINT),0.18);}
fn twig(a:vec3f,b:vec3f,w:f32) {tube(a,b,w,0.87*w,stalk_colour(),5u);}
fn some() -> f32 {return vary(0.45);}

// The plant's stems ------------------------------------------------------------------------

struct Stalk {angle:f32, spread:f32, height:f32, bend:f32, shift:f32}
fn stem_at(s:Stalk,t:f32) -> vec3f {
    let seal=is(SEAL);
    let far=select(s.spread*(0.32+0.254*t*t),p.spread*(0.95*power(t,1.79)-0.47),seal);
    var at=radial(s.angle)*far+radial(s.angle+0.5*PI)*(s.bend*sin(t*PI)+s.shift);
    at.y=s.height*select(t,sin(1.92*t),seal);
    at.x+=p.lean*at.y;
    if drift()>0.0 {at.x+=(drift()-0.2*at.x)*t*t;}
    return at;
}

// An arching stalk in five parts. Returns its tip.
fn hook(base:vec3f,dir:vec3f,reach:f32,rise:f32,arch:f32,w:f32) -> vec3f {
    var last=base;
    for(var i=1u;i<=5u;i++) {
        let t=f32(i)/5.0;
        let next=shift(base,dir,reach*t,rise*t+arch*sin(PI*t));
        twig(last,next,w);
        last=next;
    }
    return last;
}

// Draws a bud if the flower is closed, or a capsule if it is over. Returns whether it is
// either.
fn resting(base:vec3f,axis:vec3f,closed:bool) -> bool {
    let r=number(n::SIZE);
    if dry() {
        bead_as(base+axis*(0.24*r),axis,0.18*r,0.29*r,colour_at(n::STRAW),8u,4u,RIBBED);
        return true;
    }
    if !closed && !buds() {return false;}
    bead_as(base+axis*(0.42*r),axis,0.196*r,0.46*r,mix(leaf_colour(),petal_colour(),select(0.73,0.32,buds())),
        8u,5u,ALMOND);
    return true;
}
fn stamen(base:vec3f,axis:vec3f,side:vec3f,reach:f32,rise:f32,size:f32,colour:vec3f) {
    let tip=base+axis*rise+side*reach;
    tube(base,tip,size*0.27,size*0.2,colour_at(n::IVORY),4u);
    bead(tip,axis,size*0.51,size,colour,5u,3u);
}

// Surfaces ---------------------------------------------------------------------------------

// The numbers of these surfaces in `flora_plan_own`.
const LILY_TEPAL=136u;
const SNOW_TEPAL=137u;
const BULB_BELL=138u;
const MAY_LEAF=139u;
const IRIS_FALL=140u;

fn bulb_sample(q:Piece,row:u32,column:u32) -> Sample {
    let t=f32(row)/f32(q.data&255u);
    let u=f32(column)/f32((q.data>>8u)&255u);
    let uv=vec2f(u,t);
    let x=2.0*u-1.0;
    switch q.data>>24u {
        case LILY_TEPAL:{return lily_tepal(q,t,x,uv);}
        case SNOW_TEPAL:{return snow_tepal(q,t,x,uv);}
        case BULB_BELL:{return bulb_bell(q,row,t,x,uv);}
        case MAY_LEAF:{return may_leaf(q,t,x,uv);}
        default:{return iris_fall(q,t,x,uv);}
    }
}

// A tepal that curls back onto the flower stalk. a: its foot, and the size of the flower.
// b: the axis of the flower, and the number of the tepal. c: the side it is on.
fn lily_tepal(q:Piece,t:f32,x:f32,uv:vec2f) -> Sample {
    let r=q.a.w;
    let axis=q.b.xyz;
    let side=q.c.xyz;
    let w=0.234*(0.02+power(sin(PI*t),0.68));
    let arc=t*3.96;
    let pos=q.a.xyz+axis*(r*(0.59-0.31*w*x*x)*sin(arc))
        +side*(r*(0.41*(1.0-cos(arc))+0.089*t+0.31*w*x*x*cos(arc)))+cross(side,axis)*(r*w*x);
    var c=q.colour*(0.84+0.29*t);
    if t>0.15 && t<0.77 && sin(35.0*t+17.0*x+q.b.w)>0.8 {c*=0.34;}
    return Sample(pos,uv,c);
}

// A tepal of spring snowflake, with a green spot near its tip.
fn snow_tepal(q:Piece,t:f32,x:f32,uv:vec2f) -> Sample {
    let r=q.a.w;
    let side=q.c.xyz;
    let w=0.357*(0.02+power(sin(PI*t),0.49));
    let pos=q.a.xyz+q.b.xyz*(r*t)+cross(side,q.b.xyz)*(w*x*r)
        +side*(r*(0.54*t+0.258*sin(PI*t)-0.32*w*x*x+0.15*power(t,9.0)));
    let spot=length(vec2f((t-0.84)*7.6,x*2.3));
    return Sample(pos,uv,mix(q.colour*(0.84+0.17*t),q.tip,saturate(1.9-1.7*spot)));
}

// A bell with six teeth.
fn bulb_bell(q:Piece,row:u32,t:f32,x:f32,uv:vec2f) -> Sample {
    let tooth=0.5+0.5*cos(6.0*PI*x);
    let cut=power(t,7.0)*(1.0-tooth);
    let pos=q.a.xyz+q.b.xyz*(q.a.w*(t-0.205*cut))
        +around(q.b.xyz,PI*x)*(q.a.w*number(n::RING0+row)*(1.0-0.29*cut));
    var c=q.colour*(0.79+0.23*sin(t*2.4));
    if is(SEAL) {c=mix(c,q.tip,power(t,5.0));}
    return Sample(pos,uv,c);
}

// A heart-shaped leaf. a: its foot, and its size. b: the way it grows.
fn may_leaf(q:Piece,t:f32,x:f32,uv:vec2f) -> Sample {
    let size=q.a.w;
    let dir=q.b.xyz;
    let lobe=0.286*sin(2.45*abs(x))*power(1.0-t,5.0);
    let w=(0.137+0.89*power(sin(PI*(0.13+0.87*t)),0.87)-0.13*t)*(1.21-0.59*t);
    let rise=0.195*t+0.063*sin(PI*t)+0.04*x*x+0.072*w*x-0.095*lobe;
    let pos=shift(q.a.xyz,dir,number(n::BLADE_LENGTH)*size*(t-lobe),size*rise)
        +cross(dir,UP)*(x*number(n::BLADE_WIDTH)*w*size);
    return Sample(pos,uv,q.colour*(0.87+0.18*t+0.13*cos(29.0*x)));
}

// The hanging petal of an iris, pale at its foot and with dark veins. a: its foot, and the size
// of the flower. b: the way it grows.
fn iris_fall(q:Piece,t:f32,x:f32,uv:vec2f) -> Sample {
    let r=q.a.w;
    let side=q.b.xyz;
    let w=0.358*(0.025+power(sin(PI*t),0.57))*(0.29+1.377*t);
    let rise=0.32*sin(PI*t)-0.33*t*t*t+w*(0.215*x*x+0.06*sin(17.0*x+9.0*t));
    let pos=shift(q.a.xyz,side,r*(t+0.11*sin(PI*t)),r*rise)+cross(side,UP)*(r*w*x);
    let stripe=max(0.0,1.0-power(t+0.34*abs(x),3.0));
    let vein=power(abs(cos(11.0*x+1.34*sin(4.0*t+x))),6.0);
    return Sample(pos,uv,mix(q.colour,q.tip,power(stripe,1.45))*(1.0-vein*0.71));
}

fn sheet(surface:u32,rows:u32,cols:u32,panel:u32,a:vec4f,b:vec4f,c:vec4f,colour:vec3f) {
    own_in(surface,rows,cols,panel,Own(a,b,c,vec4f(0.0),colour,core_colour(),0.0));
}

// Flowers ----------------------------------------------------------------------------------

fn martagon(s:Stalk) {
    let a=s.angle;
    let r=number(n::SIZE);
    for(var tier=0u;tier<4u;tier++) {
        let count=7u-tier;
        for(var i=0u;i<count;i++) {
            let dir=radial(a+f32(tier)*TURN+f32(i)*TAU/f32(count));
            let long=number(n::BLADE_LENGTH)*(1.0-0.13*f32(tier))*some();
            let foot=stem_at(s,0.185+f32(tier)*0.128+0.01*rand());
            let rise=long*(-0.12+rand()*0.77);
            blade_twisted(foot,UP,dir,long,number(n::BLADE_WIDTH)*long/number(n::BLADE_LENGTH),rise,long*0.26,
                leaf_colour()*some(),word(n::LEAF),0.72*sin(f32(i)+a));
        }
    }
    for(var i=0u;i<7u;i++) {
        let dir=radial(a+f32(i)*TURN);
        let joint=stem_at(s,0.65+f32(i)*0.058);
        blade(joint,UP,dir,0.034,0.006,0.039,0.01,leaf_colour(),word(n::SMALL_BRACT));
        // The capsules stand upright.
        let base=hook(joint,dir,(0.094-f32(i)*0.008)*some(),0.017,select(0.027,0.002,dry()),0.002);
        let axis=unit(dir+UP*select(-2.4,4.0,dry()));
        if resting(base,axis,i>4u) {continue;}
        for(var k=0u;k<count_at(n::COUNT);k++) {
            let side=around(axis,a+f32(k)*PI/3.0);
            sheet(LILY_TEPAL,12u,6u,2u,vec4f(base,r),vec4f(axis,f32(k)),vec4f(side,0.0),petal_colour());
            stamen(base,axis,side,0.345*r,(0.95+0.065*cos(f32(k)*3.0))*r,0.149*r,core_colour());
        }
        tube(base,base+axis*(1.16*r),0.055*r,0.03*r,colour_at(n::IVORY),6u);
    }
}

fn snowflake(s:Stalk) {
    let r=number(n::SIZE);
    let dir=radial(s.angle);
    blade_tipped(stem_at(s,0.94),UP,radial(s.angle+PI),0.028,0.016,0.109,0.028,leaf_colour(),word(n::BRACT),
        colour_at(n::STRAW));
    let end=hook(stem_at(s,1.0),dir,0.107,-0.045,0.048,0.006);
    let axis=unit(dir-UP*3.2);
    let base=end+axis*(0.37*r);
    bead(end+axis*(0.174*r),axis,0.217*r,0.272*r,stalk_colour(),10u,5u);
    if dry() || resting(base,axis,false) {return;}
    for(var i=0u;i<count_at(n::COUNT);i++) {
        let side=around(axis,f32(i)*PI/3.0);
        sheet(SNOW_TEPAL,12u,8u,1u,vec4f(base,r),vec4f(axis,0.0),vec4f(side,0.0),petal_colour());
        stamen(base,axis,side,0.135*r,0.612*r,0.111*r,colour_at(n::ANTHER));
    }
}

fn star(base:vec3f,axis:vec3f,a:f32,closed:bool) {
    let may=is(MAY_LILY);
    let yellow=is(GAGEA);
    let r=number(n::SIZE);
    if resting(base,axis,closed) {return;}
    let count=count_at(n::COUNT);
    for(var i=0u;i<count;i++) {
        let side=around(axis,a+TAU*f32(i)/f32(count));
        // Every second tepal of St Bernard's lily is broad.
        var w=select(0.12,0.22,i%2u==1u);
        if may {w=0.27;}
        if yellow {w=0.183;}
        blade(base,axis,side,r,w*r,select(0.222,-0.19,may)*r,-0.073*r,petal_colour(),word(n::PETAL));
        stamen(base,axis,side,0.293*r,r*select(0.39,0.56,may),0.124*r,core_colour());
    }
    tube(base,base+axis*(select(1.06,0.43,may || yellow)*r),0.061*r,0.027*r,
        select(colour_at(n::IVORY),stalk_colour(),yellow),5u);
}

fn gagea(s:Stalk) {
    let a=s.angle;
    let leaf=leaf_colour();
    // The folded leaf closes into a hood at its tip.
    blade_twisted(stem_at(s,0.0),radial(a+1.52),UP,number(n::BLADE_LENGTH)*some(),number(n::BLADE_WIDTH),0.332,-0.095,
        leaf,word(n::LEAF),0.4);
    let top=stem_at(s,1.0);
    for(var k=0u;k<2u;k++) {
        let i=f32(k);
        blade(top,UP,radial(a+i*PI),0.21-i*0.09,0.029,0.208-0.08*i,0.06,leaf,word(n::BRACT));
    }
    for(var j=0u;j<5u;j++) {
        let i=f32(j);
        let side=radial(a+i*TURN);
        let base=shift(top,side,(0.146-i*0.028)*some(),0.12+0.032*i);
        twig(top,base,0.0039);
        star(base,unit(side+UP*(0.65+i*0.38)),a,j==4u);
    }
}

fn bell(base:vec3f,axis:vec3f,closed:bool) {
    let r=number(n::SIZE);
    let seal=is(SEAL);
    if closed || buds() || dry() {
        let size=select(0.41,0.24,seal)*r;
        let colour=select(mix(petal_colour(),stalk_colour(),0.38),colour_at(n::BERRY),dry());
        bead(base+axis*size,axis,size,size*select(1.26,1.0,dry()),colour,8u,5u);
        return;
    }
    sheet(BULB_BELL,7u,18u,1u,vec4f(base,r),vec4f(axis,0.0),vec4f(0.0),petal_colour());
    bead(base+axis*(0.47*r),axis,r*select(0.24,0.09,seal),0.18*r,select(core_colour(),colour_at(n::IVORY),seal),6u,3u);
}

fn valley(s:Stalk) {
    for(var side=-1.0;side<=1.0;side+=2.0) {
        let dir=radial(s.angle+side*1.72);
        let base=stem_at(s,0.19)+dir*0.029;
        tube(stem_at(s,0.0),base,0.017,0.008,leaf_colour(),6u);
        let long=0.392*some();
        blade_twisted(base,UP,dir,long,number(n::BLADE_WIDTH),number(n::BLADE_LENGTH)*(0.82+side*0.1),0.148,
            leaf_colour()*some(),word(n::LEAF),side*0.23);
    }
    let count=count_at(n::COUNT);
    for(var i=0u;i<count;i++) {
        let joint=stem_at(s,0.56+0.44*f32(i)/f32(count-1u));
        let dir=radial(s.angle+select(-0.42,0.42,i%2u==1u));
        let base=hook(joint,dir,0.101*some(),-0.02,0.026,0.003);
        bell(base,unit(dir-UP*4.0),i+1u==count);
    }
}

fn may_lily(s:Stalk) {
    let a=s.angle;
    for(var i=0u;i<2u;i++) {
        let joint=stem_at(s,0.481+0.166*f32(i));
        let dir=radial(a+f32(i)*2.92);
        let base=shift(joint,dir,0.04,0.045);
        twig(joint,base,0.006);
        let size=(1.0-f32(i)*0.26)*some();
        sheet(MAY_LEAF,12u,10u,0u,vec4f(base,size),vec4f(dir,0.0),vec4f(0.0),leaf_colour());
    }
    for(var j=0u;j<6u;j++) {
        let joint=stem_at(s,0.817+0.0366*f32(j));
        let count=2u+j%2u;
        for(var k=0u;k<count;k++) {
            let dir=radial(a+f32(j)*TURN+f32(k)*TAU/f32(count));
            let axis=unit(dir+UP*(0.42+f32(j)*0.17));
            let base=joint+axis*(0.04*some());
            twig(joint,base,0.0027);
            if dry() {bead(base,axis,0.019,0.021,colour_at(n::BERRY),7u,4u);} else {star(base,axis,a,j>4u);}
        }
    }
}

fn solomon(s:Stalk) {
    let a=s.angle;
    let count=count_at(n::COUNT);
    for(var j=0u;j<count;j++) {
        let i=f32(j);
        let joint=stem_at(s,0.305+0.695*i/f32(count-1u));
        let sign=select(-1.0,1.0,j%2u==1u);
        let dir=radial(a+sign*(1.17-0.054*i));
        let size=(1.0-0.035*i)*some();
        blade_twisted(joint,UP,dir,number(n::BLADE_LENGTH)*size,number(n::BLADE_WIDTH)*size,0.134-0.017*i,0.068,
            leaf_colour()*some(),word(n::LEAF),0.47*sign);
        if j==0u || j>7u {continue;}
        let fork=shift(joint,dir,0.021,-0.034);
        twig(joint,fork,0.0032);
        let bells=2u+j%3u;
        for(var k=0u;k<bells;k++) {
            let side=radial(a+f32(k)*TAU/f32(bells));
            let base=shift(fork,side,0.018,-0.024*some());
            twig(fork,base,0.0019);
            bell(base,unit(side-UP*5.0),j>6u);
        }
    }
}

fn iris(s:Stalk) {
    let a=s.angle;
    let r=number(n::SIZE);
    let tips=petal_colour();
    for(var i=0u;i<3u;i++) {
        blade(stem_at(s,0.21+f32(i)*0.224),UP,radial(a+f32(i)*PI),0.08,number(n::BLADE_WIDTH),0.235-0.041*f32(i),0.03,
            leaf_colour(),word(n::BRACT));
    }
    let joint=stem_at(s,7.0/9.0);
    for(var i=0u;i<3u;i++) {
        let dir=radial(a+f32(i)*TAU/3.0);
        let base=shift(stem_at(s,1.0),dir,select(0.016,0.063,i>0u),select(0.026,-0.082,i>0u));
        let spathe=base-UP*0.037;
        twig(joint,spathe,0.0029);
        twig(spathe,base,0.003);
        for(var sign=-1.0;sign<=1.0;sign+=2.0) {
            blade_tipped(spathe,dir,UP,0.066,0.008,sign*0.014,sign*0.009,stalk_colour(),word(n::BRACT),colour_at(n::STRAW));
        }
        if resting(base,UP,i==2u) {continue;}
        for(var j=0u;j<count_at(n::COUNT);j++) {
            let angle=a+f32(i)+f32(j)*TAU/3.0;
            let side=radial(angle);
            blade_twisted(base,radial(angle+PI/3.0),UP,r,0.205*r,0.383*r,0.17*r,tips,word(n::STANDARD),0.62);
            blade(base,UP,side,0.58*r,0.145*r,0.377*r,0.11*r,tips*1.39,word(n::STYLE));
            sheet(IRIS_FALL,11u,14u,2u,vec4f(base,r),vec4f(side,0.0),vec4f(0.0),tips);
        }
    }
}

// An egg-shaped head of small flowers, which ripen from the top down.
fn drumstick(s:Stalk) {
    let a=s.angle;
    let r=number(n::SIZE);
    let stalk=stalk_colour();
    let core=core_colour();
    let top=stem_at(s,1.0);
    let middle=top+UP*(1.06*r);
    for(var sign=-1.0;sign<=1.0;sign+=2.0) {
        blade(top,UP,radial(a+sign*0.5*PI),0.86*r,0.32*r,0.14*r,-0.24*r,colour_at(n::STRAW),word(n::BRACT));
    }
    if buds() {
        bead_as(middle,UP,0.76*r,1.15*r,stalk,12u,7u,RIBBED);
        return;
    }
    bead(middle,UP,0.8*r,1.08*r,petal_colour()*0.52,12u,7u);
    let count=count_at(n::COUNT);
    for(var i=0u;i<count;i++) {
        let t=(f32(i)+0.5)/f32(count);
        let y=2.0*t-1.0;
        let axis=radial(a+TURN*f32(i))*sqrt(1.0-y*y)+UP*y;
        let point=middle+axis*(0.923*r*(0.983+0.045*sin(a+f32(i))))+UP*(r*(0.34*y-0.083*y*y));
        let living=mix(stalk,petal_colour(),min(1.0,t*4.9))*(0.93+0.23*sin(f32(i)));
        bead(point,axis,0.262*r,0.337*r,select(living,colour_at(n::STRAW),dry()),5u,3u);
        if !dry() && t>0.29 {
            let tip=point+axis*(0.46*r);
            tube(point,tip,0.042*r,0.025*r,core,3u);
            bead(tip,axis,0.054*r,0.07*r,core,3u,2u);
        }
    }
}

fn panicle(s:Stalk) {
    let a=s.angle;
    for(var i=0u;i<5u;i++) {
        let top=i==4u;
        let joint=stem_at(s,0.54+0.081*f32(i));
        let turned=a+f32(i)*TURN;
        let count=select(5u-i,4u,top);
        var last=joint;
        for(var j=1u;j<=count;j++) {
            let t=f32(j)/f32(count);
            var next=stem_at(s,0.864+0.136*t);
            if !top {
                next=shift(joint,radial(turned),(0.196-f32(i)*0.031)*t,(0.26-0.041*f32(i))*power(t,1.42));
                twig(last,next,0.0018);
            }
            last=next;
            let axis=unit(radial(turned+f32(j)*2.28)+UP*(t*t*t+0.26));
            let base=next+axis*(0.035*some());
            twig(next,base,0.0014);
            star(base,axis,a,j==count || j==2u);
        }
    }
}

// Leaves from the ground.
fn fan(s:Stalk) {
    let onion=is(DRUMSTICK);
    let sword=is(IRIS);
    let reach=number(n::FAN_REACH);
    let count=count_at(n::FAN);
    for(var i=0u;i<count;i++) {
        let j=f32(i);
        let age=(j+0.5)/f32(count);
        let dir=radial(s.angle+j*select(TURN,PI+0.074,sword));
        let rise=number(n::BLADE_LENGTH)*(1.0-age*select(0.62,0.34,sword))*some();
        blade_with(stem_at(s,select(0.006,0.058*j,onion)),dir,UP,rise,number(n::BLADE_WIDTH),reach*age,-reach*age*0.25,
            leaf_colour()*some(),word(n::FAN_LEAF),Whim(0.0,0.68*sin(s.angle+j),onion,colour_at(n::STRAW)));
    }
}

fn grow_bulbs() {
    let count=begin_layout();
    if count==0u {return;}
    let phase=rand()*TAU;
    let seal=is(SEAL);
    let steps=number(n::STEPS);
    let girth=number(n::GIRTH);
    for(var i=0u;i<count;i++) {
        var s:Stalk;
        s.angle=phase+f32(i)*select(TURN,0.78,seal)+rand()*0.247;
        s.spread=p.spread*sqrt((f32(i)+0.64)/f32(count));
        s.height=number(n::STATURE)*(1.0-0.19*rand())*select(1.0,0.87,buds());
        s.bend=0.14*p.variation*s.spread*sin(s.angle);
        s.shift=select(0.0,0.252*((f32(i)+0.5)/f32(count)-0.5),seal);
        begin_stem(i,stem_at(s,0.0),stem_at(s,1.0));
        for(var j=0u;j<count_at(n::SEGMENTS);j++) {
            let t=f32(j)/steps;
            let next=f32(j+1u)/steps;
            tube(stem_at(s,t),stem_at(s,next),girth*(1.0-0.4*t),girth*(1.0-0.4*next),stalk_colour(),6u);
        }
        fan(s);
        switch count_at(n::FORM) {
            case MARTAGON:{martagon(s);}
            case SNOWFLAKE:{snowflake(s);}
            case GAGEA:{gagea(s);}
            case VALLEY:{valley(s);}
            case MAY_LILY:{may_lily(s);}
            case SEAL:{solomon(s);}
            case IRIS:{iris(s);}
            case DRUMSTICK:{drumstick(s);}
            default:{panicle(s);}
        }
    }
    end_layout();
}
