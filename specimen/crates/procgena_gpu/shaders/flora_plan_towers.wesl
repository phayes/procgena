// Plants with tall flower heads: the dense spikes of bistorts and burnets, the open tiers of
// figworts, loosestrife and sorrel, and the hanging tassels of amaranth. After ProcThreeTree
// 2.31.0, plants/countries/uk-towers.js. See flora/LICENSE-TreeGen.
import package::flora_common::p;
import package::surface::{PI, UP, unit};
import package::flora_plan_data::{word, number, colour_at, rand, vary, around, Piece, Sample};
import package::flora_plan_values::towers as n;
import package::flora_plan_own::FAN_LEAF;
import package::flora_plan_brush::{on, count_at, buds, dry, sparse, peak, fade, drift, leaf_colour, petal_colour, core_colour,
    radial, shift, beside, power, CONE, tube, bead, bead_as, blade, blade_tipped, blade_with, Whim, own, Own, begin_layout,
    begin_stem, end_layout};
import package::flora_plants_plan::{js_round, TAU, TURN};

fn stalk_colour() -> vec3f {return mix(leaf_colour(),colour_at(n::STALK),number(n::STALK_MIX));}
fn stalk(a:vec3f,b:vec3f,r0:f32,r1:f32) {tube(a,b,r0,r1,stalk_colour(),5u);}

// A leaf at the angle `a`. Its tip rises by `slope` of its length, and up to half of it more.
fn foliage(base:vec3f,a:f32,scale:f32,slope:f32) {
    let length=number(n::BLADE_LENGTH)*scale;
    let width=number(n::BLADE_WIDTH)*scale;
    let dir=radial(a);
    let colour=leaf_colour()*vary(1.15);
    let rise=length*(slope+0.54*rand()-0.17*fade());
    if on(n::SORREL) {
        let joint=shift(base,dir,length,rise);
        stalk(base,joint,0.004,0.0025);
        own(FAN_LEAF,8u,64u,false,Own(vec4f(joint,0.0),vec4f(dir,0.0),vec4f(0.0),vec4f(0.0),colour,vec3f(0.0),0.0));
        return;
    }
    if on(n::BURNET) {
        // Pairs of leaflets below the one at the tip.
        let salad=on(n::SALAD);
        let end=shift(base,dir,0.8*length,rise);
        tube(base,end,0.002,0.0007,leaf_colour(),4u);
        let pairs=select(4u,6u,salad);
        for(var k=0u;k<=2u*pairs;k++) {
            let side=select(select(1.0,-1.0,k%2u==1u),0.0,k==0u);
            let t=1.0-0.82*f32((k+1u)/2u)/f32(pairs);
            let size=select(0.262,0.169,salad)*length*(0.7+0.36*t)*vary(0.52);
            let lift=size*(0.13+0.58*rand());
            blade_with(mix(base,end,t),UP,radial(a+side*(1.42-0.44*t)),size,width*(0.82+0.21*t),lift,0.15*size,colour,
                word(n::LEAF),Whim(a,2.0*rand()-1.0,false,vec3f(0.0)));
        }
        return;
    }

    var petiole=number(n::PETIOLE);
    if on(n::PINK) && base.y<0.23 {petiole=0.47;}
    let root=shift(base,dir,length*petiole,rise*petiole);
    if petiole>0.0 {stalk(base,root,0.003,0.0016);}
    if on(n::EARS) {
        for(var side=-1.0;side<=1.0;side+=2.0) {
            blade(root,UP,radial(a+2.22*side),0.67*width,0.42*width,0.21*width,0.003,colour,word(n::EAR));
        }
    }
    let loose=on(n::LOOSE);
    let arch=length*select(0.21,0.1,loose);
    blade_with(root,UP,dir,length,width,rise,arch,colour,word(n::LEAF),Whim(a,1.65*(rand()-0.5),false,vec3f(0.0)));
    if scale>0.62 && !loose {
        blade(root,UP,dir,length,0.037*width,rise,arch+0.013*width,1.58*colour,word(n::MIDRIB));
    }
}

