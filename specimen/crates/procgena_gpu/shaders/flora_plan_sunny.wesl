// Mostly yellow flowers with a tuft of stamens: loosestrifes, celandine, St John's wort, golden
// saxifrage and marsh cinquefoil. After ProcThreeTree 2.31.0, plants/countries/uk-sunny.js. See
// flora/LICENSE-TreeGen.
import package::flora_common::p;
import package::surface::{PI, UP, unit};
import package::flora_plan_data::{word, number, colour_at, rand, vary, around, Piece, Sample};
import package::flora_plan_values::sunny as n;
import package::flora_plan_own::ROUND_LEAF;
import package::flora_plan_brush::{on, count_at, buds, dry, drift, leaf_colour, petal_colour, core_colour, radial, beside,
    power, CONE, RIBBED, tube, bead, bead_as, blade, blade_twisted, blade_with, Whim, own, Own, begin_layout, begin_stem, end_layout};
import package::flora_plants_plan::{js_round, TAU, TURN};

fn stalk_colour() -> vec3f {return mix(leaf_colour(),colour_at(n::STALK),number(n::STALK_MIX));}
// A stalk whose thickness at its ends is a fraction of that of the stem.
fn stalk(a:vec3f,b:vec3f,r0:f32,r1:f32,sides:u32) {
    let girth=number(n::GIRTH);
    tube(a,b,r0*girth,r1*girth,stalk_colour(),sides);
}

fn foliage(base:vec3f,a:f32,scale:f32,lift:f32) {foliage_in(base,a,scale,lift,leaf_colour());}
fn foliage_in(base:vec3f,a:f32,scale:f32,lift:f32,colour:vec3f) {
    let wort=on(n::WORT);
    let length=number(n::BLADE_LENGTH)*scale*vary(0.5);
    let half=number(n::BLADE_WIDTH)*scale;
    let shade=colour*vary(0.82);
    let rise=length*lift;
    if on(n::HEART) || on(n::SAX) || on(n::MARSH) {
        let end=beside(base,a,length*number(n::PETIOLE),rise);
        stalk(base,end,0.53,0.36,4u);
        if !on(n::MARSH) {
            own(ROUND_LEAF,4u,count_at(n::FAN_STEPS),false,Own(vec4f(end,length),vec4f(a,half,length*(0.77*rand()-0.25),0.0),
                vec4f(0.0),vec4f(0.0),shade,stalk_colour(),0.0));
            return;
        }
        // Pairs of leaflets, and one at the end.
        let pairs=select(2.0,1.0,scale<0.64);
        for(var j=-pairs;j<=pairs;j+=1.0) {
            let k=abs(j);
            let size=length*(1.0-0.14*k);
            blade_twisted(mix(end,base,0.31*k),UP,radial(a+sign(j)*(0.71+0.28*k)),size,half*(1.0-0.1*k),
                size*(0.59*rand()-0.21),0.17*size,shade,word(n::LEAF),0.58*sin(j+a));
        }
        return;
    }
    blade_twisted(base,UP,radial(a),length,half,rise,0.124*length,shade,word(select(n::LEAF,n::SMALL_LEAF,scale<0.6)),
        select(0.6*sin(a),0.0,wort));
    if !wort || dry() || scale<=0.6 {return;}
    // The small dots of St John's wort.
    let dot=mix(shade,stalk_colour(),0.95);
    for(var j=1.0;j<=6.0;j+=1.0) {
        let t=j/8.0;
        let spot=beside(base,a,length*t,rise*t+0.496*length*t*(1.0-t)+0.03*half)
            +radial(a+0.5*PI)*(0.42*half*sin(j*TURN+a));
        bead(spot,UP,0.038*half,0.022*half,dot,4u,2u);
    }
}

