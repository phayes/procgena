// TreeGen 2.17.2 nature/forest-floor.js, carpets.js, garden.js and
// paramo.js. See flora/LICENSE-TreeGen.
import package::flora_common::{UP, PI, radial, unit};
import package::flora_plants_forms as f;
import package::flora_plants_surfaces::{attach, base, accent, TURN, TAU, phase, rand, jitter, vary, form, count, width, detail, tube, bead, fruit, bloom, blade, lamina, ribbon};
import package::flora_plants_epiphytes::{fern, spray};
import package::flora_plants_edible::kitchen;
import package::flora_plants_leaves::{toothed, Serrate};

const ZERO=vec3f(0);
const GOLD=vec3f(0.815,0.429,0.032);
const WOOD=vec3f(0.181,0.091,0.041);

fn moss(i:u32) {
    let g=form();
    let a=f32(i)*TURN+phase;
    let w=width();
    let q=sqrt(f32(i)/f32(count()));
    if g==f::HAIRCAP || g==f::CUSHION {
        let r=0.55+0.44*rand();
        let pt=radial(a)*w*q+UP*0.086*rand();
        attach(7u,pt,pt+UP*r*0.57);
        bead(pt,UP,r,r*0.57,1.0,base*vary(0.28),3u,14u,10u);
        for(var k=0u;k<96u;k++){
            let u=sqrt(f32(k)/97.0);
            let d=radial(f32(k)*TURN);
            let root=pt+d*r*u+UP*r*0.56*sqrt(1.0-u*u);
            let h=0.084+rand()*0.108;
            let colour=mix(base,accent,rand());
            ribbon(lamina(root,d,UP,0.088,h,0.047,0.0088,colour*vary(0.28)),4u,2u);
            if g==f::HAIRCAP && k%13u==0u {
                var tip=root+radial(f32(k))*0.18*jitter();
                tip.y+=0.51+rand()*0.42;
                tube(root,tip,0.008,0.004,vec3f(0.309,0.063,0.031),7u);
                bead(tip,UP,0.032,0.061,1.0,vec3f(0.558,0.258,0.059),3u,5u,4u);
            }
        }
        return;
    }
    let feather=g==f::FEATHER;
    let silver=g==f::BRYUM;
    let r=w*(1.0+0.24*jitter());
    let foot=radial(a)*q*select(1.01,0.579,feather);
    let h=(1.0-0.25*q)*(0.68+0.32*rand());
    let c=base*vary(0.59);
    attach(7u,foot,foot+UP*h);
    if g==f::MARCHANTIA {
        for(var j=0u;j<3u;j++){
            var b=lamina(foot,radial(a+(f32(j)-1.0)*1.17),UP,r*2.7,0.056,r*0.86,0.07,c);
            b.power=0.42;b.ripple=0.13;b.flare=0.69;b.fold=0.26;
            ribbon(b,select(11u,18u,detail()),select(4u,6u,detail()));
        }
        if i%3u==0u {
            let top=foot+radial(a)*0.18+UP*h;
            tube(foot,top,0.021,0.014,accent,7u);
            for(var k=0u;k<8u;k++){
                var cap=lamina(top,radial(TAU*f32(k)/8.0),UP,0.249,-0.126,0.096,0.032,mix(accent,c,0.39));
                cap.flare=0.61;cap.power=0.44;
                ribbon(cap,7u,select(5u,8u,detail()));
            }
        }
    } else if feather {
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
    } else {
        let height=h*select(0.71,0.475,silver);
        let top=foot+UP*height;
        bead(foot+UP*height*0.48,UP,r*select(1.27,1.49,silver),height*0.56,1.0,c,3u,9u,7u);
        if !silver {
            for(var j=0u;j<7u;j++){
                let end=top+radial(a+f32(j)*TURN)*r*1.43-UP*r*0.86;
                tube(top,end,0.041,0.031,c,7u);
                for(var k=0u;k<5u;k++){
                    bead(mix(top,end,f32(k+1u)/5.0),UP,0.061,0.089,1.0,mix(c,accent,0.57)*vary(0.28),3u,5u,3u);
                }
            }
        }
        for(var j=0u;j<select(13u,18u,silver);j++){
            let t=f32(j)/18.0;
            var b=lamina(top+UP*(t-0.76)*r,radial(a+f32(j)*TURN),UP,r*(1.58-t),r*(0.34+t),r*0.39,0.051,mix(c,accent,0.26+t*0.71));
            b.fold=0.56;
            ribbon(b,5u,2u);
        }
        if silver && i%5u==0u {
            let end=top+radial(a)*0.143+UP*h*0.79;
            tube(top,end,0.012,0.006,c,7u);
            bead(end,unit(radial(a)*0.41+UP*0.912),0.043,0.091,1.0,accent,3u,8u,5u);
        }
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
    if g==f::GRASSTREE {
        let at=UP*0.51;
        if i==0u {
            var prev=ZERO;
            for(var k=1u;k<=29u;k++){
                let u=f32(k)/29.0;
                let pos=vec3f(0.031*sin(3.0*u),0.518*u,0.0);
                tube(prev,pos,0.099+0.011*sin(12.0*(u-1.0/29.0)),0.099+0.011*sin(12.0*u),vec3f(0.051,0.033,0.024),24u);
                prev=pos;
            }
            tube(at,UP,0.009,0.007,base,7u);
            tube(UP,UP*1.53,0.017,0.014,accent,12u);
        }
        var b=lamina(at,radial(f32(i)*TURN),UP,0.43*(1.0-0.76*t),0.55*t-0.238,w,0.158,select(base,vec3f(0.371,0.254,0.098),t<0.16));
        b.curve=jitter()*0.06;
        attach(7u,at,at+b.dir*b.reach+UP*b.rise);
        ribbon(b,8u,2u);
        return;
    }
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
fn garden(i:u32) {
    let g=form();
    let shrubby=g==f::ARCTIC || g==f::SALTBUSH || g==f::EMU || g==f::CROWBERRY;
    let rosette=g==f::DANDELION || g==f::TULIP || g==f::DOCK || g==f::COTTON_GRASS || g==f::SAXIFRAGE || g==f::AVENS;
    let creeping=g==f::ARCTIC || g==f::CROWBERRY || g==f::BINDWEED || g==f::DESERT_PEA || g==f::CLOVER || g==f::PES_CAPRAE;
    let a=phase+TURN*f32(i);
    let h=(0.58+0.42*rand())*select(1.0,0.39,creeping);
    let r=sqrt(f32(i)/f32(count()));
    let w=width();
    let b=Stem(a,f32(i),r,h,select(select(0.25,0.59,shrubby),0.82,creeping));
    let foot=radial(a)*r*select(0.24,0.14,shrubby);
    let top=path(b,1.0);
    attach(3u,foot,top);
    if g==f::COTTON_GRASS {tube(foot,top,0.005,0.002,base,7u);}
    else {
        var prev=path(b,0.0);
        let size=select(0.007,0.014,shrubby);
        for(var j=1u;j<=8u;j++){
            let t=f32(j)/8.0;
            let next=path(b,t);
            tube(prev,next,size*(1.07-0.58*(t-0.125)),size*(1.07-0.58*t),select(base,WOOD,shrubby),5u);
            prev=next;
        }
    }
    if g==f::CLOVER {
        for(var j=0u;j<3u;j++){
            var leaf=lamina(top,radial(a+f32(j)*TAU/3.0),UP,0.119,0.025,0.072,0.0119,base);
            leaf.power=0.49;leaf.flare=0.72;
            ribbon(leaf,select(7u,12u,detail()),select(4u,6u,detail()));
        }
        if i%3u==0u {
            let tip=top+UP*0.185;
            tube(top,tip,0.006,0.003,base,7u);
            for(var k=0u;k<31u;k++){
                let y=f32(k)/16.0-1.0;
                let d=radial(f32(k)*TURN)*sqrt(1.0-y*y)+UP*y;
                bead(tip+d*0.07,d,0.023,0.044,1.0,mix(accent,vec3f(0.591,0.22,0.3),rand()*0.45),3u,5u,3u);
            }
        }
        return;
    }
    let n=select(select(select(9u,11u,g==f::LAVENDER),22u,shrubby),select(6u,3u,g==f::TULIP),rosette);
    let serrated=g==f::THISTLE || g==f::NETTLE || g==f::DANDELION || g==f::MARIGOLD;
    for(var k=0u;k<n;k++){
        let t=(f32(k)+0.5)/f32(n);
        let dir=f32(k)*TURN+a;
        let len=w*select(select(3.19,2.47,shrubby),4.9,rosette)*(0.78+0.45*rand());
        let pt=path(b,select(0.13+0.852*t,0.028*f32(k),rosette));
        if g==f::DESERT_PEA {
            let end=pt+radial(dir)*0.196;
            tube(pt,end,0.004,0.002,base,7u);
            for(var j=0u;j<7u;j++){
                let side=radial(dir+select(1.0,-1.0,j%2u==1u));
                ribbon(lamina(mix(pt,end,f32(j)/7.0),side,UP,0.075,0.029,0.023,0.0075,base),4u,2u);
            }
        } else if g==f::ROSE {
            // Two pairs of toothed leaflets along a stalk, and one at its end.
            let along=unit(radial(dir)+UP*(0.35+0.25*jitter()));
            let side=radial(dir+0.5*PI);
            let reach=0.135*(0.85+0.3*rand());
            tube(pt,pt+along*reach,0.0032,0.002,base,5u);
            for(var j=0u;j<5u;j++){
                let pair=f32((j+1u)/2u);
                let way=select(-1.0,1.0,j%2u==1u);
                let out=select(along*0.42+side*way,along,j==0u);
                let at=pt+along*reach*(1.0-0.33*pair);
                toothed(at,out,cross(side,along),reach*(0.52-0.05*pair),0.37,select(way,0.0,j==0u),Serrate(7u,2u,0.03,0.11,0.05,0.5,0.62,0.35,0.24,0.9,0.0,0.05),base);
            }
        } else {
            let twist=0.42*jitter();
            let rise=select(len*(0.13+0.59*jitter()),0.29+rand()*0.41,g==f::TULIP);
            var leaf=lamina(pt,radial(dir),UP,len,rise,w,len*0.28,base*vary(0.2));
            leaf.twist=twist;leaf.fold=select(0.23,0.66,g==f::TULIP);
            leaf.power=0.66;leaf.flare=select(0.0,0.89,g==f::DANDELION);
            if g==f::COTTON_GRASS {leaf.reach=0.13+0.24*rand();leaf.rise=0.32+rand()*0.41;leaf.arch=0.13;}
            if g==f::HYPOESTES {leaf.reach*=0.48;leaf.width*=0.49;leaf.rise*=0.3;leaf.arch*=0.4;}
            ribbon(leaf,select(select(5u,9u,detail()),17u,serrated),select(4u,2u,shrubby));
        }
        if g==f::CROWBERRY && k%5u==0u {fruit(pt,0.046,0.041,accent);}
        if g==f::EMU && k%5u==1u {
            let end=pt+radial(dir)*0.11;
            tube(pt,end,0.012,0.024,accent,7u);
            bloom(end,radial(dir),0.038,accent,5u,1u,0.51,GOLD);
        }
    }
    if (g==f::DANDELION && i%3u==1u) || g==f::COTTON_GRASS {
        let ball=g==f::DANDELION;
        let m=select(47u,90u,detail());
        fruit(top,0.032,0.041,vec3f(0.617,0.509,0.231));
        for(var k=0u;k<m;k++){
            let y=select(rand(),2.0*(f32(k)+0.5)/f32(m)-1.0,ball);
            let d=radial(f32(k)*TURN)*sqrt(1.0-y*y)+UP*y;
            let tip=top+d*select(0.061,0.141,ball)+UP*select(0.077*rand(),0.0,ball);
            tube(top,tip,0.0013,0.0009,vec3f(0.723,0.604,0.366),3u);
            bead(tip,select(UP,d,ball),select(0.016,0.011,ball),select(0.044,0.012,ball),1.0,vec3f(0.973,0.913,0.746),3u,4u,3u);
        }
        return;
    }
    let axis=unit(radial(a)*0.22+UP*0.975);
    let c=accent*vary(0.28);
    let scale=max(0.77,h);
    switch g {
        case f::TULIP:{bloom(top,axis,0.105*scale,c,6u,2u,1.72,GOLD);}
        case f::ROSE:{bloom(top,axis,0.098*scale,c,9u,4u,0.58,GOLD);}
        case f::DAHLIA:{bloom(top,axis,0.151*scale,c,16u,5u,0.27,GOLD);}
        case f::PEONY:{bloom(top,axis,0.183*scale,c,13u,5u,0.65,GOLD);}
        case f::MARIGOLD:{bloom(top,axis,0.115*scale,c,11u,4u,0.42,GOLD);}
        case f::AVENS:{bloom(top,axis,0.174*scale,c,8u,1u,0.19,GOLD);}
        case f::SAXIFRAGE:{bloom(top,axis,0.128*scale,c,5u,1u,0.31,GOLD);}
        case f::DANDELION:{bloom(top,axis,0.13*scale,c,27u,3u,0.16,GOLD);}
        case f::BINDWEED,f::PES_CAPRAE:{bloom(top,axis,0.146*scale,c,5u,1u,0.92,GOLD);}
        case f::DOCK,f::LAVENDER,f::NETTLE,f::ARCTIC:{
            let m=select(select(22u,13u,g==f::ARCTIC),39u,g==f::DOCK);
            for(var k=0u;k<m;k++){
                let t=f32(k)/f32(m);
                let size=select(0.021,0.037,g==f::DOCK)*(1.0-0.58*t);
                let pt=path(b,0.72+0.28*t)+radial(f32(k)*TURN)*size;
                bead(pt,UP,size*0.73,size*1.28,1.0,accent*vary(0.28),3u,5u,3u);
            }
        }
        case f::THISTLE:{
            fruit(top,0.073,0.092,base);
            for(var j=0u;j<68u;j++){
                let tip=top+radial(f32(j)*TURN)*0.066*sqrt(f32(j)/68.0)+UP*0.067;
                let end=tip+UP*(0.074+0.023*rand());
                tube(tip,end,0.005,0.002,accent*vary(0.28),3u);
            }
        }
        case f::DESERT_PEA:{
            for(var k=0u;k<4u;k++){
                let dir=f32(k)*PI*0.5;
                let tip=top+radial(dir)*0.077;
                var petal=lamina(tip,radial(dir),UP,0.082,0.219,0.061,-0.029,accent);
                petal.fold=0.78;petal.tile=2u;
                ribbon(petal,7u,4u);
                fruit(tip,0.042,0.055,vec3f(0.021,0.007,0.015));
            }
        }
        default:{}
    }
}
fn ground(i:u32) {
    switch form() {
        case f::BASIL,f::MINT,f::DILL,f::THYME,f::SAGE,f::PARSLEY,f::CHIVES,f::CORIANDER:{kitchen(i);}
        case f::ESPELETIA,f::PYCNOPHYLLA:{frailejon(i);}
        case f::HERCULES,f::GRASSTREE,f::HAMATA,f::RIGIDA_MAT,f::PAEPALANTHUS,f::SYNGONANTHUS,f::VELLOZIA,f::TRIMERA:{alpine(i);}
        case f::CARACASANA,f::ARBOREA,f::BRASILIENSE,f::MACROPHYLLUM,f::LOPHOSORIA:{fern(i);}
        case f::BESSEAE,f::LONGIFOLIUM,f::SOBRALIA:{spray(i);}
        default:{garden(i);}
    }
}
