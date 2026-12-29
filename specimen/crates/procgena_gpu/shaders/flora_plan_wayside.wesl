// Places wild plants of open ground: cotton grass, mountain avens, crowberry, saxifrage, dock,
// bindweed, clover, dandelion, thistle, nettle and arctic willow, and the cotton of fields.
// After ProcThreeTree 2.31.0, nature/field.js. See flora/LICENSE-TreeGen.
import package::surface::{PI, UP, unit};
import package::flora_plan_data::{around, number, rand};
import package::flora_plants_plan::{TAU, TURN};
import package::flora_plan_brush::{begin_layout, end_layout, power, count_at};
import package::flora_plan_herb::{ink, polar, either_way, varied, new_limb, hair, straight_hair, stem, ball, stamens,
    BARK, LEAF, PETAL, FRUIT};
import package::flora_plan_growth::{base, accent, golden, beyond, shaped, shaped_as, upright, fan, Turn, begin_tube,
    begin_strand, mark, REACH, tilted_hair, bulb, petals, receptacle, Ring, begin_net, knot, funnel, Mound, mound,
    on_mound, begin_cover, covering};
import package::flora_plan_looks::{TUFT, TAPERED, LINT, BLOOMY};
import package::flora_plan_values::wayside as n;

// Forms, in the order of plan-wayside.mjs.
const COTTON_GRASS=0u;
const AVENS=1u;
const CROWBERRY=2u;
const SAXIFRAGE=3u;
const DOCK=4u;
const BINDWEED=5u;
const CLOVER=6u;
const DANDELION=7u;
const THISTLE=8u;
const NETTLE=9u;
const ARCTIC=10u;

const SNOW=vec3f(1.0);

// The part of a level direction that is at right angles to `axis`, as a unit vector.
fn beside_axis(a:f32,axis:vec3f) -> vec3f {
    let ring=polar(a,1.0,0.0);
    return unit(ring-axis*dot(ring,axis));
}

// Cotton grass ------------------------------------------------------------------------------

fn culm(foot:vec3f,h:f32,out:vec3f,t:f32) -> vec3f {return foot+UP*(h*t)+out*(t*t);}

// A bundle of silky hairs over a small soft core, which hangs from `node` towards `d`.
fn silk_tuft(node:vec3f,d:f32,silk:vec3f) {
    let size=0.068+0.02*rand();
    ball(node,UP,0.0085,0.011,ink(0x7a5a3cu),3u,5u,FRUIT);
    bulb(node+polar(d,0.1,-0.46)*size,normalize(polar(d,0.22,-1.0)),0.021,0.44*size,silk,4u,6u,PETAL,TUFT,vec3f(0.0));
    for(var j=0u;j<46u;j++) {
        let e=d+f32(j)*TURN;
        let out=sqrt((f32(j)*0.618)%1.0+0.03);
        let len=size*(0.82+0.4*rand());
        let tilt=0.5*either_way();
        begin_strand(3u,0.0068,silk,0.8,PETAL,silk_hair(node,d,e,out,len,0.0),silk_hair(node,d,e,out,len,1.0),tilt);
        for(var k=0u;k<=3u;k++) {mark(k,silk_hair(node,d,e,out,len,f32(k)/3.0),UP,0.0);}
    }
}
fn silk_hair(node:vec3f,d:f32,e:f32,out:f32,len:f32,t:f32) -> vec3f {
    return node+polar(e,len*out*(0.95*t-0.42*t*t),0.0)+polar(d,0.24*len*t,0.0)
        +UP*(len*(0.24*sin(PI*t)*out-t*t*(0.98-0.5*out)-0.08*t));
}

fn cotton_grass(phase:f32) {
    let silk=mix(accent(),SNOW,0.5);
    let brown=ink(0x7a5a3cu);
    let count=count_at(n::COUNT);
    for(var i=0u;i<count;i++) {
        let a=phase+f32(i)*TURN;
        let q=sqrt((f32(i)+0.5)/f32(count));
        let h=0.7+0.28*rand();
        let foot=polar(a,0.2*q,0.0);
        let out=polar(a,0.05+0.16*q,0.0);
        let top=culm(foot,h,out,1.0);
        new_limb(foot,top);
        begin_tube(6u,5u,mix(base(),brown,0.12),BARK);
        for(var j=0u;j<=6u;j++) {
            let t=f32(j)/6.0;
            mark(j,culm(foot,h,out,t),culm(foot,h,out,min(1.0,t+REACH))-culm(foot,h,out,max(0.0,t-REACH)),0.0055-0.003*t);
        }

        for(var k=0u;k<6u;k++) {
            let length=0.36+0.36*rand();
            let from_a=0.08+0.12*rand();
            let to_a=0.45+0.75*rand();
            let twist=either_way();
            shaped_as(foot,polar(a+f32(k)*TURN,1.0,0.0),UP,length,0.62*number(n::WIDTH),base(),from_a,to_a,n::BLADE,
                Turn(twist,0.0,vec3f(0.0)));
        }
        for(var k=0u;k<2u;k++) {
            upright(top,a+2.6*f32(k),0.06+0.05*rand(),0.006,mix(base(),brown,0.6),0.2+0.6*f32(k),0.8,n::BRACT);
        }

        let heads=select(2u,3u,i%3u>0u);
        for(var k=0u;k<heads;k++) {
            let d=a+f32(k)*TAU/f32(heads)+0.6*either_way();
            let node=beyond(top,d,0.035+0.045*rand(),0.012-0.022*f32(k));
            hair(top,0.5*(top+node)+UP*0.018,node,0.0035,brown,2u,0.3,BARK);
            silk_tuft(node,d,silk);
        }
    }
}

