// Climbers: vetches and sweet peas, honeysuckle, kiwi, hop, clematis, bryony and Caucasian
// spinach. Their stems wind around a support that isn't there. After ProcThreeTree 2.31.0,
// plants/countries/uk-vines.js. See flora/LICENSE-TreeGen.
import package::flora_common::p;
import package::surface::{PI, UP, unit};
import package::flora_plan_data::{DATED, DORMANT, word, number, colour_at, state, rand, vary, around, Piece, Sample};
import package::flora_plan_values::vines as n;
import package::flora_plan_own::VINE_LEAF;
import package::flora_plan_brush::{on, count_at, flag, buds, fade, drift, leaf_colour, petal_colour, core_colour, radial, shift,
    dry, ripe, beside, turned, flattened, power, CONE, tube, bead, bead_as, blade, blade_twisted, blade_tipped, blade_with,
    Whim, own, Own, begin_layout, begin_stem, end_layout};
import package::flora_plants_plan::{TAU, TURN};

// Woody climbers have random numbers of their own for their stems, which stay the same whatever
// grows on them.
var<private> stem_state:u32;
fn stem_rand() -> f32 {
    if !on(n::WOODY) {return rand();}
    let kept=state;
    state=stem_state;
    let v=rand();
    stem_state=state;
    state=kept;
    return v;
}
fn stem_vary(range:f32) -> f32 {return 1.0+(stem_rand()-0.5)*range*p.variation;}

fn stalk_colour() -> vec3f {return mix(leaf_colour(),colour_at(n::STALK),number(n::STALK_MIX));}
fn bark_colour() -> vec3f {return select(stalk_colour(),colour_at(n::WOOD),on(n::WOODY));}
fn branch(base:vec3f,end:vec3f,width:f32) {
    tube(base,end,width,0.72*width,mix(stalk_colour(),bark_colour(),select(0.0,0.64,on(n::WOODY))),5u);
}
fn petiole(base:vec3f,end:vec3f) {tube(base,end,0.00078,0.00048,stalk_colour(),4u);}

fn tendril(base:vec3f,angle:f32,length:f32) {
    let steps=number(n::COILS);
    var last=base;
    for(var j=1.0;j<=steps;j+=1.0) {
        let a=j*PI/3.0;
        let point=beside(base,angle,length*(0.35+0.65*j/steps),0.12*length*(1.0-cos(a)))
            +radial(angle+0.5*PI)*(0.12*length*sin(a));
        tube(last,point,0.0006,0.0005,stalk_colour(),3u);
        last=point;
    }
}

fn foliage(base:vec3f,angle:f32,scale:f32) {
    let legume=on(n::LEGUME);
    let clematis=on(n::CLEMATIS);
    let pea=on(n::PEA);
    let length=number(n::BLADE_LENGTH)*scale;
    let width=number(n::BLADE_WIDTH)*scale;
    let colour=leaf_colour()*vary(1.18);
    let dir=radial(angle);
    let rise=rand()*0.79-0.55-fade()*0.32;
    let end=shift(base,dir,length*number(n::PETIOLE),0.19*length);
    petiole(base,end);
    if on(n::BROAD) {
        let roll=1.3*(rand()-0.5);
        own(VINE_LEAF,3u,count_at(n::LEAF_STEPS),false,Own(vec4f(end,length),vec4f(dir,width),vec4f(rise-0.36,roll,0.0,0.0),
            vec4f(0.0),colour,vec3f(0.0),0.0));
    }
    if on(n::BRYONY) {
        if rand()>0.5 {tendril(base,angle+PI,1.24*length);}
    }

    // Pairs of leaflets.
    let pairs=number(n::PAIRS);
    for(var j=0.0;j<pairs;j+=1.0) {
        let t=select(0.17+0.78*j/pairs,0.39,pea);
        let joint=mix(base,end,t);
        let size=length*select(select(0.49,1.0,pea),0.27,on(n::VETCH))*(1.13-0.33*t);
        for(var side=-1.0;side<=1.0;side+=2.0) {
            blade_twisted(joint,UP,radial(angle+side*select(1.43-0.71*t,0.85,pea)),size,width,(rise-0.22+0.13*side)*size,
                0.18*size,colour,word(n::LEAFLET),1.52*(rand()-0.5));
        }
    }
    if legume {
        tendril(end,angle,0.55*length);
        tendril(end,angle+1.26,0.36*length);
    }
    if on(n::WOODY) {
        let size=length*select(1.0,0.54,clematis);
        blade_twisted(end,UP,dir,size,width,size*(rise-0.36),0.19*size,colour,word(n::LEAF),1.52*(rand()-0.5));
    }
}

