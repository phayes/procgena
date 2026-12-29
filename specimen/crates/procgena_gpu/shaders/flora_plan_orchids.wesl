// Places orchids and other flowers with sword-shaped leaves. After ProcThreeTree 2.31.0,
// plants/countries/uk-blades.js. See flora/LICENSE-TreeGen.
//
// This draws random numbers in the same order as ProcThreeTree, so that equal seeds give equal
// plants.
import package::flora_common::p;
import package::surface::{PI, UP, unit};
import package::flora_plan_data::{word, number, colour_at, rand, vary, around, Piece, Sample};
import package::flora_plants_plan::{TAU, TURN};
import package::flora_plan_brush::{begin_layout, begin_stem, end_layout, radial, shift, turned, flattened, power, tube, bead,
    bead_as, blade, blade_tipped, blade_twisted, own_in, Own, CONE, RIBBED, count_at, buds, dry, drift, leaf_colour,
    petal_colour, core_colour};
import package::flora_plan_values::orchids as n;

// Forms, in the order of plan-uk-blades.mjs.
const SNOWFLAKE=0u;
const SPOTTED=1u;
const MARSH=2u;
const GLADIOLUS=3u;
const EYE=4u;
fn is(form:u32) -> bool {return count_at(n::FORM)==form;}
fn is_orchid() -> bool {return is(SPOTTED) || is(MARSH);}

fn stalk_colour() -> vec3f {return mix(leaf_colour(),colour_at(n::STALK_TINT),0.27);}

// Patterned surfaces -----------------------------------------------------------------------

// The number of this surface in `flora_plan_own`.
const PATTERNED=141u;
// Its patterns.
const PETAL=0u;
const FLASH=1u;
const SPOTS=2u;
const LIP=3u;
const BELL=4u;

fn sheet(base:vec3f,axis:vec3f,dir:vec3f,long:f32,width:f32,rise:f32,arch:f32,colour:vec3f,pattern:u32,phase:f32) {
    var grid=vec2u(9u,8u);
    if pattern==SPOTS {grid=vec2u(28u,12u);}
    if pattern==LIP {grid=vec2u(12u,16u);}
    if pattern==BELL {grid=vec2u(12u,8u);}
    own_in(PATTERNED,grid.x,grid.y,select(1u,0u,pattern==SPOTS),Own(vec4f(base,long),vec4f(axis,width),vec4f(dir,rise),
        vec4f(arch,phase,f32(pattern),0.0),colour,core_colour(),0.0));
}
fn patterned(q:Piece,row:u32,column:u32) -> Sample {
    let t=f32(row)/f32(q.data&255u);
    let u=f32(column)/f32((q.data>>8u)&255u);
    let x=2.0*u-1.0;
    let edge=abs(x);
    let phase=q.d.y;
    let pattern=u32(q.d.z);
    let marsh=is(MARSH);
    let bell=pattern==BELL;

    // A lip stays broad down to its scalloped lower edge.
    let blunt=power(sin(PI*t*select(1.0,0.5,pattern==LIP)),select(0.64,0.46,bell));
    let half=q.b.w*(0.025+blunt)*(1.0+(t-0.5)*select(0.5,0.19,bell || pattern==SPOTS));
    var reach=q.a.w*t;
    var lift=q.c.w*t+q.d.x*4.0*t*(1.0-t);
    var c=q.colour*((0.76+0.34*t)*(1.0-0.11*edge));
    switch pattern {
        case SPOTS:{
            lift+=half*0.29*x*x;
            if x==0.0 {c*=1.32;}
            if sin(36.0*t+phase+2.0*x)+cos(10.0*x+9.0*t+phase)>1.36 {c*=0.16;}
        }
        case LIP:{
            let cleft=exp(-116.0*(edge-0.37)*(edge-0.37));
            reach*=1.0-t*(0.31*edge*edge*edge*edge+select(0.29,0.065,marsh)*(cleft+0.41*edge));
            reach+=q.a.w*0.032*t*cos(17.0*edge);
            lift-=half*0.38*x*x;
            let mark=sin(25.0*t+5.0*edge+phase)+cos(17.0*edge+2.0*sin(8.0*t));
            c=mix(c,colour_at(n::IVORY),select(0.42,0.61,marsh)*(1.0-t)*(1.0-t));
            if t<0.84 && mark>select(0.81,1.08,marsh) {c=q.tip;}
        }
        case BELL:{
            lift-=half*0.36*x*x;
            let wave=cos(10.0*x);
            if (t-0.82)*(t-0.82)+0.07*x*x<0.012 {c=q.tip;} else {c*=0.89+0.13*wave*wave;}
        }
        default:{
            lift+=half*(0.22*x*x+0.1*t*sin(11.0*x+5.0*t+phase));
            reach+=q.a.w*0.031*t*sin(8.0*x+phase);
            c*=0.93+0.09*cos(13.0*x+t);
            if is(GLADIOLUS) {
                c*=0.52+0.73*sqrt(t);
                if pattern==FLASH && t>0.08 && t<0.76 && edge<0.49-0.39*t {c=q.tip;}
            }
            if is(EYE) {
                c=mix(c,q.tip,power(1.0-t,4.0));
                if column%2u==1u && t<0.78 {c*=0.55;}
            }
        }
    }
    let side=unit(cross(q.c.xyz,q.b.xyz));
    return Sample(q.a.xyz+q.c.xyz*reach+side*(half*x)+q.b.xyz*lift,vec2f(u,t),c);
}

