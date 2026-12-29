// Hawkbits and their relatives, with yellow heads of strap-shaped rays, and scabious, with a
// cushion of small florets. Both stand above a rosette of leaves. After ProcThreeTree 2.31.0,
// plants/countries/uk-rosettes.js. See flora/LICENSE-TreeGen.
import package::flora_common::p;
import package::surface::{PI, UP, unit};
import package::flora_plan_data::{word, number, colour_at, rand, vary, around, Piece, Sample};
import package::flora_plan_values::rosettes as n;
import package::flora_plan_own::{LOBED_LEAF, LIGULE, LIGULE_BAND};
import package::flora_plan_brush::{on, count_at, buds, dry, fade, drift, leaf_colour, petal_colour, core_colour, radial, shift,
    turned, flattened, power, CONE, RIBBED, tube, bead, bead_as, blade, blade_twisted, blade_tipped, own, Own, begin_layout,
    begin_stem, end_layout};
import package::flora_plants_plan::{js_round, TAU, TURN};

// A number that the whole plant shares.
var<private> phase:f32;

fn stalk_colour() -> vec3f {return mix(leaf_colour(),colour_at(n::STALK),0.32);}

// A leaf of the rosette, or one of those on the stem with `upper`.
fn foliage(base:vec3f,angle:f32,length:f32,rise:f32,upper:bool) {
    let width=number(n::BLADE_WIDTH)*length/number(n::BLADE_LENGTH);
    let colour=leaf_colour()*vary(0.53);
    if on(select(n::PLAIN_ROSETTE,n::PLAIN_STEM,upper)) {
        blade_twisted(base,UP,radial(angle),length,width,rise,length*select(0.12,0.23,on(n::GOAT)),colour,
            word(select(n::LEAF,n::STEM_LEAF,upper)),0.57*sin(angle));
        return;
    }
    let sheet=Own(vec4f(base,length),vec4f(angle,width,rise,0.0),vec4f(0.0),vec4f(0.0),colour,vec3f(0.0),0.0);
    let rows=count_at(n::LOBE_ROWS);
    own(LOBED_LEAF,rows,6u,false,sheet);
    if !on(n::HAIRY) {return;}
    for(var j=1u;j<=rows;j+=2u) {
        for(var i=1u;i<=6u;i+=2u) {
            let start=lobed_point(sheet.a,sheet.b,j,i);
            tube(start,shift(start,radial(angle),0.041*width,width*number(n::HAIR)),0.009*width,0.001*width,
                colour_at(n::STRAW),3u);
        }
    }
}

// The head of a scabious.
fn pincushion(base:vec3f,axis:vec3f,r:f32,closed:bool) {
    let devil=on(n::DEVIL);
    let tips=petal_colour();
    let core=core_colour();
    let spread=number(n::CUSHION_WIDTH);
    let depth=number(n::CUSHION_DEPTH);
    let colour=select(select(0.46*tips,stalk_colour(),closed),colour_at(n::DRY_CUSHION),dry());
    let centre=base+axis*(r*select(0.18,0.52,devil));
    bead(centre,axis,r*spread,r*depth,colour,12u,6u);
    for(var j=0.0;j<9.0;j+=1.0) {
        blade(base,axis,around(axis,j*TAU/9.0),0.71*r,0.118*r,-0.15*r,0.08*r,leaf_colour(),word(n::CUSHION_BRACT));
    }

    let count=number(n::COUNT);
    let lobes=number(n::FLORETS);
    for(var j=0.0;j<count;j+=1.0) {
        let dir=around(axis,j*TURN);
        let z=1.0-(j+0.5)/count*select(1.0,1.51,devil);
        let reach=sqrt(max(1.0-z*z,0.0));
        let start=centre+dir*(spread*reach*r)+axis*(depth*z*r);
        let normal=unit(dir*reach+axis*(z*spread/depth));
        // The outermost quarter. A comparison without a division is exact at its edge.
        let rim=!devil && j+0.5>0.75*count;
        let mouth=start+normal*(r*select(0.09,0.146,rim));
        if dry() {
            // A seed with a bristle.
            bead_as(mouth,normal,0.128*r,0.21*r,colour*(0.89+0.29*sin(17.0*j)),7u,4u,CONE);
            tube(mouth,mouth+normal*(0.33*r),0.023*r,0.004*r,colour_at(n::STRAW),3u);
            continue;
        }
        if closed {
            bead_as(mouth,normal,0.128*r,0.135*r,colour*(0.89+0.29*sin(17.0*j)),7u,4u,CONE);
            continue;
        }
        let throat=tips*(0.52+0.13*z+0.16*sin(j*TURN));
        let edge=mix(tips,core,0.09+0.07*cos(13.0*j));
        tube(start,mouth,0.085*r,0.115*r,throat,5u);
        for(var k=0.0;k<lobes;k+=1.0) {
            // The florets around the rim have one long lobe, which points out.
            let petal=turned(flattened(dir,normal),normal,k*TAU/lobes);
            let length=r*select(0.163,select(0.22,0.34,k==0.0),rim);
            blade_tipped(mouth,normal,petal,length,0.097*r,0.62*length,-0.019*r,throat,word(n::FLORET_LOBE),edge);
        }
        let anther=mouth+normal*(r*(0.255+0.08*sin(13.0*j)));
        tube(mouth,anther,0.014*r,0.007*r,core,3u);
        bead(anther,normal,0.027*r,0.045*r,core,4u,2u);
    }
}

