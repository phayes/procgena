// Campions, chicory and poached egg plant: simple open flowers on forked stems. After
// ProcThreeTree 2.31.0, plants/countries/uk-meadow.js. See flora/LICENSE-TreeGen.
import package::flora_common::p;
import package::surface::{PI, UP, unit};
import package::flora_plan_data::{word, number, colour_at, rand, around, ray};
import package::flora_plan_values::chicories as n;
import package::flora_plan_compass::compass_leaf;
import package::flora_plan_brush::{on, count_at, buds, dry, drift, leaf_colour, petal_colour, core_colour, shift, RIBBED,
    tube, bead, bead_as, blade, blade_twisted, blade_with, Whim, begin_layout, begin_stem, end_layout};
import package::flora_plants_plan::{TAU, TURN};

fn calyx_colour() -> vec3f {
    let leaf=leaf_colour();
    return select(leaf,mix(leaf,colour_at(n::RUDDY),0.48),on(n::SILENE));
}

// One petal of the size `r`, at the angle `a` around the axis.
fn petal(centre:vec3f,axis:vec3f,a:f32,j:f32,length:f32,r:f32,colour:vec3f) {
    let dir=around(axis,a);
    let plain=Whim(a,0.0,false,vec3f(0.0));
    if on(n::SILENE) {
        // A narrow foot that splits into two round lobes, or into four uneven strips.
        let ragged=on(n::RAGGED);
        let fork=centre+dir*(0.2*length);
        blade_with(centre,axis,dir,0.47*length,0.128*r,0.0,0.0,colour,word(n::PETAL),plain);
        let last=select(1.0,3.0,ragged);
        for(var lobe=-last;lobe<=last;lobe+=2.0) {
            let outer=abs(lobe)==3.0;
            blade_with(fork,axis,around(axis,a+lobe*select(0.248,0.18,ragged)),length*select(0.81,0.49,outer),
                r*select(0.181,0.049,ragged),r*(0.115+0.145*sin(a+lobe)),0.012*r,colour,word(n::LOBE),
                Whim(a,0.26*sin(j+lobe),false,vec3f(0.0)));
        }
        return;
    }
    if on(n::CHICORY) {
        // A strap with five teeth.
        let rise=r*(0.24+0.14*sin(6.0*a));
        let tip=centre+dir*(0.92*length)+axis*rise;
        blade(centre,axis,dir,0.92*length,0.116*r,rise,0.02*r,colour,word(n::PETAL));
        for(var k=-2.0;k<=2.0;k+=1.0) {
            blade(tip+around(axis,a+0.5*PI)*(0.071*k*r),axis,dir,0.08*r,0.019*r,0.013*r,0.0,colour,word(n::LOBE));
        }
        return;
    }
    blade_with(centre,axis,dir,length,0.446*r,0.4*r,-0.092*r,colour,word(n::PETAL),plain);
    blade(centre,axis,dir,0.53*length,0.205*r,0.178*r,-0.019*r,core_colour(),word(n::LOBE));
}

fn bloom(base:vec3f,dir:vec3f,bud:bool) {
    let chicory=on(n::CHICORY);
    let foam=on(n::FOAM);
    let silene=on(n::SILENE);
    let calyx=calyx_colour();
    let r=number(n::SIZE)*(0.88+0.22*rand());
    let axis=unit(UP+dir*(select(0.7,0.43,foam)+rand()));
    let phase=TAU*rand();
    let closed=!dry() && (bud || buds());
    let neck=number(n::NECK);
    let centre=base+axis*(r*neck);
    bead_as(mix(base,centre,0.5),axis,r*select(0.2,0.24,silene),0.58*r*neck,calyx,8u,4u,RIBBED);
    let sepals=number(n::SEPALS);
    for(var k=0.0;k<sepals;k+=1.0) {
        blade(base,axis,around(axis,phase+(k+0.5)*TAU/sepals),r*select(0.47,0.24,silene || chicory || closed),
            r*select(0.135,0.09,chicory),r*(neck+select(0.05,0.31,closed)),-0.065*r,calyx,word(n::SEPAL));
    }
    if dry() {
        // Five bare seeds, or a capsule.
        let seed=colour_at(n::SEED_COAT);
        if foam {
            for(var k=0.0;k<5.0;k+=1.0) {
                bead(centre+around(axis,k*TAU/5.0)*(0.14*r),axis,0.092*r,0.09*r,seed,5u,3u);
            }
        } else {
            bead_as(centre+axis*(0.03*r),axis,0.225*r,0.21*r,seed,8u,5u,RIBBED);
        }
        return;
    }
    let tips=petal_colour();
    if closed {
        bead_as(centre+axis*(0.18*r),axis,0.18*r,0.38*r,mix(calyx,tips,0.46),8u,5u,RIBBED);
        return;
    }

    let colour=tips*(1.0+0.29*cos(phase)*p.variation);
    let count=number(n::COUNT);
    for(var j=0.0;j<count;j+=1.0) {
        let a=phase+(j+0.032*sin(phase+16.0*j))*TAU/count;
        petal(centre,axis,a,j,r*(0.99+0.06*cos(phase+j*TURN)),r,colour);
    }
    bead(centre+axis*(0.05*r),axis,0.124*r,0.068*r,core_colour(),7u,4u);
    let stamens=number(n::STAMENS);
    for(var j=0.0;j<stamens;j+=1.0) {
        let tip=centre+around(axis,j*TURN)*(r*number(n::STAMEN_REACH))+axis*(r*(0.2+0.09*sin(phase+j*TURN)));
        tube(centre,tip,0.019*r,0.013*r,colour_at(n::FILAMENT),4u);
        bead(tip,axis,0.033*r,0.046*r,colour_at(n::POLLEN),4u,3u);
    }
}