// Flowers and fruit ------------------------------------------------------------------------

fn pea_flower(base:vec3f,dir:vec3f,r:f32) {
    let vetch=on(n::VETCH);
    let tips=petal_colour();
    let core=core_colour();
    let throat=shift(base,dir,0.37*r,select(0.0,-0.44*r,vetch));
    tube(base,throat,0.13*r,0.24*r,core,5u);
    // The upright petal bends back above two cupped ones, with the keel between them.
    blade_tipped(throat,dir,UP,r*select(1.14,0.5,vetch),r*select(0.84,0.44,vetch),r*select(-0.26,0.71,vetch),0.31*r,core,
        word(n::STANDARD),tips);
    for(var side=-1.0;side<=1.0;side+=2.0) {
        blade(throat,cross(dir,UP)*side,unit(dir+UP*select(-0.27,-0.78,vetch)),r,0.42*r,0.17*r,0.18*r,tips,
            word(n::SIDE_PETAL));
    }
    blade(throat,UP,dir,0.94*r,0.18*r,-0.4*r,-0.19*r,core,word(n::KEEL));
}

// A long tube that opens into two lips.
fn trumpet(base:vec3f,dir:vec3f,r:f32,closed:bool) {
    let tips=petal_colour();
    let core=core_colour();
    let axis=unit(dir+UP*select(0.37,2.65,closed));
    let throat=base+axis*(0.69*r);
    tube(base,throat,0.043*r,0.083*r,select(tips,core,closed),7u);
    if closed {
        bead(throat,axis,0.09*r,0.21*r,core,8u,5u);
        return;
    }
    let normal=flattened(UP,axis);
    for(var j=-2.0;j<=2.0;j+=1.0) {
        let lower=j==2.0;
        let side=turned(normal,axis,select((j+0.5)*0.45,PI,lower));
        blade(throat,side,axis,0.31*r,r*select(0.083,0.087,lower),0.35*r,-0.08*r,tips,word(n::PETAL));
        let anther=throat+axis*(0.58*r)+side*(0.14*r);
        tube(throat,anther,0.009*r,0.006*r,tips,3u);
        bead(anther,axis,0.02*r,0.043*r,colour_at(n::POLLEN),4u,2u);
    }
}

fn star(base:vec3f,dir:vec3f,r:f32) {
    let kiwi=on(n::KIWI);
    let bryony=on(n::BRYONY);
    let tips=petal_colour();
    let core=core_colour();
    let axis=unit(dir+UP*select(0.34,-0.85,kiwi));
    if on(n::CLEMATIS) {
        // Four sepals almost hidden by a burst of long, fine stamens.
        for(var j=0.0;j<4.0;j+=1.0) {
            blade(base,axis,around(axis,0.5*PI*j),0.8*r,0.19*r,-0.34*r,0.16*r,tips,word(n::PETAL));
        }
        for(var j=0u;j<22u;j++) {
            let spread=0.25+0.8*sqrt((f32(j)+0.5)/22.0);
            let a=TURN*f32(j);
            blade_tipped(base,around(axis,a+0.5*PI),unit(axis+around(axis,a)*(1.3*spread)),
                r*(1.0-0.12*spread)*vary(0.3),0.055*r,0.0,0.05*r,tips,word(n::STAMEN),select(core,tips,j%3u!=0u));
        }
        bead(base,axis,0.13*r,0.3*r,core,5u,3u);
        return;
    }
    let colour=select(tips,mix(stalk_colour(),tips,0.55),bryony);
    for(var j=0.0;j<5.0;j+=1.0) {
        blade_tipped(base,axis,around(axis,0.2*TAU*j),r,r*select(0.39,0.49,kiwi),r*select(0.18,0.33,kiwi),-0.12*r,colour,
            word(n::PETAL),tips);
    }
    bead(base,axis,0.26*r,0.28*r,select(core,leaf_colour(),kiwi),7u,4u);
    if bryony {return;}
    for(var j=0.0;j<16.0;j+=1.0) {
        let tip=base+axis*(r*(0.64-0.015*j))+around(axis,TURN*j)*(0.03*r*j);
        tube(base,tip,0.031*r,0.018*r,tips,3u);
        bead(tip,axis,0.048*r,0.084*r,core,4u,2u);
    }
}

