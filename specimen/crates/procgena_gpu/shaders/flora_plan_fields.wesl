// Places flowers of meadows and dry grassland: knapweed, scabious, thistle, eryngo, plantain and
// burnet-saxifrage. After ProcThreeTree 2.31.0, plants/countries/cz-meadows.js. See
// flora/LICENSE-TreeGen.
//
// This draws random numbers in the same order as ProcThreeTree, so that equal seeds give equal
// plants.
import package::flora_common::p;
import package::surface::{PI, UP, unit};
import package::flora_plan_data::{word, number, colour_at, rand, vary, around, Piece, Sample};
import package::flora_plants_plan::{TAU, TURN};
import package::flora_plan_brush::{begin_layout, begin_stem, end_layout, radial, shift, power, tube, bead, blade,
    blade_tipped, blade_twisted, own, Own, count_at, buds, dry, drift, fade, leaf_colour, petal_colour, core_colour};
import package::flora_plan_values::fields as n;

// Forms, in the order of plan-cz-meadows.mjs.
const KNAPWEED=0u;
const SCABIOUS=1u;
const THISTLE=2u;
const ERYNGO=3u;
const PLANTAIN=4u;
const BURNET=5u;
fn is(form:u32) -> bool {return count_at(n::FORM)==form;}

fn stem_colour() -> vec3f {
    let green=mix(leaf_colour(),colour_at(n::STEM_TINT),number(n::TINT));
    return mix(green,colour_at(n::RED),number(n::RUDDY));
}
fn pollen_colour() -> vec3f {return mix(colour_at(n::POLLEN),colour_at(n::OLD_POLLEN),fade());}
fn some() -> f32 {return vary(0.44);}
fn at(base:vec3f,a:f32,reach:f32,rise:f32) -> vec3f {return shift(base,radial(a),reach,rise);}
fn stalk(a:vec3f,b:vec3f,r:f32) {tube(a,b,r,0.72*r,stem_colour(),5u);}

// Surfaces ---------------------------------------------------------------------------------

// The numbers of these surfaces in `flora_plan_own`.
const RIBBED_LEAF=149u;
const SCABIOUS_LIP=150u;

fn field_sample(q:Piece,row:u32,column:u32) -> Sample {
    let t=f32(row)/f32(q.data&255u);
    let u=f32(column)/f32((q.data>>8u)&255u);
    if q.data>>24u==RIBBED_LEAF {return ribbed_leaf(q,t,u,column);}
    return scabious_lip(q,t,u);
}

// The leaf of plantain, with five ribs along it. a: its foot and length. b: its direction,
// width, rise and arch.
fn ribbed_leaf(q:Piece,t:f32,u:f32,column:u32) -> Sample {
    let x=2.0*u-1.0;
    let edge=abs(x);
    let rib=column%2u==0u && column>0u && column<12u;
    let half=q.b.y*(0.014+power(sin(PI*t),0.78))*(1.0+0.59*(t-0.5));
    var pos=at(q.a.xyz,q.b.x,q.a.w*t,q.b.z*t+q.b.w*4.0*t*(1.0-t))+radial(q.b.x+0.5*PI)*(half*x);
    pos.y+=half*(0.32*edge+select(0.0,0.06,rib)+0.22*x*sin(7.0*t+q.b.x));
    return Sample(pos,vec2f(u,t),q.colour*(select(0.81,1.36,rib)+0.22*t));
}

// An outer floret of scabious: a fan that ends in three lobes. a: its foot, and the size of the
// flower head. b: the axis of the head, and the slope of the fan. c: its direction.
fn scabious_lip(q:Piece,t:f32,u:f32) -> Sample {
    let x=2.0*u-1.0;
    let edge=0.095*cos(3.0*PI*x)-0.16*x*x;
    let side=cross(q.c.xyz,q.b.xyz);
    let pos=q.a.xyz+q.a.w*(q.c.xyz*(0.63*t+edge*t*t*t)+side*(x*(0.048+0.26*sin(t*1.92)))
        +q.b.xyz*(q.b.w*t+0.085*x*x-0.27*t*(1.0-t)));
    return Sample(pos,vec2f(u,t),q.colour*(0.71+0.31*t+0.48*edge));
}

