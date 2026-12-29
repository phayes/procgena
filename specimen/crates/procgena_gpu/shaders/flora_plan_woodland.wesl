// Places flowers of the woodland floor: anemone, violet, herb Paris, periwinkle, lungwort and
// spring pea. After ProcThreeTree 2.31.0, plants/countries/cz-woodland.js. See
// flora/LICENSE-TreeGen.
//
// This draws random numbers in the same order as ProcThreeTree, so that equal seeds give equal
// plants.
import package::flora_common::p;
import package::surface::{PI, UP, unit};
import package::flora_plan_data::{word, number, colour_at, rand, vary, around, Piece, Sample};
import package::flora_plants_plan::{TAU, TURN};
import package::flora_plan_brush::{begin_layout, begin_stem, end_layout, radial, shift, power, tube, bead, bead_as, blade,
    blade_tipped, blade_with, own, Own, Whim, RIBBED, count_at, buds, dry, drift, fade, leaf_colour as faded_leaf_colour,
    petal_colour, core_colour};
import package::flora_plan_values::woodland as n;

// Forms, in the order of plan-cz-woodland.mjs.
const ANEMONE=0u;
const VIOLET=1u;
const PARIS=2u;
const VINCA=3u;
const LUNGWORT=4u;
const PEA=5u;
fn is(form:u32) -> bool {return count_at(n::FORM)==form;}

// The evergreen leaves of periwinkle hardly fade.
fn leaf_colour() -> vec3f {
    if is(VINCA) {return mix(p.leaf_colour,colour_at(n::STRAW),0.24*fade());}
    return faded_leaf_colour();
}
fn stalk_colour() -> vec3f {return mix(leaf_colour(),colour_at(n::STALK_TINT),0.31);}
fn cream() -> vec3f {return colour_at(n::CREAM);}
fn some() -> f32 {return vary(0.56);}
fn at(base:vec3f,a:f32,reach:f32,rise:f32) -> vec3f {return shift(base,radial(a),reach,rise);}
fn stem(a:vec3f,b:vec3f,r:f32) {tube(a,b,r,0.87*r,stalk_colour(),5u);}

// Surfaces ---------------------------------------------------------------------------------

// The numbers of these surfaces in `flora_plan_own`.
const VIOLET_LEAF=146u;
const PARIS_LEAF=147u;
const VINCA_PETAL=148u;

fn woodland_sample(q:Piece,row:u32,column:u32) -> Sample {
    let t=f32(row)/f32(q.data&255u);
    let u=f32(column)/f32((q.data>>8u)&255u);
    let x=2.0*u-1.0;
    // These use a little less of the picture than other surfaces.
    let uv=0.0191+0.9618*vec2f(u,t);
    switch q.data>>24u {
        case VIOLET_LEAF:{return violet_leaf(q,t,x,column,uv);}
        case PARIS_LEAF:{return paris_leaf(q,t,x,uv);}
        default:{return vinca_petal(q,t,x,uv);}
    }
}

// A scalloped heart-shaped leaf around the end of its stalk. a: that end, and its scale. b: its
// direction, and how far it tilts sideways.
fn violet_leaf(q:Piece,t:f32,x:f32,column:u32,uv:vec2f) -> Sample {
    let a=q.b.x;
    let long=q.a.w*number(n::BLADE_LENGTH);
    let b=x*3.01;
    let vein=cos(8.0*PI*x);
    let radius=(0.004+0.996*t)*(1.0-0.95*power(abs(x),12.0))*select(1.0,0.947,column%2u==1u);
    let z=long*radius*cos(b)*(1.0-0.76*x*x);
    let w=q.a.w*number(n::BLADE_WIDTH)*radius*sin(b)*(0.68+0.68*x*x);
    let pos=at(q.a.xyz,a,z,q.b.y*w+0.43*z+long*t*(0.47-0.53*t+0.018*vein))+radial(a+0.5*PI)*w;
    let c=q.colour*(0.77+0.28*t+0.07*vein+0.048*sin(23.0*b+t));
    return Sample(pos,uv,mix(c,cream(),power(vein,8.0)*(0.115-0.096*t)));
}

// A broad ribbed leaf. a: its foot and length. b: its direction and slope.
fn paris_leaf(q:Piece,t:f32,x:f32,uv:vec2f) -> Sample {
    let w=number(n::BLADE_WIDTH)*(0.018+power(sin(PI*t),0.79))*x;
    let rib=cos(6.0*PI*x);
    let rise=q.a.w*t*(q.b.y+0.46-0.57*t)+0.24*abs(w)-0.002*rib*sin(PI*t);
    let pos=at(q.a.xyz,q.b.x,q.a.w*t,rise)+radial(q.b.x+0.5*PI)*w;
    return Sample(pos,uv,q.colour*(0.84+0.24*t+0.14*rib+0.071*sin(51.0*t+x*7.0)));
}