// The petal at the angle `angle` around the axis.
fn petal(base:vec3f,axis:vec3f,angle:f32,r:f32,colour:vec3f) {
    let wort=on(n::WORT);
    let core=core_colour();
    let dir=around(axis,angle);
    let length=r*(1.0+0.06*cos(4.0*angle));
    let wide=number(n::PETAL_WIDTH);
    if on(n::MARSH) {
        blade_with(base,axis,dir,length,wide*r,r*number(n::PETAL_RISE),-0.076*r,core,word(n::PETAL),Whim(0.0,0.0,true,colour));
        blade(base,axis,around(axis,angle+PI/5.0),0.51*r,0.112*r,0.29*r,-0.09*r,core,word(n::SMALL_PETAL));
        return;
    }
    let rise=r*(number(n::PETAL_RISE)+0.055*cos(3.0*angle));
    blade_with(base,axis,dir,length,wide*r,rise,-0.075*r,core,word(n::PETAL),Whim(0.0,select(0.15,0.24,wort),true,colour));
    if !wort {return;}
    // Dark dots near the end of the petal, which lie on its folded and twisted surface.
    let t=6.0/7.0;
    let half=wide*r*(0.022+power(sin(PI*t),0.69)*(1.0+0.68*(t-0.5)));
    let middle=base+dir*(length*t)+axis*(rise*t-0.3*r*t*(1.0-t));
    let turn=0.24*t*t;
    for(var k=0u;k<3u;k++) {
        let x=select(select(0.07,-0.44,k==1u),-0.86,k==0u);
        let dot=middle+around(axis,angle-0.5*PI)*(half*x*cos(turn))+axis*(half*(0.18*x*x+x*sin(turn)));
        bead(dot,axis,0.019*r,0.022*r,colour_at(n::GLAND),4u,2u);
    }
}

// A flower, or a bud with `late`.
fn bloom(base:vec3f,a:f32,scale:f32,late:bool) {
    let wort=on(n::WORT);
    let marsh=on(n::MARSH);
    let heart=on(n::HEART);
    let sax=on(n::SAX);
    let stem=stalk_colour();
    let tips=petal_colour();
    let core=core_colour();
    let r=number(n::SIZE)*scale*vary(0.32);
    let axis=unit(UP+radial(a)*(number(n::TILT)*vary(1.5)));
    let phase=TAU*rand();
    let closed=buds() || late;
    bead(base,axis,0.23*r,0.21*r,stem,6u,3u);
    let sepals=number(n::SEPALS);
    for(var j=0.0;j<sepals;j+=1.0) {
        blade(base-axis*(0.14*r),axis,around(axis,phase+(j+0.5)*TAU/sepals),r*select(0.58,0.27,closed),0.126*r,
            r*select(0.14,0.7,closed),-0.049*r,stem,word(n::SEPAL));
    }
    if closed || dry() {
        // One bud or capsule, or a ball of eleven fruits.
        let coat=select(mix(stem,tips,select(0.24,0.64,marsh)),core,dry());
        let shape=select(RIBBED,CONE,dry() && !on(n::RUNNER));
        let many=dry() && (heart || marsh);
        for(var j=0u;j<select(1u,11u,many);j++) {
            var dir=axis;
            if many {dir=unit(axis+around(axis,f32(j)*TURN)*0.56);}
            bead_as(base+dir*(0.34*r),dir,select(0.34,0.132,many)*r,0.34*r,coat,7u,4u,shape);
        }
        return;
    }

    // Celandine has eight to ten petals.
    let colour=tips*(1.0+0.12*sin(phase));
    var petals=number(n::COUNT);
    if heart {petals+=js_round(1.25*sin(phase));}
    for(var j=0.0;j<petals;j+=1.0) {
        petal(base,axis,phase+(j+0.034*sin(phase+j*TURN))*TAU/petals,r,colour);
    }
    let centre=base+axis*(0.17*r);
    bead(centre,axis,r*select(0.19,0.28,marsh),r*select(0.145,0.24,marsh),core,8u,4u);
    if marsh || heart {
        for(var j=0.0;j<22.0;j+=1.0) {
            let t=sqrt(j/22.0);
            let seed=centre+around(axis,TURN*j)*(select(0.17,0.25,marsh)*r*t)
                +axis*(select(0.15,0.24,marsh)*r*sqrt(1.0-t*t));
            bead(seed,axis,0.047*r,0.062*r,1.32*core,5u,3u);
        }
    }
    let stamens=count_at(n::STAMENS);
    for(var k=0u;k<stamens;k++) {
        // Those of St John's wort stand in three bundles.
        let j=f32(k);
        let angle=phase+select(j*TAU/f32(stamens),f32(k%3u)*TAU/3.0+0.46*sin(j),wort);
        let reach=select(select(0.248,0.36,marsh || sax),0.4+0.19*cos(j*TURN),wort);
        let rise=select(0.44,0.8,wort)+0.104*sin(phase+j*TURN);
        let tip=base+around(axis,angle)*(r*reach)+axis*(r*rise);
        tube(base,tip,0.019*r,0.011*r,select(colour,tips,marsh),3u);
        bead(tip,axis,0.039*r,0.052*r,colour_at(n::POLLEN),select(5u,4u,wort || sax),select(3u,2u,wort || sax));
    }
}

