// Places Virginia wild strawberry: small crowns joined by runners, each with two leaves and a
// flower. After ProcThreeTree 2.31.0, plants/herb.js. See flora/LICENSE-TreeGen. The toothed
// leaflets are our own.
//
// This draws random numbers in the order of the original.
import package::flora_common::p;
import package::surface::{UP, unit};
import package::flora_plan_data::{word, number, colour_at, around, rand, state, STEP};
import package::flora_plants_plan::{TAU, TURN};
import package::flora_plan_brush::{begin_layout, begin_stem, end_layout, tube, bead, blade, wind, fade, leaf_colour,
    petal_colour, core_colour};
import package::flora_plan_growth::own_leaf;
import package::flora_plan_values::strawberry as n;

// This many metres as a fraction of the plant's height.
fn metres(x:f32) -> f32 {return x*number(n::METRE);}
fn ray(a:f32) -> vec3f {return vec3f(cos(a),0.0,sin(a));}
fn twig(a:vec3f,b:vec3f,r:f32,colour:vec3f) {tube(a,b,metres(r),0.74*metres(r),colour,4u);}

// A leaflet from `at` along the angle `a`. It rises first and then bends over. `outer` is 0 for the
// middle one, and -1 or 1 for those at a smaller or larger angle.
fn leaflet(at:vec3f,a:f32,outer:f32) {
    let length=metres(0.049);
    let rise=metres(0.012);
    let arch=metres(0.007);
    // The slopes of its middle at the foot and at the tip.
    let first=atan2(rise+4.0*arch,length);
    let last=atan2(rise-4.0*arch,length);
    let chord=sqrt(length*length+rise*rise);
    let dir=ray(a)*cos(first)+UP*sin(first);
    own_leaf(at,dir,chord*cos(0.5*(first-last)),first-last,outer,leaf_colour(),n::LEAFLET);
}
fn leaflets(at:vec3f,a:f32) {
    // Each has random numbers of its own, which don't change those of the rest of the plant.
    let after=state;
    for(var k=0u;k<3u;k++) {
        let side=f32(k)-1.0;
        leaflet(at,a+1.12*side,side);
        state+=STEP;
    }
    state=after;
}

fn flower(at:vec3f,axis:vec3f) {
    let r=metres(0.011);
    let colour=mix(petal_colour(),colour_at(n::WILTED),0.8*fade());
    for(var k=0u;k<5u;k++) {
        blade(at,axis,around(axis,f32(k)*TAU/5.0),r,0.43*r,0.22*r,0.08*r,colour,word(n::PETAL));
    }
    bead(at,axis,0.24*r,0.26*r,core_colour(),7u,4u);
}

fn grow_strawberry() {
    let count=begin_layout();
    let phase=6.28*rand();
    for(var i=0u;i<count;i++) {
        let a=f32(i)*TURN+phase+0.24*rand();
        let f=sqrt(f32(i)/f32(count));
        let foot=ray(a)*(1.39*p.spread*f);
        var top=foot+ray(a)*(0.22*p.spread*f)+UP*(0.96-0.16*f*rand());
        top.x+=p.lean+wind();
        begin_stem(i,foot,top);

        // A jointed runner from the first crown.
        if i>0u {
            let runner=colour_at(n::RUNNER);
            var joint=0.5*foot+ray(a+1.57)*metres(0.021);
            joint.y=metres(0.013);
            twig(vec3f(0.0),joint,0.0018,runner);
            twig(joint,foot,0.0017,runner);
        }
        for(var side=0u;side<2u;side++) {
            let angle=a+select(-1.39,1.39,side==1u);
            let end=mix(foot,top,0.55+0.2*rand())+ray(angle)*metres(0.054);
            twig(foot,end,0.0017,leaf_colour());
            leaflets(end,angle);
        }
        let head=mix(foot,top,0.57+0.09*rand());
        twig(foot,head,0.0012,leaf_colour());
        flower(head,unit(ray(a)*0.36+UP));
    }
    end_layout();
}
