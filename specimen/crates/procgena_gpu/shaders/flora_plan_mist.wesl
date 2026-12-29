// Borage and its relatives, honeywort, speedwell and barrenwort: small flowers on curled or
// straight sprays. After ProcThreeTree 2.31.0, plants/countries/uk-mist.js. See
// flora/LICENSE-TreeGen.
import package::flora_common::p;
import package::surface::{PI, UP, unit};
import package::flora_plan_data::{word, number, colour_at, rand, vary, around, Piece, Sample};
import package::flora_plan_values::mist as n;
import package::flora_plan_own::HEART_LEAF;
import package::flora_plan_brush::{on, count_at, buds, dry, drift, leaf_colour, petal_colour, core_colour, radial, beside,
    turned, flattened, power, BALL, CONE, RIBBED, tube, bead, bead_as, seed_ring, blade, blade_tipped, blade_with, Whim, own, Own, begin_layout, begin_stem,
    end_layout};
import package::flora_plants_plan::{TAU, TURN};

fn stalk_colour() -> vec3f {return mix(leaf_colour(),colour_at(n::STALK),0.32);}
fn stalk(a:vec3f,b:vec3f,r0:f32,r1:f32) {tube(a,b,r0,r1,stalk_colour(),5u);}

// A stalk that bends towards `control`. Those of borage are hairy.
fn arch(start:vec3f,control:vec3f,end:vec3f,radius:f32) {
    var last=start;
    for(var j=1.0;j<=6.0;j+=1.0) {
        let t=j/6.0;
        let next=mix(mix(start,control,t),mix(control,end,t),t);
        stalk(last,next,radius,radius);
        if on(n::BORAGE) {
            let axis=unit(next-last);
            for(var k=0.0;k<4.0;k+=1.0) {
                let base=mix(last,next,0.25*k);
                tube(base,base+around(axis,j+TURN*k)*0.005,0.00038,0.00005,colour_at(n::CREAM),3u);
            }
        }
        last=next;
    }
}

// Leaves -----------------------------------------------------------------------------------

fn heart(base:vec3f,a:f32,scale:f32,slope:f32) {
    let tint=leaf_colour()*vary(0.94);
    let tilt=0.52*(rand()-0.5);
    own(HEART_LEAF,6u,70u,false,Own(vec4f(base,number(n::BLADE_LENGTH)*scale),
        vec4f(a,number(n::BLADE_WIDTH)*scale,slope,tilt),vec4f(0.0),vec4f(0.0),tint,stalk_colour(),0.0));
}

fn foliage(node:vec3f,a:f32,scale:f32,height:f32) {
    let barren=on(n::BARREN);
    let length=number(n::BLADE_LENGTH)*scale;
    let width=number(n::BLADE_WIDTH)*scale;
    if on(n::HEARTS) {
        // Heart-shaped blades: three on the stalk for barrenwort, or one.
        let joint=beside(node,a,0.71*length,height);
        arch(node,beside(node,a,0.038*scale,0.8*height),joint,0.0045*scale);
        if !barren {
            heart(joint,a,scale,-0.17+0.87*rand());
            return;
        }
        for(var side=-1.0;side<=1.0;side+=1.0) {
            let b=a+1.22*side;
            let base=beside(joint,b,select(0.047,0.098,side==0.0),0.032);
            stalk(joint,base,0.003,0.0024);
            heart(base,b,scale*select(0.84,1.0,side==0.0),-0.17+0.87*rand());
        }
        return;
    }

    let tint=leaf_colour()*vary(0.6);
    let rise=length*height;
    let twist=0.94*(rand()-0.5);
    blade_with(node,UP,radial(a),length,width,rise,0.27*length,tint,word(n::LEAF),Whim(a,twist,false,vec3f(0.0)));
    blade(node,UP,radial(a),length,0.029*width,rise,0.276*length,stalk_colour(),word(n::MIDRIB));
    if !on(n::HONEY) {return;}
    // Pale flecks, which lie on the folded surface of the leaf.
    for(var j=2u;j<=12u;j++) {
        let t=f32(j)/16.0;
        let x=select(-1.0,1.0,j%2u==1u)/3.0;
        let half=width*(0.022+power(sin(PI*t),number(n::LEAF_SHAPE))*(1.0+number(n::LEAF_FLARE)*(t-0.5)));
        let waves=sin(12.0*t+a+6.0*x)+0.41*sin(27.0*t+13.0*x);
        let lift=0.18*x*x+number(n::LEAF_RIPPLE)*waves*t;
        let turn=twist*t*t;
        var spot=beside(node,a,length*t,rise*t+1.08*length*t*(1.0-t))+radial(a-0.5*PI)*(half*x*cos(turn));
        spot.y+=half*(lift+x*sin(turn));
        bead(spot,UP,0.0018*scale,0.0011*scale,colour_at(n::CREAM),5u,2u);
    }
}