// The hanging cone of a hop, with a spiral of bracts.
fn cone(base:vec3f,r:f32) {
    let axis=-UP;
    let tips=petal_colour();
    let core=core_colour();
    bead_as(base+axis*r,axis,0.45*r,r,core,7u,5u,CONE);
    for(var j=0.0;j<17.0;j+=1.0) {
        let t=j/17.0;
        let dir=radial(j*TURN);
        let scale=r*(1.0-0.54*t*t);
        let bract=base+axis*(1.62*r*t);
        blade_tipped(bract,axis,dir,0.52*scale,0.38*scale,0.93*scale,-0.24*scale,core,word(n::BRACT),tips);
        if fade()==0.0 {tube(bract,shift(bract,dir,0.67*scale,-0.7*scale),0.018*r,0.007*r,tips,3u);}
    }
}

fn fruit(base:vec3f,dir:vec3f,r:f32) {
    if on(n::CLEMATIS) {
        // Each seed trails a long, silky plume.
        bead(base,UP,0.2*r,0.2*r,core_colour(),5u,3u);
        for(var j=0.0;j<26.0;j+=1.0) {
            let y=1.0-1.85*(j+0.5)/26.0;
            let ray=radial(j*TURN)*sqrt(1.0-y*y)+UP*y;
            let length=1.75*r*vary(0.4);
            let rise=(rand()-0.5)*1.9*r;
            blade_twisted(base+ray*(0.12*r),radial(j*TURN+0.5*PI),ray,length,0.075*r,rise,0.5*r,colour_at(n::SILK),
                word(n::PLUME),2.0*rand());
        }
        return;
    }
    if on(n::LEGUME) {
        blade(base,UP,unit(dir-1.38*UP),3.14*r,0.24*r,0.35*r,-0.24*r,leaf_colour(),word(n::POD));
        return;
    }
    let kiwi=on(n::KIWI);
    let size=r*select(select(0.54,0.69,kiwi),0.14,on(n::HONEY));
    let length=size*select(1.0,1.45,kiwi);
    let axis=unit(dir-3.0*UP);
    let colour=select(mix(colour_at(n::BERRY),colour_at(n::OLD_BERRY),fade()),leaf_colour(),kiwi);
    bead(base+axis*length,axis,size,length,colour,9u,6u);
}

// One of the side sprays of a flower head of Caucasian spinach.
fn spinach_spray(joint:vec3f,ray:vec3f,t:f32,r:f32,mature:bool) {
    let tips=petal_colour();
    let stalk=stalk_colour();
    let reach=0.034*(1.0-0.8*t)*vary(0.56);
    let end=shift(joint,ray,reach,0.02*vary(0.56));
    tube(joint,end,0.00042,0.00022,stalk,3u);
    for(var k=0u;k<11u;k++) {
        let point=mix(joint,end,f32(k)/10.0);
        let tip=beside(point,f32(k)*TURN,0.003,0.003);
        tube(point,tip,0.00023,0.00015,stalk,3u);
        let shade=select(select(tips,core_colour(),mature || k%3u==0u),leaf_colour(),buds());
        bead(tip,UP,r*select(1.0,0.56,buds()),r,shade,5u,3u);
        if buds() || mature || k%3u!=1u {continue;}
        for(var l=0.0;l<5.0;l+=1.0) {
            blade(tip,UP,radial(0.2*TAU*l),1.45*r,0.5*r,0.64*r,-0.16*r,tips,word(n::PETAL));
        }
    }
}

