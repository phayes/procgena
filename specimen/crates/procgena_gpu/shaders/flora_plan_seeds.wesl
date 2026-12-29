// The heads of the meadow grasses: a curved axis with branches at its nodes, and spikelets along
// each branch, or a dense cylinder, or a round burr. After ProcThreeTree 2.31.0,
// plants/seed-heads.js. See flora/LICENSE-TreeGen.
//
// This draws random numbers in the same order as ProcThreeTree, so that equal seeds give equal
// plants. flora/tools/plan-swards.mjs has the numbers of each species. Spikelets, awns and hairs
// are in metres there, so they are life size on a plant of any height.
import package::surface::{PI, UP, unit};
import package::flora_plan_data::{number, colour_at, rand, vary, around};
import package::flora_plants_plan::{straight as rod, TAU, TURN, FLOWER, FLOWER_STALK};
import package::flora_plan_brush::{bead, count_at, on, power, turned};
import package::flora_plan_grass::{strip2, strip3, strip4};
import package::flora_plan_values::sward as n;

struct Head {
    base:vec3f, axis:vec3f,
    // The way it nods, which is level.
    side:vec3f,
    length:f32, colour:vec3f, stem:vec3f,
}
// Kinds of heads and of spikelets, and outlines of heads, in the order of plan-swards.mjs.
const CYLINDER=2u;
const BURR=3u;
const SCALES=1u;
const PRESSED=2u;
const SOLID=3u;
const SPINDLE=1u;
const EVEN=2u;

var<private> head:Head;
// Fractions of the height of the plant for a metre, and for half the width of a branch.
var<private> metres:f32;
var<private> thin:f32;
var<private> seed:vec3f;
var<private> silk:vec3f;
var<private> awn_colour:vec3f;

// A point of the axis, from 0 at its foot to 1 at its tip.
fn axis_at(t:f32) -> vec3f {
    let nod=number(n::NOD);
    return head.base+head.axis*(head.length*t*(1.0-0.3*nod*t))+head.side*(0.72*head.length*nod*t*t)
        -UP*(0.62*head.length*nod*t*t*t);
}
// A random direction across `dir`.
fn beside(dir:vec3f) -> vec3f {return around(dir,TAU*rand());}
fn hair(at:vec3f,dir:vec3f,length:f32,width:f32,colour:vec3f) {
    strip2(at,at+dir*length,width*metres,0.2*width*metres,beside(dir),colour,FLOWER);
}

// Spikelets --------------------------------------------------------------------------------

// Two rows of keeled scales, folded over a shared flat midline.
fn grow_scales(at:vec3f,dir:vec3f,length:f32,width:f32,colour:vec3f) {
    let across=beside(dir);
    let face=cross(across,dir);
    let heart=on(n::HEART);
    let count=count_at(n::SCALES);
    for(var j=0u;j<count;j++) {
        let t=f32(j)/f32(count);
        let root=at+dir*(0.78*length*t);
        let broad=select(0.62+0.8*t*(1.0-t)-0.25*t,1.0-0.55*t,heart);
        for(var side=0u;side<2u;side++) {
            let reach=across*(select(-1.0,1.0,side==1u)*width*broad);
            let end=root+reach*select(0.86,0.42,heart)+dir*(length*select(0.42,0.4,heart));
            strip3(root+face*(0.12*width*(1.0-t)),root+reach+dir*(0.16*length),end,
                0.2*width,0.52*width*broad,0.08*width,across,colour*(0.78+0.34*f32((j+side)%2u)),FLOWER);
        }
    }
}

fn grow_hairs(at:vec3f,dir:vec3f,length:f32) {
    for(var j=0u;j<count_at(n::HAIRS);j++) {
        let ray=around(dir,f32(j)*TURN+6.0*rand());
        let lean=unit(dir+ray*(0.35+0.3*rand()));
        let long=number(n::HAIR_LENGTH)*metres*vary(1.2);
        hair(at+dir*(0.12*length),lean,long,number(n::HAIR_WIDTH),silk);
    }
}