// Mountain avens ----------------------------------------------------------------------------

fn avens(phase:f32) {
    let petal=mix(accent(),SNOW,0.55);
    let wood=ink(0x6d4b35u);
    let spread=0.86;
    new_limb(vec3f(0.0),UP*0.1);
    for(var i=0u;i<12u;i++) {
        let a=phase+f32(i)*TURN;
        begin_tube(4u,4u,wood,BARK);
        for(var j=0u;j<=4u;j++) {
            // Every point of these runners strays by chance, also those that only give a direction.
            let t=f32(j)/4.0;
            let middle=stray(a,spread,t);
            let ahead=stray(a,spread,min(1.0,t+REACH));
            let behind=stray(a,spread,max(0.0,t-REACH));
            mark(j,middle,ahead-behind,0.012-0.007*t);
        }
    }

    // A flat mat of small scalloped leaves.
    for(var i=0u;i<156u;i++) {
        let a=phase+f32(i)*TURN;
        let at=polar(a,spread*sqrt((f32(i)+0.3)/156.0),0.03+0.05*rand());
        let open=0.75+0.6*rand();
        let d=a+1.6*either_way();
        let length=0.18+0.06*rand();
        upright(at,d,length,0.046,base()*(0.92+0.2*rand()),open,open+0.45,n::SCALLOPED);
    }

    let count=count_at(n::COUNT);
    for(var i=0u;i<count;i++) {
        let a=phase+0.5+f32(i)*TURN;
        let r=0.7*sqrt((f32(i)+0.35)/f32(count));
        let h=0.55+0.35*rand();
        let top=polar(a,r+0.07,0.04+h);
        new_limb(polar(a,r,0.04),top);
        begin_tube(5u,5u,mix(base(),wood,0.55),BARK);
        for(var j=0u;j<=5u;j++) {
            let t=f32(j)/5.0;
            let ahead=min(1.0,t+REACH);
            let behind=max(0.0,t-REACH);
            mark(j,polar(a,r+0.07*t*t,0.04+h*t),polar(a,0.07*(ahead*ahead-behind*behind),h*(ahead-behind)),0.011-0.003*t);
        }
        let axis=normalize(polar(a,0.22+0.2*either_way(),1.0));
        receptacle(top,axis,0.19,0.16,base());
        petals(top,axis,0.19,petal,phase,Ring(8u,1.0,1.35,1.0,0.31,0u),n::WIDE_PETAL);
        stamens(top,axis,40u,0.085,0.07,ink(0xf5cf52u),ink(0xf2b51fu),0.0062,0.35);
        ball(top+axis*0.018,axis,0.026,0.026,ink(0xb3b03eu),3u,6u,FRUIT);
    }
}
fn stray(a:f32,spread:f32,t:f32) -> vec3f {return polar(a+0.4*t*either_way(),0.02+0.8*spread*t,0.025);}

// Shoots that creep and branch --------------------------------------------------------------

// A main shoot at the angle `a` with the length `reach`, or a side shoot from `root`.
struct Shoot {root:vec3f, a:f32, reach:f32, rise:f32, i:f32, side:bool}
fn shoot_at(s:Shoot,t:f32) -> vec3f {
    if count_at(n::FORM)==CROWBERRY {
        if s.side {return s.root+polar(s.a,s.reach*t*(1.0-0.3*t),s.rise*t*t+0.03*t);}
        let wave=sin(5.0*t+s.i);
        return polar(s.a+0.3*sin(3.0*t+s.i),0.04+s.reach*t,0.035+0.05*wave*wave+0.2*power(t,5.0));
    }
    if s.side {return s.root+polar(s.a,s.reach*t,0.3*t*t);}
    let wave=sin(5.0*t+s.i);
    return polar(s.a+0.35*sin(2.4*t+s.i),0.02+s.reach*t,0.03+0.035*wave*wave+0.34*power(t,4.0));
}
fn shoot_tube(s:Shoot,rows:u32,cols:u32,colour:vec3f,r:f32,thinner:f32) {
    begin_tube(rows,cols,colour,BARK);
    for(var j=0u;j<=rows;j++) {
        let t=f32(j)/f32(rows);
        mark(j,shoot_at(s,t),shoot_at(s,min(1.0,t+REACH))-shoot_at(s,max(0.0,t-REACH)),r-thinner*t);
    }
}

// The main shoots of a crowberry, each followed by its seven side shoots. There is room for as
// many as the plan has.
const MOST_SHOOTS=128u;
var<private> shoots:array<Shoot,MOST_SHOOTS>;

