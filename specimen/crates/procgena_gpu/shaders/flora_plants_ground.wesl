// Fern moss, and the herbs and shrubs without a plan, from nature/{carpets,garden,paramo}.js of
// TreeGen 2.17.2. See flora/LICENSE-TreeGen.
import package::flora_common::{UP, PI, radial, unit};
import package::flora_plants_forms as f;
import package::flora_plants_surfaces::{attach, base, accent, TURN, TAU, phase, rand, jitter, vary, form, count, width, detail, tube, bead, fruit, bloom, blade, lamina, ribbon};
import package::flora_plants_epiphytes::{fern, spray};

const ZERO=vec3f(0);
const GOLD=vec3f(0.815,0.429,0.032);
const WOOD=vec3f(0.181,0.091,0.041);

fn moss(i:u32) {
    let a=f32(i)*TURN+phase;
    let q=sqrt(f32(i)/f32(count()));
    // This random number has no use.
    _=rand();
    let foot=radial(a)*q*0.579;
    let h=(1.0-0.25*q)*(0.68+0.32*rand());
    let c=base*vary(0.59);
    attach(7u,foot,foot+UP*h);
    for(var j=0u;j<9u;j++){ribbon(lamina(foot,radial(a+f32(j)*TURN),UP,0.55,0.267,0.118,0.055,c),5u,2u);}
    var prev=foot;
    for(var j=0u;j<29u;j++){
        let t=(f32(j)+0.8)/30.0;
        let pos=foot+radial(a+0.33*sin(3.0*t+f32(i)))*1.65*t+UP*h*(t+0.25*sin(t*PI));
        tube(prev,pos,0.024*(1.0-0.9*(t-1.0/30.0)),0.024*(1.0-0.9*t),c,5u);
        prev=pos;
        let size=0.36*(1.0-t*t);
        var b=lamina(pos,radial(a+select(-1.06,1.06,j%2u==1u)),UP,size,0.071,0.064*(1.0-0.62*t),size*0.29,mix(c,accent,0.23+0.59*t));
        b.fold=0.51;
        ribbon(b,select(9u,15u,detail()),2u);
    }
}