// Long bristles at the tip, which can bend once, and stream to one side.
fn grow_awns(tip:vec3f,dir:vec3f) {
    let count=count_at(n::AWNS);
    if count==0u {return;}
    let knee=number(n::KNEE);
    let stream=number(n::STREAM);
    let bent=knee>0.0;
    let width=number(n::AWN_WIDTH)*metres;
    let start=6.0*rand();
    for(var j=0u;j<count;j++) {
        let ray=around(dir,start+f32(j)*TAU/f32(count));
        let lean=unit(dir+ray*(number(n::FLARE)*vary(1.0)));
        let reach=number(n::AWN_LENGTH)*metres*vary(1.0);
        let elbow=tip+lean*(reach*select(0.5,0.38,bent));
        let end=elbow+unit(lean+ray*knee+head.side*stream)*(reach*select(0.5,0.62,bent));
        let across=beside(lean);
        if bent || stream!=0.0 {
            strip3(tip,elbow,end,width,0.8*width,0.2*width,across,awn_colour,FLOWER);
        } else {
            strip2(tip,end,width,0.2*width,across,awn_colour,FLOWER);
        }
    }
}

fn grow_spikelet(at:vec3f,dir:vec3f) {
    let length=number(n::SPIKE_LENGTH)*metres*(0.85+0.3*rand());
    let width=number(n::SPIKE_WIDTH)*metres;
    let colour=seed*vary(1.4);
    let tip=at+dir*length;
    switch count_at(n::BODY) {
        case SCALES:{grow_scales(at,dir,length,width,colour);}
        // Pressed rows overlap, so that only the pointed half of each spikelet shows.
        case PRESSED:{rod(at+dir*(0.1*length),tip,width,0.14*width,colour,3u,FLOWER);}
        case SOLID:{
            let middle=at+dir*(0.4*length);
            rod(at,middle,0.3*width,width,0.86*colour,3u,FLOWER);
            rod(middle,tip,width,0.12*width,colour,3u,FLOWER);
        }
        default:{
            strip3(at,at+dir*(0.45*length),tip,0.25*width,width,0.12*width,beside(dir),colour,FLOWER);
        }
    }
    grow_hairs(at,dir,length);
    grow_awns(tip,dir);
}

// Branches ---------------------------------------------------------------------------------

struct Branch {node:vec3f, way:vec3f, reach:f32, spin:f32}
fn branch_at(b:Branch,u:f32) -> vec3f {
    return b.node+b.way*(b.reach*u)-UP*(0.6*b.reach*number(n::SAG)*u*u);
}

// Half the width of the head at `t`, as a fraction of the longest branch.
fn swell(t:f32) -> f32 {
    let taper=number(n::TAPER);
    switch count_at(n::OUTLINE) {
        case SPINDLE:{return power(sin(PI*(0.16+0.76*t)),0.8)*(1.0-taper*t);}
        case EVEN:{return 1.0-taper*power(t,6.0);}
        default:{return 1.0-taper*t;}
    }
}

fn grow_branch_line(b:Branch,flat:vec3f) {
    let colour=select(head.stem,seed,number(n::GLOW)>0.0);
    let foot=vec4f(b.node,thin);
    let tip=vec4f(branch_at(b,1.0),0.45*thin);
    if abs(number(n::SAG))<=0.1 {
        strip2(foot.xyz,tip.xyz,foot.w,tip.w,flat,colour,FLOWER_STALK);
    } else if count_at(n::BENDS)==2u || b.reach*number(n::TALL)<0.12 {
        strip3(foot.xyz,branch_at(b,0.5),tip.xyz,foot.w,0.725*thin,tip.w,flat,colour,FLOWER_STALK);
    } else {
        strip4(foot,vec4f(branch_at(b,0.33),(1.0-0.55/3.0)*thin),vec4f(branch_at(b,0.67),(1.0-1.1/3.0)*thin),tip,
            3u,flat,colour,FLOWER_STALK);
    }
}

