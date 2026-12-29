// Places plants of the spiny thickets of Madagascar: Alluaudia, octopus tree and Pachypodium. After
// ProcThreeTree 2.31.0, nature/thicket.js. See flora/LICENSE-TreeGen.
import package::surface::{PI, UP};
import package::flora_plan_data::{number, rand, Piece, Sample};
import package::flora_plants_plan::{TAU, TURN};
import package::flora_plan_brush::{begin_layout, end_layout, power, count_at};
import package::flora_plan_herb::{ink, polar, either_way, varied, new_limb, stem, next_hoop, on_hoop, herb, Herb, spot,
    BARK, LEAF, FRUIT};
import package::flora_plan_growth::{base, accent, golden, begin_tube, mark, REACH, begin_net, knot, strap, Sway, needle,
    bulb, trumpet, Trumpet, corolla, Corolla};
import package::flora_plan_flesh::{pulp, Pulp};
import package::flora_plan_looks::COBBLE;
import package::flora_plan_values::thicket as n;

// Forms, in the order of plan-thicket.mjs.
const DUMOSA=0u;
const ASCENDENS=1u;
const DIDIEREA=2u;
const BREVICAULE=3u;
const LAMEREI=4u;
const GEAYI=5u;
const RUTENBERGIANUM=6u;
const DENSIFLORUM=8u;
const BARONII=10u;

fn bone() -> vec3f {return ink(0xc2ae93u);}

// Small leaves ------------------------------------------------------------------------------

// The number of this surface in `flora_plan_own`.
const SCRUB_LEAF=152u;

// A small leaf of two squares. `tip` is its width at the end as a share of `width`, and `lift`
// how far the end bends up.
fn scrub_leaf(at:vec3f,dir:vec3f,across:vec3f,length:f32,width:f32,tip:f32,lift:f32,colour:vec3f) {
    herb(SCRUB_LEAF,2u,1u,LEAF,Herb(vec4f(at,length),vec4f(dir,width),vec4f(across,tip),vec4f(lift,0.0,0.0,0.0),colour,
        vec3f(0.0),0.0));
}
fn scrub_leaf_sample(q:Piece,row:u32,column:u32) -> Sample {
    let at=spot(q,row,column);
    var widths=array<f32,3>(0.35,1.0,q.c.w);
    let pos=q.a.xyz+q.b.xyz*(q.a.w*at.t)+q.c.xyz*((at.u-0.5)*q.b.w*widths[row])+UP*(q.d.x*at.t*at.t);
    return Sample(pos,vec2f(at.u,at.t),q.colour*(0.85+0.3*at.t));
}

// Alluaudia dumosa --------------------------------------------------------------------------

// A rod whose forks are still to be drawn. `forks` is how many it has, and `fork` the next one.
struct Rod {at:vec3f, dir:vec3f, side:vec3f, length:f32, r:f32, depth:u32, forks:u32, spin:f32, fork:u32}