// A dense spike of florets.
fn spike(base:vec3f,a:f32,scale:f32) {
    let salad=on(n::SALAD);
    let bistort=on(n::BISTORT);
    let tips=petal_colour();
    let core=core_colour();
    let r=number(n::SIZE)*scale*select(1.0,0.72,buds());
    let length=(1.0-number(n::STATURE))*scale*select(1.0,0.64,buds());
    let axis=unit(UP+radial(a+sin(4.0*a))*(0.19*vary(1.89)));
    let centre=base+axis*(0.5*length);
    let colour=select(tips,mix(leaf_colour(),stalk_colour(),0.27),buds() || salad);
    bead(centre,axis,0.82*r,0.51*length,0.68*colour,9u,7u);
    let florets=js_round(number(n::COUNT)*scale);
    for(var j=0.0;j<florets;j+=1.0) {
        let t=(j+0.5)/florets;
        let side=around(axis,a+TURN*j+0.28*sin(j+a));
        let radius=r*sqrt(1.0-power(abs(2.0*t-1.0),select(6.0,2.0,salad)));
        let point=base+axis*(length*t)+side*(0.7*radius);
        let face=unit(side+axis*(1.35*(t-0.44)));
        let size=0.35*r*vary(0.52);
        let shade=colour*vary(1.34);
        bead(point,face,size,1.24*size,shade,5u,3u);
        if buds() || dry() {continue;}
        let end=point+face*size;
        if salad {
            // Female flowers at the top, and male ones with hanging stamens at the bottom.
            for(var k=0.0;k<4.0;k+=1.0) {
                let dir=around(face,0.5*PI*k);
                if t>0.64 {
                    blade(end,face,dir,size,0.39*size,1.37*size,-0.28*size,tips,word(n::PETAL));
                } else if t<0.38 {
                    let anther=shift(end,dir,size,-size*(1.7+0.45*sin(j+k)));
                    tube(end,anther,0.00051,0.00037,core,3u);
                    bead(anther,UP,0.0009,0.0014,core,4u,2u);
                }
            }
            continue;
        }
        if bistort && t>=0.83 {continue;}
        let lobes=select(4u,5u,bistort);
        for(var k=0u;k<lobes;k++) {
            let dir=around(face,TAU*f32(k)/f32(lobes));
            blade(end,face,dir,0.85*size,0.44*size,0.59*size,-0.12*size,shade,word(n::PETAL));
            if k%2u==0u {continue;}
            let tip=end+face*(size*select(0.92,1.7,on(n::PINK)))+dir*(0.41*size);
            tube(end,tip,0.096*size,0.067*size,core,3u);
            bead(tip,face,0.147*size,0.184*size,core,4u,2u);
        }
    }
}

fn sorrel_flower(base:vec3f,face:vec3f,side:vec3f,r:f32,fruit:bool,colour:vec3f) {
    let core=core_colour();
    if fruit {
        bead(base,side,r,0.16*r,core,10u,4u);
        bead(base,side,0.52*r,0.33*r,stalk_colour(),7u,4u);
        return;
    }
    for(var k=0.0;k<4.0;k+=1.0) {
        let dir=around(face,0.5*PI*k);
        blade(base,face,dir,0.57*r,0.31*r,0.44*r,-0.17*r,colour,word(n::PETAL));
        let tip=base+face*(0.64*r)+dir*(0.23*r);
        tube(base,tip,0.035*r,0.026*r,colour,3u);
        bead(tip,face,0.095*r,0.12*r,core,4u,2u);
    }
}