// Leaves -----------------------------------------------------------------------------------

fn foliage(base:vec3f,a:f32,scale:f32,pitch:f32) {
    let long=number(n::BLADE_LENGTH)*scale*some();
    let width=number(n::BLADE_WIDTH)*scale;
    // Upper leaves droop, and those near the ground stay above it.
    let rise=max(long*(pitch-0.25*fade()),-0.52*base.y);
    let leaf=leaf_colour();
    if is(BURNET) || (is(SCABIOUS) && base.y>0.07) {
        let broad=is(BURNET) && base.y<0.26;
        let end=at(base,a,0.72*long,rise);
        tube(base,end,0.0024,0.0012,stem_colour(),4u);
        for(var k=0u;k<4u;k++) {
            let joint=mix(end,base,f32(k)*0.23);
            let pair=select(1.0,0.0,k==0u);
            for(var sign=-pair;sign<=pair;sign+=2.0) {
                blade_twisted(joint,UP,radial(a+sign*select(0.82,1.23,broad)),long*(0.28+0.03*f32(k)),
                    width*select(0.24,1.0,broad),0.29*rise,0.046*long,leaf,
                    word(select(n::LEAFLET,n::BROAD_LEAFLET,broad)),0.82*cos(f32(k)+a));
            }
        }
        return;
    }
    blade_twisted(base,UP,radial(a),long,width,rise,0.16*long,leaf,word(n::LEAF),0.89*sin(a));
    if is(ERYNGO) {
        for(var side=-1.0;side<=1.0;side+=2.0) {
            blade_tipped(base,UP,radial(a+side*0.87),long*0.67,width*0.74,rise*0.7,0.05*long,leaf,word(n::LOBE),stem_colour());
        }
    }
}

// Flower heads -----------------------------------------------------------------------------

// The head of knapweed or thistle: a cup of overlapping scales, with a brush of thin florets.
fn tuft(base:vec3f,axis:vec3f,r:f32,closed:bool) {
    let stem=stem_colour();
    let core=core_colour();
    let tips=petal_colour();
    let thistle=is(THISTLE);
    let width=r*select(0.42,0.58,thistle);
    bead(base+axis*(r*0.49),axis,width*0.92,0.55*r,core*0.57,10u,5u);
    for(var i=0u;i<21u;i++) {
        let k=f32(i);
        let t=k/21.0;
        let dir=around(axis,k*TURN);
        let across=0.96-1.24*t;
        let start=base+axis*(t*0.63*r)+dir*(width*sqrt(1.0-across*across)*0.87);
        blade_tipped(start,axis,dir,width*(0.86-0.98*t),width*0.44,0.38*r,-0.16*r,stem,word(n::SCALE),
            core*(1.39+0.54*sin(k*8.0)));
    }
    if closed {return;}

    let rim=base+axis*(0.91*r);
    let ink=select(tips,pollen_colour(),dry());
    bead(rim,axis,width*0.96,0.34*r,ink,8u,4u);
    let threads=select(39u,count_at(n::COUNT),thistle);
    for(var i=0u;i<threads;i++) {
        let k=f32(i);
        let d=sqrt((k+0.5)/f32(threads));
        let dir=around(axis,k*TURN);
        let start=rim+dir*(width*d*0.84);
        let h=r*(0.78-0.22*d*d+0.09*sin(k*17.0));
        blade_tipped(start,axis,dir,r*d*0.36,0.061*r,h,0.08*r,ink,word(n::FINE),select(core,ink*1.48,i%3u!=0u));
        if i%2u==1u {
            tube(start,start+axis*(h*1.23)+dir*(d*0.41*r),0.019*r,0.011*r,select(tips*1.62,ink,dry()),3u);
        }
    }
    if thistle || dry() {return;}

    // The outer florets of knapweed, each split into three.
    let count=count_at(n::COUNT);
    for(var j=0u;j<count;j++) {
        let a=f32(j)*TAU/f32(count);
        let dir=around(axis,a);
        let start=rim+dir*(width*0.86);
        let fork=start+dir*(0.35*r)+axis*(r*(0.31+0.1*sin(f32(j)*5.0)));
        tube(start,fork,0.032*r,0.06*r,tips,4u);
        for(var side=-1.0;side<=1.0;side+=1.0) {
            blade_tipped(fork,axis,around(axis,a+side*0.66),r*0.42,r*0.043,r*(0.31-0.14*abs(side)),-0.054*r,tips,
                word(n::FINE),tips*1.5);
        }
    }
}