// The ball of seeds of a hawkbit, each with a fan of seven bristles.
fn seed_clock(centre:vec3f,axis:vec3f,r:f32) {
    let seeds=number(n::CLOCK_SEEDS);
    let stalk=stalk_colour();
    let straw=colour_at(n::STRAW);
    for(var j=0.0;j<seeds;j+=1.0) {
        let z=1.0-1.61*(j+0.5)/seeds;
        let dir=around(axis,TURN*j)*sqrt(1.0-z*z)+axis*z;
        let seed=centre+dir*((0.54+0.039*sin(7.0*j))*r);
        tube(centre,seed,0.021*r,0.01*r,stalk,3u);
        for(var k=0.0;k<7.0;k+=1.0) {
            tube(seed,seed+dir*(0.39*r)+around(dir,k*TAU/7.0)*(0.23*r),0.012*r,0.006*r,straw,3u);
        }
    }
}

// The head of a hawkbit: three rings of rays.
fn ray_head(base:vec3f,axis:vec3f,r:f32,closed:bool) {
    let goat=on(n::GOAT);
    let leaf=leaf_colour();
    let tips=petal_colour();
    let core=core_colour();
    let stalk=stalk_colour();
    let centre=base+axis*(0.47*r);
    bead_as(base+axis*(0.26*r),axis,0.27*r,0.33*r,leaf,9u,5u,RIBBED);
    let bracts=number(n::BRACTS);
    for(var j=0.0;j<bracts;j+=1.0) {
        let reach=select(select(0.37,1.36,goat),0.16,closed);
        let rise=select(select(0.62,0.33,goat),select(1.0,1.79,goat),closed);
        blade_tipped(base,axis,around(axis,j*TAU/bracts),r*reach,r*select(0.084,0.138,goat),r*rise,-0.13*r,stalk,
            word(n::BRACT),leaf);
    }
    if dry() {
        seed_clock(centre,axis,r*number(n::CLOCK_WIDTH));
        return;
    }
    if closed {
        bead_as(centre,axis,0.19*r,r*select(0.39,0.61,goat),stalk,9u,6u,CONE);
        return;
    }

    bead(centre,axis,0.21*r,0.21*r,core,10u,4u);
    for(var j=0.0;j<19.0;j+=1.0) {
        let floret=centre+around(axis,j*TURN)*(0.041*r*sqrt(j));
        bead_as(floret+axis*((0.29-0.004*j)*r),axis,0.043*r,0.161*r,core,5u,3u,CONE);
    }
    for(var ring=0.0;ring<3.0;ring+=1.0) {
        let rays=js_round(number(n::COUNT)*(1.0-0.23*ring));
        for(var j=0.0;j<rays;j+=1.0) {
            let flutter=sin(j*TURN+5.0*ring+phase);
            let dir=around(axis,(j+0.39*ring+0.087*flutter)*TAU/rays);
            let length=r*(1.0-0.27*ring+0.079*flutter);
            let rise=r*(0.16+0.16*ring+0.126*sin(13.0*j+phase));
            let width=r*number(n::RAY_WIDTH)*(1.0+0.12*flutter);
            var ray=Own(vec4f(centre,length),vec4f(dir,width),vec4f(axis,rise),vec4f(flutter,r,0.0,0.0),
                tips*(0.96+0.096*flutter),core,0.0);
            own(LIGULE,4u,10u,true,ray);
            if ring==0.0 && on(n::BANDED) {
                ray.colour=colour_at(n::STRIPE);
                own(LIGULE_BAND,4u,2u,true,ray);
            }
            if ring<2.0 {continue;}

            // The style, which forks at its end.
            let style=centre+dir*(0.19*r)+axis*(0.39*r);
            tube(centre,style,0.021*r,0.014*r,core,4u);
            for(var side=-1.0;side<=1.0;side+=2.0) {
                let end=style+cross(dir,axis)*(0.042*side*r)+axis*(0.068*r);
                tube(style,end,0.014*r,0.008*r,tips,3u);
            }
        }
    }
}