fn figwort_flower(base:vec3f,face:vec3f,direction:f32,r:f32,colour:vec3f) {
    let leaf=leaf_colour();
    let core=core_colour();
    for(var m=0.0;m<5.0;m+=1.0) {
        blade_tipped(base,around(face,0.2*TAU*m),face,0.58*r,r*select(0.22,0.31,on(n::WATER)),0.54*r,0.14*r,leaf,
            word(n::SEPAL),1.62*leaf);
    }
    let lip=base+face*(0.97*r);
    bead(base+face*(0.54*r),face,0.51*r,0.57*r,core,10u,6u);
    bead(lip,face,0.32*r,0.21*r,0.22*colour,7u,4u);
    for(var side=-1.0;side<=1.0;side+=2.0) {
        let hood=radial(direction+0.43*side);
        blade(lip,UP,hood,0.53*r,0.28*r,0.45*r,0.19*r,colour,word(n::PETAL));
        let pollen=shift(lip,hood,0.46*r,-0.045*r);
        tube(lip,pollen,0.046*r,0.031*r,core,3u);
        bead(pollen,UP,0.077*r,0.053*r,colour_at(n::POLLEN),5u,2u);
    }
    blade(lip,UP,radial(direction),0.44*r,0.23*r,-0.23*r,-0.06*r,colour,word(n::LIP));
}

fn loosestrife_flower(base:vec3f,face:vec3f,angle:f32,r:f32,colour:vec3f) {
    let core=core_colour();
    for(var m=0u;m<6u;m++) {
        let petal=around(face,PI*f32(m)/3.0);
        blade_with(base,face,petal,r,0.33*r,0.28*r,-0.048*r,colour,word(n::PETAL),
            Whim(f32(m)+angle,0.0,false,vec3f(0.0)));
        let anther=base+face*(r*select(0.41,0.63,m%2u==1u))+petal*(0.23*r);
        tube(base,anther,0.00044,0.00031,petal_colour(),3u);
        bead(anther,face,0.056*r,0.084*r,core,4u,2u);
    }
}

struct Stalk {angle:f32, spread:f32, height:f32, bend:f32}
fn along(s:Stalk,t:f32) -> vec3f {
    let reach=s.spread*(0.14+select(0.43,0.19,on(n::TASSELS))*t+0.086*sin(PI*t));
    var at=radial(s.angle)*reach+radial(s.angle+0.5*PI)*(s.bend*(sin(PI*t)+0.44*sin(6.5*t)));
    at.y=s.height*t;
    at.x+=p.lean*at.y;
    if drift()>0.0 {at.x+=(drift()-0.28*at.x)*t*t;}
    return at;
}

// Flowers on short arms, which get smaller towards the tip. The last ones are still closed.
fn grow_tiers(s:Stalk) {
    let loose=on(n::LOOSE);
    let sorrel=on(n::SORREL);
    let figwort=on(n::FIGWORT);
    let leaf=leaf_colour();
    let tips=petal_colour();
    let count=count_at(n::COUNT);
    for(var j=0u;j<count;j++) {
        let t=(f32(j)+0.26*sin(s.angle+4.0*f32(j)))/f32(count);
        let r=number(n::SIZE)*(1.0-0.32*t)*vary(0.52);
        let origin=along(s,1.0-select(0.37,0.29,loose)*(1.0-t));
        let arms=select(select(2u,1u,sorrel),4u+j%2u,loose);
        for(var k=0u;k<arms;k++) {
            let angle=s.angle+f32(j)*select(TURN,0.5*PI,figwort)+TAU*f32(k)/f32(arms)+0.31*(rand()-0.5);
            let reach=select(select(0.094,0.072,sorrel),0.007,loose)*(1.0-0.82*t)*vary(1.03);
            var rise:f32;
            if loose {rise=0.014*rand();} else {rise=0.062*vary(1.25);}
            let tip=beside(origin,angle,reach,rise);
            stalk(origin,tip,0.002,0.0012);
            if !sorrel && k<2u {foliage(origin,angle,0.41-0.32*t,0.73);}

            let flowers=select(select(3u,9u,sorrel),1u,loose);
            for(var i=0u;i<flowers;i++) {
                let u=f32(i)/f32(flowers);
                let direction=angle+f32(i)*select(TURN,2.05,figwort);
                let side=radial(direction);
                let joint=mix(origin,tip,1.0-select(0.54,0.86,sorrel)*u);
                let face=unit(side+UP*(0.21+0.84*rand()));
                let base=joint+face*(r*select(0.85,2.14,figwort));
                let closed=buds() || j+1u==count || (i>0u && t+0.51*u>0.96);
                let colour=tips*vary(0.8);
                if loose {tube(joint,base,0.002,0.003,stalk_colour(),5u);}
                else {tube(joint,base,0.0014,0.0011,stalk_colour(),4u);}
                if sorrel {
                    if closed && !dry() {bead(base,face,0.52*r,0.72*r,leaf,6u,4u);}
                    else {sorrel_flower(base,face,side,r,dry() || t-0.28*u<0.48+fade(),colour);}
                } else if closed || dry() {
                    let coat=select(mix(leaf,tips,select(0.3,0.68,loose)),stalk_colour(),dry());
                    bead_as(base,face,0.43*r,0.78*r,coat,7u,4u,CONE);
                } else if figwort {
                    figwort_flower(base,face,direction,r,colour);
                } else {
                    loosestrife_flower(base,face,angle,r,colour);
                }
            }
        }
    }
}