fn scabious_head(base:vec3f,axis:vec3f,r:f32,closed:bool) {
    let core=core_colour();
    let tips=petal_colour();
    let disc=base+axis*(0.38*r);
    let width=0.51*r;
    bead(base+axis*(0.2*r),axis,width,0.26*r,leaf_colour(),7u,3u);
    if closed {return;}
    bead(disc,axis,width,width*0.78,select(core,pollen_colour(),dry()),8u,4u);
    for(var k=0u;k<42u;k++) {
        let d=sqrt(f32(k)/42.0);
        let dir=around(axis,f32(k)*TURN);
        let centre=disc+dir*(d*width)+axis*(r*(0.4-0.22*d*d));
        bead(centre,axis,0.082*r,0.119*r,select(core,tips,k%3u!=0u),5u,2u);
        blade(centre,axis,dir,0.035*r,0.024*r,0.22*r,0.0,pollen_colour(),word(n::FINE));
    }
    if dry() {return;}
    let count=count_at(n::COUNT);
    for(var k=0u;k<count;k++) {
        let dir=around(axis,f32(k)*TAU/f32(count));
        let lift=0.14+0.15*sin(f32(k)*11.0)-fade()*0.58;
        own(SCABIOUS_LIP,3u,8u,true,Own(vec4f(disc+dir*(0.74*width),r),vec4f(axis,lift),vec4f(dir,0.0),vec4f(0.0),
            tips,vec3f(0.0),0.0));
    }
}

// The dark spike of plantain. A ring of stamens stands out somewhere on it.
fn plantain_spike(base:vec3f,axis:vec3f,r:f32,phase:f32) {
    let tips=petal_colour();
    let height=r*3.33*select(1.0,0.68,buds());
    let centre=base+axis*height;
    let colour=select(core_colour(),leaf_colour(),buds());
    let width=r*0.91;
    bead(centre,axis,width,height,colour,12u,8u);
    for(var k=0u;k<56u;k++) {
        let y=2.0*(f32(k)+0.5)/56.0-1.0;
        let dir=around(axis,f32(k)*TURN);
        let point=centre+axis*(y*height)+dir*(width*0.86*sqrt(1.0-y*y));
        blade_tipped(point,axis,dir,0.24*r,0.37*r,r*0.71,-0.21*r,colour,word(n::HUSK),colour*1.86);
    }
    if buds() || dry() {return;}
    let count=count_at(n::COUNT);
    for(var i=0u;i<count;i++) {
        let k=f32(i);
        let dir=around(axis,k*TURN);
        let y=(0.43*sin(phase)+0.13*cos(19.0*k))*height;
        let root=centre+axis*y+dir*(0.61*r);
        let anther=root+dir*(r*(1.4+0.17*sin(k)))+axis*(r*(0.25+0.22*cos(k)));
        tube(root,anther,r*0.054,r*0.038,tips,3u);
        bead(anther,axis,r*0.136,r*0.24,tips,5u,3u);
    }
}