// A slanting petal of periwinkle. a: its foot, and the size of the flower. b: the axis of the
// flower. c: the side it is on.
fn vinca_petal(q:Piece,t:f32,x:f32,uv:vec2f) -> Sample {
    let w=(0.035+power(sin(PI*t),0.53)*(0.62+0.68*t))*x;
    let reach=0.09+0.86*t-0.31*w*t;
    let lift=0.33*t-0.21*t*t+0.18*w*t;
    let skew=0.407*w+0.41*t*t-0.087*w*w;
    let side=cross(q.c.xyz,q.b.xyz);
    let pos=q.a.xyz+q.a.w*(q.c.xyz*reach+q.b.xyz*lift+side*skew);
    return Sample(pos,uv,mix(q.colour*(0.79+0.31*t),q.tip,max(0.0,1.0-3.0*t)));
}

// The plant's stems ------------------------------------------------------------------------

struct Stalk {angle:f32, root:vec3f, spread:f32, height:f32}
fn stem_at(s:Stalk,t:f32) -> vec3f {
    var reach=0.437*t;
    if is(PARIS) {reach=0.045*t;}
    if is(VINCA) {reach=0.49*sin(1.86*t);}
    if is(LUNGWORT) {reach=0.298*t;}
    let y=s.height*select(t,power(t,1.69),is(VINCA));
    var point=at(s.root,s.angle,s.spread*reach,y)+radial(s.angle+0.5*PI)*(s.spread*p.variation*0.139*sin(PI*t));
    if drift()>0.0 {point.x*=1.0-0.34*t;}
    point.x+=p.lean*y+drift()*t*t;
    return point;
}

// Leaves -----------------------------------------------------------------------------------

fn violet_leaves(s:Stalk) {
    for(var i=0u;i<3u;i++) {
        let j=f32(i);
        let a=s.angle+j*TURN;
        let node=stem_at(s,j*0.235);
        let reach=0.174-j*0.041;
        let h=0.23-0.062*j;
        let scale=some()*(1.0-0.16*j);
        var joint=at(node,a,reach,h);
        var middle=at(node,a,reach*0.36,h*0.56);
        joint.x+=h*(p.lean+h*drift());
        middle.x+=h*(0.56*p.lean+0.31*h*drift());
        stem(node,middle,0.006);
        stem(middle,joint,0.005);
        let colour=leaf_colour()*some();
        let tilt=(rand()-0.5)*0.71;
        own(VIOLET_LEAF,5u,48u,false,Own(vec4f(joint,scale),vec4f(a,tilt,0.0,0.0),vec4f(0.0),vec4f(0.0),colour,vec3f(0.0),0.0));
    }
}

// The deeply cut bracts of anemone.
fn anemone_leaf(node:vec3f,a:f32,scale:f32) {
    let joint=at(node,a,0.022*scale,0.012);
    stem(node,joint,0.005);
    for(var k=-1.0;k<=1.0;k+=1.0) {
        let angle=a+k*0.58;
        let long=scale*number(n::BLADE_LENGTH)*select(0.81,1.0,k==0.0);
        let colour=leaf_colour()*some();
        for(var j=-1.0;j<=1.0;j+=1.0) {
            let mid=j==0.0;
            blade(joint,UP,radial(angle+j*0.265),long*select(0.77,1.0,mid),scale*number(n::BLADE_WIDTH)*select(0.65,0.87,mid),
                long*(0.42*sin(angle)+select(-0.03,0.12,mid)),long*0.16,colour,word(n::LEAF));
        }
    }
}

fn paris_leaves(s:Stalk,phase:f32) {
    let node=stem_at(s,0.802);
    for(var j=0u;j<4u;j++) {
        let b=s.angle+f32(j)*0.5*PI;
        let long=number(n::BLADE_LENGTH)*some();
        own(PARIS_LEAF,12u,12u,false,Own(vec4f(node,long),vec4f(b,0.23*sin(b+phase),0.0,0.0),vec4f(0.0),vec4f(0.0),
            leaf_colour(),vec3f(0.0),0.0));
    }
}