fn rod_at(o:Rod,t:f32) -> vec3f {
    return o.at+o.dir*(o.length*t)+o.side*(o.length*sin(PI*t))+UP*(0.12*o.length*t*t);
}
fn rod(phase:f32,at:vec3f,dir:vec3f,length:f32,r:f32,depth:u32) -> Rod {
    let side=polar(phase+r*5000.0,0.14*either_way(),0.0);
    var o=Rod(at,dir,side,length,r,depth,0u,0.0,0u);
    let grey=mix(base(),ink(0x9a8f7cu),0.45);
    let c=varied(select(mix(grey,accent(),0.25),grey,depth>0u),0.3);
    let rows=select(select(8u,5u,depth>0u),7u,depth>2u);
    let cols=select(6u,9u,depth>2u);
    begin_net(rows,cols,select(FRUIT,BARK,depth>1u),true);
    for(var j=0u;j<=rows;j++) {
        let t=f32(j)/f32(rows);
        next_hoop(j,rod_at(o,t),rod_at(o,min(1.0,t+REACH))-rod_at(o,max(0.0,t-REACH)));
        let blunt=select(1.0-0.6*max(0.0,(t-0.86)/0.14),1.0,depth>0u);
        for(var k=0u;k<cols;k++) {
            let a=TAU*f32(k)/f32(cols);
            knot(on_hoop(a,r*(1.0-0.22*t)*blunt),c*(0.95+0.09*cos(3.0*a+24.0*t)));
        }
    }

    // Short scattered spines, and on the last rods a few leaves.
    if depth<3u {
        for(var i=0u;i<22u;i++) {
            let t=(f32(i)+rand())/11.5;
            if t>0.96 {continue;}
            let out=normalize(polar(f32(i)*TURN,1.0,0.25));
            needle(rod_at(o,t)+out*(0.75*r),out,0.014,0.0055,bone());
            if depth==0u && i%2u==1u {
                needle(rod_at(o,t)+out*(0.8*r),normalize(out+UP*0.8),0.017,0.013,accent());
            }
        }
    }
    if depth==0u {return o;}
    o.forks=select(2u,3u,depth>1u);
    o.spin=rand()*TAU;
    return o;
}
const MOST_RODS=5u;
fn rods(phase:f32) {
    new_limb(vec3f(0.0),UP);
    var open:array<Rod,MOST_RODS>;
    open[0]=rod(phase,vec3f(0.0),normalize(UP+polar(phase,0.06,0.0)),0.17,0.034,4u);
    var deep=1u;
    while deep>0u {
        let o=open[deep-1u];
        if o.fork==o.forks {deep--; continue;}
        open[deep-1u].fork++;

        let a=o.spin+f32(o.fork)*TAU/f32(o.forks)+0.5*either_way();
        var out=o.dir+polar(a,select(0.5,0.62,o.depth>3u),0.0);
        out.y=max(out.y,0.72);
        var joint=1.0;
        if o.fork>0u {joint=0.98-0.2*rand();}
        let length=o.length*select(0.95,1.05,o.depth==4u)*(0.82+0.3*rand());
        open[deep]=rod(phase,rod_at(o,joint),normalize(out),length,o.r*select(0.78,0.7,o.fork>0u),o.depth-1u);
        deep++;
    }
}

// Alluaudia ascendens and the octopus tree --------------------------------------------------

struct Arm {start:vec3f, a:f32, reach:f32, top:f32, sway:f32, r:f32, octopus:bool}
fn trunk_at(phase:f32,fork:f32,t:f32) -> vec3f {return polar(phase,0.012*sin(4.0*t),fork*t);}
fn arm_at(o:Arm,t:f32) -> vec3f {
    let out=select(sin(1.35*t),1.25*sin(1.9*t)-0.18*t*t,o.octopus);
    let rise=select(t,power(t,1.25),o.octopus);
    return o.start+polar(o.a,o.reach*out,o.top*rise)+polar(o.a+0.5*PI,o.sway*sin(4.4*t),0.0);
}
fn arm_radius(o:Arm,t:f32) -> f32 {return o.r*(1.15-0.5*t)*sqrt(max(0.01,1.0-power(t,24.0)));}

