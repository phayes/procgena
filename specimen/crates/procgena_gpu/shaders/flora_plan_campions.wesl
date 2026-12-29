// Two bellflowers with flowers in the axils of their leaves, or crowded at the top. After
// ProcThreeTree 2.31.0, plants/countries/uk-campions.js. See flora/LICENSE-TreeGen.
import package::flora_common::p;
import package::surface::{PI, UP, unit};
import package::flora_plan_data::{word, number, colour_at, rand, vary, around, Piece, Sample};
import package::flora_plan_values::campions as n;
import package::flora_plan_own::{NETTLE_BLADE, BELL};
import package::flora_plan_brush::{on, buds, gone_over, drift, leaf_colour, petal_colour, core_colour, radial, shift, beside, power,
    RIBBED, tube, bead, bead_as, blade, blade_twisted, own, Own, begin_layout, begin_stem, end_layout};
import package::flora_plants_plan::{TAU, TURN};

fn stem_colour() -> vec3f {return mix(leaf_colour(),colour_at(n::STEM),0.28);}
fn stalk(a:vec3f,b:vec3f,r0:f32,r1:f32) {tube(a,b,r0,r1,stem_colour(),5u);}

fn foliage(base:vec3f,angle:f32,scale:f32,rise:f32) {
    let dir=radial(angle);
    let length=number(n::BLADE_LENGTH)*scale;
    let width=number(n::BLADE_WIDTH)*scale;
    let colour=leaf_colour()*vary(0.86);
    let petiole=0.39*length*scale;
    let root=shift(base,dir,petiole,0.52*petiole);
    stalk(base,root,0.0017,0.0017*0.72);
    if on(n::NETTLE) && scale>0.55 {
        own(NETTLE_BLADE,5u,56u,false,Own(vec4f(root,length),vec4f(dir,width),vec4f(rise,rand()-0.5,0.0,0.0),vec4f(0.0),
            colour,vec3f(0.0),0.0));
        return;
    }
    blade_twisted(root,UP,dir,length,width,length*rise,0.17*length,colour,word(n::LEAF),1.38*(rand()-0.5));
}

fn bloom(base:vec3f,angle:f32,rise:f32,closed:bool) {
    let leaf=leaf_colour();
    let stem=stem_colour();
    let core=core_colour();
    let axis=unit(radial(angle)+UP*rise);
    let r=number(n::SIZE)*vary(0.31);
    let colour=petal_colour()*vary(0.5);
    bead(base-axis*(0.075*r),axis,0.149*r,0.119*r,leaf,8u,4u);
    let petals=number(n::COUNT);
    for(var i=0.0;i<petals;i+=1.0) {
        blade(base,axis,around(axis,i*TAU/petals),0.32*r,0.078*r,0.31*r,-0.077*r,leaf,word(n::SEPAL));
    }
    if buds() || closed || gone_over() {
        var middle=0.63*0.43*r;
        var height=0.43*r;
        if gone_over() {
            middle=0.63*0.19*r;
            height=0.19*r;
        }
        let husk=select(mix(colour,stem,0.49),stem,buds() || gone_over());
        bead_as(base+axis*middle,axis,0.214*r,height,husk,10u,5u,RIBBED);
        return;
    }

    // The bell, and a stigma with three arms.
    own(BELL,7u,40u,true,Own(vec4f(base,r),vec4f(axis,0.0),vec4f(0.0),vec4f(0.0),colour,vec3f(0.0),0.0));
    let end=base+axis*(0.85*r);
    tube(base,end,0.042*r,0.023*r,core,5u);
    for(var i=0.0;i<3.0;i+=1.0) {
        tube(end,end+axis*(0.11*r)+around(axis,i*TAU/3.0)*(0.074*r),0.022*r,0.014*r,core,4u);
    }
}

// A group of flowers in the axil of a leaf, or at the tip of the stem with `terminal`.
fn spray(base:vec3f,angle:f32,flowers:u32,terminal:bool) {
    let nettle=on(n::NETTLE);
    for(var k=0u;k<flowers;k++) {
        let j=f32(k);
        let a=angle+select(select(-0.49,0.49,k%2u==1u)*j,j*TURN,terminal);
        let reach=select(0.009*sqrt(j+0.2),0.89*number(n::SIZE),nettle);
        let out=reach*vary(0.5);
        var end=beside(base,a,out,reach*(0.46+0.52*rand()));
        if !nettle {end.y=base.y+0.021*vary(0.5)-0.0019*j;}
        stalk(base,end,0.0017,0.0017*0.72);
        var rise:f32;
        if nettle {rise=-0.34+1.49*rand();} else {rise=4.7*vary(0.5)/(1.0+0.48*j);}
        bloom(end,a,rise,k>0u && select(k%5u==0u,k+1u==flowers,nettle));
    }
}