// A side branch with four flowers.
fn spray(node:vec3f,a:f32,t:f32,height:f32) {
    let tall=on(n::TALL);
    let reach=select(0.081,0.29*(1.0-t),tall)*vary(0.5);
    let end=beside(node,a,reach,height*(1.0-t)*select(0.89,0.48,tall)*vary(0.28));
    let elbow=mix(node,end,0.49)+radial(a)*(0.21*reach);
    stalk(node,elbow,0.69,0.48,5u);
    stalk(elbow,end,0.48,0.32,4u);
    foliage(elbow,a,0.49,0.47);
    if on(n::WORT) {foliage(elbow,a+PI,0.47,0.59);}
    bloom(end,a,0.9,tall && t>0.85);
    for(var k=0u;k<3u;k++) {
        let joint=mix(elbow,end,0.21*f32(k));
        let angle=a+select(-1.0,1.0,k==1u)*(1.1+0.22*f32(k));
        let tip=beside(joint,angle,number(n::SIZE)*(2.28-0.22*f32(k)),0.79*(end.y-joint.y));
        stalk(joint,tip,0.38,0.24,4u);
        var late=false;
        if k==2u {late=rand()<0.75;}
        bloom(tip,angle,0.85,late);
    }
}

struct Stalk {angle:f32, spread:f32, height:f32, bend:f32}
// Where the joint `j` of the stem is.
fn along(s:Stalk,j:f32) -> vec3f {
    let runner=on(n::RUNNER);
    let slow=on(n::MARSH) || on(n::SAX);
    let t=j/number(n::NODES);
    var extent=select(0.51,0.36,on(n::HEART))*t;
    if runner {extent=t;}
    if slow {extent=0.56*sin(0.5*PI*t);}
    var at=radial(s.angle)*(s.spread*(number(n::ROOT)+extent));
    at.y=s.height*t;
    if slow {at.y=s.height*power(t,1.53);}
    if runner {at.y=0.046+0.027*sin(s.angle+2.0*j)+0.09*power(t,4.0);}
    at+=radial(s.angle+0.5*PI)*(s.bend*sin(PI*t));
    at.x+=p.lean*at.y+drift()*t*t;
    return at;
}

// The leaves and flowers at the joint `j` of the stem `i`.
fn grow_node(s:Stalk,i:u32,j:u32,node:vec3f) {
    let nodes=count_at(n::NODES);
    let wort=on(n::WORT);
    let t=f32(j)/f32(nodes);
    let angle=s.angle+f32(j)*select(TURN,0.5*PI,wort || on(n::SAX));
    if on(n::RUNNER) {
        for(var side=-1.0;side<=1.0;side+=2.0) {
            foliage(node,s.angle+1.43*side+0.22*sin(f32(j)),1.0-0.24*t,0.37+0.57*rand());
        }
        if j==2u || j==4u || (j==5u && i%2u==1u) {
            let dir=s.angle+select(1.23,-1.23,j==2u);
            let tip=beside(node,dir,0.123,s.height*vary(0.41)-node.y);
            stalk(node,tip,0.68,0.49,5u);
            bloom(tip,dir,1.0,j==5u);
        }
        return;
    }
    let heart=on(n::HEART);
    let marsh=on(n::MARSH);
    if heart || marsh {
        if j<=select(6u,3u,heart) {foliage(node,angle,1.29-0.93*t,0.14+0.97*rand());}
        if heart && j==1u {foliage(node,angle+PI,1.16,0.22+0.33*rand());}
        if marsh && j>=5u && j<=7u {
            let tip=beside(node,angle,0.13*vary(0.5),0.54*(s.height-node.y));
            stalk(node,tip,0.68,0.44,5u);
            bloom(tip,angle,0.83,j==7u);
        }
        return;
    }

    if j==nodes {return;}
    let whorl=number(n::WHORL);
    let first=count_at(n::FIRST_SPRAY);
    for(var k=0.0;k<whorl;k+=1.0) {
        let dir=angle+k*TAU/whorl;
        foliage(node,dir,1.09-0.52*t,0.1+0.34*t+0.27*rand());
        if wort && j>=4u && j<11u {
            let reach=0.036*vary(0.5);
            let shoot=beside(node,dir,reach,0.088*vary(0.5));
            stalk(node,shoot,0.47,0.31,4u);
            for(var m=1.0;m<=2.0;m+=1.0) {
                let joint=mix(node,shoot,0.5*m);
                foliage(joint,dir-1.26,0.59-0.06*m,0.7);
                foliage(joint,dir+1.26,0.59-0.06*m,0.7);
            }
        }
        if !on(n::SAX) && j>=first && j<first+3u {spray(node,dir,t,s.height);}
    }
}

