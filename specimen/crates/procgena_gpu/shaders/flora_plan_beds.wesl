// Three groups of garden and hedge plants: orpine and centaury, with flat clusters of stars,
// love-in-a-mist, with flowers in a whorl of threads, and willowherb, evening primrose and
// gaura, with four petals on a long neck. After ProcThreeTree 2.31.0,
// plants/countries/uk-beds.js. See flora/LICENSE-TreeGen.
import package::flora_common::p;
import package::surface::{PI, UP, unit};
import package::flora_plan_data::{word, number, colour_at, rand, vary, around};
import package::flora_plan_values::beds as n;
import package::flora_plan_brush::{on, count_at, buds, dry, fade, drift, leaf_colour, petal_colour, core_colour, radial, beside,
    turned, flattened, CONE, RIBBED, tube, bead, bead_as, blade, blade_twisted, blade_with, Whim, begin_layout, begin_stem,
    end_layout};
import package::flora_plants_plan::{js_round, TAU, TURN};

fn stem_colour() -> vec3f {
    return mix(leaf_colour(),colour_at(n::STEM),number(n::STEM_MIX)*select(1.0,1.0-fade(),on(n::GAURA)));
}
fn bud_colour() -> vec3f {return select(mix(stem_colour(),petal_colour(),0.26),core_colour(),on(n::GAURA) && !dry());}
fn seed_colour() -> vec3f {return mix(stem_colour(),colour_at(n::HUSK),select(0.17,0.77,dry()));}
fn stalk(a:vec3f,b:vec3f,r0:f32,r1:f32) {tube(a,b,r0,r1,stem_colour(),select(6u,4u,on(n::CENTAURY)));}

// Leaves -----------------------------------------------------------------------------------

// A leaf cut into threads. Those around a flower, with `bract`, are cut only once.
fn feather(base:vec3f,a:f32,length:f32,rise:f32,bract:bool) {
    let leaf=leaf_colour();
    let tip=beside(base,a,length,rise);
    let width=number(n::BLADE_WIDTH)*select(1.0,0.54,bract);
    tube(base,tip,width,0.22*width,leaf,3u);
    for(var j=1.0;j<=3.0;j+=1.0) {
        let joint=mix(base,tip,0.2*j);
        let size=length*(0.64-0.1*j);
        for(var side=-1.0;side<=1.0;side+=2.0) {
            let b=a+side*(1.39-0.19*j);
            let end=beside(joint,b,size,size*(0.66+0.38*sin(3.0*b)));
            tube(joint,end,0.77*width,0.16*width,leaf,3u);
            if bract {continue;}
            let fork=mix(joint,end,0.41);
            for(var branch=-1.0;branch<=1.0;branch+=2.0) {
                let c=b+0.79*branch;
                blade(fork,UP,radial(c),0.7*size,0.69*width,0.54*size,0.005,leaf,word(n::THREAD));
                tube(fork,beside(fork,c+0.33*branch,0.43*size,0.32*size),0.64*width,0.13*width,stem_colour(),3u);
            }
        }
    }
}

fn foliage(node:vec3f,a:f32,scale:f32,slope:f32) {
    let length=number(n::BLADE_LENGTH)*scale*vary(0.28);
    let rise=max(-0.8*node.y,length*(slope+0.61*(rand()-0.5)-0.1));
    if on(n::NIGELLA) {
        feather(node,a,length,rise,false);
        return;
    }
    let colour=leaf_colour()*vary(0.68);
    let arch=length*select(0.22,0.115,on(n::ORPINE));
    blade_twisted(node,UP,radial(a),length,number(n::BLADE_WIDTH)*scale,rise,arch,colour,word(n::LEAF),1.48*(rand()-0.5));
    if on(n::PRIMROSE) {
        blade(node,UP,radial(a),length,0.0012*scale,rise+0.0003,arch+0.0004,1.38*stem_colour(),word(n::MIDRIB));
    }
}

// Flowers ----------------------------------------------------------------------------------

