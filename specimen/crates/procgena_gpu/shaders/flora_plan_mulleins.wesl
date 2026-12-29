// Common vetch, ground ivy, white dead-nettle, great mullein and teasel: flowers in the angles
// of the leaves, a dense spike, or bristly heads. After ProcThreeTree 2.31.0,
// plants/countries/uk-spires.js. See flora/LICENSE-TreeGen.
import package::flora_common::p;
import package::surface::{PI, UP, unit};
import package::flora_plan_data::{word, number, rand, ray, around};
import package::flora_plan_values::mulleins as n;
import package::flora_plan_brush::{on, count_at, buds, dry, sparse, wind, leaf_colour, petal_colour, core_colour, shift, power,
    tube, bead, blade, blade_tipped, blade_twisted, blade_with, Whim, begin_layout, begin_stem, end_layout};
import package::flora_plants_plan::{TAU, TURN};

// The leaf of a vetch: pairs of leaflets, and a curling tendril at the end.
fn vetch_leaf(node:vec3f,a:f32,size:f32,colour:vec3f) {
    let length=number(n::BLADE_LENGTH)*size;
    let end=shift(node,ray(a),length,0.54*length);
    tube(node,end,0.002,0.001,colour,4u);
    for(var i=1.0;i<=5.0;i+=1.0) {
        let base=mix(node,end,i/5.6);
        for(var side=-1.0;side<=1.0;side+=2.0) {
            blade(base,UP,ray(a+side*(1.19-0.085*i)),0.29*length,number(n::BLADE_WIDTH)*size,0.16*length,0.005,colour,
                word(n::LEAF));
        }
    }
    var last=end;
    for(var i=1.0;i<=14.0;i+=1.0) {
        let t=i/14.0;
        let tip=shift(end,ray(a),length*(0.28*t+0.1*sin(8.0*t)),length*(0.31*t+0.1*(1.0-cos(8.0*t))));
        tube(last,tip,0.001,0.0008,colour,3u);
        last=tip;
    }
}

// A flower in the angle between a leaf and the stem.
fn axil(node:vec3f,a:f32,r:f32) {
    let vetch=on(n::VETCH);
    let ivy=on(n::IVY);
    let leaf=leaf_colour();
    let tips=petal_colour();
    let core=core_colour();
    let dir=ray(a);
    let mouth=shift(node,dir,select(0.58,0.91,ivy)*r,select(0.73,0.61,vetch)*r);
    tube(node,mouth,0.084*r,0.177*r,select(tips,leaf,buds() || dry() || vetch),6u);
    if dry() {
        // The pod of a vetch, or an empty calyx.
        let pod=shift(mouth,dir,r,-0.33*r);
        if vetch {bead(pod,unit(pod-mouth),0.19*r,1.11*r,0.26*leaf,7u,4u);} else {bead(mouth,dir,0.19*r,0.31*r,leaf,7u,4u);}
        return;
    }
    if buds() {
        bead(mouth,dir,0.19*r,0.31*r,mix(leaf,tips,0.24),7u,4u);
        return;
    }
    if vetch {
        blade_tipped(mouth,dir,UP,0.81*r,0.45*r,0.13*r,-0.12*r,tips,word(n::UPPER),core);
        bead(shift(mouth,dir,0.28*r,0.0),dir,0.13*r,0.31*r,core,7u,4u);
        for(var side=-1.0;side<=1.0;side+=2.0) {
            blade_with(mouth,UP,ray(a+0.24*side),0.68*r,0.19*r,0.18*r,0.11*r,core,word(n::LOWER),
                Whim(0.0,1.23*side,true,1.35*core));
        }
        return;
    }

    // A dead-nettle has an arched hood, and ground ivy a broad lower lip.
    blade(mouth,UP,dir,0.54*r,0.23*r,0.08*r,select(0.28,0.11,ivy)*r,tips,word(n::UPPER));
    for(var j=-1;j<=1;j++) {
        blade_tipped(mouth,UP,ray(a+0.76*f32(j)),select(0.41,0.59,j==0)*r,select(0.13,0.27,ivy && j==0)*r,-0.22*r,
            -0.043*r,select(tips,core,ivy),word(n::LOWER),tips);
    }
    bead(mouth,dir,0.143*r,0.17*r,select(0.69*tips,core,ivy),6u,4u);
    for(var side=-1.0;side<=1.0;side+=2.0) {
        if ivy {
            blade(mouth,UP,ray(a+0.18*side),0.38*r,0.037*r,-0.16*r,0.0,core,word(n::STREAK));
            continue;
        }
        let anther=shift(mouth,ray(a+0.23*side),0.33*r,0.19*r);
        tube(mouth,anther,0.028*r,0.019*r,tips,4u);
        bead(anther,dir,0.046*r,0.085*r,core,5u,3u);
    }
}

