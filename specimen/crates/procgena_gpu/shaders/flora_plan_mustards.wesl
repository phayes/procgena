// Rockets, honesty, woad and other plants of the mustard family, whose flowers have four
// petals, and weld with its long spike. After ProcThreeTree 2.31.0,
// plants/countries/uk-mustards.js. See flora/LICENSE-TreeGen.
import package::flora_common::p;
import package::surface::{PI, UP, unit};
import package::flora_plan_data::{word, number, colour_at, rand, vary, around};
import package::flora_plan_values::mustards as n;
import package::flora_plan_compass::compass_leaf;
import package::flora_plan_brush::{on, count_at, buds, dry, gone_over, fade, drift, leaf_colour, petal_colour, core_colour,
    radial, beside, turned, power, LEMON, RIBBED, tube, bead, bead_as, blade, blade_twisted, blade_with, Whim, begin_layout, begin_stem, end_layout};
import package::flora_plants_plan::{js_round, TAU, TURN};

fn stalk_colour() -> vec3f {return mix(leaf_colour(),colour_at(n::STALK),0.29);}
fn pod_colour() -> vec3f {
    if on(n::HONESTY) {return colour_at(select(n::SILIQUE,n::DRY_SILIQUE,dry()));}
    if on(n::WOAD) && gone_over() {return colour_at(n::KEY);}
    return mix(stalk_colour(),colour_at(n::STRAW),fade());
}

// A leaf at `t` of the way up a stem.
fn foliage(base:vec3f,a:f32,t:f32,scale:f32) {
    let honesty=on(n::HONESTY);
    let woad=on(n::WOAD);
    let dragon=on(n::DRAGON);
    let stalk=stalk_colour();
    let length=number(n::BLADE_LENGTH)*(1.0-0.81*t)*scale*vary(0.28);
    let width=number(n::BLADE_WIDTH)*length/number(n::BLADE_LENGTH);
    let rise=length*(0.04+0.54*t+0.41*rand());
    var colour=leaf_colour()*vary(0.45);
    if honesty && !dry() {colour=mix(colour,colour_at(n::SHADE),0.46*(0.5+0.5*sin(a)));}
    if on(n::CUCKOO) {
        // Pairs of leaflets, which are round near the ground and narrow above.
        let basal=t<0.1;
        let end=beside(base,a,0.8*length,rise);
        tube(base,end,0.0019,0.0008,stalk,4u);
        for(var j=0u;j<=4u;j++) {
            let joint=mix(end,base,0.2*f32(j));
            for(var k=0u;k<select(1u,2u,j>0u);k++) {
                let side=select(0.0,2.0*f32(k)-1.0,j>0u);
                blade_twisted(joint,UP,radial(a+side*(1.0+0.11*f32(j))),length*select(0.36,0.21,basal),
                    width*select(0.32,1.0,basal),0.32*rise,0.048*length,colour,word(n::LEAFLET),0.61*sin(f32(j)+a));
            }
        }
        return;
    }
    if (on(n::STOCK) || dragon) && t<0.23 {
        compass_leaf(base,radial(a),length,width,atan2(length,rise),colour);
        return;
    }
    if on(n::TURKISH) && t<0.45 {
        // The lobe at the end is much larger than the pairs below, which point backward.
        let middle=beside(base,a,0.41*length,0.55*rise);
        tube(base,middle,0.0028,0.002,stalk,4u);
        for(var j=1.0;j<=3.0;j+=1.0) {
            for(var side=-1.0;side<=1.0;side+=2.0) {
                blade(mix(base,middle,j/3.0),UP,radial(a+1.87*side),width*(0.51+0.22*j),0.28*width,0.09*rise,0.12*width,colour,
                    word(n::LEAFLET));
            }
        }
        blade(middle,UP,radial(a),0.59*length,width,0.45*rise,0.06*length,colour,word(n::END_LOBE));
        return;
    }

    let stalked=honesty || (woad && t<0.16);
    let petiole=select(0.0,0.26*length,stalked);
    let start=beside(base,a,petiole,0.56*petiole);
    if stalked {tube(base,start,0.0026,0.0017,stalk,4u);}
    if honesty || (woad && !stalked) {
        for(var side=-1.0;side<=1.0;side+=2.0) {
            blade(start,UP,radial(a+side*select(2.4,1.27,honesty)),width,width*select(0.45,0.55,honesty),
                width*select(-0.75,0.22,honesty),0.0,colour,word(n::EAR));
        }
    }
    blade_with(start,UP,radial(a),length-petiole,width*select(1.0,0.5,dragon),rise-0.56*petiole,0.13*length,colour,
        word(select(n::LEAF,n::STALKED_LEAF,woad && stalked)),Whim(a,0.55*sin(a),false,vec3f(0.0)));
}