// Domes of small stars on a few forks.
fn cyme(base:vec3f,a:f32) {
    let centaury=on(n::CENTAURY);
    let leaf=leaf_colour();
    let stem=stem_colour();
    let bud=select(bud_colour(),seed_colour(),dry());
    let tips=petal_colour();
    let core=core_colour();
    let girth=number(n::GIRTH);
    let reach=select(0.058,0.047,centaury);
    let height=select(0.086,0.067,centaury);
    let forks=number(n::FORKS);
    let flowers=number(n::COUNT);
    for(var j=0.0;j<forks;j+=1.0) {
        let b=a+(j-1.0)*TAU/(forks-1.0);
        var out=0.0;
        if j>0.0 {out=reach*vary(0.27);}
        let cap=beside(base,b,out,height*select(0.69,1.0,j==0.0)*vary(0.34));
        stalk(base,cap,0.51*girth,0.26*girth);
        if j>0.0 {blade(base,UP,radial(b),0.78*reach,0.22*reach,0.43*height,0.012,leaf,word(n::BRACT));}
        for(var k=0.0;k<flowers;k+=1.0) {
            let angle=b+k*TURN;
            let t=sqrt(k/flowers);
            let foot=beside(cap,angle,select(0.54*reach,0.041,centaury)*t,0.034*(1.0-0.61*t*t)*vary(0.7));
            let axis=unit(UP+radial(angle)*(select(1.71,0.84,centaury)*t));
            let size=number(n::SIZE)*vary(0.44);
            let colour=mix(tips,core,0.27*rand());
            tube(cap,foot,0.002,0.0014,stem,3u);
            let mouth=foot+axis*select(0.003,0.024,centaury);
            tube(foot,mouth,0.002,0.29*size,bud,4u);
            if buds() || dry() || k==flowers-1.0 {
                bead(mouth,axis,0.49*size,0.67*size,bud,5u,3u);
                continue;
            }
            bead(mouth,axis,0.24*size,0.33*size,core,5u,2u);
            for(var m=0.0;m<5.0;m+=1.0) {
                let dir=around(axis,0.2*TAU*m+angle);
                blade(mouth,axis,dir,size,size*select(0.29,0.36,centaury),0.46*size,-0.14*size,colour,word(n::PETAL));
                if centaury {
                    let end=mouth+axis*0.011+dir*0.0044;
                    tube(mouth,end,0.00076,0.00055,tips,3u);
                    bead(end,axis,0.0017,0.0034,core,5u,3u);
                } else {
                    tube(mouth,mouth+axis*(0.76*size)+dir*(0.43*size),0.0006,0.00044,tips,3u);
                }
            }
        }
    }
}

// A flower of love-in-a-mist. Those on side branches set seed first.
fn mist(base:vec3f,a:f32,side:bool) {
    let tips=petal_colour();
    let stem=stem_colour();
    let r=number(n::SIZE);
    let axis=unit(UP+0.85*radial(a));
    let pod=dry() || (side && fade()>0.0);
    let colour=mix(tips,colour_at(n::BLUSH),0.7*rand());
    for(var j=0.0;j<8.0;j+=1.0) {
        // The bracts on the near side hang below the tilted flower.
        let angle=0.25*PI*j;
        let length=1.33*r*vary(0.44);
        feather(base,a+angle,length,r*(0.25+0.48*rand()-0.91*cos(angle)),true);
    }
    if buds() {
        bead(base+axis*(0.33*r),axis,0.32*r,0.4*r,bud_colour(),9u,5u);
        return;
    }

    // The seed pod, with its horns.
    let length=r*select(0.31,1.03,pod);
    bead_as(base+axis*(0.49*length),axis,r*select(0.19,0.48,pod),0.54*length,stem,16u,8u,RIBBED);
    let horns=number(n::COUNT);
    for(var j=0.0;j<horns;j+=1.0) {
        let dir=around(axis,j*TAU/horns);
        let horn=base+axis*(0.8*length)+dir*(0.14*r);
        tube(horn,horn+dir*(0.34*r)+axis*(r*select(0.25,0.6,pod)),0.0022,0.00045,stem,4u);
    }
    if pod {return;}
    for(var j=0.0;j<15.0;j+=1.0) {
        let dir=around(axis,j*TURN);
        let scale=r*(1.0-0.032*j);
        blade_with(base,axis,dir,scale,0.34*scale,r*(0.08+0.024*j),-0.08*r,tips,word(n::PETAL),Whim(j,0.0,true,colour));
        let anther=base+axis*(0.46*r)+dir*(0.38*r);
        tube(base,anther,0.0011,0.0007,colour,3u);
        bead(anther,dir,0.0016,0.003,core_colour(),5u,3u);
    }
}