fn frailejon(i:u32) {
    let tall=form()==f::PYCNOPHYLLA;
    let dry=vec3f(0.041,0.027,0.024);
    let stalk=vec3f(0.402,0.376,0.25);
    let centre=UP*select(0.376,1.164,tall);
    if i==0u {tube(ZERO,centre,0.073,0.096,dry,12u);}
    let skirt=select(195u,343u,tall);
    for(var j=i;j<skirt;j+=count()){
        let t=0.12+0.88*f32(j)/f32(skirt);
        let d=radial(phase+f32(j)*TURN);
        let start=centre*t+d*(0.056+0.022*t);
        let rise=-min(start.y,0.087+0.148*rand());
        let reach=0.034+0.113*rand()+0.137*pow(t,9.0);
        let span=width()*(0.47+0.62*rand());
        let c=mix(dry,stalk,0.025+0.35*rand());
        var b=lamina(start,d,UP,reach,rise,span,0.007+0.049*t*t*t,c*vary(0.49));
        b.fold=0.43;b.twist=jitter()*0.62;b.curve=jitter()*0.033;b.ripple=0.31;b.power=0.77;
        ribbon(b,select(5u,10u,detail()),select(2u,4u,detail()));
    }
    let t=(f32(i)+0.5)/f32(count());
    let a=phase+f32(i)*TURN+0.09*jitter();
    let tilt=1.54-t*2.16+0.15*jitter();
    let len=(0.33+0.146*sin(2.86*t))*(0.86+0.24*rand());
    let start=centre+UP*(0.5-t)*0.073;
    let tint=mix(base,vec3f(0.652,0.665,0.571),0.06+0.54*rand());
    var b=lamina(start,radial(a),UP,len*cos(tilt),len*sin(tilt),width()*(0.72+0.53*rand()),0.032*t,tint);
    b.flare=0.63;b.power=0.66;b.fold=0.42;b.twist=0.39*jitter();b.curve=0.037*jitter();b.ripple=0.053;
    attach(7u,start,start+b.dir*b.reach+UP*b.rise);
    ribbon(b,select(7u,12u,detail()),select(4u,6u,detail()));
    if i>=5u || (i==4u && rand()<0.5) {return;}
    let reach=0.165+0.207*rand();
    let h=0.451+0.186*rand();
    let end=centre+UP*h+radial(a)*reach;
    tube(centre,end,0.0055,0.0029,stalk,6u);
    for(var j=0u;j<6u;j++){
        let node=mix(centre,end,1.0-f32(j)*0.058);
        let dir=radial(a+f32(j)*TURN);
        let pt=node+UP*(0.035+f32(j)*0.008)+dir*select(0.043+rand()*0.04,0.0,j==0u);
        tube(node,pt,0.0032,0.0023,stalk,6u);
        let facing=unit(dir*0.8+UP*(0.47+0.62*rand()));
        let radius=0.022+0.008*rand();
        bloom(pt,facing,radius,accent*vary(0.28),select(10u,15u,detail()),1u,0.21,WOOD);
        bead(pt+facing*radius*0.13,facing,radius*0.48,radius*0.22,1.0,WOOD,3u,8u,4u);
    }
}
fn alpine(i:u32) {
    let g=form();
    let a=phase+f32(i)*TURN;
    let d=radial(a);
    let t=f32(i)/f32(count());
    let w=width();
    let cushion=g==f::RIGIDA_MAT;
    let root=d*select(0.13,0.76,cushion)*sqrt(t);
    let height=select(select(0.43,0.91,g==f::HERCULES),0.147,cushion);
    let tip=root+UP*height*(0.86+rand()*0.28);
    attach(3u,root,tip);
    if cushion {
        bead(tip,UP,w,0.126,1.0,base*vary(0.24),1u,8u,5u);
        for(var j=0u;j<9u;j++){
            ribbon(lamina(tip,radial(a+TURN*f32(j)),UP,0.084,0.117,0.024,0.01,base*vary(0.21)),4u,2u);
        }
        return;
    }
    if g==f::VELLOZIA || g==f::TRIMERA {
        tube(root,tip,0.026,0.009,WOOD,7u);
        for(var j=0u;j<21u;j++){
            let q=f32(j)/21.0;
            blade(mix(root,tip,0.56+0.44*q),a+TURN*f32(j),0.26*(1.0-q),0.26*q-0.091,w,0.09,base);
        }
        if g==f::VELLOZIA {bloom(tip,UP,0.093,accent,6u,1u,0.42,GOLD);}
        return;
    }
    var b=lamina(root,d,UP,0.48*(1.0-t*0.91),height*(1.46*t-0.24),w,0.12,base*vary(0.23));
    b.flare=-0.72;b.fold=0.51;b.twist=jitter()*0.52;
    ribbon(b,12u,4u);
    if i%5u==0u {
        let end=tip+d*0.23+UP*0.39;
        tube(root,end,0.003,0.002,base,6u);
        fruit(end,select(0.024,0.042,g==f::PAEPALANTHUS),0.036,accent);
    }
}
struct Stem {a:f32,i:f32,r:f32,h:f32,extent:f32}
fn path(b:Stem,t:f32) -> vec3f {
    return radial(b.a+0.15*sin(6.0*t+b.i))*b.r*(0.23+t*b.extent)+UP*(b.h*t+0.037*sin(t*TAU));
}
// Beach morning glory, which creeps, and polka dot plant.
fn garden(i:u32) {
    let creeping=form()==f::PES_CAPRAE;
    let a=phase+TURN*f32(i);
    let h=(0.58+0.42*rand())*select(1.0,0.39,creeping);
    let r=sqrt(f32(i)/f32(count()));
    let w=width();
    let b=Stem(a,f32(i),r,h,select(0.25,0.82,creeping));
    let top=path(b,1.0);
    attach(3u,radial(a)*r*0.24,top);
    var prev=path(b,0.0);
    for(var j=1u;j<=8u;j++){
        let t=f32(j)/8.0;
        let next=path(b,t);
        tube(prev,next,0.007*(1.07-0.58*(t-0.125)),0.007*(1.07-0.58*t),base,5u);
        prev=next;
    }
    for(var k=0u;k<9u;k++){
        let t=(f32(k)+0.5)/9.0;
        let len=w*3.19*(0.78+0.45*rand());
        let twist=0.42*jitter();
        let rise=len*(0.13+0.59*jitter());
        // This random number has no use.
        _=rand();
        var leaf=lamina(path(b,0.13+0.852*t),radial(f32(k)*TURN+a),UP,len,rise,w,len*0.28,base*vary(0.2));
        leaf.twist=twist;leaf.fold=0.23;leaf.power=0.66;
        if !creeping {leaf.reach*=0.48;leaf.width*=0.49;leaf.rise*=0.3;leaf.arch*=0.4;}
        ribbon(leaf,select(5u,9u,detail()),4u);
    }
    if creeping {
        let axis=unit(radial(a)*0.22+UP*0.975);
        bloom(top,axis,0.146*max(0.77,h),accent*vary(0.28),5u,1u,0.92,GOLD);
    }
}
fn ground(i:u32) {
    switch form() {
        case f::ESPELETIA,f::PYCNOPHYLLA:{frailejon(i);}
        case f::HERCULES,f::HAMATA,f::RIGIDA_MAT,f::PAEPALANTHUS,f::SYNGONANTHUS,f::VELLOZIA,f::TRIMERA:{alpine(i);}
        case f::CARACASANA,f::ARBOREA,f::BRASILIENSE,f::MACROPHYLLUM,f::LOPHOSORIA:{fern(i);}
        case f::BESSEAE,f::LONGIFOLIUM,f::SOBRALIA:{spray(i);}
        default:{garden(i);}
    }
}