// A flower head on a stem, or on a side branch with `lateral`.
fn head(foot:vec3f,a:f32,size:f32,lateral:bool) {
    var base=foot;
    let closed=buds() || (!dry() && lateral && sin(7.0*a)>0.54);
    var axis=unit(UP+radial(a)*(0.21+0.54*rand()));
    if closed && on(n::ROUGH) {
        // The buds of rough hawkbit nod.
        for(var k=1.0;k<=5.0;k+=1.0) {
            let t=0.49*k;
            let bend=shift(foot,radial(a),0.42*size*(1.0-cos(t)),0.42*size*sin(t));
            tube(base,bend,0.0033,0.0033,stalk_colour(),5u);
            base=bend;
        }
        axis=unit(vec3f(axis.x,-0.74,axis.z));
    }
    if on(n::AUTUMN) {tube(base-0.005*UP,base+axis*(0.37*size),0.1*size,0.29*size,stalk_colour(),6u);}
    if on(n::CUSHION) {pincushion(base,axis,size,closed);} else {ray_head(base,axis,size,closed);}
}

struct Stalk {root:vec3f, angle:f32, reach:f32, height:f32, bow:f32}
fn along(s:Stalk,t:f32) -> vec3f {
    var at=s.root+radial(s.angle)*(s.reach*t*select(0.55,0.13,on(n::MOUSE)))+radial(s.angle+1.57)*(s.bow*sin(PI*t));
    at.y=s.height*t;
    at.x+=p.lean*at.y+drift()*t*t;
    return at;
}
fn girth(t:f32) -> f32 {return select(0.0045,0.006,on(n::MOUSE))*(1.0-0.58*t);}

fn grow_rosettes() {
    let count=begin_layout();
    if count==0u {return;}
    let mouse=on(n::MOUSE);
    let goat=on(n::GOAT);
    let cushion=on(n::CUSHION);
    let stalk=stalk_colour();
    let leaf_length=number(n::BLADE_LENGTH);
    let size=number(n::SIZE);
    phase=TAU*rand();
    for(var i=0u;i<count;i++) {
        let a=phase+f32(i)*TURN+0.29*rand();
        let reach=p.spread*sqrt((f32(i)+0.16)/f32(count));
        let root=radial(a)*(reach*select(0.048,0.55,mouse));
        var height=number(n::STATURE);
        if i>0u {height*=0.61+0.29*rand();}
        let s=Stalk(root,a,reach,height,(rand()-0.5)*0.22*p.spread);
        begin_stem(i,along(s,0.0),along(s,1.0));

        // Mouse-ear hawkweed has a rosette at the end of each runner, and others have only one.
        if mouse {tube(vec3f(0.0),root,0.005,0.003,stalk,4u);}
        if i==0u || mouse {
            let leaves=number(n::BASAL);
            for(var j=0.0;j<leaves;j+=1.0) {
                let length=leaf_length*vary(0.51)*(1.0-0.26*j/leaves);
                foliage(root,a+TURN*j,length,length*(0.066+number(n::LIFT)*j/leaves),false);
            }
        }
        for(var j=0u;j<12u;j++) {
            let t=f32(j)/12.0;
            let u=f32(j+1u)/12.0;
            let joint=along(s,t);
            tube(joint,along(s,u),girth(t),girth(u),stalk,6u);
            if j==0u || j>=9u || !(goat || (cushion && j%2u==1u)) {continue;}
            let bearing=a+f32(j)*select(TURN,0.25*PI,cushion);
            let length=leaf_length*(1.0-t)*vary(0.32);
            foliage(joint,bearing,length,length*select(0.38,1.26,goat),true);
            if cushion {foliage(joint,bearing+PI,length,0.53*length,true);}
        }
        head(along(s,1.0),a,size,i>0u);

        let branches=count_at(n::BRANCHES);
        for(var j=0u;j<branches;j++) {
            let t=number(n::BRANCH_START)+0.17*f32(j)+0.06*sin(a);
            let base=along(s,t);
            let angle=a+select(-1.58,1.58,j==0u);
            let dir=radial(angle);
            let span=p.spread*number(n::BRANCH_REACH)*vary(0.32);
            let tip=along(s,t+(1.0-t)*(0.54+0.36*rand()))+dir*span;
            let elbow=mix(base,tip,0.48)+dir*(span*number(n::ELBOW_REACH));
            tube(base,elbow,0.0024,0.0024*0.89,stalk,5u);
            tube(elbow,tip,0.0024*0.89,0.0019,stalk,5u);
            if cushion {foliage(elbow,angle,0.41*leaf_length,0.042,true);}
            else {blade(base,UP,dir,0.022,0.006,0.038,0.0,leaf_colour(),word(n::SCALE));}
            head(tip,angle,0.87*size,true);
        }
    }
    end_layout();
}