fn pea_leaves(s:Stalk) {
    for(var i=0u;i<4u;i++) {
        let j=f32(i);
        let node=stem_at(s,0.11+0.172*j);
        let b=s.angle+j*2.86;
        let long=number(n::BLADE_LENGTH)*some()*(1.0-0.08*j);
        let end=at(node,b,long*1.34,long*0.82);
        stem(node,end,0.004);
        blade(node,UP,radial(b+1.0),0.063,0.017,0.052,0.014,leaf_colour(),word(n::STIPULE));
        for(var k=0u;k<3u;k++) {
            let pair=mix(node,end,0.26+0.35*f32(k));
            for(var sign=-1.0;sign<=1.0;sign+=2.0) {
                blade(pair,UP,radial(b+sign*(1.24-0.34*f32(k))),long,number(n::BLADE_WIDTH)*(1.0-j*0.087),
                    long*(0.11+sin(b)*0.27),long*0.24,leaf_colour()*some(),word(n::LEAF));
            }
        }
    }
}

// The simple leaves of periwinkle, in pairs, and of lungwort.
fn simple_leaves(s:Stalk) {
    let vinca=is(VINCA);
    for(var i=0u;i<5u;i++) {
        let j=f32(i);
        let node=stem_at(s,0.138+0.166*j);
        let b=s.angle+j*select(TURN,0.5*PI,vinca);
        let long=number(n::BLADE_LENGTH)*some()*(1.0-j*select(0.14,0.068,vinca));
        for(var k=0u;k<select(1u,2u,vinca);k++) {
            let turned=b+f32(k)*PI;
            var start=node;
            if vinca {
                start=node+radial(turned)*0.024;
                stem(node,start,0.004);
            }
            blade_with(start,UP,radial(turned),long,number(n::BLADE_WIDTH)*long/number(n::BLADE_LENGTH),
                long*(0.21+0.34*sin(turned)),long*0.186,leaf_colour()*some(),word(n::LEAF),
                Whim(b,0.48*cos(b),false,vec3f(0.0)));
        }
    }
}

// Flowers ----------------------------------------------------------------------------------

fn bud(base:vec3f,axis:vec3f,r:f32,colour:vec3f) {
    bead(base+axis*(0.31*r),axis,0.246*r,0.35*r,leaf_colour(),7u,4u);
    bead(base+axis*(0.59*r),axis,0.223*r,0.39*r,colour,8u,5u);
}

fn paris_flower(base:vec3f,axis:vec3f,r:f32,colour:vec3f) {
    let core=core_colour();
    bead(base+axis*(0.21*r),axis,select(0.162,0.31,dry())*r,0.21*r,select(core,colour_at(n::BERRY),dry()),12u,7u);
    for(var j=0u;j<8u;j++) {
        // Four green sepals and four thin petals.
        let odd=j%2u==1u;
        let dir=around(axis,f32(j)*0.25*PI);
        blade(base,axis,dir,r,r*select(0.142,0.027,odd),r*select(-0.28,0.23,odd),0.19*r,select(leaf_colour(),colour,odd),
            word(n::SEPAL));
        if dry() {continue;}
        let tip=base+around(axis,(f32(j)+0.33)*0.25*PI)*(r*0.48)+axis*(0.49*r);
        let wire=0.023*r;
        tube(base,tip,wire,wire,colour,4u);
        bead(tip,axis,wire+0.021*r,0.151*r,colour_at(n::ANTHER),5u,3u);
        tube(tip,tip+axis*(0.38*r),wire,0.005*r,colour,3u);
        if odd {
            tube(base+axis*(0.375*r),base+axis*(0.54*r)+dir*(0.142*r),0.027*r,0.008*r,core,4u);
        }
    }
}

fn vinca_flower(base:vec3f,axis:vec3f,r:f32,colour:vec3f) {
    let core=core_colour();
    let centre=base+axis*(0.7*r);
    tube(base,centre,0.116*r,0.188*r,colour,10u);
    let count=count_at(n::COUNT);
    for(var j=0u;j<count;j++) {
        own(VINCA_PETAL,10u,8u,true,Own(vec4f(centre,r),vec4f(axis,0.0),vec4f(around(axis,f32(j)*TAU/f32(count)),0.0),
            vec4f(0.0),colour,core,0.0));
    }
    bead(centre,axis,0.212*r,0.07*r,core,10u,4u);
    bead(centre+axis*(0.064*r),axis,0.073*r,0.023*r,colour_at(n::EYE),7u,4u);
}

