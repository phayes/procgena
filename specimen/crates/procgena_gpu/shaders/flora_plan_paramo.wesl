// Places the bunchgrass of the Andean páramo: a tuft whose outer leaves arch over and turn to
// straw, and stems with open panicles. After ProcThreeTree 2.31.0, plants/tussock.js. See
// flora/LICENSE-TreeGen.
//
// This draws random numbers in the same order as ProcThreeTree, so that equal seeds give equal
// plants.
import package::flora_common::p;
import package::surface::UP;
import package::flora_plan_data::{word, number, rand, ray};
import package::flora_plants_plan::{straight as rod, TAU, FLOWER, FLOWER_STALK};
import package::flora_plan_brush::{begin_layout, end_layout, begin_stem, blade_with, Whim, power, dry, leaf_colour,
    petal_colour};
import package::flora_plan_grass::{head_count, lush};
import package::flora_plan_herb_heads::golden;
import package::flora_plan_values::paramo as n;

fn grow_leaf(i:u32,count:u32,a:f32,leaf:vec3f,tip:vec3f) {
    let age=power((f32(i)+rand())/f32(count),0.4);
    let root=ray(a)*(age*(0.064+0.066*rand()));
    let dir=ray(a+0.46*(rand()-0.5));
    let reach=(0.046+0.35*age)*(0.42+0.88*rand());
    let arch=(0.216+0.289*rand())*power(age,2.04);
    let upright=(0.57+0.235*rand())*(1.0-min(1.0,1.29*power(age,2.4)));
    let rise=upright+0.051*rand();

    let old=age>select(0.7,0.85,lush())+0.23*(rand()-0.5);
    var colour:vec3f;
    if old {colour=mix(leaf,tip,0.44+0.56*rand());} else {colour=mix(leaf,tip,0.34*rand());}
    colour*=0.81+(rand()-0.5)*p.variation;
    let half=number(n::SIZE)*(0.45+0.82*rand());
    begin_stem(i,root,root+dir*reach+UP*(rise+arch));
    blade_with(root,UP,dir,reach,half,rise,arch,colour,word(n::LEAF),
        Whim(a,1.1*(rand()-0.5),false,vec3f(0.0)));
}

fn grow_panicle(a:f32,tip:vec3f,limb_of:u32) {
    let foot=ray(a)*(0.074*rand());
    var axis=ray(a)*(0.092+0.282*rand());
    axis.y=0.77+0.21*rand();
    let colour=tip*(0.53+0.51*rand());
    begin_stem(limb_of,foot,foot+axis);
    rod(foot,foot+axis,0.0024,0.00053,colour,5u,FLOWER_STALK);
    for(var j=0u;j<9u;j++) {
        let t=f32(j)/9.0;
        let start=foot+axis*(0.72+0.26*t);
        var step=ray(a+golden(j))*((0.05+0.079*rand())*(1.0-0.71*t));
        step.y=0.032+0.037*rand();
        rod(start,start+step,0.0012,0.00056,colour,3u,FLOWER_STALK);
        for(var k=0u;k<4u;k++) {
            let at=start+step*(0.4+0.2*f32(k));
            var end=at+ray(a+golden(k))*(0.012*rand());
            end.y+=0.009+0.018*rand();
            rod(at,end,0.0028,0.0005,colour,4u,FLOWER);
        }
    }
}

fn grow_paramo() {
    let count=begin_layout();
    if count==0u {return;}
    let tip=petal_colour();
    let leaf=mix(leaf_colour(),tip,select(0.0,0.78,dry()));
    let phase=TAU*rand();
    for(var i=0u;i<count;i++) {grow_leaf(i,count,phase+golden(i),leaf,tip);}
    for(var i=0u;i<head_count();i++) {grow_panicle(phase+golden(i),tip,count+i);}
    end_layout();
}