fn crowberry(phase:f32) {
    let wood=ink(0x7d4c37u);
    let fresh=mix(base(),ink(0x93b344u),0.55);
    let count=min(count_at(n::COUNT),MOST_SHOOTS/8u);
    for(var i=0u;i<count;i++) {
        let a=phase+f32(i)*TURN;
        let s=Shoot(vec3f(0.0),a,0.95+0.6*rand(),0.0,f32(i),false);
        shoots[8u*i]=s;
        new_limb(shoot_at(s,0.0),shoot_at(s,1.0));
        shoot_tube(s,9u,5u,wood,0.018,0.012);
        for(var k=0u;k<7u;k++) {
            let root=shoot_at(s,0.12+0.118*f32(k));
            let d=a+select(-1.0,1.0,k%2u==1u)*(0.65+0.5*rand());
            let len=0.42+0.22*rand();
            let side=Shoot(root,d,len,0.12+0.3*rand(),0.0,true);
            shoots[8u*i+k+1u]=side;
            begin_strand(4u,0.013,wood,0.6,BARK,shoot_at(side,0.0),shoot_at(side,1.0),0.0);
            for(var j=0u;j<=4u;j++) {mark(j,shoot_at(side,0.25*f32(j)),UP,0.0);}
        }
    }

    // Short plump needles clothe every shoot.
    new_limb(vec3f(0.0),UP*0.3);
    for(var i=0u;i<8u*count;i++) {
        let s=shoots[i];
        let first=select(0.12,0.04,s.side);
        let needles=select(72u,44u,s.side);
        let spin=rand()*TAU;
        for(var j=0u;j<needles;j++) {
            let t=first+(1.0-first)*(f32(j)+0.5)/f32(needles);
            let at=shoot_at(s,t);
            let along=normalize(shoot_at(s,min(1.0,t+0.03))-shoot_at(s,t-0.03));
            let dir=normalize(polar(spin+f32(j)*TURN,0.86,0.32)+along*0.75);
            let tint=mix(base(),fresh,t*t*(0.7+0.3*rand()));
            let end=at+dir*0.082;
            tilted_hair(at,0.5*(at+end),end,0.021,tint,1u,0.5,LEAF,0.6*either_way());
        }
    }
    for(var i=0u;i<34u;i++) {
        let at=shoot_at(shoots[(i*5u+1u)%(8u*count)],0.42+0.3*rand());
        for(var k=0u;k<select(1u,2u,i%3u==0u);k++) {
            bulb(beyond(at,f32(i)*TURN+2.4*f32(k),0.045,0.035),UP,0.041,0.04,accent(),6u,8u,PETAL,BLOOMY,ink(0x5b5f86u));
        }
    }
}

// The leaves of arctic willow along a shoot.
fn willow_leaves(s:Shoot,count:u32,scale:f32,phase:f32,young:vec3f) {
    for(var k=0u;k<count;k++) {
        let at=shoot_at(s,0.22+0.78*(f32(k)+0.5)/f32(count));
        let d=phase+f32(k)*TURN+scale*9.0;
        let end=at+polar(d,0.35,0.65)*0.07;
        straight_hair(at,end,0.011,young,0.2,BARK);
        let length=0.24*scale*(0.85+0.3*rand());
        let from_a=0.6+0.4*rand();
        let to_a=1.35+0.3*either_way();
        upright(end,d,length,0.085*scale,select(young,base(),k%4u>0u),from_a,to_a,n::WILLOW);
    }
}
fn arctic_willow(phase:f32) {
    let wood=ink(0x7a5a41u);
    let young=mix(base(),ink(0xb7c08au),0.35);
    for(var i=0u;i<count_at(n::COUNT);i++) {
        let a=phase+f32(i)*TURN;
        let s=Shoot(vec3f(0.0),a,1.15+0.55*rand(),0.0,f32(i),false);
        new_limb(shoot_at(s,0.0),shoot_at(s,1.0));
        shoot_tube(s,9u,6u,wood,0.036,0.026);
        willow_leaves(s,9u,1.0,phase,young);
        for(var k=0u;k<2u;k++) {
            let d=a+select(0.95,-0.9,k==1u);
            let side=Shoot(shoot_at(s,0.36+0.28*f32(k)),d,0.42+0.15*rand(),0.0,0.0,true);
            shoot_tube(side,5u,5u,wood,0.018,0.01);
            willow_leaves(side,6u,0.9,phase,young);
            if (i+k)%2u==1u {continue;}

            // Upright catkins bristle with pale stigmas on a woolly core.
            let foot=shoot_at(side,0.75);
            let top=beyond(foot,d,0.04,0.17);
            straight_hair(foot,top,0.014,young,0.1,BARK);
            bulb(top+UP*0.15,UP,0.042,0.16,mix(accent(),ink(0xb06a63u),0.45),6u,7u,FRUIT,TAPERED,vec3f(0.0));
            for(var j=0u;j<40u;j++) {
                let y=(f32(j)+0.5)/40.0;
                let e=f32(j)*TURN;
                let at=top+UP*(0.02+0.27*y)+polar(e,0.036*sqrt(max(0.0,1.0-pow(abs(2.0*y-1.0),4.0))),0.0);
                let end=at+normalize(polar(e,1.0,0.45))*0.042;
                tilted_hair(at,0.5*(at+end),end,0.012,select(ink(0xece3b0u),accent(),j%3u>0u),1u,0.4,BARK,f32(j));
            }
        }
    }
}

// Purple saxifrage --------------------------------------------------------------------------