fn spiny_tree(phase:f32,octopus:bool) {
    let arms=count_at(n::COUNT)*select(2u,1u,octopus);
    let bark=mix(base(),ink(0xa39584u),0.5);
    let fork=select(0.33,0.17,octopus);
    let thick=select(0.024,0.05,octopus);
    new_limb(vec3f(0.0),trunk_at(phase,fork,1.0));
    begin_tube(9u,12u,bark,BARK);
    for(var j=0u;j<=9u;j++) {
        let t=f32(j)/9.0;
        mark(j,trunk_at(phase,fork,t),trunk_at(phase,fork,min(1.0,t+REACH))-trunk_at(phase,fork,max(0.0,t-REACH)),
            thick*(1.05-0.2*t+0.35*power(1.0-t,6.0)));
    }
    for(var i=0u;i<arms;i++) {
        let share=f32(i)/f32(arms);
        let q=sqrt((f32(i)+0.3)/f32(arms));
        var o:Arm;
        o.octopus=octopus;
        o.a=phase+TURN*f32(i);
        o.start=trunk_at(phase,fork,1.0-select(0.55,0.4,octopus)*share);
        o.reach=number(n::WIDTH)*select(0.12+0.72*q,0.35+0.75*q,octopus);
        let uneven=either_way();
        o.top=select((1.0-o.start.y)*(1.0-0.24*q+0.07*uneven),(0.98-o.start.y)*(1.0-0.45*q+0.24*uneven),octopus);
        o.sway=select(0.02,0.07,octopus)*either_way();
        o.r=select(0.0125,0.023,octopus)*(1.0+0.15*either_way());
        spiny_arm(o,bark);
    }
}
fn spiny_arm(o:Arm,bark:vec3f) {
    let octopus=o.octopus;
    new_limb(o.start,arm_at(o,1.0));
    let rows=select(11u,16u,octopus);
    let cols=select(6u,7u,octopus);
    begin_net(rows,cols,BARK,true);
    for(var j=0u;j<=rows;j++) {
        let t=f32(j)/f32(rows);
        next_hoop(j,arm_at(o,t),arm_at(o,min(1.0,t+REACH))-arm_at(o,max(0.0,t-REACH)));
        for(var k=0u;k<cols;k++) {
            let a=TAU*f32(k)/f32(cols);
            knot(on_hoop(a,arm_radius(o,t)),bark*(0.92+0.1*cos(5.0*a)));
        }
    }

    let leaves=select(300u,660u,octopus);
    for(var j=0u;j<leaves;j++) {
        let t=select(0.12,0.16,octopus)+select(0.88,0.84,octopus)*(f32(j)+rand())/f32(leaves);
        let z=select(f32(j%5u)*1.257+0.35*t,golden(j),octopus);
        let out=polar(z,1.0,0.0);
        let at=arm_at(o,min(1.0,t))+out*(0.8*arm_radius(o,min(0.97,t)));
        var lift=0.9;
        var length=0.017;
        if octopus {
            lift=0.15+0.9*rand()+20.0*max(0.0,t-0.9);
            length=0.044+0.022*rand();
        }
        if j%select(3u,4u,octopus)==0u {
            needle(at,normalize(out+UP*(0.2*either_way())),select(0.012,0.03,octopus),0.004,bone());
            if t<0.24 {continue;}
        }
        scrub_leaf(at,normalize(out+UP*lift),polar(z+0.5*PI,1.0,0.0),length,select(0.0145,0.0062,octopus),
            select(0.55,0.1,octopus),select(0.0,0.006,octopus),varied(accent(),0.45));
    }
}

// Pachypodium brevicaule --------------------------------------------------------------------

// The mass that all its knobs sit on.
fn dome_at(a:f32,t:f32) -> vec3f {
    let q=0.5*PI*t;
    return polar(a,sin(q)*(1.0+0.07*cos(3.0*a+1.0)+0.04*cos(5.0*a)),0.5*cos(q));
}
fn cobble(phase:f32) {
    let grey=ink(0xc2bfb4u);
    new_limb(vec3f(0.0),0.5*UP);
    begin_net(9u,22u,FRUIT,true);
    for(var j=0u;j<=9u;j++) {
        for(var k=0u;k<22u;k++) {knot(dome_at(TAU*f32(k)/22.0,max(0.01,f32(j)/9.0)),grey*0.5);}
    }
    for(var i=0u;i<40u;i++) {
        let k=f32(i);
        let t=select(0.02,power((k+0.3)/40.0,0.62),i>0u);
        let a=phase+k*TURN;
        let at=dome_at(a,t);
        let out=normalize(vec3f(at.x,max(0.1,1.7*at.y),at.z));
        let r=(0.25-0.045*t)*(0.86+0.3*rand());
        bulb(at-out*(0.18*r),out,r,0.86*r,varied(grey,0.25),11u,16u,FRUIT,COBBLE,vec3f(k,0.0,0.0));
        let top=at+out*(0.66*r);
        if t<0.93 {
            for(var j=0u;j<3u;j++) {
                let dir=normalize(polar(f32(j)*2.1+k,0.9,0.0)+out*0.8);
                pulp(top,dir,out,base(),Pulp(0.1+0.03*rand(),0.034,0.007,0.0,vec3f(0.0),vec3f(0.0)),n::TUFT);
            }
        }
        if i%6u!=1u || t>0.8 {continue;}
        let lean=normalize(out+UP*0.7);
        let tip=top+lean*0.16;
        stem(top,tip,0.008,0.011,mix(base(),accent(),0.4),6u);
        corolla(tip,normalize(lean+polar(k,0.35,0.0)),0.12,accent(),Corolla(5.0,1u,0.18,0.62,0.0,accent()*0.72,phase),
            n::PETAL);
    }
}

