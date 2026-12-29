// Places two tree ferns and a fern with whole leaves. After ProcThreeTree 2.31.0,
// nature/ecuador-ferns.js. See flora/LICENSE-TreeGen.
import package::surface::{PI, UP};
import package::flora_plan_data::{number, rand};
import package::flora_plants_plan::{TAU, TURN};
import package::flora_plan_brush::{begin_layout, end_layout, power, count_at};
import package::flora_plan_herb::{ink, polar, either_way, new_limb, stem, hair, straight_hair, BARK, LEAF, FRUIT};
import package::flora_plan_growth::{base, accent, golden, beyond, begin_tube, mark, REACH, flat_ball, strap, Sway};
import package::flora_plan_values::tree_ferns as n;

// Forms, in the order of plan-tree-ferns.mjs.
const TALL=0u;
const SERRATUM=2u;

struct Frond {foot:vec3f, a:f32, out:f32, rise:f32, arch:f32}
fn frond_at(o:Frond,s:f32) -> vec3f {return beyond(o.foot,o.a,o.out*s,o.rise*s+o.arch*s*(1.0-s));}
// The young tip of a frond, still rolled up.
fn crozier_at(end:vec3f,a:f32,t:f32) -> vec3f {
    return beyond(end,a,0.029*(1.0-(1.0-t)*cos(8.0*t)),0.029*(1.0-t)*sin(8.0*t));
}

fn tree_fern(phase:f32,tall:bool) {
    let trunk=polar(phase,0.023,select(0.693,0.976,tall));
    new_limb(vec3f(0.0),trunk);
    begin_tube(18u,12u,ink(0x563a28u),BARK);
    for(var j=0u;j<=18u;j++) {
        let t=f32(j)/18.0;
        mark(j,trunk*t,trunk,0.028+0.008*power(t,4.0));
    }
    for(var i=0u;i<122u;i++) {
        flat_ball(beyond(trunk*(f32(i)/122.0),phase+golden(i),0.028,0.0),UP,0.008,0.023,0.693,accent(),4u,5u,FRUIT);
    }
    for(var i=0u;i<3u;i++) {
        let a=phase+f32(i)*TURN;
        let end=beyond(trunk,a,0.07,0.146+0.03*either_way());
        stem(trunk,end,0.008,0.005,accent(),7u);
        begin_tube(18u,10u,accent(),BARK);
        for(var j=0u;j<=18u;j++) {
            let t=f32(j)/18.0;
            mark(j,crozier_at(end,a,t),crozier_at(end,a,min(1.0,t+REACH))-crozier_at(end,a,max(0.0,t-REACH)),0.004);
        }
    }

    let count=count_at(n::COUNT);
    for(var i=0u;i<count;i++) {
        let a=phase+f32(i)*TURN;
        let theta=1.826*(f32(i)+0.5)/f32(count)-0.625;
        let length=select(0.6,0.47,tall)*(0.91+0.14*rand());
        let o=Frond(trunk,a,length*cos(theta),length*sin(theta),0.769*length);
        new_limb(trunk,frond_at(o,1.0));
        begin_tube(17u,5u,accent(),BARK);
        for(var j=0u;j<=17u;j++) {
            let s=f32(j)/17.0;
            mark(j,frond_at(o,s),frond_at(o,min(1.0,s+REACH))-frond_at(o,max(0.0,s-REACH)),0.006-0.0049*s);
        }
        for(var j=0u;j<19u;j++) {
            for(var side=-1.0;side<=1.0;side+=2.0) {pinna(o,(f32(j)+0.48+0.236*side)/19.0,side,tall);}
        }
    }
}
// One of the two halves of a frond at `u` along it. It droops from its own midrib and carries narrow
// pinnules, which shorten towards its tip.
fn pinna(o:Frond,u:f32,side:f32,tall:bool) {
    let foot=frond_at(o,0.201+0.796*u);
    let reach=number(n::WIDTH)*1.05*sqrt(1.0-power(u,1.87))*select(1.36,1.42,tall);
    let d=o.a+side*(1.45-0.62*u*u);
    let along=polar(d,1.0,0.0);
    let across=polar(d+0.5*PI,1.0,0.0);
    hair(foot,foot+along*(0.5*reach)-UP*(0.04*reach),foot+along*reach-UP*(0.26*reach),0.0034,
        mix(base(),accent(),0.45),2u,0.5,BARK);
    let short=1.0-0.55*u*u*u;
    let pairs=max(4.0,floor(13.0*short+0.5));
    for(var k=0u;k<u32(pairs);k++) {
        let v=0.07+0.9*(f32(k)+0.5)/pairs;
        let node=foot+along*(reach*v)+UP*(reach*(0.1*v-0.36*v*v));
        let size=0.0305*power(sin(PI*(0.2+0.74*v)),0.7)*(1.0-0.35*u*u*u);
        for(var w=-1.0;w<=1.0;w+=2.0) {
            let end=node+(across*w+along*0.42)*size-UP*(0.3*size);
            straight_hair(node,end,0.88*reach/pairs,base()*(0.95+0.2*v),0.62,LEAF);
        }
    }
}

fn whole_fern(phase:f32) {
    let count=count_at(n::COUNT);
    for(var i=0u;i<count;i++) {
        let a=phase+f32(i)*TURN;
        let theta=0.056+1.389*(f32(i)+0.5)/f32(count);
        let length=0.796*(0.91+0.14*rand());
        new_limb(vec3f(0.0),polar(a,length*cos(theta),length*sin(theta)));
        strap(vec3f(0.0),polar(a,1.0,0.0),UP,length*cos(theta),length*sin(theta),number(n::WIDTH),base(),0.161,n::BLADE,
            Sway(0.0,0.428*either_way(),vec3f(0.0)));
    }
}

fn grow_tree_ferns() {
    if begin_layout()==0u {return;}
    let phase=TAU*rand();
    let f=count_at(n::FORM);
    if f==SERRATUM {whole_fern(phase);} else {tree_fern(phase,f==TALL);}
    end_layout();
}