// Surfaces ---------------------------------------------------------------------------------

// A point of a leaf with rounded lobes or deep cuts. a: its foot and length. b: its angle, half
// its width, and how far its tip rises.
fn lobed_point(a:vec4f,b:vec4f,row:u32,column:u32) -> vec3f {
    let t=f32(row)/number(n::LOBE_ROWS);
    let x=f32(column)/3.0-1.0;
    let angle=b.x;
    let span=b.y*(0.012+power(sin(PI*t),0.64)*(1.0+number(n::LOBE_TAPER)*(t-0.5)));
    let cut=0.5+0.5*cos(TAU*number(n::LOBES)*t+sign(x)*0.45+0.53*sin(angle+9.0*t));
    let y=x*span*(1.0-number(n::LOBE_DEPTH)*power(cut,number(n::LOBE_ROUND))*min(1.0,6.0*(1.0-t)));
    let dir=radial(angle);
    var at=shift(a.xyz,dir,a.w*t,t*(b.z+0.48*a.w*(1.0-t)));
    at+=cross(dir,UP)*y+dir*(number(n::LOBE_SWEEP)*abs(y));
    at.y+=y*(0.19*x+0.04*sin(angle+9.0*t)+0.24*t*sin(angle));
    return at;
}
fn lobed_leaf(q:Piece,row:u32,column:u32) -> Sample {
    let t=f32(row)/number(n::LOBE_ROWS);
    return Sample(lobed_point(q.a,q.b,row,column),vec2f(f32(column)/6.0,t),
        q.colour*select(0.75+0.38*t,1.42,column==3u));
}

// A point of a strap-shaped ray that ends in five teeth. a: its foot and length. b: the way it
// grows, and half its width. c: its upper side, and how far its tip rises. d: how it flutters,
// and the radius of the flower head.
fn ligule_point(q:Piece,row:u32,column:u32) -> vec3f {
    let t=f32(row)/4.0;
    let x=f32(column)/5.0-1.0;
    let flutter=q.d.x;
    let side=cross(q.b.xyz,q.c.xyz);
    var at=q.a.xyz+q.b.xyz*(t*q.a.w)+q.c.xyz*(t*(q.c.w-0.24*q.d.y*(1.0-t)))+side*(0.52*q.b.w*t*t*flutter);
    at+=side*(q.b.w*x*(0.31+0.66*t+0.25*sin(PI*t)))+q.c.xyz*(q.b.w*x*(0.33*x+0.5*t*flutter));
    if row==4u && column%2u==0u {at-=q.b.xyz*(0.041*q.d.y);}
    return at;
}
// `tip` is the colour at its foot.
fn ligule(q:Piece,row:u32,column:u32) -> Sample {
    let t=f32(row)/4.0;
    let x=f32(column)/5.0-1.0;
    let light=0.79+0.26*t-0.11*x*x+0.064*f32(column%2u);
    return Sample(ligule_point(q,row,column),vec2f(0.1*f32(column),t),mix(q.tip,q.colour,t)*light);
}
// The coloured band along the underside of such a ray.
fn ligule_band(q:Piece,row:u32,column:u32) -> Sample {
    return Sample(ligule_point(q,row,column+4u)-q.c.xyz*(0.0015*q.d.y),vec2f(0.5*f32(column),0.25*f32(row)),q.colour);
}