fn anemone_flower(base:vec3f,axis:vec3f,r:f32,colour:vec3f) {
    let core=core_colour();
    let count=count_at(n::COUNT);
    for(var i=0u;i<count;i++) {
        let j=f32(i);
        blade_with(base,axis,around(axis,j*TAU/f32(count)),r*(0.956+0.059*sin(j)),r*0.397,r*(0.229+0.121*f32(i%2u)),
            -0.083*r,colour*0.82,word(n::PETAL),Whim(j,0.23*sin(j*TURN),true,colour*1.22));
    }
    bead(base+axis*(0.136*r),axis,0.137*r,0.153*r,mix(leaf_colour(),cream(),0.18),7u,4u);
    for(var i=0u;i<20u;i++) {
        let j=f32(i);
        let tip=base+around(axis,j*TURN)*(r*(0.18+0.113*j/20.0))+axis*(r*(0.38+0.053*sin(j*5.0)));
        tube(base,tip,r*0.017,r*0.012,core,3u);
        bead(tip,axis,0.038*r,0.055*r,core,5u,3u);
    }
}

fn violet_flower(base:vec3f,a:f32,r:f32,colour:vec3f) {
    let dir=radial(a);
    let axis=unit(dir+UP*0.24);
    let side=radial(a+0.5*PI);
    let vertical=unit(UP-dir*0.24);
    if dry() {
        bead_as(base,UP,r*0.19,r*0.38,leaf_colour(),8u,4u,RIBBED);
        return;
    }
    if buds() {
        bud(base,axis,r,colour);
        return;
    }
    let dark=colour*0.36;
    let end=shift(base,dir,-0.58*r,-0.117*r);
    tube(base,end,r*0.126,r*0.081,dark,7u);
    bead(end,dir,0.083*r,0.098*r,dark,7u,4u);

    // Two petals at the sides, two on top, and the pale lower one.
    var angles=array<f32,5>(-1.91,1.91,-0.54,0.54,PI);
    for(var i=0u;i<5u;i++) {
        let angle=angles[i];
        let lower=i==4u;
        let petal=vertical*cos(angle)+side*sin(angle);
        blade_with(base,axis,petal,r*select(0.954,1.07,lower),r*select(0.319,0.399,lower),0.18*r,-0.105*r,
            select(colour,cream(),lower),word(n::PETAL),Whim(0.0,0.31*sin(angle),true,colour*1.28));
        if cos(angle)>0.0 {continue;}
        if !lower {
            blade_tipped(base,axis,petal,0.29*r,0.084*r,0.014*r,-0.018*r,cream(),word(n::PATCH),colour);
        }
        let lines=select(0.0,1.0,lower);
        for(var sign=-lines;sign<=lines;sign+=1.0) {
            blade(base,axis,petal+side*(sign*0.26),select(0.32,0.52,lower)*r,0.013*r,0.029*r,-0.018*r,dark,word(n::LINE));
        }
    }
    bead(base+axis*(0.052*r),axis,0.091*r,0.133*r,core_colour(),7u,4u);
}

// A curled spray of lungwort. Its flowers turn from blue to pink towards the tip.
fn cyme(node:vec3f,a:f32) {
    var last=node;
    for(var j=0u;j<6u;j++) {
        let t=f32(j)/5.0;
        let joint=at(node,a,0.129*t,0.157*t-0.145*t*t);
        if j>0u {stem(last,joint,0.004);}
        last=joint;
        let axis=unit(radial(a+select(-0.71,0.71,j%2u==1u))+UP*(1.23-1.96*t));
        let base=joint+axis*0.042;
        stem(joint,base,0.003);
        let r=number(n::SIZE)*(1.0-0.23*t);
        let rim=base+axis*(0.79*r);
        let colour=mix(petal_colour(),core_colour(),power(t,1.5));
        tube(base,base+axis*(0.56*r),0.142*r,0.208*r,leaf_colour(),6u);
        if dry() {continue;}
        if buds() || j>=4u {
            bud(base,axis,r,colour);
            continue;
        }
        tube(base+axis*(0.42*r),rim,0.15*r,0.27*r,colour,10u);
        for(var k=0u;k<5u;k++) {
            let dir=around(axis,f32(k)*TAU/5.0);
            blade(rim+dir*(0.13*r),axis,dir,0.43*r,0.241*r,0.134*r,0.059*r,colour,word(n::PETAL));
        }
        bead(rim-axis*(0.046*r),axis,0.176*r,0.06*r,colour*0.28,6u,3u);
    }
}

