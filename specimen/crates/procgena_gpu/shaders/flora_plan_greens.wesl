// Leafy plants with small green or purple flowers: lady's mantle, good King Henry, tree spinach
// and Chinese artichoke. After ProcThreeTree 2.31.0, plants/countries/uk-greens.js. See
// flora/LICENSE-TreeGen.
import package::flora_common::p;
import package::surface::{PI, UP, unit};
import package::flora_plan_data::{word, number, colour_at, rand, around, ray};
import package::flora_plan_values::greens as n;
import package::flora_plan_brush::{on, count_at, buds, dry, sparse, fade, drift, leaf_colour, petal_colour, core_colour,
    shift, power, tube, bead, blade, blade_with, Whim, begin_layout, begin_stem, end_layout};
import package::flora_plants_plan::{js_round, TAU, TURN};

fn ripe_core() -> vec3f {return mix(core_colour(),petal_colour(),fade());}
fn stalk(a:vec3f,b:vec3f,r0:f32,r1:f32) {tube(a,b,r0,r1,leaf_colour(),5u);}

// A leaf. With `flush` above 0 it is young, and has a magenta foot.
fn foliage(node:vec3f,a:f32,size:f32,flush:f32) {
    let mantle=on(n::MANTLE);
    let dir=ray(a);
    let length=number(n::BLADE_LENGTH)*size;
    let width=number(n::BLADE_WIDTH)*size;
    var lift=0.25;
    if mantle {lift=0.64+0.64*rand();}
    let foot=shift(node,dir,length*number(n::PETIOLE),length*lift);
    stalk(node,foot,0.032*length,0.021*length);
    var colour=leaf_colour()*(0.72+0.78*rand());
    if flush>0.0 && !dry() {colour=mix(colour,colour_at(n::MAGENTA),0.95-fade());}
    var slope=0.8;
    if flush==0.0 {slope=rand()*0.73-0.46;}
    let rise=max(-0.87*foot.y,length*(slope-0.25*fade()));
    if mantle {
        // Nine folded lobes that overlap, with a notch at the stalk.
        for(var j=-4.0;j<=4.0;j+=1.0) {
            let taper=1.0-0.017*j*j;
            blade(foot,UP,ray(a+0.61*j),length*taper,width*taper,rise*cos(0.61*j),-0.06*length,colour,word(n::LEAF));
        }
        return;
    }
    blade_with(foot,UP,dir,length,width,rise,0.15*length,colour,word(n::LEAF),
        Whim(a,rand()-0.5,flush>0.0,mix(colour,leaf_colour(),1.0-flush)));
    if !on(n::ARROW) {return;}
    for(var side=-1.0;side<=1.0;side+=2.0) {
        blade(foot,UP,ray(a+2.04*side),1.06*width,0.58*width,-0.12*width,0.09*width,colour,word(n::EAR));
    }
}

struct Stalk {foot:vec3f, end:vec3f, bend:vec3f}
fn along(s:Stalk,t:f32) -> vec3f {return mix(s.foot,s.end,t)+s.bend*sin(PI*t);}

// The loose flower heads of lady's mantle.
fn flower_spray(s:Stalk,a:f32) {
    let leaf=leaf_colour();
    let r=number(n::SIZE);
    for(var j=0.0;j<6.0;j+=1.0) {
        let node=along(s,1.0-0.042*j);
        let head=shift(node,ray(a+j*TURN),0.019*j,0.021+0.033*rand()+0.014*j);
        stalk(node,head,0.004,0.002);
        for(var k=0.0;k<10.0;k+=1.0) {
            let width=r*sqrt(k);
            let flower=shift(head,ray(a+k*TURN),width,0.023-0.4*width+0.008*rand());
            tube(head,flower,0.0014,0.0009,leaf,4u);
            let closed=buds() || dry() || k<3.0;
            let size=r*select(0.23,0.41,closed);
            bead(flower,UP,size,1.1*size,select(ripe_core(),leaf,closed),5u,2u);
            if closed {continue;}
            let petals=number(n::COUNT);
            for(var m=0.0;m<petals;m+=1.0) {
                blade(flower,UP,ray(a+k+0.5*PI*m),r,0.43*r,0.65*r,-0.08*r,petal_colour(),word(n::PETAL));
            }
        }
    }
}