// The round head of eryngo in its star of spiny bracts.
fn globe(base:vec3f,axis:vec3f,r:f32) {
    let leaf=leaf_colour();
    let stem=stem_colour();
    let centre=base+axis*r;
    let count=count_at(n::COUNT);
    for(var k=0u;k<count;k++) {
        blade_tipped(base,axis,around(axis,f32(k)*TAU/f32(count)),r*(2.54+0.39*sin(f32(k)*4.0)),0.31*r,-0.54*r,0.19*r,
            leaf,word(n::BRACT),stem);
    }
    bead(centre,axis,0.82*r,r,select(core_colour(),leaf,buds()),9u,6u);
    for(var i=0u;i<39u;i++) {
        let dir=around(axis,f32(i)*TURN);
        let t=(f32(i)-16.0)/23.0;
        let point=centre+dir*(0.82*r*sqrt(1.0-t*t))+axis*(r*t);
        blade(point,axis,dir,0.26*r,0.11*r,0.29*r,0.0,leaf,word(n::FINE));
        if !buds() {bead(point,axis,0.151*r,0.166*r,petal_colour(),4u,2u);}
    }
}

// The umbel of burnet-saxifrage, made of small umbels.
fn umbel(base:vec3f,axis:vec3f,r:f32) {
    let stem=stem_colour();
    let count=count_at(n::COUNT);
    for(var k=0u;k<count;k++) {
        let d=sqrt((f32(k)+0.6)/f32(count));
        let joint=base+around(axis,f32(k)*TURN)*(d*r*select(0.92,0.55,buds()))+axis*(r*(1.0-0.33*d*d));
        tube(base,joint,0.00115,0.00076,stem,3u);
        for(var j=0u;j<7u;j++) {
            let middle=j==0u;
            let point=joint+around(axis,f32(j)*TAU/6.0)*select(r*0.165,0.0,middle)+axis*(r*select(0.14,0.21,middle));
            tube(joint,point,0.011*r,0.009*r,stem,3u);
            bead(point,axis,0.054*r,select(0.054,0.105,dry())*r,select(core_colour(),stem,buds()),4u,2u);
            if buds() || dry() {continue;}
            for(var h=0u;h<5u;h++) {
                blade(point,axis,around(axis,f32(h)*TAU/5.0+f32(j)),0.089*r,0.04*r,0.054*r,-0.015*r,petal_colour(),
                    word(n::SHORT));
            }
        }
    }
}

// One flower head. Some of the heads on side branches (`lateral`) are still closed.
fn head(base:vec3f,a:f32,scale:f32,lateral:bool) {
    let phase=rand()*TAU;
    let axis=unit(UP+radial(a)*((0.19+0.12*cos(phase))*select(1.6,0.6,is(PLANTAIN))));
    let r=number(n::SIZE)*scale*vary(0.28);
    let closed=buds() || (lateral && !dry() && phase<1.0);
    switch count_at(n::FORM) {
        case PLANTAIN:{plantain_spike(base,axis,r,phase);}
        case ERYNGO:{globe(base,axis,r);}
        case BURNET:{umbel(base,axis,r);}
        case SCABIOUS:{scabious_head(base,axis,r,closed);}
        default:{tuft(base,axis,r,closed);}
    }
}

// The heads at the end of a branch: a group for thistle, a fork with leaves for eryngo, and a
// single head for the others.
fn cluster(base:vec3f,a:f32,scale:f32,lateral:bool) {
    let eryngo=is(ERYNGO);
    if !eryngo && !is(THISTLE) {
        head(base,a,select(1.0,0.87,lateral),lateral);
        return;
    }
    let count=select(4u,2u,eryngo);
    let reach=select(number(n::SIZE)*1.25,0.16*p.spread,eryngo);
    for(var k=0u;k<count;k++) {
        let angle=a+f32(k)*TAU/f32(count);
        let out=reach*scale*some();
        let end=at(base,angle,out,reach*some()*select(1.18,0.81,eryngo));
        stalk(base,end,select(0.00126,0.0052,eryngo));
        if eryngo {foliage(base,angle,0.41,-0.23);}
        head(end,angle,scale*0.91,true);
    }
    let end=at(base,a,reach*0.19,reach*select(1.78,1.12,eryngo));
    stalk(base,end,select(0.00135,0.0052,eryngo));
    head(end,a,scale,false);
}

// The plant's stems ------------------------------------------------------------------------