fn fruit(base:vec3f,a:f32,r:f32) {
    let pod=pod_colour();
    let honesty=on(n::HONESTY);
    if on(n::WELD) || on(n::TURKISH) {
        bead_as(base+UP*(0.55*r),UP,0.65*r,0.85*r,pod,8u,4u,select(LEMON,RIBBED,on(n::WELD)));
        return;
    }
    if on(n::WOAD) {
        blade(base,radial(a+0.5*PI),UP,-4.5*r,0.86*r,0.0,0.24*r,pod,word(n::KEY_BLADE));
        return;
    }
    if !honesty && !on(n::DRAGON) {
        // A long thin pod, with two horns on that of stock.
        let cuckoo=on(n::CUCKOO);
        let stock=on(n::STOCK);
        let length=r*select(select(5.3,4.4,stock),3.4,cuckoo);
        let end=beside(base,a,length*select(0.64,0.22,cuckoo),0.78*length);
        tube(base,end,0.1*r,0.054*r,pod,5u);
        if !stock {return;}
        for(var side=-1.0;side<=1.0;side+=2.0) {
            tube(end,beside(end,a+1.1*side,0.22*r,0.29*r),0.054*r,0.012*r,pod,3u);
        }
        return;
    }

    // Flat round pods. Those of honesty show their seeds until they are dry.
    let radius=r*select(1.07,select(0.8,1.28,gone_over()),honesty);
    let centre=beside(base,a,0.32*radius,0.91*radius);
    let normal=radial(a+0.5*PI);
    bead(centre,normal,radius,0.12*radius,pod,select(7u,16u,honesty),4u);
    if !honesty || dry() {return;}
    for(var i=-1.0;i<=1.0;i+=1.0) {
        bead(beside(centre,a,0.48*radius*i,0.38*radius*sin(2.0*i+a)),normal,0.15*radius,0.17*radius,0.63*pod,6u,3u);
    }
}

fn floret(base:vec3f,a:f32,r:f32,tilt:f32,colour:vec3f) {
    let stock=on(n::STOCK);
    let tips=petal_colour();
    let core=core_colour();
    let axis=turned(UP,radial(a+0.5*PI),tilt);
    let throat=base+axis*(r*select(0.26,0.8,stock));
    tube(base,throat,0.13*r,0.24*r,stalk_colour(),5u);
    bead(throat,axis,0.24*r,0.19*r,core,6u,3u);
    let width=r*select(select(0.406,0.49,on(n::CUCKOO)),0.203,stock);
    for(var j=0.0;j<4.0;j+=1.0) {
        blade_with(throat,axis,around(axis,a+0.5*PI*j),r,width,r*(0.17+0.1*sin(a+j)),-0.09*r,colour,word(n::PETAL),
            Whim(a+j,select(0.12,0.55,stock),true,tips));
    }
    if on(n::SMALL) {return;}
    for(var j=0u;j<6u;j++) {
        let tip=throat+around(axis,f32(j)*PI/3.0)*(0.16*r)+axis*(r*select(0.19,0.28,j%3u!=0u));
        tube(throat,tip,0.025*r,0.017*r,colour,3u);
        bead(tip,axis,0.052*r,0.092*r,core,4u,3u);
    }
}

// A fan of narrow petals above a cushion of anthers.
fn weld_flower(base:vec3f,a:f32,r:f32) {
    bead_as(base,radial(a),0.83*r,0.66*r,core_colour(),7u,4u,RIBBED);
    for(var j=-2.0;j<=2.0;j+=1.0) {
        blade(base,UP,radial(a+0.6*j),r,0.19*r,r*(1.3-0.18*j*j),0.0,petal_colour(),word(n::PETAL));
    }
}