// A group of flowers, or of fruit with `mature`.
fn cluster(base:vec3f,angle:f32,mature:bool) {
    if dormant() {return;}
    let vetch=on(n::VETCH);
    let legume=on(n::LEGUME);
    let honey=on(n::HONEY);
    let clematis=on(n::CLEMATIS);
    let hop=on(n::HOP);
    let stalk=stalk_colour();
    let r=number(n::SIZE)*vary(0.56);
    let reach=number(n::PEDUNCLE);
    let end=beside(base,angle,0.26*reach,reach);
    if reach>0.0 {petiole(base,end);}
    let count=count_at(n::COUNT);
    for(var j=0u;j<count;j++) {
        let k=f32(j);
        let t=k/f32(count-1u);
        let ray=radial(angle+select(k*TURN,0.64*sin(2.74*k),vetch));
        let joint=mix(base,end,t);
        if on(n::SPINACH) {
            spinach_spray(joint,ray,t,r,mature);
            continue;
        }

        var pedicel=0.0028;
        if legume {pedicel=r*select(1.1,0.72,vetch)*vary(0.56);}
        else if clematis {pedicel=0.006+0.024*rand();}
        else if !honey {pedicel=0.009+0.01*rand();}
        var rise=0.014*t;
        if on(n::KIWI) || hop {rise=-0.012*vary(1.8);}
        else if legume {rise=0.19*r;}
        else if clematis {rise=0.026*t;}
        let point=shift(joint,ray,pedicel,rise);
        let size=r*(0.89+0.15*cos(k*TURN)-select(0.0,0.14*t,vetch));
        tube(joint,point,0.00047,0.00031,stalk,4u);
        // The last fifth of a raceme of peas is still closed.
        let closed=buds() || (legume && 5u*j>=4u*(count-1u)) || (honey && j>6u) || (clematis && j%5u==4u);
        // Seed heads are twice as wide as the flowers, so fewer fill the spray.
        if clematis && mature && j>5u {continue;}
        if hop && !buds() {cone(point,size);}
        else if mature {fruit(point,ray,size);}
        else if honey {trumpet(point,ray,r,closed);}
        else if closed {bead(point,UP,0.35*r,0.57*r,stalk,6u,3u);}
        else if legume {pea_flower(point,ray,size);}
        else {star(point,ray,size);}
    }
}

// Stems ------------------------------------------------------------------------------------

struct Stalk {angle:f32, height:f32, spread:f32, twist:f32, sweep:f32}
fn along(s:Stalk,t:f32) -> vec3f {
    let bow=sin(PI*t);
    var at=beside(vec3f(0.0),s.angle+s.sweep*t,s.spread*(0.08+0.78*t+number(n::ARCH)*bow),s.height*t);
    at+=radial(s.angle+s.twist*t)*(p.spread*(0.05+0.075*bow));
    at.x+=p.lean*at.y+drift()*t*t;
    return at;
}

// Whether only the woody stems are left for the winter.
fn dormant() -> bool {return flag(DORMANT) && on(n::WOODY);}

// Leaves on both sides of a node, or on one.
fn leaves(node:vec3f,angle:f32,other:f32,scale:f32) {
    if dormant() {return;}
    foliage(node,angle,scale);
    if on(n::OPPOSITE) {foliage(node,other,scale);}
}

// A side shoot from a node. Returns its end.
fn side_shoot(node:vec3f,a:f32) -> vec3f {
    let woody=on(n::WOODY);
    let length=p.spread*select(0.34,0.23,on(n::LEGUME))*stem_vary(0.56);
    let elbow=beside(node,a,0.52*length,0.034*stem_vary(1.6));
    var rise=0.027;
    if woody || on(n::HOP) {rise=0.04*(stem_rand()-0.58);}
    let end=beside(elbow,a+0.53,0.48*length,rise);
    branch(node,elbow,0.0011);
    branch(elbow,end,0.0007);
    leaves(elbow,a-1.34,a+1.8,0.84);
    if woody {leaves(end,a-1.47,a+1.62,0.71);}
    return end;
}