// The other pachypodiums --------------------------------------------------------------------

// The trunk, or a branch from `foot` at the angle `a`.
struct Bole {branch:bool, foot:vec3f, a:f32, out:f32, high:f32}
fn bole_at(o:Bole,t:f32) -> vec3f {
    if o.branch {return o.foot+polar(o.a,o.out*(0.72*t+0.28*sin(0.72*PI*t)),o.high*t);}
    let bow=sin(PI*t);
    return polar(o.a,o.out*bow*bow,o.high*t);
}
fn prickles(phase:f32,o:Bole,size:f32,count:u32) {
    for(var i=0u;i<count;i++) {
        let t=0.068+0.91*f32(i)/f32(count);
        let angle=phase+f32(i)*TURN;
        let at=bole_at(o,t)+polar(angle,size*(1.0-0.38*t),0.0);
        for(var s=-1.0;s<=1.0;s+=2.0) {stem(at,at+polar(angle+s*0.41,0.024,0.015),0.0048,0.00018,bone(),4u);}
    }
}

fn pachypodium(phase:f32,f:u32) {
    let column=f==GEAYI;
    let tall=column || f==LAMEREI || f==RUTENBERGIANUM;
    let red=f==BARONII;
    let swollen=!tall && !red;
    var grey=ink(0x978d7au);
    var high=0.241;
    var radius=0.241;
    if column {grey=ink(0xa09186u); high=0.91; radius=0.057;}
    else if tall {high=0.57; radius=0.076;}
    else if red {grey=ink(0x918168u); high=0.327; radius=0.096;}
    let pale=ink(0xc5beb0u);
    let trunk=Bole(false,vec3f(0.0),phase,select(0.0,0.025,tall),high);
    new_limb(vec3f(0.0),bole_at(trunk,1.0));
    if swollen {
        // A smooth flask that is widest near the soil and runs into the branches.
        begin_net(18u,22u,FRUIT,true);
        for(var j=0u;j<=18u;j++) {
            let t=f32(j)/18.0;
            next_hoop(j,UP*(high*1.06*t),UP);
            let r=radius*(0.52+0.56*sin(PI*(0.12+0.72*t))-0.12*t)*sqrt(max(0.001,1.0-power(t,6.0)));
            for(var k=0u;k<22u;k++) {
                let a=TAU*f32(k)/22.0;
                let lumps=(0.09*cos(3.0*a+1.5*t+phase)+0.05*cos(5.0*a-3.0*t))*(0.4+0.6*sin(PI*t));
                knot(on_hoop(a,r*(1.0+lumps)),mix(grey,pale,0.45*t)*(0.86+0.16*t+0.03*cos(4.0*a)));
            }
        }
    } else {
        begin_net(22u,17u,BARK,true);
        for(var j=0u;j<=22u;j++) {
            let t=f32(j)/22.0;
            next_hoop(j,bole_at(trunk,t),bole_at(trunk,min(1.0,t+REACH))-bole_at(trunk,max(0.0,t-REACH)));
            let r=radius*(1.1-0.51*t+0.157*sin(PI*t)-0.58*power(t,12.0));
            for(var k=0u;k<17u;k++) {
                let a=TAU*f32(k)/17.0;
                knot(on_hoop(a,r*(1.0+0.05*cos(6.0*a+2.0*t)+0.012*sin(5.0*a+39.0*t))),grey*(0.78+0.26*t));
            }
        }
        prickles(phase,trunk,radius,select(57u,123u,tall));
    }

    for(var i=0u;i<count_at(n::COUNT);i++) {
        let q=(f32(i)+0.15)/number(n::COUNT);
        var o=Bole(true,bole_at(trunk,0.975-0.41*q),phase+TURN*f32(i),0.0,0.031);
        if !column {
            o.out=number(n::WIDTH)*(0.17+0.841*power(q,0.59));
            o.high=select(0.382,0.534,f==DENSIFLORUM)*(1.0-0.67*q+0.22*either_way());
        }
        let end=bole_at(o,1.0);
        new_limb(o.foot,end);
        let r=select(select(0.053,0.027,red),0.033,tall);
        begin_tube(14u,8u,select(grey,mix(grey,pale,0.3),swollen),FRUIT);
        for(var j=0u;j<=14u;j++) {
            let t=f32(j)/14.0;
            let foot=select(0.0,1.1*power(1.0-t,5.0),swollen);
            mark(j,bole_at(o,t),bole_at(o,min(1.0,t+REACH))-bole_at(o,max(0.0,t-REACH)),
                r*(1.3-0.72*t+foot+0.02*sin(44.0*t)));
        }
        prickles(phase,o,r,select(19u,37u,tall));
        crown(o.a,end,f,column,tall);
        if !column && (red || i%3u!=1u) {blossoms(o.a,end,f,tall,swollen);}
    }
}
// The leaves at the end of a branch.
fn crown(a:f32,end:vec3f,f:u32,column:bool,tall:bool) {
    var leaves=11u;
    if column {leaves=48u;} else if tall {leaves=26u;} else if f==DENSIFLORUM {leaves=7u;}
    var width=0.179;
    if column {width=0.052;} else if tall {width=0.096;} else if f==BARONII {width=0.24;}
    let vein=select(bone(),ink(0xc9967du),column);
    for(var j=0u;j<leaves;j++) {
        let span=select(0.117,0.17,tall)*(1.0+0.24*either_way());
        let tilt=1.85*f32(j)/f32(leaves)-0.51;
        let twist=0.331*either_way();
        strap(end,polar(a+f32(j)*TURN,1.0,0.0),UP,span*cos(tilt),span*sin(tilt),span*width,base(),0.19*span,n::LEAF,
            Sway(0.0,twist,vein));
    }
}
// Narrow tubes that open into five separate, slightly twisted lobes.
fn blossoms(a:f32,end:vec3f,f:u32,tall:bool,swollen:bool) {
    var rise=0.076;
    if f==BARONII {rise=0.252;} else if swollen {rise=0.293+0.11*either_way();}
    let spike=end+polar(a+0.512,0.069,rise);
    stem(end,spike,0.007,0.004,base(),7u);
    let throat=select(accent()*0.7,ink(0xfff4d4u),f==BARONII);
    for(var j=0u;j<select(4u,3u,tall);j++) {
        let dir=normalize(polar(a+f32(j)*TURN,0.83,0.66));
        let tint=mix(accent(),base(),0.15);
        trumpet(spike,dir,select(0.06,0.076,swollen),0.0125,tint,Trumpet(1.1,5.0,0.0,4u,6u,0.0,tint));
        corolla(spike+dir*select(0.052,0.07,swollen),dir,select(0.047,0.044,tall),accent(),
            Corolla(5.0,1u,0.22,0.62,0.0,throat,f32(j)),n::PETAL);
    }
}

fn grow_thicket() {
    if begin_layout()==0u {return;}
    let phase=TAU*rand();
    let f=count_at(n::FORM);
    switch f {
        case DUMOSA:{rods(phase);}
        case ASCENDENS,DIDIEREA:{spiny_tree(phase,f==DIDIEREA);}
        case BREVICAULE:{cobble(phase);}
        default:{pachypodium(phase,f);}
    }
    end_layout();
}