fn saxifrage(phase:f32) {
    let m=Mound(1.1,0.5,0.04,0.03,phase);
    begin_cover(1.1,0.5);
    new_limb(vec3f(0.0),UP*0.5);
    mound(m,base(),9u,36u);

    // Opposite scale leaves overlap in four ranks on tightly packed shoots.
    for(var i=0u;i<380u;i++) {
        let a=phase+golden(i);
        let q=covering(i,380u);
        let at=on_mound(m,a,q);
        let axis=normalize(polar(a,0.9*q*q+0.1*either_way(),1.0));
        let tint=mix(base(),ink(0x8c5a3cu),0.3*power(rand(),3.0));
        for(var k=0u;k<6u;k++) {
            let inner=k>3u;
            let d=f32(i)+0.5*PI*f32(k)+select(0.0,0.25*PI,inner);
            let dir=beside_axis(d,axis)+axis*select(0.42,1.1,inner);
            let root=at+axis*select(0.012,0.03,inner);
            let end=root+dir*0.078;
            hair(root,0.5*(root+end),end,0.066,tint*select(1.05,1.35,inner),2u,0.85,LEAF);
        }
    }

    let violet=mix(accent(),ink(0xa743b5u),0.4);
    for(var i=0u;i<78u;i++) {
        let a=phase+1.1+f32(i)*TURN;
        let q=covering(i,78u)*0.97;
        let at=on_mound(m,a,q);
        let axis=normalize(polar(a,0.85*q*q+0.2*either_way(),1.0));
        let top=at+axis*(0.1+0.05*rand());
        straight_hair(at,top,0.02,mix(base(),accent(),0.4),0.2,BARK);
        let colour=varied(violet,0.3);
        receptacle(top,axis,0.145,0.22,base());
        petals(top,axis,0.145,colour,f32(i),Ring(5u,0.55,1.2,1.0,0.38,0u),n::STAR_PETAL);
        stamens(top,axis,6u,0.05,0.06,mix(violet,SNOW,0.2),ink(0xc9682fu),0.007,0.3);
    }
}

// Dock --------------------------------------------------------------------------------------

// A flowering stem, or a branch of one from `root`.
struct Spire {root:vec3f, a:f32, lean:f32, h:f32, side:bool}
fn spire_at(s:Spire,t:f32) -> vec3f {
    if s.side {return s.root+polar(s.a,0.12*sin(1.5*t),s.h*t);}
    return polar(s.a,0.03+s.lean*t+0.02*sin(4.0*t),s.h*t);
}
// Whorls of winged fruit from `first` of its length on.
fn dock_fruit(s:Spire,first:f32,count:u32,r:f32,size:f32) {
    for(var k=0u;k<count;k++) {
        let at=spire_at(s,first+(1.01-first)*f32(k)/f32(count));
        let ring=1.0-0.5*f32(k)/f32(count);
        for(var j=0u;j<7u;j++) {
            let d=f32(k)+f32(j)*TAU/7.0+0.4*either_way();
            let foot=beyond(at,d,0.2*r,0.026*either_way());
            let length=r*ring*(1.15+0.5*rand());
            let from_a=0.95+0.7*rand();
            let to_a=2.5+0.4*either_way();
            var colour=accent();
            if (j+k)%3u==1u {colour=mix(colour,ink(0xc98a4au),0.5);}
            else if (j+k)%3u==2u {colour=mix(colour,ink(0x8f9a4cu),0.55);}
            upright(foot,d,length,size*ring,colour,from_a,to_a,n::WING);
        }
    }
}
fn dock(phase:f32) {
    for(var i=0u;i<15u;i++) {
        let a=phase+f32(i)*TURN;
        let q=(f32(i)+0.5)/15.0;
        let foot=polar(a,0.03,0.0);
        let tip=polar(a,0.12+0.07*rand(),0.08+0.08*q);
        new_limb(foot,tip);
        hair(foot,0.5*(foot+tip)+UP*0.03,tip,0.014,mix(base(),accent(),0.3),2u,0.1,LEAF);
        let d=a+0.3*either_way();
        let from_a=0.5+0.55*rand();
        let to_a=1.75+0.2*either_way();
        upright(tip,d,0.33-0.09*q,0.088,base(),from_a,to_a,n::DOCK_LEAF);
    }
    let count=count_at(n::COUNT);
    let red=mix(base(),accent(),0.45);
    for(var i=0u;i<count;i++) {
        let a=phase+0.8+f32(i)*TURN;
        var h=1.0;
        if i>0u {h=0.68+0.26*rand();}
        let s=Spire(vec3f(0.0),a,0.17*sqrt(f32(i)/f32(count)),h,false);
        new_limb(spire_at(s,0.0),spire_at(s,1.0));
        spire_tube(s,9u,5u,red,0.0085,0.0055);
        dock_fruit(s,0.52,13u,0.03,0.019);
        for(var k=0u;k<2u;k++) {
            let j=f32(k);
            upright(spire_at(s,0.26+0.14*j),a+2.4*j+1.0,0.19-0.05*j,0.038,base(),0.7,1.8,n::STEM_LEAF);
            let side=Spire(spire_at(s,0.42+0.13*j),a+1.0+2.7*j,0.0,0.3*h,true);
            spire_tube(side,5u,4u,red,0.005,0.003);
            dock_fruit(side,0.18,6u,0.027,0.017);
        }
    }
}
fn spire_tube(s:Spire,rows:u32,cols:u32,colour:vec3f,r:f32,thinner:f32) {
    begin_tube(rows,cols,colour,BARK);
    for(var j=0u;j<=rows;j++) {
        let t=f32(j)/f32(rows);
        mark(j,spire_at(s,t),spire_at(s,min(1.0,t+REACH))-spire_at(s,max(0.0,t-REACH)),r-thinner*t);
    }
}