// Stems and leaves -------------------------------------------------------------------------

struct Stalk {angle:f32, spread:f32, height:f32, bend:f32}
fn stem_at(s:Stalk,t:f32) -> vec3f {
    var at=radial(s.angle)*(s.spread*(0.28+0.28*t))+radial(s.angle+0.5*PI)*(s.bend*sin(PI*t))+UP*(s.height*t);
    at.x+=p.lean*at.y+drift()*t*t;
    return at;
}

fn foliage(s:Stalk) {
    let snow=is(SNOWFLAKE);
    let orchid=is_orchid();
    let marsh=is(MARSH);
    let count=count_at(n::LEAVES);
    for(var j=0u;j<count;j++) {
        let f=f32(j)/f32(count);
        let node=stem_at(s,select(0.012+0.065*f,0.029+0.72*power(f,1.58),orchid));
        let angle=s.angle+f32(j)*select(PI,TURN,orchid)+rand()*select(0.32,1.3,snow);
        let dir=radial(angle);
        let long=number(n::BLADE_LENGTH)*s.height*vary(0.5)*(1.0-f*select(0.15,0.74,orchid));
        let colour=leaf_colour()*vary(0.84);
        if orchid {
            let width=number(n::BLADE_WIDTH)*(1.0-0.6*f);
            let reach=long*select(0.84,0.48,marsh)*(1.0-0.62*f);
            let rise=long*(select(0.34,0.77,marsh)+0.59*f);
            if !marsh && j<5u {
                sheet(node,UP,dir,reach,width,rise,long*0.21,colour,SPOTS,angle);
            } else {
                blade_twisted(node,UP,dir,reach,width,rise,long*0.14,colour,word(n::LEAF),0.42);
            }
            continue;
        }
        let reach=long*(0.13+select(0.32,0.51,is(EYE))*f)*vary(0.5);
        let twist=(rand()-0.5)*select(0.83,2.1,snow);
        blade_twisted(node,dir,UP,long*(1.0-f*0.24),number(n::BLADE_WIDTH),reach,-0.26*reach,colour,word(n::LEAF),twist);
    }
}

// Flowers ----------------------------------------------------------------------------------