// Flowers along a stalk, with pods below them and buds above.
fn raceme(base:vec3f,a:f32,scale:f32) {
    let weld=on(n::WELD);
    let stalk=stalk_colour();
    let tips=petal_colour();
    let length=(1.0-number(n::STATURE))*scale;
    let over=gone_over();
    // Long pods stand up above the end of the stalk.
    let tall=over && !on(n::HONESTY) && !weld && !on(n::SMALL);
    let tip=beside(base,a,length*select(0.17,0.35,on(n::DRAGON)),select(0.94,0.49,tall)*length);
    let girth=select(0.0019,0.0026,weld);
    if !weld {tube(base,tip,girth,0.69*girth,stalk,5u);}
    let count=js_round(number(n::COUNT)*scale*vary(0.24));
    let throat=mix(tips,colour_at(n::PALE),number(n::THROAT_MIX));
    var last=base;
    for(var j=0.0;j<count;j+=1.0) {
        let t=j/count;
        let b=a+TURN*j;
        var joint=mix(base,tip,t);
        if weld {
            // The spike of weld droops to one side.
            joint+=radial(a)*(length*(0.16*power(t,9.0)-0.14*t));
            let width=girth*(1.0-0.5*t);
            if j>0.0 {tube(last,joint,width,width,stalk,5u);}
            last=joint;
        }
        let r=number(n::SIZE)*vary(0.3)*(0.87+0.13*scale);
        let seeded=over || (!buds() && t<number(n::FRUITING));
        let bud=buds() || t>number(n::BUDDING);
        let reach=number(n::PEDICEL)*select(1.0,0.47,bud && !over)*(1.0-0.65*t*t)*vary(0.45);
        // Half as many of the broad pods of honesty ripen.
        if over && on(n::HONESTY) && u32(j)%2u==1u {continue;}
        let rise=select(reach*select(0.58+0.49*t,0.36,seeded),0.004,weld);
        let end=beside(joint,b,reach,rise);
        tube(joint,end,0.001,0.00065,stalk,4u);
        if seeded {
            fruit(end,b,r);
        } else if bud {
            bead(end,UP,0.34*r,0.61*r,stalk,6u,3u);
            bead(end+UP*(0.4*r),UP,0.27*r,0.36*r,tips,5u,3u);
        } else if weld {
            weld_flower(end,b,r);
        } else {
            floret(end,b,r,1.36-1.17*t,throat);
        }
    }
}

struct Stalk {angle:f32, spread:f32, height:f32, bend:f32}
fn along(s:Stalk,t:f32) -> vec3f {
    var at=radial(s.angle)*(s.spread*(0.13+0.87*t))+radial(s.angle+0.5*PI)*(s.bend*sin(PI*t));
    at.y=s.height*t;
    if drift()>0.0 {at.x=at.x*(1.0-0.27*t)+drift()*t*t;}
    at.x+=p.lean*at.y;
    return at;
}
fn girth(t:f32) -> f32 {return select(0.0058,0.0032,on(n::CUCKOO))*(1.0-0.57*t);}

fn grow_branches(s:Stalk) {
    let woad=on(n::WOAD);
    let dragon=on(n::DRAGON);
    let stalk=stalk_colour();
    let branches=number(n::BRANCHES);
    for(var j=0.0;j<branches;j+=1.0) {
        let b=s.angle+TURN*(j+1.0);
        let t=number(n::BRANCH_START)+0.39*j/branches;
        let start=along(s,t);
        let reach=p.spread*(select(0.41,0.51,dragon)-0.21*j/branches)*vary(0.3);
        var rise=s.height*(1.0-t);
        if woad {rise*=0.78+0.19*rand();} else {rise*=0.56+0.37*rand();}
        let end=beside(start,b,reach,rise);
        let elbow=mix(start,end,0.55)+radial(b)*(0.06*p.spread);
        tube(start,elbow,0.003,0.0021,stalk,5u);
        tube(elbow,end,0.0021,0.0016,stalk,5u);
        foliage(elbow,b,t,0.48);
        raceme(end,b,0.81);
        if woad || dragon || on(n::TURKISH) {
            let fork=beside(elbow,b+1.62,0.18*p.spread,0.9*(end.y-elbow.y));
            tube(elbow,fork,0.0017,0.0011,stalk,4u);
            raceme(fork,b+1.62,0.69);
        }
    }
}

fn grow_mustards() {
    let count=begin_layout();
    if count==0u {return;}
    let stalk=stalk_colour();
    let nodes=number(n::NODES);
    let phase=TAU*rand();
    for(var i=0u;i<count;i++) {
        let a=phase+TURN*f32(i)+0.26*rand();
        var height=number(n::STATURE);
        if i>0u {height*=0.68+0.29*rand();}
        let spread=p.spread*sqrt((f32(i)+0.12)/f32(count))*select(0.44,0.72,on(n::STOCK) || on(n::CUCKOO));
        let s=Stalk(a,spread,height,0.19*p.spread*(rand()-0.5));
        begin_stem(i,along(s,0.0),along(s,1.0));

        let basal=number(n::BASAL);
        for(var j=1.0;j<=basal;j+=1.0) {foliage(along(s,0.021),a-j*TURN,0.03,vary(0.25));}
        for(var j=0.0;j<nodes;j+=1.0) {
            let t=j/nodes;
            let u=(j+1.0)/nodes;
            tube(along(s,t),along(s,u),girth(t),girth(u),stalk,6u);
            if j<number(n::LEAFY) {
                let base=along(s,t+0.016+0.04*rand());
                foliage(base,a+TURN*j+0.44*rand(),t,1.0);
            }
        }
        raceme(along(s,1.0),a,1.0);
        grow_branches(s);
    }
    end_layout();
}