// Bindweed ----------------------------------------------------------------------------------

fn trail(a:f32,i:u32,reach:f32,t:f32) -> vec3f {
    let k=f32(i);
    let wave=sin(9.0*t+k);
    let lift=select(0.12,0.4,i%3u==0u);
    return polar(a+0.5*sin(2.6*t+k),0.04+reach*t,0.02+lift*power(t,2.4)+0.035*wave*wave)
        +polar(a+0.5*PI,0.03*sin(12.0*t),0.0);
}
fn bindweed(phase:f32) {
    let pink=mix(accent(),ink(0xef9fc0u),0.5);
    for(var i=0u;i<count_at(n::COUNT);i++) {
        let a=phase+f32(i)*TURN;
        let reach=0.62+0.42*rand();
        new_limb(trail(a,i,reach,0.0),trail(a,i,reach,1.0));
        begin_tube(18u,5u,mix(base(),ink(0x8d6a4au),0.2),BARK);
        for(var j=0u;j<=18u;j++) {
            let t=f32(j)/18.0;
            mark(j,trail(a,i,reach,t),trail(a,i,reach,min(1.0,t+REACH))-trail(a,i,reach,max(0.0,t-REACH)),0.0085-0.004*t);
        }
        for(var k=0u;k<13u;k++) {
            let at=trail(a,i,reach,(f32(k)+0.7)/13.4);
            let d=a+select(-1.0,1.0,k%2u==1u)*(0.9+0.5*rand());
            let end=beyond(at,d,0.05,0.05+0.05*rand());
            straight_hair(at,end,0.006,base(),0.2,BARK);
            let e=d+0.4*either_way();
            let from_a=0.95+0.4*either_way();
            let to_a=1.65+0.3*either_way();
            upright(end,e,0.14-0.035*f32(k)/13.0,0.031,base(),from_a,to_a,n::ARROW);
            if (k+i)%6u!=3u {continue;}

            let top=beyond(at,d+2.2,0.05,0.13+0.07*rand());
            tilted_hair(at,0.5*(at+top),top,0.006,base(),2u,0.2,BARK,0.7);
            let axis=normalize(polar(d+1.6,0.75,1.0));
            for(var s=0u;s<5u;s++) {
                shaped(top,polar(f32(s)*TAU/5.0,1.0,0.0),axis,0.022,0.008,base(),0.7,0.3,n::SEPAL);
            }
            funnel(top,axis,0.095,0.075,mix(accent(),SNOW,0.35),ink(0xdfe08cu),
                select(mix(accent(),SNOW,0.6),pink,i%2u==1u));
            stamens(top+axis*0.035,axis,5u,0.012,0.035,ink(0xf3eee0u),ink(0xf3eee0u),0.0022,0.2);
        }
    }
}

// Clover ------------------------------------------------------------------------------------

fn clover(phase:f32) {
    let pale=mix(base(),ink(0xd7e2b4u),0.55);
    let blush=mix(accent(),ink(0xd58f9du),0.55);
    let count=count_at(n::COUNT);
    let leaves=4u*count;
    for(var i=0u;i<leaves;i++) {
        let a=phase+f32(i)*TURN;
        let r=0.98*sqrt((f32(i)+0.4)/f32(leaves));
        let top=polar(a,r,0.17+0.17*rand()-0.06*r);
        let foot=polar(a,0.86*r,0.0);
        new_limb(foot,top);
        hair(foot,0.5*(foot+top)+polar(a,0.03,0.0),top,0.009,base(),2u,0.1,BARK);
        let spin=a+either_way();
        let size=0.092+0.03*rand();
        let tilt=1.25+0.2*either_way();
        for(var j=0u;j<3u;j++) {
            shaped_as(top,polar(spin+f32(j)*TAU/3.0,1.0,0.0),UP,size,0.47*size,base(),tilt,tilt+0.3,n::CLOVER_LEAF,
                Turn(0.0,0.0,pale));
        }
    }

    let heads=0.6*f32(count);
    for(var i=0u;i<u32(floor(heads+0.5));i++) {
        let a=phase+0.9+f32(i)*TURN;
        let r=0.85*sqrt((f32(i)+0.4)/heads);
        let h=0.5+0.22*rand();
        let top=polar(a,r+0.04*sin(3.0),h);
        new_limb(polar(a,r,0.0),top);
        begin_tube(4u,4u,base(),BARK);
        for(var j=0u;j<=4u;j++) {
            let t=0.25*f32(j);
            let ahead=min(1.0,t+REACH);
            let behind=max(0.0,t-REACH);
            mark(j,polar(a,r+0.04*sin(3.0*t),h*t),polar(a,0.04*(sin(3.0*ahead)-sin(3.0*behind)),h*(ahead-behind)),0.0058);
        }

        // Slim pea flowers stand on the crown and sag around the lower rim.
        let middle=top+UP*0.035;
        ball(middle,UP,0.04,0.042,mix(accent(),base(),0.25),3u,7u,FRUIT);
        for(var k=0u;k<42u;k++) {
            let y=1.0-1.6*(f32(k)+0.5)/42.0;
            let d=f32(k)*TURN;
            let low=max(0.0,0.1-y);
            let colour=mix(mix(accent(),SNOW,0.6),blush,min(0.5,0.8*low+0.08*rand()));
            let foot=acos(y);
            upright(middle+polar(d,sqrt(1.0-y*y),y)*0.03,d,0.058,0.0165,colour,foot,foot+select(0.4,-0.6,y>-0.2),n::PEA);
        }
    }
}