// Nodding bells from one point on top of the stem.
fn snowflake(top:vec3f,a:f32) {
    let stalk=stalk_colour();
    let tips=petal_colour();
    blade_twisted(top,UP,radial(a),0.063,0.009,0.033,0.015,stalk,word(n::SPATHE),1.2);
    let count=count_at(n::COUNT);
    for(var j=0u;j<count;j++) {
        let angle=a+f32(j)*TAU/f32(count)+rand()*0.48;
        let dir=radial(angle);
        let r=number(n::SIZE)*vary(0.5);
        let reach=(0.067+0.018*f32(j%2u))*vary(0.5);
        var end=top;
        for(var k=1u;k<=10u;k++) {
            let t=f32(k)/10.0;
            let next=shift(top,dir,reach*sin(t*1.47),0.057*sin(PI*t)-t*0.021*f32(j));
            tube(end,next,0.0017,0.0017,stalk,5u);
            end=next;
        }
        let axis=unit(dir-UP*4.0);
        bead_as(end+axis*(0.16*r),axis,select(0.17,0.32,dry())*r,0.25*r,stalk,9u,5u,RIBBED);
        if dry() {continue;}
        let base=end+axis*(0.36*r);
        for(var k=0u;k<6u;k++) {
            let side=around(axis,f32(k)*PI/3.0+angle);
            if buds() {
                sheet(base,side,axis,r,r*0.13,r*0.05,r*0.15,tips,BELL,f32(k));
                continue;
            }
            sheet(base,side,axis,r,r*0.269,r*0.44,r*(0.16+0.045*f32(k%2u)),tips,BELL,f32(k));
            let anther=base+axis*(0.48*r)+side*(0.08*r);
            tube(base,anther,0.016*r,0.012*r,tips,4u);
            bead(anther,axis,0.034*r,0.24*r,colour_at(n::POLLEN),5u,3u);
        }
    }
}

fn orchid_flower(base:vec3f,dir:vec3f,r:f32,colour:vec3f,angle:f32) {
    let wing=cross(dir,UP);
    let hood=colour*0.82;
    for(var sign=-1.0;sign<=1.0;sign+=2.0) {
        let side=wing*sign;
        blade_twisted(base,dir,side,0.96*r,0.24*r,-0.14*r,0.09*r,colour,word(n::WING),0.69*sign);
        blade(base,dir,unit(UP+side*0.37),0.66*r,0.24*r,0.41*r,-0.07*r,hood,word(n::UPPER_WING));
    }
    blade(base,UP,dir,0.52*r,0.27*r,0.51*r,0.27*r,hood,word(n::HOOD_PETAL));
    sheet(base,dir,-UP,r,r*select(0.61,0.64,is(MARSH)),0.24*r,0.17*r,colour,LIP,angle);
    tube(base,shift(base,dir,-0.81*r,-0.43*r),0.16*r,0.067*r,hood,5u);
    bead(base+dir*(0.15*r),dir,0.135*r,0.19*r,colour_at(n::IVORY),7u,4u);
}

// A flower with six tepals. The lower ones of gladiolus have pale streaks.
fn flower_face(base:vec3f,axis:vec3f,r:f32,colour:vec3f,angle:f32) {
    let sword=is(GLADIOLUS);
    let top=flattened(UP,axis);
    for(var k=0u;k<6u;k++) {
        let lower=sword && k>=2u && k<=4u;
        let side=turned(top,axis,f32(k)*PI/3.0+0.045*sin(f32(k)+angle));
        var long=r;
        if sword && k==0u {long=r*1.21;}
        if lower {long=r*0.78;}
        let width=long*select(select(0.45,0.36,lower),0.41,is(EYE));
        let rise=r*(select(0.26,0.51,sword)+0.067*cos(angle+3.0*f32(k)));
        sheet(base,axis,side,long,width,rise,-0.14*r,colour,select(PETAL,FLASH,lower),angle+f32(k));
    }
    let core=core_colour();
    bead(base,axis,0.21*r,0.2*r,select(colour*0.49,core,is(EYE)),7u,4u);
    for(var k=-1.0;k<=1.0;k+=1.0) {
        let tip=base+axis*(r*select(0.37,0.77,sword))+top*select(0.0,0.24*r,sword)+cross(axis,top)*(k*r*0.11);
        tube(base,tip,0.034*r,0.024*r,petal_colour(),4u);
        bead(tip,axis,0.047*r,0.092*r,core,6u,4u);
    }
}