// The spikelet `g` of a branch.
fn grow_grain(b:Branch,g:u32,across:vec3f) {
    let grains=count_at(n::GRAINS);
    let first=number(n::FROM);
    var u=1.0;
    if grains>1u {u=first+(1.0-first)*f32(g+1u)/f32(grains);}
    var at=branch_at(b,u);
    let along=unit(b.way-UP*(1.2*number(n::SAG)*u));

    var dir:vec3f;
    if on(n::COMB) {
        // A row that hangs below the branch.
        let under=-unit(UP-b.way*b.way.y);
        dir=along*0.55+under*number(n::COMB)+across*select(0.16,-0.16,g%2u==0u);
    } else if on(n::RANKS) {
        dir=along+around(along,f32(g)*2.09+b.spin)*number(n::RANKS);
    } else {
        let ray=around(along,f32(g)*TURN+6.0*rand());
        dir=along+ray*(number(n::LOOSE)*(0.5+rand()));
        if on(n::TWIG) {
            if !on(n::BODY) && !on(n::AWNS) && !on(n::HAIRS) && !on(n::HANG) {
                grow_fine_grain(b,at,unit(dir),u);
                return;
            }
            let twig=unit(along+around(along,f32(g)*TURN+2.0*rand())*0.8);
            let stalk=b.reach*number(n::TWIG)*(1.25-0.8*u)*vary(1.0);
            strip2(at,at+twig*stalk,0.55*thin,0.4*thin,beside(twig),head.stem,FLOWER_STALK);
            at+=twig*stalk;
        }
    }
    grow_spikelet(at,unit(dir-UP*number(n::HANG)));
}
// On the finest heads a spikelet and its stalk share one ribbon.
fn grow_fine_grain(b:Branch,at:vec3f,dir:vec3f,u:f32) {
    let stalk=b.reach*number(n::TWIG)*(1.25-0.8*u)*vary(1.0);
    let size=number(n::SPIKE_LENGTH)*metres*vary(1.0);
    let width=number(n::SPIKE_WIDTH)*metres;
    let across=beside(dir);
    strip3(at,at+dir*(stalk+0.4*size),at+dir*(stalk+size),0.5*thin,width,0.15*width,across,seed*vary(1.4),FLOWER);
}

fn grow_branch(i:u32,k:u32,t:f32,ahead:vec3f) {
    let whorl=number(n::WHORL);
    var spin:f32;
    var ray:vec3f;
    if on(n::ALTERNATE) {
        spin=f32(i)*PI;
        ray=unit(cross(head.side,UP)*select(-1.0,1.0,i%2u==1u)+head.side*0.3);
    } else {
        spin=f32(i)*TURN+f32(k)*TAU/whorl+0.7*(rand()-0.5);
        ray=around(head.axis,spin);
    }
    if on(n::ONE_SIDED) {ray=unit(mix(ray,head.side,number(n::ONE_SIDED)));}

    let angle=mix(number(n::OPEN),number(n::CLOSE),t)*vary(0.7);
    let reach=head.length*number(n::REACH)*swell(t)*vary(0.9);
    let b=Branch(axis_at(t),unit(ahead*cos(angle)+ray*sin(angle)),reach,spin);
    var across=cross(b.way,ray);
    if dot(across,across)<1e-6 {across=beside(b.way);}
    across=unit(across);

    // A ribbon that is turned at random never shows its edge on one side only.
    grow_branch_line(b,turned(across,b.way,PI*rand()));
    for(var g=0u;g<count_at(n::GRAINS);g++) {grow_grain(b,g,across);}
}

fn grow_branched() {
    let first=number(n::FIRST);
    let last=number(n::LAST);
    if last>0.0 {
        let steps=select(3u,6u,number(n::NOD)>0.2);
        for(var j=0u;j<steps;j++) {
            let a=f32(j)/f32(steps);
            let b=f32(j+1u)/f32(steps);
            rod(axis_at(last*a),axis_at(last*b),thin*(1.5-0.8*a),thin*(1.5-0.8*b),head.stem,3u,FLOWER_STALK);
        }
    }
    let nodes=count_at(n::NODES);
    for(var i=0u;i<nodes;i++) {
        var t=last;
        var ahead=head.axis;
        if nodes>1u {
            t=mix(first,last,f32(i)/f32(nodes-1u));
            ahead=unit(axis_at(min(1.0,t)+0.02)-axis_at(min(1.0,t)-0.02));
        }
        for(var k=0u;k<count_at(n::WHORL);k++) {grow_branch(i,k,t,ahead);}
    }
}