// Rings of flowers along a stalk. Those of Chinese artichoke have two lips.
fn spike(base:vec3f,end:vec3f,a:f32) {
    let mint=on(n::MINT);
    let spinach=on(n::SPINACH);
    let leaf=leaf_colour();
    let tips=petal_colour();
    let core=ripe_core();
    stalk(base,end,0.0036,0.0016);
    let count=number(n::COUNT);
    let florets=number(n::FLORETS);
    for(var j=0.0;j<count;j+=1.0) {
        let t=j/(count-1.0);
        var node=mix(base,end,select(t,1.0-power(1.0-t,1.5),mint));
        let size=number(n::SIZE)*(0.87+0.29*rand())*(1.0-0.44*t);
        if !mint && t<0.67 {
            let side=shift(node,ray(a+j*TURN),size*select(0.97,6.0,spinach),size*select(1.28,6.0,spinach));
            tube(node,side,0.25*size,0.14*size,leaf,4u);
            node=side;
        }
        for(var k=0.0;k<florets;k+=1.0) {
            let dir=ray(a+j*TURN+k*TAU/florets);
            let flower=shift(node,dir,0.83*size,0.46*size);
            let closed=buds() || dry() || (mint && j==count-1.0);
            if mint {blade(node,UP,dir,1.2*size,0.32*size,0.19*size,0.0,leaf,word(n::BRACT));}
            bead(flower,dir,0.59*size,size,select(tips,leaf,closed),6u,3u);
            if closed {continue;}
            if mint {
                blade(flower,UP,dir,1.24*size,0.51*size,-0.48*size,0.25*size,core,word(n::PETAL));
                blade(flower,UP,dir,0.82*size,0.39*size,0.74*size,0.28*size,tips,word(n::HOOD));
            } else {
                bead(flower+dir*(0.68*size),UP,0.43*size,0.52*size,core,5u,2u);
            }
        }
    }
}

// A side shoot of tree spinach. Its innermost leaves are magenta, and the next ones still have
// a magenta foot.
fn side_shoot(node:vec3f,a:f32,t:f32,size:f32) {
    let tip=shift(node,ray(a),p.spread*(0.55-0.375*t),0.24-0.13*t);
    stalk(node,tip,0.0026,0.0016);
    for(var k=1.0;k<=8.0;k+=1.0) {
        var flush=0.0;
        if k>5.0 {flush=0.2;}
        if k>6.0 {flush=0.9;}
        if k>7.0 {flush=1.0;}
        foliage(mix(node,tip,min(1.0,k/6.0)),a+TURN*k,size*(0.95-0.073*k),flush);
    }
    if t>0.57 {spike(tip,shift(tip,ray(a),0.014,0.064),a);}
}

fn grow_greens() {
    let count=begin_layout();
    if count==0u {return;}
    let mantle=on(n::MANTLE);
    let mint=on(n::MINT);
    let spinach=on(n::SPINACH);
    let top=number(n::TOP);
    let girth=select(0.006,0.009,mantle);
    let phase=TAU*rand();
    for(var i=0u;i<count;i++) {
        let a=phase+TURN*f32(i);
        let dir=ray(a);
        let spread=p.spread*sqrt(f32(i)/f32(count));
        let base=dir*(0.21*spread);
        var height=number(n::STATURE);
        if i>0u {height*=1.0-0.25*rand();}
        var end=shift(base,dir,0.32*spread,height);
        end.x+=height*(p.lean+min(0.18,drift()));
        let s=Stalk(base,end,ray(a+0.5*PI)*((rand()-0.5)*p.variation*0.128));
        begin_stem(i,base,end);
        for(var j=0.0;j<6.0;j+=1.0) {
            tube(along(s,top*j/6.0),along(s,top*(j+1.0)/6.0),girth*(1.0-0.07*j),girth*(1.0-0.07*(j+1.0)),leaf_colour(),
                select(6u,4u,mint));
        }

        // Tree spinach has a single stem. A thin plant has fewer side shoots.
        var nodes=number(n::NODES);
        if spinach {nodes=max(4.0,js_round(nodes*min(1.0,p.density*select(1.0,0.5,sparse()))));}
        for(var j=0.0;j<nodes;j+=1.0) {
            let t=(j+0.5*rand())/nodes;
            let node=along(s,0.064+select(0.91*top*t,0.91*t*t,mantle));
            let angle=a+j*select(TURN,0.5*PI,mint)+0.17*rand();
            let size=(1.16-select(0.62,0.95,mantle || mint)*t)*(0.92+0.15*rand());
            foliage(node,angle,size,0.0);
            if mint {foliage(node,angle+PI,size,0.0);}
            if spinach {side_shoot(node,angle,t,size);}
        }
        if mantle {flower_spray(s,a);} else {spike(along(s,top),end,a);}
    }
    end_layout();
}