// A rope of tiny flowers, which bends over and hangs down.
fn tassel(base:vec3f,a:f32,scale:f32) {
    let dir=radial(a);
    let side=radial(a+0.5*PI);
    let length=scale*select(0.362,0.114,buds())*vary(0.52);
    let arch=0.055*scale*vary(1.37);
    let reach=0.087*scale*vary(0.95);
    let radius=number(n::SIZE)*scale*select(1.0,0.58,buds());
    let colour=select(petal_colour(),stalk_colour(),buds());
    let cord=select(core_colour(),leaf_colour(),buds());
    var last=base;
    for(var j=1u;j<=38u;j++) {
        let t=f32(j)/38.0;
        let r=radius*(1.0-0.59*power(t,4.0))*vary(0.78);
        let point=shift(base,dir,reach*(1.0-power(1.0-t,9.0)),arch*(1.0-power(1.0-t,14.0))-length*power(t,1.63))
            +side*(0.022*t*sin(7.0*t+a));
        tube(last,point,0.93*r,0.9*r,cord,6u);
        let depth=0.68*r+0.51*distance(point,last);
        let axis=unit(point-last);
        for(var k=0.0;k<5.0;k+=1.0) {
            let tuft=point+around(axis,0.2*TAU*k+TURN*f32(j))*(0.74*r);
            bead_as(mix(tuft,last,0.77*rand()),axis,0.64*r,depth,colour*vary(1.52),5u,3u,CONE);
        }
        last=point;
    }
}

fn grow_branches(s:Stalk) {
    let tassels=on(n::TASSELS);
    var branches=number(n::BRANCHES);
    if sparse() {branches=number(n::BRANCHES_SPARSE);}
    if peak() {branches=number(n::BRANCHES_PEAK);}
    let width=number(n::GIRTH);
    let top=along(s,1.0);
    for(var k=0.0;k<branches;k+=1.0) {
        let angle=s.angle+TURN*k;
        let side=radial(angle);
        let base=along(s,0.23+0.55*k/branches);
        let reach=p.spread*select(0.29,0.46,tassels)*vary(0.52);
        let end=shift(base,side,reach,(top.y-base.y)*(0.54+0.38*rand()));
        let elbow=mix(base,end,0.46)+side*(0.22*reach);
        stalk(base,elbow,0.71*width,0.48*width);
        stalk(elbow,end,0.48*width,0.32*width);
        foliage(elbow,angle+1.1,select(0.49,0.97,tassels),0.16);
        if !tassels {
            spike(end,angle,0.85);
            continue;
        }
        foliage(elbow,angle-1.1,0.82,0.24);
        foliage(mix(base,elbow,0.4),angle-0.32,1.0,0.11);
        foliage(end,angle+PI,0.77,0.26);
        tassel(end,angle,0.74*vary(0.52));
        tassel(end,angle+1.31,0.47*vary(0.52));
    }
}