// Flowers ----------------------------------------------------------------------------------

// A hanging tube with five short lobes.
fn pendant(base:vec3f,axis:vec3f,r:f32,colour:vec3f) {
    let mouth=base+axis*(0.84*r);
    let waist=base+axis*(0.48*r);
    let width=0.24*r;
    tube(base,waist,0.16*r,1.13*width,colour,12u);
    tube(waist,mouth,1.13*width,width,colour,12u);
    bead(waist,axis,width,0.27*r,0.45*colour,7u,4u);
    for(var k=0.0;k<5.0;k+=1.0) {
        let side=around(axis,0.2*TAU*k);
        blade_tipped(mouth+side*width,side,axis,0.17*r,0.145*r,-0.018*r,0.02*r,colour,word(n::PETAL),1.7*colour);
    }
}

fn open_flower(base:vec3f,axis:vec3f,r:f32,colour:vec3f) {
    let borage=on(n::BORAGE);
    let barren=on(n::BARREN);
    let speedwell=on(n::SPEEDWELL);
    let core=core_colour();
    let cream=colour_at(n::CREAM);
    let down=flattened(-UP,axis);
    let throat=mix(colour,cream,number(n::THROAT_MIX));
    let rise=number(n::PETAL_RISE);
    let count=count_at(n::COUNT);
    for(var k=0u;k<count;k++) {
        // The lowest petal of a speedwell is small.
        let dir=turned(down,axis,TAU*f32(k)/f32(count));
        let small=speedwell && k==0u;
        var width=0.398;
        if borage {width=0.32;} else if speedwell && !small {width=0.55;}
        blade_with(base,axis,dir,r*select(1.0,0.76,small),width*r,rise*r,-0.049*r,throat,word(n::PETAL),
            Whim(f32(k),0.0,true,colour));
        if borage || speedwell {
            blade_tipped(base,axis,dir,0.364*r,0.117*r,0.34*rise*r,-0.012*r,cream,word(n::EYE),colour);
        }
        if borage || barren {
            let tip=base+axis*(r*select(0.44,0.65,borage))+dir*(0.036*r);
            let root=base+dir*(0.176*r);
            tube(root,tip,0.096*r,0.038*r,core,5u);
            if barren {
                bead(tip,dir,0.047*r,0.089*r,core,5u,3u);
                tube(root,base+dir*(0.35*r)-axis*(0.29*r),0.143*r,0.049*r,colour,6u);
            }
        } else if speedwell {
            blade(base+axis*(0.012*r),axis,dir,r*select(0.78,0.52,small),0.022*r,0.068*r,-0.029*r,colour_at(n::GUIDE),
                word(n::LINE));
            if k%2u==0u {continue;}
            let tip=base+dir*(0.44*r)+axis*(0.55*r);
            tube(base,tip,0.028*r,0.022*r,cream,4u);
            bead(tip,dir,0.059*r,0.093*r,colour_at(n::ANTHER),6u,3u);
        } else {
            bead(base+dir*(0.179*r)+axis*(0.07*r),axis,0.113*r,0.096*r,core,5u,3u);
        }
    }
    if !borage && !barren {
        bead(base,axis,0.132*r,0.127*r,select(colour_at(n::DARK),stalk_colour(),speedwell),6u,3u);
    }
}

fn bloom(base:vec3f,axis:vec3f,r:f32,young:bool) {
    let leaf=leaf_colour();
    let closed=buds() || young;
    let colour=petal_colour()*vary(0.6);
    bead(base-axis*(0.137*r),axis,0.207*r,0.141*r,leaf,6u,3u);
    if on(n::BORAGE) || dry() {
        let down=flattened(-UP,axis);
        let long=select(0.47,0.91,on(n::BORAGE));
        for(var j=0.0;j<5.0;j+=1.0) {
            blade(base-axis*(0.086*r),axis,turned(down,axis,(2.0*j+1.0)*PI/5.0),r*select(long,0.24,closed),0.107*r,
                r*select(-0.22,long,closed),-0.085*r,leaf,word(n::SEPAL));
        }
    }
    if dry() {
        // Four nutlets, or a capsule.
        if on(n::HONEY) || on(n::BARREN) || on(n::SPEEDWELL) {
            bead_as(base+axis*(0.23*r),axis,0.28*r,r*select(0.42,0.16,on(n::SPEEDWELL)),stalk_colour(),7u,4u,RIBBED);
        } else {
            seed_ring(base+axis*(0.19*r),axis,4u,0.17*r,0.122*r,0.21*r,colour_at(n::NUTLET),BALL);
        }
    } else if closed {
        bead_as(base+axis*(0.31*r),axis,0.257*r,0.42*r,mix(leaf,colour,select(0.59,0.24,buds())),7u,4u,CONE);
    } else if on(n::HONEY) {
        pendant(base,axis,r,colour);
    } else {
        open_flower(base,axis,r,colour);
    }
}

