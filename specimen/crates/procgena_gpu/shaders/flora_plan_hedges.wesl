// Agrimony: leaves with large and small pairs of leaflets, below a slender spike of yellow
// flowers. After ProcThreeTree 2.31.0, plants/countries/uk-hedges.js. See
// flora/LICENSE-TreeGen.
import package::flora_common::p;
import package::surface::{PI, UP, unit};
import package::flora_plan_data::{word, number, colour_at, rand, around};
import package::flora_plan_values::hedges as n;
import package::flora_plan_brush::{buds, dry, peak, wind, leaf_colour, petal_colour, core_colour, radial, RIBBED, tube, bead,
    bead_as, blade, blade_twisted, begin_layout, begin_stem, end_layout};
import package::flora_plants_plan::TAU;

struct Stalk {angle:f32, spread:f32, height:f32, bend:f32}
fn along(s:Stalk,t:f32) -> vec3f {
    var at=radial(s.angle)*(s.spread*(0.15+0.54*t))+radial(s.angle+0.5*PI)*(s.bend*sin(PI*t));
    at.y=s.height*t;
    at.x+=p.lean*at.y+wind()*t*t;
    return at;
}

// The leaf `j` from the ground.
fn foliage(s:Stalk,j:f32) {
    let leaf=leaf_colour();
    let base=along(s,0.05+0.011*j*j+0.016*rand());
    let a=s.angle+2.4*j;
    let length=number(n::BLADE_LENGTH)*(1.0-0.059*j)*(0.89+0.19*rand());
    var tip=base+radial(a)*length;
    tip.y+=length*(0.2+0.51*rand());
    tube(base,tip,0.0016,0.001,leaf,4u);
    for(var k=-5;k<=5;k++) {
        let side=f32(k);
        let scale=select(select(0.34,0.83,abs(k)%2==1),1.0,k==0);
        let size=0.5*length*scale;
        blade_twisted(mix(base,tip,1.0-0.15*abs(side)),UP,radial(a+sign(side)*(1.1+0.04*abs(side))),size,
            number(n::BLADE_WIDTH)*scale*length/number(n::BLADE_LENGTH),0.27*size,0.15*size,leaf,word(n::LEAFLET),
            1.2*(rand()-0.5));
    }
}

// A flower at `t` of the way up the spike: a burr with hooks, open, or a bud.
fn flower(base:vec3f,a:f32,t:f32,spent:bool) {
    let leaf=leaf_colour();
    let core=core_colour();
    let bud=buds() || t>0.74;
    let axis=unit(radial(a)+UP*select(select(0.46,1.4,bud),-0.54,spent));
    let size=number(n::SIZE)*(1.0-0.39*t*t);
    let head=base+axis*size;
    tube(base,head,min(0.0016,0.6*number(n::SIZE)),min(0.001,0.5*number(n::SIZE)),leaf,4u);
    if spent {
        let burr=colour_at(select(n::BURR,n::DRY_BURR,dry()));
        bead_as(head,axis,0.42*size,0.62*size,burr,16u,3u,RIBBED);
        for(var k=0.0;k<8.0;k+=1.0) {
            blade(head,axis,around(axis,0.25*PI*k),0.56*size,0.057*size,0.73*size,0.0,burr,word(n::HOOK));
        }
        return;
    }
    if bud {
        bead(head,axis,0.42*size,0.62*size,leaf,8u,3u);
        return;
    }
    let petals=number(n::COUNT);
    for(var k=0.0;k<petals;k+=1.0) {
        let dir=around(axis,k*TAU/petals);
        blade(head,axis,dir,size,0.45*size,0.27*size,-0.09*size,petal_colour(),word(n::PETAL));
        blade(head,axis,dir,0.27*size,0.05*size,0.38*size,0.0,core,word(n::STAMEN));
    }
    bead(head,axis,0.28*size,0.21*size,core,7u,3u);
}

fn grow_hedges() {
    let count=begin_layout();
    if count==0u {return;}
    let phase=TAU*rand();
    for(var i=0u;i<count;i++) {
        let angle=phase+2.4*f32(i)+0.3*rand();
        let spread=p.spread*sqrt((f32(i)+0.3)/f32(count));
        let height=number(n::STATURE)-0.21*rand();
        let s=Stalk(angle,spread,height,(rand()-0.5)*0.23*p.variation);
        begin_stem(i,along(s,0.0),along(s,1.0));
        for(var j=0.0;j<12.0;j+=1.0) {
            tube(along(s,j/12.0),along(s,(j+1.0)/12.0),0.004-0.0002*j,0.004-0.0002*(j+1.0),leaf_colour(),5u);
        }
        for(var j=0.0;j<8.0;j+=1.0) {foliage(s,j);}

        // Flowers open from the bottom upwards.
        let first=select(0.22,0.02,peak())+0.2*rand();
        for(var j=0.0;j<29.0;j+=1.0) {
            let t=j/28.0;
            flower(along(s,0.65+0.35*t*(1.7-0.7*t)),angle+2.4*j,t,dry() || (!buds() && t<first));
        }
    }
    end_layout();
}