struct Stem {angle:f32, height:f32, reach:f32, bend:f32}
fn node(s:Stem,t:f32) -> vec3f {
    let bow=sin(t*PI);
    var pos=radial(s.angle)*(s.reach*(0.055+t+0.15*bow));
    pos.y=s.height*t;
    pos+=radial(s.angle+0.5*PI)*(s.bend*bow);
    pos.x+=p.lean*pos.y+drift()*t*t;
    return pos;
}

fn basal_leaves(s:Stem) {
    if is(KNAPWEED) {return;}
    if !is(PLANTAIN) {
        for(var k=0u;k<4u;k++) {
            let scale=some();
            foliage(node(s,0.026),s.angle+f32(k)*TURN,scale,0.21+0.57*rand());
        }
        return;
    }
    for(var k=0u;k<3u;k++) {
        let tilt=0.24+0.85*rand();
        let long=number(n::BLADE_LENGTH)*(0.67+0.35*rand());
        let shape=vec4f(s.angle+f32(k)*TURN,number(n::BLADE_WIDTH)*some(),long*sin(tilt)*(1.0-0.53*fade()),long*0.14);
        own(RIBBED_LEAF,10u,12u,false,Own(vec4f(node(s,0.008),long*cos(tilt)),shape,vec4f(0.0),vec4f(0.0),leaf_colour(),
            vec3f(0.0),0.0));
    }
}

fn thistle_wings(s:Stem,base:vec3f,next:vec3f,t:f32) {
    let axis=unit(next-base);
    for(var k=0u;k<4u;k++) {
        blade(base,axis,around(axis,s.angle+f32(k)*0.5*PI),0.002,0.008*(1.0-0.5*t),distance(base,next),-0.004,
            leaf_colour(),word(n::WING));
    }
}

fn grow_fields() {
    let count=begin_layout();
    if count==0u {return;}
    let scabious=is(SCABIOUS);
    let nodes=count_at(n::NODES);
    let first=count_at(n::FIRST);
    let girth=number(n::GIRTH);
    let phase=rand()*TAU;
    for(var i=0u;i<count;i++) {
        var s:Stem;
        s.angle=phase+TURN*f32(i)+0.31*rand();
        s.height=number(n::STATURE);
        if i>0u {s.height*=0.68+0.31*rand();}
        s.reach=p.spread*sqrt((f32(i)+0.32)/f32(count))*select(0.48,0.21,is(ERYNGO));
        s.bend=p.spread*(rand()-0.5)*0.21;
        begin_stem(i,node(s,0.0),node(s,1.0));

        basal_leaves(s);
        for(var j=0u;j<nodes;j++) {
            let t=f32(j)/f32(nodes);
            let base=node(s,t);
            let next=node(s,f32(j+1u)/f32(nodes));
            let angle=s.angle+f32(j)*select(TURN,0.5*PI,scabious);
            let radius=girth*(1.0-0.53*t);
            tube(base,next,radius,radius-girth*0.53/f32(nodes),stem_colour(),6u);
            if is(PLANTAIN) {continue;}
            if is(THISTLE) {thistle_wings(s,base,next,t);}
            if j==0u {continue;}

            if t<select(0.95,0.69,scabious || is(BURNET)) {
                let scale=1.12-t*0.84;
                let pitch=0.56*t+0.26*sin(angle);
                foliage(base,angle,scale,pitch);
                if scabious {foliage(base,angle+PI,scale,pitch);}
            }
            if j<first || j>nodes-2u {continue;}
            if (j-first)%count_at(n::STEP)!=0u {continue;}

            // A branch in two pieces.
            let spread=p.spread*select(0.4,0.52,is(ERYNGO))*(1.3-0.88*t)*some();
            let rise=s.height*(1.0-t)*(0.61+0.33*rand());
            let end=at(base,angle,spread,rise);
            let elbow=at(base,angle,spread*0.69,rise*0.44);
            stalk(base,elbow,radius);
            stalk(elbow,end,0.77*radius);
            if !is(THISTLE) && !scabious {foliage(elbow,angle+1.34,0.36,0.52);}
            cluster(end,angle,0.89,true);
        }
        cluster(node(s,1.0),s.angle,1.0,false);
    }
    end_layout();
}