// A leaf at `t` of the way up a stem.
fn foliage(node:vec3f,angle:f32,t:f32) {
    let foam=on(n::FOAM);
    let leaf=leaf_colour();
    let dir=ray(angle);
    let scale=1.0-select(0.65,0.32,foam)*t;
    let length=number(n::BLADE_LENGTH)*scale*(0.88+0.23*rand());
    let width=number(n::BLADE_WIDTH)*scale;
    if !foam {
        blade_twisted(node,UP,dir,length,width,length*(0.12+0.67*t),0.23*length,leaf,word(n::LEAF),0.42*sin(angle));
        return;
    }
    let end=shift(node,dir,0.62*length,0.22*length);
    tube(node,end,0.025*length,0.014*length,leaf,4u);
    for(var k=-3.0;k<=3.0;k+=1.0) {
        blade_twisted(mix(end,node,0.22*abs(k)),UP,ray(angle+1.11*sign(k)),0.38*length,0.78*width,
            length*(0.09+0.24*cos(angle+k)),0.075*length,leaf,word(n::LEAF),0.66*cos(k));
    }
}

struct Stalk {angle:f32, spread:f32, height:f32, curve:f32, root:f32}
// Each stem has ten joints, which `j` counts.
fn along(s:Stalk,j:f32) -> vec3f {
    let t=0.1*j;
    let extent=select(0.43*t,0.51*sin(0.5*PI*t),on(n::FOAM));
    var at=ray(s.angle)*(s.spread*(s.root+extent))+ray(s.angle+0.5*PI)*(s.curve*sin(PI*t));
    at.y=s.height*t*(1.0+0.31*s.curve*sin(j));
    at.x+=p.lean*at.y+drift()*t*t;
    return at;
}

fn grow_chicories() {
    let count=begin_layout();
    if count==0u {return;}
    let chicory=on(n::CHICORY);
    let silene=on(n::SILENE);
    let ragged=on(n::RAGGED);
    let leaf=leaf_colour();
    let girth=number(n::GIRTH);
    let root=select(0.14,0.28,on(n::FOAM));
    let phase=TAU*rand();
    for(var i=0u;i<count;i++) {
        let a=phase+f32(i)*TURN+0.26*rand();
        let dir=ray(a);
        let spread=p.spread*sqrt((f32(i)+0.3)/f32(count));
        let height=number(n::STATURE)*(0.81+0.19*rand())-0.14*spread;
        let s=Stalk(a,spread,height,(rand()-0.5)*p.variation*0.23,root);
        var last=dir*(root*spread);
        begin_stem(i,last,along(s,10.0));
        if chicory || ragged {
            for(var j=0.0;j<5.0;j+=1.0) {
                let angle=a+j*TURN;
                if ragged {
                    foliage(last,angle,0.0);
                    continue;
                }
                let length=number(n::BLADE_LENGTH)*(0.79+0.26*rand());
                compass_leaf(last,ray(angle),length,number(n::BLADE_WIDTH),1.35-0.4*rand(),leaf);
            }
        }

        for(var j=1u;j<=10u;j++) {
            let t=0.1*f32(j);
            let node=along(s,f32(j));
            tube(last,node,girth*(1.06-0.6*t),girth*(1.0-0.6*t),leaf,6u);
            last=node;
            let angle=a+f32(j)*select(TURN,0.5*PI,silene);
            if j<=count_at(n::LEAF_NODES) {
                foliage(node,angle,t);
                if silene {foliage(node,angle+PI,t);}
            }
            if j<count_at(n::FIRST_BRANCH) || j==10u {continue;}
            let side=ray(angle);
            let reach=select(0.087,0.116,chicory)*(0.63+0.37*rand());
            let end=shift(node,side,reach,0.66*height*(1.0-t));
            tube(node,end,0.68*girth,0.39*girth,leaf,5u);
            if chicory {bloom(node,side,j%2u==0u);}
            bloom(end,side,rand()<0.26);
        }
        bloom(last,dir,false);
    }
    end_layout();
}