// A dense spike of buds, some of them open.
fn mullein_spike(base:vec3f,a:f32) {
    let leaf=leaf_colour();
    let core=core_colour();
    let petals=count_at(n::COUNT);
    tube(base,base+UP*0.31,0.014,0.007,leaf,9u);
    for(var i=0u;i<160u;i++) {
        let t=f32(i)/160.0;
        let dir=ray(a+TURN*f32(i));
        let r=number(n::SIZE)*(1.0-0.48*power(t,5.0));
        let bud=shift(base,dir,1.18*r,0.31*t);
        var opening=t>0.23 && t<0.69;
        if opening && i%7u!=0u {opening=rand()<0.24;}
        bead(bud,UP,0.51*r,0.78*r,leaf*(0.74+0.58*rand()),6u,4u);
        if !opening || buds() || dry() {
            blade(bud,UP,dir,0.54*r,0.38*r,r,-0.18*r,leaf,word(n::SEPAL));
            continue;
        }
        let axis=unit(dir+0.37*UP);
        let centre=bud+axis*(0.48*r);
        for(var j=0u;j<petals;j++) {
            let petal=around(axis,TAU*f32(j)/f32(petals));
            blade(centre,axis,petal,r,0.53*r,0.33*r,-0.08*r,petal_colour(),word(n::LOWER));
            bead(centre+petal*(0.21*r)+axis*(0.24*r),axis,0.068*r,0.17*r,core,4u,3u);
        }
        bead(centre,axis,0.24*r,0.31*r,core,5u,3u);
    }
}

// The head of a teasel, with a band of open flowers around its middle.
fn teasel_head(base:vec3f,a:f32,r:f32) {
    let leaf=leaf_colour();
    let centre=base+UP*(1.93*r);
    let husk=mix(leaf,core_colour(),select(select(0.67,0.23,buds()),0.0,dry()));
    bead(centre,UP,r,2.0*r,husk,13u,10u);
    for(var j=0.0;j<number(n::COUNT);j+=1.0) {
        blade(base,UP,ray(a+TURN*j),(2.46+0.62*sin(j))*r,0.151*r,(3.2+1.55*cos(j))*r,-1.09*r,1.27*leaf,word(n::BRACT));
    }
    for(var i=0.0;i<480.0;i+=1.0) {
        let t=i/240.0-1.0;
        let dir=ray(a+TURN*i);
        let point=shift(centre,dir,0.91*r*sqrt(1.0-t*t),1.92*r*t);
        blade(point,UP,dir,(0.46-0.21*t*t+0.08*sin(19.0*i))*r,0.059*r,(0.22+0.45*t)*r,0.0,husk*(1.54+0.46*sin(i)),
            word(n::BRISTLE));
        if !buds() && !dry() && abs(t+0.043*sin(i))<0.28 {
            bead(shift(point,dir,0.31*r,0.0),dir,0.132*r,0.31*r,petal_colour()*(1.0+0.32*sin(i)),4u,3u);
        }
    }
}

struct Stalk {angle:f32, spread:f32, height:f32}
fn along(s:Stalk,t:f32) -> vec3f {
    var reach=0.24+0.39*t;
    var rise=t;
    if on(n::MULLEIN) || on(n::TEASEL) {reach=0.19;}
    if on(n::IVY) {
        reach=0.09+0.57*min(1.0,2.0*t);
        rise=max(0.1*t,t*t);
    }
    var at=ray(s.angle)*(s.spread*reach)+ray(s.angle+0.5*PI)*(select(0.018,0.064,on(n::VETCH))*sin(TAU*t));
    at.y=s.height*rise;
    at.x+=p.lean*at.y+wind()*t*t;
    return at;
}