fn pea_flowers(s:Stalk) {
    let core=core_colour();
    let count=count_at(n::COUNT);
    for(var j=0u;j<count;j++) {
        let t=f32(j)/f32(count-1u);
        let node=stem_at(s,0.788+0.212*t);
        let b=s.angle+f32(j)*TURN;
        let dir=radial(b);
        let side=radial(b+0.5*PI);
        let base=at(node,b,0.062-0.028*t,0.029+0.012*t);
        stem(node,base,0.0026);
        let r=number(n::SIZE)*(1.0-0.22*t);
        let axis=unit(dir-UP*0.56);
        let colour=mix(petal_colour(),core,power(1.0-t,1.5));
        if dry() {
            tube(base,at(base,b,0.047,-0.179),0.009,0.005,colour_at(n::POD),5u);
            continue;
        }
        if buds() || j+1u==count {
            bud(base,axis,0.69*r,colour);
            continue;
        }
        bead(base,axis,0.124*r,0.269*r,leaf_colour(),6u,3u);
        blade_tipped(base,UP,dir,0.579*r,0.419*r,0.582*r,-0.206*r,colour,word(n::STANDARD),colour*1.22);
        bead(base+axis*(r*0.55),axis,0.111*r,0.481*r,core*1.34,7u,4u);
        for(var sign=-1.0;sign<=1.0;sign+=2.0) {
            blade_tipped(base,side,axis,0.917*r,0.223*r,sign*0.134*r,sign*0.158*r,colour,
                word(select(n::RIGHT_WING,n::LEFT_WING,sign<0.0)),core);
        }
    }
}

// The flowers of anemone, herb Paris and periwinkle, one or two on each stem.
fn stars(s:Stalk,i:u32) {
    let paris=is(PARIS);
    for(var j=0u;j<select(1u,2u,is(ANEMONE) && i%2u==1u);j++) {
        var base=stem_at(s,1.0);
        if j>0u {
            let node=stem_at(s,0.726);
            base=at(node,s.angle+PI,0.159,0.16);
            stem(node,base,0.004);
        }
        var rise=0.17;
        if !paris {rise=0.59+0.91*rand();}
        let axis=unit(UP+radial(s.angle+PI*f32(j))*rise);
        let r=number(n::SIZE)*some();
        let colour=petal_colour()*some();
        if buds() {bud(base,axis,r,colour);}
        else if paris {paris_flower(base,axis,r,colour);}
        else if is(VINCA) {
            // Periwinkle drops its flowers whole.
            if !dry() {vinca_flower(base,axis,r,colour);}
        } else if dry() {
            bead_as(base+axis*(0.196*r),axis,0.17*r,0.22*r,stalk_colour(),9u,5u,RIBBED);
        } else {
            anemone_flower(base,axis,r,colour);
        }
    }
}

fn grow_woodland() {
    let count=begin_layout();
    if count==0u {return;}
    let phase=rand()*TAU;
    for(var i=0u;i<count;i++) {
        var s:Stalk;
        s.angle=phase+f32(i)*TURN+0.33*rand();
        s.spread=p.spread*sqrt((f32(i)+0.24)/f32(count));
        s.height=number(n::STATURE)*(0.773+0.227*rand())*select(1.0,0.79,buds());
        s.root=radial(s.angle)*(s.spread*number(n::ROOT));
        begin_stem(i,s.root,stem_at(s,1.0));

        switch count_at(n::FORM) {
            case VIOLET:{violet_leaves(s);}
            case ANEMONE:{
                for(var j=0u;j<3u;j++) {anemone_leaf(stem_at(s,0.726),s.angle+f32(j)*TAU/3.0,some());}
            }
            case PARIS:{paris_leaves(s,phase);}
            case PEA:{pea_leaves(s);}
            default:{simple_leaves(s);}
        }
        for(var j=0u;j<10u;j++) {
            stem(stem_at(s,f32(j)/10.0),stem_at(s,f32(j+1u)/10.0),number(n::GIRTH)*(1.0-f32(j)*0.041));
        }
        switch count_at(n::FORM) {
            case PEA:{pea_flowers(s);}
            case LUNGWORT:{
                cyme(stem_at(s,1.0),s.angle);
                let node=stem_at(s,0.819);
                let side=at(node,s.angle+PI,0.117,0.104);
                stem(node,side,0.005);
                cyme(side,s.angle+PI);
            }
            case VIOLET:{
                let r=number(n::SIZE)*some();
                violet_flower(stem_at(s,1.0),s.angle,r,petal_colour()*some());
            }
            default:{stars(s,i);}
        }
    }
    end_layout();
}