// An open flower with four petals. Those of gaura form a fan above the stamens, which hang.
fn cup(base:vec3f,a:f32) {
    let gaura=on(n::GAURA);
    let willow=on(n::WILLOW);
    let r=number(n::SIZE);
    let tips=petal_colour();
    let core=core_colour();
    let axis=unit(radial(a)+UP*select(0.73,0.26,gaura));
    let upright=flattened(UP,axis);
    let ivory=select(colour_at(n::FILAMENT),core,willow);
    var throat=tips;
    if willow {throat=mix(tips,ivory,0.32);}
    if gaura {throat=mix(tips,bud_colour(),0.29);}
    var style=base+axis*(r*select(0.82,1.33,gaura));
    if gaura {style.y-=0.56*r;}
    tube(base,style,0.079*r,0.056*r,ivory,5u);

    let width=r*select(select(0.61,0.321,willow),0.287,gaura);
    for(var j=0.0;j<4.0;j+=1.0) {
        // Each petal of willowherb is two lobes that overlap.
        let angle=(j-1.5)*select(0.5*PI,0.94,gaura);
        for(var k=0u;k<select(1u,2u,willow);k++) {
            let lobe=select(0.0,0.44*f32(k)-0.22,willow);
            blade_with(base,axis,turned(upright,axis,angle+lobe),r,width,r*select(0.39+0.07*lobe,0.14,gaura),-0.12*r,throat,
                word(n::PETAL),Whim(j+lobe,0.0,true,tips));
        }
        let side=turned(upright,axis,0.5*PI*j);
        blade(base,axis,side,0.28*r,0.085*r,-0.75*r,0.09*r,select(stem_colour(),core,gaura),word(n::SEPAL));
        tube(style,style+side*(0.23*r),0.044*r,0.033*r,ivory,4u);
    }
    for(var j=0.0;j<8.0;j+=1.0) {
        let dir=turned(upright,axis,select(0.25*PI*j,PI+(j-3.5)*0.31,gaura));
        let end=base+axis*(r*(select(0.5,1.0,gaura)+0.14*sin(4.0*j)))+dir*(r*select(0.28,0.61,gaura));
        tube(base,end,0.032*r,0.019*r,ivory,3u);
        bead(end,dir,0.056*r,0.114*r,select(core,ivory,willow),5u,3u);
    }
}

// Flowers along the end of a stem, with seed pods below them and buds above.
fn raceme(base:vec3f,a:f32,side:bool) {
    let gaura=on(n::GAURA);
    let willow=on(n::WILLOW);
    let primrose=on(n::PRIMROSE);
    let stem=stem_colour();
    let girth=number(n::GIRTH);
    let r=number(n::SIZE);
    let spacing=number(n::SPACING)*select(1.0,0.86,side);
    let count=number(n::COUNT);
    var node=base;
    for(var j=0.0;j<count;j+=1.0) {
        let b=a+j*TURN;
        let t=j/count;
        let end=beside(node,a,spacing*select(0.15,0.39+0.45*t,gaura),spacing);
        stalk(node,end,girth*(0.65-0.41*t),girth*(0.65-0.41*(j+1.0)/count));
        let axis=unit(UP+radial(b)*((1.0-t)*vary(0.44)*select(1.36,1.0,gaura)));
        let size=r*vary(0.35);
        if dry() || (!buds() && j<3.0) {
            let length=size*select(select(1.29,4.33,willow),0.45,gaura);
            bead_as(node+axis*(0.49*length),axis,0.14*size,0.53*length,seed_colour(),6u,4u,RIBBED);
        } else {
            let mouth=node+axis*(select(select(2.32,3.96,willow),1.56,gaura)*size*(1.0-0.58*t));
            tube(node,mouth,0.136*r,0.075*r,stem,5u);
            if buds() || j>select(6.0,5.0,gaura) {
                bead_as(mouth+axis*(0.38*size),axis,0.199*size,0.47*size,bud_colour(),7u,5u,CONE);
            } else {
                if willow || primrose {bead(mouth,axis,0.28*size,0.21*size,stem,6u,3u);}
                cup(mouth,b);
            }
        }
        if !gaura && u32(j)%2u==0u {foliage(node,b,0.34-0.26*t,0.45);}
        node=end;
    }
}