fn spike(s:Stalk) {
    let sword=is(GLADIOLUS);
    let eye=is(EYE);
    let orchid=is_orchid();
    let stalk=stalk_colour();
    let count=count_at(n::COUNT);
    for(var j=0u;j<count;j++) {
        let t=f32(j)/f32(count-1u);
        let node=stem_at(s,number(n::SPIKE_START)+(1.0-number(n::SPIKE_START))*t);
        var angle=s.angle+f32(j)*select(TURN,PI,eye);
        if sword {angle=s.angle+select(-0.68,0.68,j%2u==1u);}
        angle+=rand()*0.34;
        let r=number(n::SIZE)*vary(0.29)*(1.0-select(0.23,0.4,orchid)*power(t,4.0));
        let colour=petal_colour()*vary(0.57);

        // One bract, or two around a cluster.
        var long=select(select(0.034,0.052,is(MARSH)),0.06,sword);
        if eye {long=0.087;}
        long*=1.0-0.51*t;
        if eye {
            blade(node,UP,radial(angle+0.86),long*0.41,long*0.15,0.81*long,-0.14*long,stalk,word(n::SIDE_BRACT));
        }
        if orchid && !dry() {
            blade_tipped(node,UP,radial(angle),long*0.31,long*0.153,long,-0.11*long,leaf_colour(),word(n::BRACT),
                core_colour()*0.64);
        } else {
            blade(node,UP,radial(angle),long*0.31,long*0.153,long,-0.11*long,leaf_colour(),word(n::BRACT));
        }

        for(var k=0u;k<select(1u,4u,eye);k++) {
            let dir=radial(angle+f32(k)*1.37);
            // A flower right at the limit is still open.
            let closed=buds() || dry() || t>select(0.83,0.80001,orchid) || k>=2u;
            var reach=r*select(1.36,1.16,orchid);
            var rise=r*select(0.89+f32(k)*0.43,0.65,orchid);
            var pitch=select(0.25,0.84,eye);
            if closed {
                reach=r*0.54;
                rise=r*1.32;
                pitch=2.0;
            }
            let base=shift(node,dir,reach,rise);
            let axis=unit(dir+UP*pitch);
            let radius=select(0.0016,0.15*r,orchid);
            if sword && !closed {
                let throat=mix(node,base,0.67);
                tube(node,throat,radius,0.14*r,colour*0.73,6u);
                tube(throat,base,0.14*r,0.29*r,colour,8u);
            } else {
                tube(node,base,radius,radius,stalk,5u);
            }
            if closed {
                let green=mix(stalk,colour,select(0.66,0.32,buds()));
                bead_as(base+axis*(0.37*r),axis,r*0.3,r*select(0.55,0.87,sword),select(green,leaf_colour()*0.73,dry()),
                    7u,4u,select(CONE,RIBBED,dry()));
            } else if orchid {
                orchid_flower(base,dir,r,colour,angle);
            } else {
                flower_face(base,axis,r,colour,angle);
            }
        }
    }
}

fn grow_orchids() {
    let count=begin_layout();
    if count==0u {return;}
    let phase=rand()*TAU;
    let snow=is(SNOWFLAKE);
    let girth=select(0.0047,0.007,snow || is_orchid());
    for(var i=0u;i<count;i++) {
        var s:Stalk;
        s.angle=phase+TURN*f32(i)+rand()*0.42;
        s.spread=p.spread*sqrt(f32(i)/f32(count));
        s.height=number(n::STATURE);
        if i>0u {s.height*=0.72+0.24*rand();}
        s.bend=(rand()-0.5)*0.075;
        begin_stem(i,stem_at(s,0.0),stem_at(s,1.0));
        for(var j=0u;j<12u;j++) {
            let t=f32(j)/12.0;
            let next=f32(j+1u)/12.0;
            tube(stem_at(s,t),stem_at(s,next),girth*(1.0-0.49*t),girth*(1.0-0.49*next),stalk_colour(),6u);
        }
        foliage(s);
        if snow {snowflake(stem_at(s,1.0),s.angle);} else {spike(s);}
    }
    end_layout();
}