fn grow_vines() {
    let count=begin_layout();
    if count==0u {return;}
    let woody=on(n::WOODY);
    let clematis=on(n::CLEMATIS);
    let bryony=on(n::BRYONY);
    stem_state=p.seed;
    if woody {state=p.seed^0x7519u;}
    let stalk=stalk_colour();
    let bark=bark_colour();
    let nodes=count_at(n::NODES);
    let girth=number(n::GIRTH);
    let phase=TAU*stem_rand();
    for(var i=0u;i<count;i++) {
        let angle=phase+f32(i)*TURN+0.4*stem_rand();
        var height=number(n::STATURE);
        if i>0u {height*=0.64+0.35*stem_rand();}
        let spread=(p.spread-drift())*(0.23+0.32*stem_rand());
        let twist=number(n::TURNS)*stem_vary(0.56);
        let s=Stalk(angle,height,spread,twist,(stem_rand()-0.5)*number(n::SWEEP));
        begin_stem(i,along(s,0.0),along(s,1.0));
        var last=along(s,0.0);
        for(var j=1u;j<=nodes;j++) {
            var t=1.0;
            if j<nodes {t=(f32(j)+0.42*(stem_rand()-0.5))/f32(nodes);}
            let node=along(s,t);
            tube(last,node,girth*(1.0-0.78*f32(j-1u)/f32(nodes)),girth*(1.0-0.78*t),mix(bark,stalk,t*t),6u);
            let a=angle+f32(j)*select(TURN,0.5*PI,on(n::OPPOSITE))+0.61*stem_rand();
            if on(n::PEA) {
                // The stems of peas have two flat wings.
                for(var side=-1.0;side<=1.0;side+=2.0) {
                    blade(last,radial(a),unit(node-last),distance(node,last),0.002,0.0013*side,0.0006*side,leaf_colour(),
                        word(n::STEM_WING));
                }
            }
            last=node;
            if woody && t<0.16 {continue;}
            leaves(node,a,a+PI,(1.0-0.31*power(t,5.0))*vary(0.56));

            // Lower flowers set seed while the tips still flower. On a day of the year, those of
            // clematis and kiwi wait until the flowers fade, and in the end all are in seed.
            let early=!flag(DATED) && ((clematis && t<0.4) || (on(n::KIWI) && t<0.6));
            let late=flag(DATED) && (dry() || ripe());
            let spent=!buds() && ((fade()>0.0 && t<0.8) || early || late);
            if j<nodes && (t<0.3 || j%count_at(n::EVERY)!=0u) {
                if t>0.3 && !dormant() && (bryony || clematis) && j%2u==1u {
                    let spray=beside(node,a+0.4,p.spread*select(0.3,0.16,bryony)*vary(0.56),0.02);
                    branch(node,spray,0.0007);
                    cluster(spray,a+0.4,spent);
                }
                continue;
            }
            if j==nodes {
                cluster(node,angle+s.sweep,spent);
                continue;
            }
            cluster(side_shoot(node,a),a,spent);
        }
    }
    end_layout();
}

// Surfaces ---------------------------------------------------------------------------------

// A broad leaf, a sheet around the end of its stalk with a gap at the back. a: that end, and
// the length of the leaf. b: the way it grows, and half its width. c: how far it droops, and
// how far it is rolled to one side.
fn vine_leaf(q:Piece,row:u32,column:u32) -> Sample {
    let hop=on(n::HOP);
    let t=(f32(row)+0.01)/3.01;
    let a=PI*(2.0*f32(column)/number(n::LEAF_STEPS)-1.0);
    let vein=cos(5.0*a);
    var r=t;
    if on(n::LOBED) {
        let gap=0.5*(1.0-vein);
        r*=1.0-select(0.34,0.44,hop)*gap*gap;
    }
    if hop && column%2u==1u {r*=0.9;}
    let side=sin(a);
    let back=sin(0.5*a);
    let fork=sin(2.0*a);
    let x=side*r;
    let y=(0.5+0.5*cos(a)-0.51*back*back*back*back*fork*fork-select(0.0,0.16*side*side,on(n::SPINACH)))*r;

    let length=q.a.w;
    let width=q.b.w;
    var at=shift(q.a.xyz,q.b.xyz,length*y,length*(q.c.x*y+0.12*sin(PI*t)))+cross(q.b.xyz,UP)*(x*width);
    at.y+=width*(q.c.y*x+0.15*x*x+0.06*r*vein);
    return Sample(at,vec2f(0.11125+0.104*x,0.05625+0.15*y)/0.2225,q.colour*(0.88+0.26*y+0.12*vein));
}