fn girth(t:f32) -> f32 {return number(n::GIRTH)*(1.0-0.66*t);}

fn grow_towers() {
    let count=begin_layout();
    if count==0u {return;}
    let figwort=on(n::FIGWORT);
    let water=on(n::WATER);
    let tassels=on(n::TASSELS);
    let basal=on(n::BASAL);
    let phase=TAU*rand();
    for(var i=0u;i<count;i++) {
        let a=phase+TURN*f32(i)+0.29*rand();
        let spread=p.spread*sqrt((f32(i)+0.16)/f32(count));
        var height=number(n::STATURE)*select(1.0,0.85,buds());
        if i>0u {height*=0.66+0.31*rand();}
        let s=Stalk(a,spread,height,(rand()-0.5)*0.29*p.spread);
        begin_stem(i,along(s,0.0),along(s,1.0));
        for(var j=0u;j<12u;j++) {
            let t=f32(j)/12.0;
            let u=f32(j+1u)/12.0;
            let base=along(s,t);
            let end=along(s,u);
            tube(base,end,girth(t),girth(u),stalk_colour(),count_at(n::STEM_SIDES));
            if !water {continue;}
            // The stem of water figwort has a wing on each corner.
            for(var k=0.0;k<4.0;k+=1.0) {
                let edge=around(unit(end-base),0.5*PI*k);
                tube(base+edge*girth(t),end+edge*girth(u),0.0023,0.002,leaf_colour(),3u);
            }
        }

        if basal {
            let rosette=number(n::ROSETTE);
            for(var j=0.0;j<rosette;j+=1.0) {
                foliage(along(s,0.024+0.009*j),a+TURN*j,vary(0.67),0.047+0.74*j/rosette);
            }
        }
        let nodes=number(n::NODES);
        let leaves=number(n::LEAVES);
        for(var j=0.0;j<nodes;j+=1.0) {
            let t=(j+0.32*sin(a+TURN*j))/nodes;
            let base=along(s,0.094+t*select(0.69,0.54,figwort));
            for(var k=0.0;k<leaves;k+=1.0) {
                let angle=a+select(TURN,0.5*PI,figwort)*j+TAU*k/leaves+0.28*sin(j);
                let scale=select(1.0,0.76,basal)*(1.0-select(0.56,0.18,tassels)*t)*vary(0.71);
                foliage(base,angle,scale,0.08+0.29*t);
            }
        }

        let top=along(s,1.0);
        if on(n::BURNET) || on(n::BISTORT) {
            var scale=1.0;
            if i>0u {scale=0.9*vary(0.72);}
            spike(top,a,scale);
        } else if tassels {
            for(var j=0.0;j<3.0;j+=1.0) {tassel(top,a+TURN*j,1.0-0.14*j);}
        } else {
            let tip=select(leaf_colour(),stalk_colour(),dry());
            bead(top,UP,0.29*number(n::SIZE),0.45*number(n::SIZE),tip,7u,4u);
            grow_tiers(s);
        }
        grow_branches(s);
    }
    end_layout();
}

// Surfaces ---------------------------------------------------------------------------------

// The leaf of a sorrel, a single sheet around the end of its stalk. a: that end. b: the way
// the leaf looks.
fn fan_leaf(q:Piece,row:u32,column:u32) -> Sample {
    let t=f32(row)/8.0;
    let u=f32(column)/32.0-1.0;
    let a=2.94*u;
    let r=t*(0.051+0.019*cos(a))*(1.0-0.92*power(abs(u),12.0));
    let pos=q.a.xyz+cross(q.b.xyz,UP)*(1.04*r*sin(a))+q.b.xyz*(r*cos(a))+UP*(r*(0.38-0.72*t+0.06*cos(6.0*a)));
    return Sample(pos,vec2f(0.5+0.4*t*sin(a),0.5+0.4*t*cos(a)),q.colour*(0.98+0.08*cos(6.0*a)));
}