fn grow_sunny() {
    let count=begin_layout();
    if count==0u {return;}
    let runner=on(n::RUNNER);
    let nodes=count_at(n::NODES);
    let phase=TAU*rand();
    for(var i=0u;i<count;i++) {
        let a=phase+f32(i)*TURN+0.29*rand();
        var spread=p.spread;
        if runner {spread*=0.72*vary(0.5);} else {spread*=sqrt((f32(i)+0.24)/f32(count));}
        var height=number(n::STATURE);
        if i>0u {height*=0.64+select(0.35,0.26,on(n::MARSH))*rand();}
        let s=Stalk(a,spread,height,0.27*p.spread*(rand()-0.5));
        var last=radial(a)*(spread*number(n::ROOT));
        begin_stem(i,last,along(s,f32(nodes)));
        for(var j=1u;j<=nodes;j++) {
            let node=along(s,f32(j));
            stalk(last,node,1.0-0.53*f32(j-1u)/f32(nodes),1.0-0.53*f32(j)/f32(nodes),count_at(n::STEM_SIDES));
            last=node;
            grow_node(s,i,j,node);
        }
        if runner {continue;}
        bloom(last,a,1.0,false);
        if !on(n::SAX) {continue;}

        // Yellow bracts around the flowers of the saxifrage.
        let leaf=leaf_colour();
        let bract=select(mix(leaf,petal_colour(),0.68),leaf,buds() || dry());
        for(var k=0.0;k<5.0;k+=1.0) {
            let dir=a+k*TURN;
            let reach=0.065*vary(0.5);
            let tip=beside(last,dir,reach,-0.041*vary(0.5));
            stalk(last,tip,0.44,0.31,4u);
            foliage_in(tip,dir,0.58,-0.33,bract);
            bloom(tip,dir,0.89,k==4.0);
        }
    }
    end_layout();
}

// Surfaces ---------------------------------------------------------------------------------

// A round leaf with shallow scallops, a sheet around the end of its stalk. a: that end, and
// the length of the leaf. b: its angle, half its width, and how far its tip rises. `tip` is the
// colour of the ring on a leaf of celandine.
fn round_leaf(q:Piece,row:u32,column:u32) -> Sample {
    let heart=on(n::HEART);
    let t=0.006+0.994*f32(row)/4.0;
    let u=2.0*f32(column)/number(n::FAN_STEPS)-1.0;
    let angle=u*select(1.91,2.78,heart);
    let wave=cos(PI*u*select(8.0,7.0,heart));
    let r=t*(1.0+select(0.068,0.035,heart)*wave)*(1.0-0.68*u*u);
    let x=r*sin(angle)*select(1.46,1.23,heart);
    let y=r*cos(angle);
    let length=q.a.w;
    let rise=q.b.z*y+length*(0.33*t*(1.0-t)+0.14*x*x+0.021*t*wave);
    let pos=beside(q.a.xyz,q.b.x,length*y,rise)+radial(q.b.x+0.5*PI)*(x*q.b.y);

    var shade=q.colour*(0.84+0.17*t+0.12*wave);
    if heart && row==3u {shade=mix(shade,q.tip,0.33+0.26*sin(5.0*angle+q.b.x));}
    return Sample(pos,vec2f(0.11125+0.092*x,0.07625+0.142*y)/0.2225,shade);
}