// The flowers at the end of a stem, or of a side branch with `side`.
fn head(base:vec3f,a:f32,side:bool) {
    if on(n::CYME) {cyme(base,a);} else if on(n::NIGELLA) {mist(base,a,side);} else {raceme(base,a,side);}
}

// Stems ------------------------------------------------------------------------------------

struct Stalk {angle:f32, spread:f32, height:f32, bend:f32}
fn along(s:Stalk,t:f32) -> vec3f {
    var reach=0.19+select(0.22,0.4,on(n::ORPINE))*t+0.086*sin(PI*t);
    if on(n::GAURA) {reach=0.11+0.34*t*t;}
    var at=beside(vec3f(0.0),s.angle,reach*s.spread,s.height*t);
    at.x+=p.lean*s.height*t+drift()*t*t;
    return at+radial(s.angle+0.5*PI)*(s.bend*sin(PI*t));
}
// One leaf, or two on opposite sides.
fn leaves(node:vec3f,a:f32,scale:f32,slope:f32) {
    foliage(node,a,scale,slope);
    if on(n::PAIRED) {foliage(node,a+PI,scale,slope);}
}

fn grow_branches(s:Stalk) {
    let centaury=on(n::CENTAURY);
    let girth=number(n::GIRTH);
    let nodes=number(n::NODES);
    let joints=number(n::JOINTS);
    let branches=number(n::BRANCHES);
    for(var j=0.0;j<branches;j+=1.0) {
        let b=s.angle+j*select(TURN,PI,centaury);
        let foot=along(s,js_round(nodes*select(0.34+0.4*j/branches,0.54,centaury))/nodes);
        let reach=0.32*p.spread*vary(0.44);
        let end=beside(foot,b,reach,(s.height-foot.y)*(0.62+0.32*rand()));
        let elbow=mix(foot,end,0.54)+radial(b)*0.016;
        stalk(foot,elbow,0.8*girth,0.68*girth);
        stalk(elbow,end,0.68*girth,0.54*girth);
        for(var k=1.0;k<=joints;k+=1.0) {
            let t=2.0*k/(joints+1.0);
            var joint=mix(foot,elbow,t);
            if t>=1.0 {joint=mix(elbow,end,t-1.0);}
            leaves(joint,b+k*TURN,0.8-0.22*t,0.59);
        }
        head(end,b,true);
    }
}

fn grow_beds() {
    let count=begin_layout();
    if count==0u {return;}
    let orpine=on(n::ORPINE);
    let gaura=on(n::GAURA);
    let girth=number(n::GIRTH);
    let nodes=number(n::NODES);
    let phase=TAU*rand();
    for(var i=0u;i<count;i++) {
        let a=phase+f32(i)*TURN+0.31*rand();
        var height=number(n::STATURE);
        if i>0u {height*=0.71+0.26*rand();}
        let spread=p.spread*sqrt((f32(i)+0.08)/f32(count))*vary(0.27);
        let s=Stalk(a,spread,height,0.092*(rand()-0.5));
        begin_stem(i,along(s,0.0),along(s,1.0));
        if on(n::CENTAURY) || on(n::PRIMROSE) {
            for(var j=0.0;j<10.0;j+=1.0) {foliage(along(s,0.022),a+TURN*j,1.21-0.047*j,0.13);}
        }
        for(var j=0.0;j<nodes;j+=1.0) {
            let t=j/nodes;
            let u=(j+1.0)/nodes;
            let start=along(s,t);
            let end=along(s,u);
            stalk(start,end,girth*(1.0-0.35*t),girth*(1.0-0.35*u));
            if gaura && j>12.0 {continue;}
            let b=a+j*select(TURN,0.5*PI,on(n::PAIRED))+0.51*rand();
            var size=1.0-select(0.54,0.88,gaura)*t;
            if orpine {size=0.72+0.35*sin(PI*t)-0.11*t;}
            leaves(mix(start,end,0.22+0.57*rand()),b,size,0.17+0.39*t);
        }
        head(along(s,1.0),a,false);
        grow_branches(s);
    }
    end_layout();
}