// A spray that uncurls as its flowers open, on alternating sides.
fn cyme(root:vec3f,a:f32) {
    let honey=on(n::HONEY);
    let borage=on(n::BORAGE);
    let core=core_colour();
    let flowers=count_at(n::FLOWERS);
    var last=root;
    for(var j=0u;j<flowers;j++) {
        let t=f32(j+1u)/f32(flowers);
        let reach=select(select(0.068,0.091,borage),0.108,honey)*sin(2.13*t);
        let joint=beside(root,a,reach,select(0.319*t-0.222*t*t,0.137*t-0.19*t*t,honey));
        let girth=0.0033-0.0016*t;
        stalk(last,joint,girth,0.8*girth);
        last=joint;
        let side=select(-1.0,1.0,j%2u==1u);
        let dir=radial(a+side*(0.63+1.45*rand()));
        var slope=-2.35;
        if borage {slope=-0.38-rand();} else if !honey {slope=0.37+1.4*rand();}
        let axis=unit(dir+UP*slope);
        if honey {
            // The flowers hang below bracts that overlap.
            blade_with(joint,UP,unit(radial(a)+0.67*dir),0.062,0.034,0.064-0.117*t,0.021,mix(leaf_colour(),core,0.4+0.54*t),
                word(n::BRACT),Whim(0.0,0.6*side,true,core));
        }
        let base=joint+axis*(select(select(0.02,0.046,borage),0.024,honey)*vary(0.6));
        if borage {arch(joint,joint+dir*0.031+UP*0.038,base,0.0022);} else {stalk(joint,base,0.0016,0.8*0.0016);}
        // Whole numbers tell exactly which flowers are in the last fifth.
        bloom(base,axis,number(n::SIZE)*(1.12-0.29*t)*vary(0.32),5u*(j+1u)>4u*flowers);
    }
}

fn raceme(root:vec3f,a:f32,rise:f32) {
    let barren=on(n::BARREN);
    let flowers=count_at(n::FLOWERS);
    var last=root;
    for(var j=0u;j<flowers;j++) {
        let t=f32(j)/f32(flowers-1u);
        let joint=beside(root,a,0.137*t*(0.56+0.44*t),rise*t);
        let girth=0.0035-0.0018*t;
        if j>0u {stalk(last,joint,girth,0.8*girth);}
        last=joint;
        let b=a+f32(j)*TURN;
        let reach=select(0.069,0.09,barren)*(1.0-0.55*t)*vary(0.6);
        let axis=unit(radial(b)+UP*(select(0.68,-0.86,barren)+0.68*(rand()-0.5)));
        let base=beside(joint,b,reach,reach*select(0.57,-0.26,barren));
        if barren {arch(joint,beside(joint,b,0.92*reach,0.049),base,0.00175);}
        else {stalk(joint,base,0.0017,0.8*0.0017);}
        bloom(base,axis,number(n::SIZE)*vary(0.38)*(1.0-0.18*t),5u*j>4u*(flowers-1u));
    }
}

// Stems ------------------------------------------------------------------------------------

struct Stalk {angle:f32, spread:f32, height:f32, bend:f32}
fn along(s:Stalk,t:f32) -> vec3f {
    let speedwell=on(n::SPEEDWELL);
    let sweep=select(0.39*t,0.49*(1.0-power(1.0-t,3.0)),speedwell);
    var at=beside(vec3f(0.0),s.angle,s.spread*(0.12+sweep),s.height*select(t,power(t,1.55),speedwell));
    at+=radial(s.angle+0.5*PI)*(s.bend*sin(PI*t));
    at.x+=p.lean*at.y;
    if drift()>0.0 {at.x+=(drift()-0.25*at.x)*t*t;}
    return at;
}
fn girth_at(j:u32) -> f32 {return number(n::GIRTH)*(1.0-0.051*f32(j));}