struct Stalk {angle:f32, spread:f32, height:f32, bend:f32}
fn along(s:Stalk,t:f32) -> vec3f {
    let bow=sin(PI*t);
    var at=radial(s.angle)*(s.spread*(0.08+0.55*t+0.11*bow))+radial(s.angle+0.5*PI)*(s.bend*bow);
    at.y=s.height*t;
    at.x+=p.lean*at.y+drift()*t*t;
    return at;
}
fn girth(t:f32) -> f32 {return 0.0043*(1.0-0.59*t);}

fn grow_bellflowers() {
    let count=begin_layout();
    if count==0u {return;}
    let nettle=on(n::NETTLE);
    let phase=TAU*rand();
    for(var i=0u;i<count;i++) {
        let a=phase+TURN*f32(i)+0.38*rand();
        var height=number(n::STATURE);
        if i>0u {height*=0.66+0.32*rand();}
        let spread=p.spread*sqrt((f32(i)+0.13)/f32(count));
        let s=Stalk(a,spread,height,0.073*(rand()-0.5));
        begin_stem(i,along(s,0.0),along(s,1.0));
        var t=0.0;
        for(var j=0u;j<10u;j++) {
            var next=1.0;
            if j<9u {next=(f32(j)+0.73+0.54*rand())/10.0;}
            let joint=along(s,next);
            stalk(along(s,t),joint,girth(t),girth(next));
            t=next;
            let angle=a+f32(j)*TURN+0.46*rand();
            let scale=(1.0-0.83*t)*vary(0.34);
            foliage(joint,angle,scale,-0.14+0.49*t+0.75*rand());
            if nettle {
                if t>0.53 {spray(joint,angle,select(1u,2u,j==9u || j==7u),j==9u);}
            } else if j==9u {
                for(var k=1.0;k<5.0;k+=1.0) {foliage(joint,angle+k*TURN,0.235,1.08);}
                spray(joint,angle,9u,true);
            } else if j==7u || j==6u {
                spray(joint,angle,3u,false);
            }
        }
    }
    end_layout();
}

// Surfaces ---------------------------------------------------------------------------------

// Texture coordinates of a sheet, a little inside its tile.
fn inside(u:f32,v:f32) -> vec2f {return (0.00025+0.222*vec2f(u,v))/0.2225;}

// A toothed heart-shaped leaf, a sheet around the end of its stalk. a: that end, and the length
// of the leaf. b: the way it grows, and half its width. c: how far its tip rises, and how far
// it is tilted sideways.
fn nettle_blade(q:Piece,row:u32,column:u32) -> Sample {
    let u=f32(column)/56.0;
    let t=f32(row)/5.0;
    let a=4.9*(u-0.5);
    let vein=cos(8.0*a);
    let r=(0.004+t)*(1.0-0.07*cos(14.0*a)-select(0.0,0.145,column%2u==1u));
    let x=sin(a)*r;
    let y=r*(cos(a)+0.59*x*x)*(1.0-0.66*power(u,8.0)-0.66*power(1.0-u,8.0));
    let rise=q.a.w*(q.c.x*y+0.19*sin(PI*t)+0.045*t*vein+1.04*x*q.c.y);
    let pos=shift(q.a.xyz,q.b.xyz,q.a.w*y,rise)+cross(q.b.xyz,UP)*(q.b.w*x);
    return Sample(pos,inside(u,t),q.colour*(0.78+0.3*t+0.15*vein));
}

// A bell of joined petals with a pale rib along each. a: its foot, and the size of the flower.
// b: its axis.
fn bell(q:Piece,row:u32,column:u32) -> Sample {
    let nettle=on(n::NETTLE);
    let u=f32(column)/40.0;
    let t=f32(row)/7.0;
    let a=TAU*u;
    let lobe=0.5+0.5*cos(number(n::COUNT)*a);
    let height=t*(1.0-0.38*(1.0-lobe)*t*t*t+0.04*sin(3.0*a)*t);
    let width=0.081+select(0.25,0.31,nettle)*sqrt(t)+select(0.17,0.265,nettle)*lobe*t*t*t*t;
    let pos=q.a.xyz+q.b.xyz*(q.a.w*height)+around(q.b.xyz,a)*(q.a.w*width*(1.0-0.06*cos(10.0*a)));
    return Sample(pos,inside(u,t),q.colour*(0.53+0.5*t+0.28*power(lobe,8.0)));
}