// Dandelion ---------------------------------------------------------------------------------

fn dandelion(phase:f32) {
    for(var i=0u;i<17u;i++) {
        let a=phase+f32(i)*TURN;
        let q=(f32(i)+0.5)/17.0;
        let at=polar(a,0.02,0.012);
        let length=0.47-0.12*q+0.05*either_way();
        let from_a=0.75-0.35*q+0.2*rand();
        let curve=0.12*either_way();
        new_limb(at,at+polar(a,length,0.1));
        shaped_as(at,polar(a,1.0,0.0),UP,length,0.058,base(),from_a,1.75-0.5*q,n::LION,Turn(0.0,curve,vec3f(0.0)));
    }
    let count=count_at(n::COUNT);
    for(var i=0u;i<count;i++) {
        let a=phase+0.7+f32(i)*TURN;
        let clock=i%3u==1u;
        let h=select(0.5,0.8,clock)+0.2*rand();
        let r=0.07+0.1*sqrt(f32(i)/f32(count));
        let top=polar(a,0.02+r,h);
        new_limb(polar(a,0.02,0.0),top);
        begin_tube(6u,6u,mix(base(),ink(0xa9685au),0.35),BARK);
        for(var j=0u;j<=6u;j++) {
            let t=f32(j)/6.0;
            let ahead=min(1.0,t+REACH);
            let behind=max(0.0,t-REACH);
            let out=r*(ahead*(1.6-0.6*ahead)-behind*(1.6-0.6*behind));
            mark(j,polar(a,0.02+r*t*(1.6-0.6*t),h*t),polar(a,out,h*(ahead-behind)),0.008-0.0015*t);
        }
        if clock {seed_clock(top);} else {dandelion_flower(top,normalize(polar(a,0.18,1.0)));}
    }
}
// Every seed holds a flat star of hairs. Together the stars close a globe.
fn seed_clock(top:vec3f) {
    bulb(top+UP*0.004,UP,0.02,0.017,ink(0xa4824fu),4u,8u,FRUIT,0u,vec3f(0.0));
    for(var k=0u;k<9u;k++) {upright(top,f32(k)*TAU/9.0,0.05,0.007,base(),1.8,2.9,n::BRACT);}
    let down=ink(0xf6f4ecu);
    for(var k=0u;k<110u;k++) {
        let y=1.0-1.86*(f32(k)+0.5)/110.0;
        let a=f32(k)*TURN;
        let d=polar(a,sqrt(1.0-y*y),y);
        let tip=top+d*0.098;
        straight_hair(top+d*0.018,tip,0.0024,select(ink(0xb8a583u),down,k%2u==1u),0.5,BARK);
        let across=polar(a+0.5*PI,1.0,0.0);
        let other=cross(d,across);
        for(var j=0u;j<7u;j++) {
            let q=f32(j)*TAU/7.0+f32(k);
            let end=tip+across*(0.03*cos(q))+other*(0.03*sin(q))+d*0.014;
            tilted_hair(tip,0.5*(tip+end),end,0.0026,down,1u,0.7,PETAL,q);
        }
    }
}
// Strap florets, widest and lowest at the rim, build a full dome.
fn dandelion_flower(top:vec3f,axis:vec3f) {
    stem(top-axis*0.012,top+axis*0.028,0.018,0.028,base(),9u);
    for(var k=0u;k<8u;k++) {shaped(top,polar(f32(k)*TAU/8.0,1.0,0.0),axis,0.045,0.008,base(),1.5,2.8,n::BRACT);}
    for(var k=0u;k<84u;k++) {
        let q=1.0-f32(k)/84.0;
        let d=f32(k)*TURN;
        let tilt=0.12+1.42*power(q,0.75);
        let to_a=tilt+0.12*either_way();
        shaped(top+axis*0.024+polar(d,0.02*q,0.0),polar(d,1.0,0.0),axis,0.046+0.05*q,0.0088,
            mix(accent(),ink(0xf09a12u),0.4*(1.0-q)),0.75*tilt,to_a,n::STRAP);
    }
}

// Thistle -----------------------------------------------------------------------------------