// Dense heads ------------------------------------------------------------------------------

// Long bracts all around a small middle.
fn grow_burr() {
    let heart=head.base+head.axis*(0.4*head.length);
    rod(head.base,heart,thin,thin,head.stem,4u,FLOWER_STALK);
    bead(heart,head.axis,0.1*head.length,0.1*head.length,seed,5u,3u);
    let count=count_at(n::BURR);
    for(var j=0u;j<count;j++) {
        let z=1.0-2.0*(f32(j)+0.5)/f32(count);
        let ray=around(head.axis,f32(j)*TURN)*sqrt(1.0-z*z)+head.axis*z;
        let reach=0.62*head.length*vary(1.2);
        let flat=beside(ray);
        strip3(heart,heart+ray*(0.3*reach),heart+ray*reach,0.8*thin,thin,0.16*thin,flat,seed*vary(1.0),FLOWER);
    }
}

// The radius of a cylinder.
fn cylinder_width(t:f32) -> f32 {
    let wide=number(n::CYLINDER)*metres;
    if on(n::STOUT) {return wide*power(sin(PI*(0.13+0.77*t)),0.6);}
    return wide*min(1.0,min(0.55+4.0*t,0.35+3.2*(1.0-t)));
}
// A solid core of packed spikelets under a coat of bristles.
fn grow_cylinder() {
    for(var j=0u;j<7u;j++) {
        let a=f32(j)/7.0;
        let b=f32(j+1u)/7.0;
        rod(axis_at(a),axis_at(b),0.86*cylinder_width(a),0.86*cylinder_width(b),seed*number(n::CORE_LIGHT),7u,FLOWER);
    }
    let scale=number(n::SCALE);
    let flat=scale>0.0;
    let rows=number(n::ROWS);
    let size=select(1.0,scale,flat)*number(n::CYLINDER)*metres*0.62*sqrt(170.0/rows);
    for(var j=0u;j<u32(rows);j++) {
        let t=(f32(j)+0.5)/rows;
        let a=f32(j)*TURN;
        let ray=around(head.axis,a);
        let grain=axis_at(t)+ray*(0.8*cylinder_width(t));
        let dir=unit(head.axis+ray*0.75);
        let across=around(head.axis,a+0.5*PI);
        let colour=seed*vary(1.5);
        if flat {
            strip2(grain,grain+dir*(1.5*size),0.5*size,0.06*size,across,colour,FLOWER);
        } else {
            strip3(grain,grain+dir*(0.7*size),grain+dir*(1.5*size),0.2*size,0.42*size,0.06*size,across,colour,FLOWER);
        }
        for(var k=0u;k<count_at(n::BRISTLES);k++) {
            let lean=unit(head.axis+around(head.axis,a+f32(k)-0.5)*(0.9+0.3*rand()));
            let long=number(n::BRISTLE_LENGTH)*metres*vary(1.0);
            hair(grain,lean,long,number(n::BRISTLE_WIDTH),silk);
        }
    }
}

// Places the head `h` of seed. `limb` is its stem.
fn grow_seeds(h:Head) {
    head=h;
    metres=1.0/number(n::TALL);
    thin=number(n::LINE)*metres;

    let cream=colour_at(n::CREAM);
    let dark=number(n::DARK);
    let glow=number(n::GLOW);
    seed=mix(h.colour,cream,number(n::PALE))*((1.0-0.5*dark)*select(1.0,glow,glow>0.0));
    silk=mix(seed,cream,0.42);
    awn_colour=mix(seed,cream,0.24);
    if dark>0.0 {awn_colour=0.55*seed;}
    if on(n::AWN_TINTED) {awn_colour=colour_at(n::AWN);}

    switch count_at(n::HEAD) {
        case BURR:{grow_burr();}
        case CYLINDER:{grow_cylinder();}
        default:{grow_branched();}
    }
}