// The leaves at the joint `j` of a stem.
fn grow_leaves(s:Stalk,node:vec3f,j:u32) {
    let speedwell=on(n::SPEEDWELL);
    let b=s.angle+f32(j)*select(TURN,0.5*PI,speedwell);
    if on(n::HEARTS) {
        if j<2u {
            let rise=select(0.17,0.26,on(n::BARREN))+0.24*rand();
            foliage(along(s,0.0),b,vary(0.6),rise);
        } else if on(n::BUGLOSS) && (j==3u || j==6u) {
            foliage(node,b,0.74-0.063*f32(j),0.091);
        }
        return;
    }
    if j==0u {return;}
    let scale=(1.0-0.046*f32(j))*vary(0.47);
    foliage(node,b,scale,0.036+0.48*rand());
    if speedwell {foliage(node,b+PI,scale,0.26);}
}

// The flowers of a stem: two sprays at its top, or three.
fn grow_flowers(s:Stalk) {
    if on(n::SPEEDWELL) {
        for(var side=-1.0;side<=1.0;side+=2.0) {raceme(along(s,0.9),s.angle+1.37*side,0.78*s.height);}
        return;
    }
    let barren=on(n::BARREN);
    let bugloss=on(n::BUGLOSS);
    for(var k=0u;k<3u;k++) {
        // The middle one, then those to the left and right.
        let side=select(2.0*f32(k)-3.0,0.0,k==0u);
        let joint=along(s,select(0.7+0.1*side,1.0,k==0u));
        let b=s.angle+1.49*side*vary(0.55);
        var root=joint;
        if k>0u {
            root=beside(joint,b,0.28*p.spread,0.78*(s.height-joint.y));
            arch(joint,beside(joint,b,0.24*p.spread,0.051),root,0.0032);
            if !barren {foliage(root,b+TURN,select(0.39,0.24,bugloss),select(0.38,0.039,bugloss));}
        }
        if barren {raceme(root,b,0.072);} else {cyme(root,b);}
    }
}

fn grow_mist() {
    let count=begin_layout();
    if count==0u {return;}
    let phase=TAU*rand();
    for(var i=0u;i<count;i++) {
        let a=phase+f32(i)*TURN+0.31*rand();
        let spread=p.spread*sqrt((f32(i)+0.17)/f32(count));
        var height=number(n::STATURE)*select(1.0,0.79,buds());
        if i>0u {height*=0.7+0.29*rand();}
        let s=Stalk(a,spread,height,(rand()-0.5)*0.24*p.variation);
        begin_stem(i,along(s,0.0),along(s,1.0));
        for(var j=0u;j<10u;j++) {
            let node=along(s,f32(j)/10.0);
            stalk(node,along(s,f32(j+1u)/10.0),girth_at(j),girth_at(j+1u));
            grow_leaves(s,node,j);
        }
        grow_flowers(s);
    }
    end_layout();
}

// Surfaces ---------------------------------------------------------------------------------

// A heart-shaped leaf, a sheet around the end of its stalk with veins in the colour `tip`. a:
// that end, and the length of the leaf. b: its angle, half its width, and how far it slopes
// lengthwise and sideways.
fn heart_leaf(q:Piece,row:u32,column:u32) -> Sample {
    let t=(f32(row)+0.01)/6.01;
    let u=f32(column)/35.0-1.0;
    let angle=3.06*u;
    let lobe=cos(7.0*PI*u);
    let tooth=select(0.0,number(n::TOOTH),column%2u==1u);
    let r=t*(1.0-tooth)*(1.0-0.93*power(abs(u),12.0));
    let x=q.b.y*r*sin(angle);
    let z=q.a.w*r*cos(angle)*(1.0-0.87*u*u);
    let lift=q.b.z*z+q.b.w*x+q.a.w*t*(0.49-0.63*t+0.042*lobe);
    let pos=beside(q.a.xyz,q.b.x,z,lift)+radial(q.b.x+0.5*PI)*x;

    var colour=q.colour*(0.72+0.32*t+0.09*lobe+0.065*cos(3.0*f32(column)+f32(row)));
    colour=mix(colour,q.tip,power(lobe,16.0)*(0.56-0.42*t));
    if on(n::BARREN) {colour=mix(colour,q.tip,0.85*power(t,5.0));}
    return Sample(pos,0.5+vec2f(sin(angle),cos(angle))*(0.109*t/0.2225),colour);
}