fn spine_colour() -> vec3f {return mix(base(),ink(0xe9e2b8u),0.6);}
fn thistle_leaf(at:vec3f,a:f32,length:f32,from_a:f32) {
    shaped_as(at,polar(a,1.0,0.0),UP,length,0.23*length,base(),from_a,from_a+0.75,n::THORNY,Turn(0.0,0.0,spine_colour()));
}
fn thistle_head(at:vec3f,axis:vec3f,r:f32,open:bool) {
    bulb(at+axis*(0.75*r),axis,0.82*r,r,base(),5u,9u,FRUIT,TAPERED,vec3f(0.0));
    for(var k=0u;k<46u;k++) {
        let y=1.6*f32(k)/46.0-0.8;
        let dir=beside_axis(f32(k)*TURN,axis);
        let root=at+axis*(r*(0.75+0.95*y))+dir*(0.76*r*sqrt(1.0-y*y));
        shaped(root,dir,axis,0.62*r,0.09*r,select(spine_colour(),base(),k%3u>0u),0.55-0.3*y,1.25-0.6*y,n::SCALE);
    }
    let count=select(22u,110u,open);
    let length=r*select(0.45,1.45,open);
    for(var k=0u;k<count;k++) {
        let q=sqrt((f32(k)+0.5)/f32(count));
        let dir=beside_axis(f32(k)*TURN,axis);
        let root=at+axis*(1.6*r)+dir*(0.42*r*q);
        let up=axis*(length*(1.0-0.34*q*q));
        let out=dir*(0.72*length*q);
        tilted_hair(root,root+0.5*up+out*power(0.5,1.4),root+up+out,0.1*r,mix(accent(),SNOW,0.25*rand()*q),2u,0.35,
            PETAL,f32(k));
    }
}
fn thistle(phase:f32) {
    for(var i=0u;i<7u;i++) {
        let a=phase+f32(i)*TURN;
        let length=0.27+0.05*rand();
        let from_a=0.95+0.2*rand();
        let at=polar(a,0.02,0.012);
        new_limb(at,at+polar(a,length,0.1));
        thistle_leaf(at,a,length,from_a);
    }
    let count=count_at(n::COUNT);
    for(var i=0u;i<count;i++) {
        let a=phase+f32(i)*TURN;
        let h=0.66+0.22*rand();
        let lean=0.03+0.2*sqrt(f32(i)/f32(count));
        let foot=polar(a,0.02,0.0);
        let top=polar(a,0.02+lean,h);
        new_limb(foot,top);
        begin_tube(8u,6u,base(),BARK);
        for(var j=0u;j<=8u;j++) {
            let t=f32(j)/8.0;
            mark(j,mix(foot,top,t),top-foot,0.0095-0.004*t);
        }

        // Spiny wings run down the stem from every leaf.
        var turns=array<f32,4>(0.0,0.5,1.0,-0.5);
        for(var s=0u;s<4u;s++) {
            begin_net(16u,1u,LEAF,false);
            for(var j=0u;j<=16u;j++) {
                let t=f32(j)/16.0;
                let odd=j%2u==1u;
                let at=mix(foot,top,0.06+0.86*t);
                let out=polar(a+PI*turns[s]+1.2*t,1.0,0.0);
                knot(at+out*0.005,base());
                knot(at+out*(0.005+select(0.004,0.013,odd)),select(base(),mix(base(),spine_colour(),0.45),odd));
            }
        }
        for(var k=0u;k<6u;k++) {
            let j=f32(k);
            thistle_leaf(mix(foot,top,0.16+0.13*j),a+j*TURN,0.21-0.024*j,0.7+0.15*rand());
        }
        thistle_head(top,normalize(polar(a,0.16,1.0)),0.042,true);
        let root=mix(foot,top,0.74);
        let axis=normalize(polar(a+1.7,0.5,1.0));
        let end=root+axis*0.13;
        stem(root,end,0.0055,0.005,base(),7u);
        thistle_head(end,axis,0.031,false);
    }
}

// Nettle ------------------------------------------------------------------------------------

fn nettle_at(a:f32,r:f32,h:f32,t:f32) -> vec3f {return polar(a,r*(0.55+0.5*t)+0.012*sin(5.0*t),h*t);}

// A thin catkin that arches out from the stem and hangs.
fn catkin(at:vec3f,a:f32,length:f32,colour:vec3f) {
    begin_net(9u,3u,FRUIT,true);
    for(var j=0u;j<=9u;j++) {
        let t=f32(j)/9.0;
        let odd=j%2u==1u;
        let middle=at+polar(a,0.75*length*sin(1.5*t),length*(0.3*t-1.15*t*t));
        for(var k=0u;k<3u;k++) {
            knot(middle+polar(f32(k)*TAU/3.0,select(0.0028,0.0072,odd)*(1.0-0.6*t),0.0),colour*select(0.85,1.1,odd));
        }
    }
}
fn nettle(phase:f32) {
    let string=mix(base(),accent(),0.6);
    let count=count_at(n::COUNT);
    for(var i=0u;i<=count;i++) {
        let a=phase+f32(i)*TURN;
        var h=1.0;
        if i>0u {h=0.62+0.36*rand();}
        let r=0.2*sqrt(f32(i)/f32(count));
        new_limb(nettle_at(a,r,h,0.0),nettle_at(a,r,h,1.0));
        begin_tube(9u,4u,mix(base(),ink(0x86704eu),0.2),BARK);
        for(var j=0u;j<=9u;j++) {
            let t=f32(j)/9.0;
            mark(j,nettle_at(a,r,h,t),nettle_at(a,r,h,min(1.0,t+REACH))-nettle_at(a,r,h,max(0.0,t-REACH)),0.0075-0.004*t);
        }
        for(var k=0u;k<9u;k++) {
            let t=0.17+0.82*f32(k)/8.0;
            let at=nettle_at(a,r,h,t);
            let size=0.165*(0.62+0.5*sin(PI*min(1.0,1.05*t)))*select(1.0,0.5,k==8u);
            let late=power(t,4.0);
            for(var s=0u;s<2u;s++) {
                let d=a+PI*f32(s)+0.5*PI*f32(k)+0.2*either_way();
                let end=at+polar(d,0.24,0.13)*size;
                straight_hair(at,end,0.0045,base(),0.2,BARK);
                upright(end,d,size,0.31*size,base()*(0.85+0.35*t),1.05-0.45*late,1.95-0.6*late,n::NETTLE_LEAF);
                if k<4u || k>7u {continue;}
                for(var side=0u;side<select(2u,1u,k%2u==1u);side++) {
                    let w=select(-0.5,0.5,side==1u);
                    catkin(at,d+0.6*w+0.2*PI,0.085+0.04*rand(),string);
                }
            }
        }
    }
}