// The two leaves of a node, with a branch at each of the upper ones of a teasel.
fn grow_pair(node:vec3f,angle:f32,t:f32,size:f32,colour:vec3f,branched:bool) {
    let ivy=on(n::IVY);
    let teasel=on(n::TEASEL);
    let girth=number(n::GIRTH);
    let width=number(n::BLADE_WIDTH)*size;
    let length=number(n::BLADE_LENGTH)*size;
    let leaf=leaf_colour();
    for(var k=0u;k<2u;k++) {
        let b=angle+f32(k)*PI;
        let dir=ray(b);
        var foot=node;
        if !teasel {
            foot=shift(node,dir,0.32*length,length*select(0.09,0.22,ivy));
            tube(node,foot,0.62*girth,0.45*girth,leaf,4u);
        }
        let rise=max(-0.86*foot.y,length*(0.29*t-0.21+0.24*(rand()-0.5)));
        if ivy {
            // The leaf runs back towards its stalk, which puts its notch there.
            blade(shift(foot,dir,length,rise),UP,-dir,1.25*length,width,-rise,0.12*length,colour,word(n::LEAF));
        } else {
            blade_twisted(foot,UP,dir,length,width,rise,0.17*length,colour,word(n::LEAF),0.78*(rand()-0.5));
        }
        if !branched {continue;}
        let bend=shift(node,dir,0.36*p.spread,0.108);
        let away=p.spread*(0.13+0.13*rand());
        let end=shift(bend,dir,away,0.145+0.1*rand());
        tube(node,bend,1.24*0.0034,0.0034,leaf,6u);
        tube(bend,end,0.0034,0.0034,leaf,6u);
        for(var side=-1.0;side<=1.0;side+=2.0) {
            blade(bend,UP,ray(b+1.44*side),0.53*length,0.013,0.043,0.02,colour,word(n::BRACT_LEAF));
        }
        teasel_head(end,b,0.79*number(n::SIZE));
    }
}

fn grow_mulleins() {
    let count=begin_layout();
    if count==0u {return;}
    let vetch=on(n::VETCH);
    let ivy=on(n::IVY);
    let mullein=on(n::MULLEIN);
    let teasel=on(n::TEASEL);
    let girth=number(n::GIRTH);
    let nodes=count_at(n::NODES);
    let flowers=number(n::COUNT);
    let leaf=leaf_colour();
    let phase=TAU*rand();
    for(var i=0u;i<count;i++) {
        let a=phase+TURN*f32(i)+0.26*rand();
        let spread=sqrt(f32(i)/f32(count))*p.spread*select(1.0,0.87,wind()>0.0);
        let height=number(n::STATURE)*(1.0-rand()*p.variation*select(0.07,0.56,i>0u));
        let s=Stalk(a,spread,height);
        begin_stem(i,along(s,0.0),along(s,1.0));

        var last=along(s,0.0);
        for(var j=1u;j<=nodes;j++) {
            let t=f32(j)/f32(nodes);
            var level=t;
            if mullein {level=max(0.007*f32(j),(f32(j)-8.0)/16.0);}
            if teasel {level=pow(t,1.43);}
            let node=along(s,level);
            tube(last,node,girth,girth,leaf,select(4u,6u,vetch || mullein || teasel));
            let angle=a+f32(j)*select(0.5*PI,TURN,vetch || mullein)+0.36*rand()+select(0.0,0.2*PI,ivy);
            let colour=leaf*(0.83+0.39*rand());
            if teasel {
                for(var k=1.0;k<13.0;k+=1.0) {
                    blade(mix(last,node,k/13.0),UP,ray(angle+TURN*k),0.01,0.0019,-0.005,0.0,colour,word(n::PRICKLE));
                }
            }
            last=node;
            if mullein {
                let length=number(n::BLADE_LENGTH)*(1.0-0.72*t)*(0.91+0.21*rand());
                if !sparse() || j%3u!=0u {
                    blade(node,UP,ray(angle),length*(1.0-0.55*t),number(n::BLADE_WIDTH)*(1.0-0.75*t),
                        length*(0.09+0.89*t),0.17*length,colour,word(n::LEAF));
                }
                continue;
            }
            if teasel && j==nodes {continue;}
            let size=(1.11-0.59*t*t)*(0.89+0.21*rand());
            if vetch {vetch_leaf(node,angle,size,colour);}
            else {grow_pair(node,angle,t,size,colour,teasel && (j==6u || (j==5u && !sparse())));}
            if teasel || j<5u || j==nodes {continue;}
            for(var k=0.0;k<flowers;k+=1.0) {
                var b=angle+(k+0.25)*TAU/flowers;
                if ivy {b=a+0.71*(k-1.0)+0.39*cos(angle);}
                if vetch {b=angle+select(-0.84,0.84,k>0.0);}
                axil(node,b,number(n::SIZE)*(0.87+0.23*rand()));
            }
        }
        if mullein {mullein_spike(last,a);}
        if teasel {teasel_head(last,a,number(n::SIZE));}
    }
    end_layout();
}