// Cotton ------------------------------------------------------------------------------------

fn cotton_leaf(at:vec3f,a:f32,r:f32) {
    let end=at+polar(a,0.6,0.3)*r;
    hair(at,0.5*(at+end),end,0.006,base(),2u,0.2,BARK);
    fan(end,a,r,base(),1.75+0.35*either_way(),n::PALM);
}
fn twig(start:vec3f,end:vec3f,a:f32,t:f32) -> vec3f {return mix(start,end,t)+polar(a+0.5*PI,0.03*sin(7.0*t),0.0);}
// The open husk is a dry star, out of which locks of lint swell.
fn boll(at:vec3f,axis:vec3f,i:u32) {
    let locks=4u+i%2u;
    for(var j=0u;j<locks;j++) {
        let dir=beside_axis(f32(j)*TAU/f32(locks)+f32(i),axis);
        shaped(at,dir,axis,0.066,0.021,ink(0x8a6746u),0.8,2.1,n::HUSK);
        bulb(at+axis*0.032+dir*0.023,normalize(axis+dir*0.55),0.027,0.034,mix(accent(),SNOW,0.6),8u,12u,PETAL,LINT,
            vec3f(f32(j)));
    }
}
fn cotton(phase:f32) {
    let bark=ink(0x7b5745u);
    let count=count_at(n::COUNT);
    new_limb(vec3f(0.0),UP*0.94);
    begin_tube(8u,8u,bark,BARK);
    for(var j=0u;j<=8u;j++) {
        let t=f32(j)/8.0;
        let ahead=min(1.0,t+REACH);
        let behind=max(0.0,t-REACH);
        mark(j,polar(phase,0.012*sin(5.0*t),0.94*t),
            polar(phase,0.012*(sin(5.0*ahead)-sin(5.0*behind)),0.94*(ahead-behind)),0.017-0.012*t);
    }
    for(var i=0u;i<count;i++) {
        let a=phase+f32(i)*TURN;
        let t=(f32(i)+0.5)/f32(count);
        let start=UP*(0.16+0.74*t);
        let end=polar(a,0.35*(1.0-0.55*t*t),start.y+0.09+0.08*rand());
        new_limb(start,end);
        begin_tube(6u,5u,bark,BARK);
        for(var j=0u;j<=6u;j++) {
            let u=f32(j)/6.0;
            mark(j,twig(start,end,a,u),twig(start,end,a,min(1.0,u+REACH))-twig(start,end,a,max(0.0,u-REACH)),0.0075-0.004*u);
        }
        for(var k=1u;k<5u;k++) {
            let d=a+select(-1.1,1.1,k%2u==1u)+0.3*either_way();
            cotton_leaf(twig(start,end,a,f32(k)/4.6),d,(0.105-0.02*t)*(0.85+0.3*rand()));
        }
        cotton_leaf(start-UP*0.03,a+2.4,0.11);
        boll(end,normalize(polar(a,0.35,0.95)),i);
        if i%3u==0u {
            let root=twig(start,end,a,0.55);
            let at=beyond(root,a+1.4,0.05,0.06);
            stem(root,at,0.005,0.004,bark,7u);
            boll(at,normalize(polar(a+1.0,0.35,0.95)),i);
        }
    }
}

fn grow_wayside() {
    if begin_layout()==0u {return;}
    let phase=TAU*rand();
    switch count_at(n::FORM) {
        case COTTON_GRASS:{cotton_grass(phase);}
        case AVENS:{avens(phase);}
        case CROWBERRY:{crowberry(phase);}
        case SAXIFRAGE:{saxifrage(phase);}
        case DOCK:{dock(phase);}
        case BINDWEED:{bindweed(phase);}
        case CLOVER:{clover(phase);}
        case DANDELION:{dandelion(phase);}
        case THISTLE:{thistle(phase);}
        case NETTLE:{nettle(phase);}
        case ARCTIC:{arctic_willow(phase);}
        default:{cotton(phase);}
    }
    end_layout();
}
