// TreeGen 2.17.2 nature/canopy.js, paramo.js and garden.js.
// See flora/LICENSE-TreeGen.
import package::flora_common::{p, UP, PI, radial, unit};
import package::flora_lobes::Lobes;
import package::flora_plants_forms as f;
import package::flora_plants_leaves::lobed;
import package::flora_plants_surfaces::{attach, base, accent, TURN, TAU, phase, rand, jitter, vary, form, count, width, detail, tube, bead, fruit, bloom, blade, lamina, ribbon};

const ZERO=vec3f(0);
const WOOD=vec3f(0.171,0.087,0.055);
const GOLD=vec3f(0.815,0.429,0.032);
struct Cane {root:vec3f,d:vec3f,side:vec3f,h:f32,reach:f32}
fn point(b:Cane,t:f32) -> vec3f {
    if form()==f::CHUSQUEA {
        return b.root+UP*b.h*t+b.d*b.reach*pow(t,1.32)+b.side*0.024*sin(6.0*t);
    }
    return b.root+UP*b.h*t+b.d*(b.reach*t*t+0.011*sin(PI*t))+b.side*0.009*sin(t*5.0);
}
fn bamboo(i:u32) {
    let g=form();
    let cane=g==f::CANE;
    let fountain=g==f::FOUNTAIN;
    let chusquea=g==f::CHUSQUEA;
    let edge=sqrt(f32(i)/f32(count()));
    let a=phase+f32(i)*TURN;
    let d=radial(a);
    var h=1.0;
    if i>0u {h=0.72+0.31*rand();}
    let w=width()*(0.88+select(0.21,0.34,chusquea)*rand());
    let n=select(u32(floor(0.5+h*select(select(select(24.0,15.0,fountain),11.0,g==f::BELLY),12.0,cane))),10u,chusquea);
    let foot=d*edge*select(select(select(0.094,0.16,cane),0.11,fountain),0.191,chusquea);
    var reach=select(0.095,0.32,fountain)*edge*(0.5+rand());
    var c=base*vary(0.28);
    let straw=vec3f(0.328,0.184,0.072);
    if chusquea {
        h=0.96+jitter()*0.14-edge*0.317;
        reach=(0.17+rand()*0.16)*edge;
        c=mix(straw,base,0.1+0.52*rand());
    }
    let b=Cane(foot,d,radial(a+0.5*PI),h,reach);
    attach(3u,foot,point(b,1.0));
    var prev=foot;
    var r=w;
    let rows=n*select(select(3u,5u,detail()),2u,chusquea);
    for(var j=1u;j<=rows;j++){
        let t=f32(j)/f32(rows);
        let next=point(b,t);
        let bulge=sin(t*f32(n)*PI);
        let size=w*select(1.0-0.49*t*t,1.0-0.52*t,chusquea)*select(1.0,1.0+0.56*bulge*bulge,g==f::BELLY);
        tube(prev,next,r,size,c,select(8u,12u,detail()));
        prev=next;r=size;
    }
    for(var k=1u;k<n+select(0u,1u,chusquea);k++) {
        let t=f32(k)/f32(n);
        let at=point(b,t);
        let radius=w*(1.0-0.49*t*t);
        if chusquea {
            if k<n {tube(at,point(b,t+0.009),w*(1.37-0.6*t),w,straw*1.24,5u);}
            if k<2u || (k<5u && rand()<0.18) {continue;}
            let angle=a+f32(k)*TURN+0.26*jitter();
            var end=at+UP*(0.063+0.088*rand());
            end+=radial(angle)*(0.038+0.08*rand());
            tube(at,end,w*0.65,0.0016,c,4u);
            let leaf=mix(base,accent,0.13+0.66*rand());
            for(var j=0u;j<8u;j++){
                let root=mix(at,end,0.16+0.114*f32(j));
                let dir=angle+select(-1.0,1.0,j%2u==1u)*(0.36+rand()*1.14);
                let l=0.028+0.052*rand();
                let old=rand()<select(0.12,0.53,j<2u);
                let y=select(0.102,0.024,old)+0.048*rand();
                var leaf_b=lamina(root,radial(dir),UP,l,y,0.0042+rand()*0.0048,0.011,select(leaf,straw,old));
                leaf_b.fold=0.34;leaf_b.curve=0.014*jitter();leaf_b.twist=0.28*jitter();leaf_b.power=0.8;
                ribbon(leaf_b,select(4u,7u,detail()),select(2u,4u,detail()));
            }
            continue;
        }
        tube(point(b,t-0.004),point(b,t+0.003),radius*1.18,radius*1.07,mix(c,vec3f(0.815,0.672,0.324),0.43),select(7u,12u,detail()));
        if cane || t<select(0.41+0.16*cos(f32(i)*7.0),0.235,fountain) {continue;}
        let angle=a+f32(k)*2.96;
        let span=(0.116+0.124*rand())*(1.0-0.58*t);
        let tip=at+radial(angle)*span+UP*(0.061+jitter()*0.023);
        tube(at,tip,width()*0.23,width()*0.063,c,4u);
        for(var j=0u;j<8u;j++){
            let len=(0.061+0.05*rand())*select(select(1.0,0.76,g==f::GIANT),1.15,fountain);
            let side=angle+select(0.76,-0.76,j%2u==1u)+0.36*jitter();
            let curve=jitter()*len*0.17;
            var leaf=lamina(mix(at,tip,0.16+f32(j)*0.119),radial(side),UP,len,len*(0.51-f32(j)*0.15),len*select(0.126,0.151,fountain),len*0.19,accent*vary(0.2));
            leaf.fold=0.23;leaf.curve=curve;
            ribbon(leaf,select(4u,6u,detail()),2u);
        }
    }
    if chusquea {return;}
    let leaves=select(7u,15u,cane);
    for(var j=0u;j<leaves;j++){
        let t=f32(j)/f32(leaves);
        let l=(0.105+0.054*rand())*select(1.0,2.0,cane);
        let twist=0.74*jitter();
        var leaf=lamina(point(b,0.86+t*0.14),radial(f32(j)*TURN+a),UP,l*(1.0-0.81*t),l*(t*1.47-0.46),select(0.011,0.015,cane),l*0.47,accent*vary(0.2));
        leaf.twist=twist;leaf.power=0.57;leaf.flare=-0.54;
        ribbon(leaf,select(7u,12u,detail()),select(4u,6u,detail()));
    }
}

fn tropical(i:u32) {
    let g=form();
    let w=width();
    let banana=g==f::BANANA;
    let screw=g==f::PANDANUS;
    let ti=g==f::TI;
    let croton=g==f::CROTON;
    let ginger=g==f::GINGER || g==f::COSTUS || g==f::SCABER;
    let heliconia=g==f::STRICTA || g==f::ROSTRATA || g==f::CHARTACEA;
    let rosette=g==f::VASE || g==f::BROMELIAD || g==f::WATER_LETTUCE || g==f::IMPERIALIS || g==f::BLANCHETIANA || g==f::LACINIOSA || g==f::VARIEGATA;
    let heart=g==f::EAR || g==f::TARO || g==f::CALADIUM || g==f::MONSTERA || g==f::ANTHURIUM || g==f::VERRUCOSUM || g==f::MAMEI || g==f::PASTAZANUM || g==f::MONTRICHARDIA;
    let cane=g==f::SEGUINE || g==f::MACULATA || g==f::VEITCHIANA;
    var h=0.0;
    if banana {h=0.47;}
    if screw || cane {h=0.56;}
    if ti {h=0.64;}
    if croton {h=0.83;}
    if ginger {h=0.21;}
    if h>0.0 && i==0u {
        let r=select(select(0.021,0.056,banana),0.068,screw);
        var prev=ZERO;
        for(var j=1u;j<=32u;j++){
            let t=f32(j)/32.0;
            let tip=vec3f(0.046*t*t,h*t,0.0);
            tube(prev,tip,r*(1.28-0.49*(t-1.0/32.0)),r*(1.28-0.49*t),select(base,WOOD,screw)*(0.89+0.138*sin(73.0*t)),8u);
            prev=tip;
        }
        if screw {
            for(var j=0u;j<11u;j++){
                let start=UP*(0.11+rand()*0.18);
                tube(start,radial(TURN*f32(j))*(0.21+rand()*0.19),0.029,0.013,WOOD,7u);
            }
        }
    }
    let a=phase+f32(i)*TURN;
    let t=(f32(i)+0.37)/f32(count());
    let d=radial(a);
    let l=(0.89+rand()*0.21)*(1.0-0.3*pow(t,5.0));
    let start=vec3f(0.046*h*1.5,h*select(0.77+0.23*t,0.12+0.88*t,croton||cane),0.0);
    var stalk=0.42;
    if rosette || ti || screw {stalk=0.0;}
    if banana {stalk=0.13;}
    if croton || cane {stalk=0.09;}
    if ginger {stalk=0.66;}
    if g==f::PARADISE || heliconia {stalk=0.59;}
    let at=start+d*stalk*(0.75-0.59*t)*l+UP*stalk*(0.62+0.75*t)*l;
    if stalk>0.0 {tube(start,at,w*select(0.064,0.13,banana),w*0.046,base*vary(0.28),7u);}
    let len=l*select(select(select(select(0.47,0.69,banana),0.31,croton),0.84,rosette),0.59,screw);
    let rise=len*(1.52*t-select(select(0.48,0.64,banana||screw),0.28,rosette));
    var tint=select(0.0,0.63,g==f::CALADIUM);
    if ti || croton || g==f::ALBIVENIS {tint=0.6*rand();}
    let c=mix(base,accent,tint)*vary(0.28);
    var b=lamina(at,d,UP,len*(1.0-0.64*t),rise,w*l,len*select(select(0.235,0.31,rosette),0.46,screw),c);
    b.twist=jitter()*0.39;b.fold=select(0.33,0.21,heart);b.curve=jitter()*0.082;
    b.flare=select(0.035,-0.84,heart);b.ripple=0.074;b.power=select(0.75,0.58,heart);
    let split=g==f::MONSTERA || g==f::SPLIT || banana;
    if split {
        b.curve=0.0;b.twist=0.0;b.flare=0.0;b.reach=len;b.width=w*select(0.34,0.77,banana);
    }
    attach(7u,start,at+d*b.reach+UP*rise);
    ribbon(b,select(14u,24u,detail()),select(6u,10u,detail()));
    if split {
        let cuts=select(select(5u,12u,g==f::SPLIT),7u,g==f::MONSTERA);
        for(var k=0u;k<2u*cuts;k++){
            let j=k%cuts;
            let u=(f32(j)+0.55+0.15*jitter())/(f32(cuts)+0.35);
            let side=radial(a+select(-0.5*PI,0.5*PI,k>=cuts));
            let lobe=w*pow(sin(PI*u),0.54)*(1.12-0.28*u);
            let pt=at+d*len*u+UP*(rise*u+b.arch*4.0*u*(1.0-u));
            let forward=len*select(0.1+0.14*u,0.08,banana);
            let gap=g==f::MONSTERA && j%3u!=1u;
            let root=pt+side*lobe*select(0.12,0.4,gap);
            let offset=side*lobe*0.81+d*forward;
            var pinna=lamina(root,unit(offset),UP,length(offset),-lobe*0.23,len/(2.0*f32(cuts))*select(1.23,1.55,banana),lobe*0.1125,c);
            pinna.power=select(0.54,0.21,banana);pinna.fold=0.15;pinna.twist=0.16*jitter();pinna.ripple=0.08;pinna.tile=2u;
            ribbon(pinna,select(5u,9u,detail()),4u);
            if gap {tube(pt+side*lobe*0.16,root+side*lobe*0.13,w*0.06,w*0.034,c,6u);}
        }
    }
    if i>=select(4u,1u,rosette) || g==f::WATER_LETTUCE {return;}
    if g==f::PARADISE || ginger || rosette || g==f::ANTHURIUM || g==f::PEACE || heliconia || g==f::SINNINGIA {
        let tip=select(d*(0.14+f32(i)*0.042)+UP*(0.65+rand()*0.27),UP*0.58,rosette);
        tube(ZERO,tip,select(0.009,0.028,rosette),0.009,base,7u);
        if g==f::PARADISE {
            var beak=lamina(tip,d,UP,0.28,0.045,0.036,0.028,vec3f(0.162,0.069,0.08));
            beak.fold=1.5;
            ribbon(beak,10u,6u);
            for(var j=0u;j<6u;j++){
                let az=a+0.14*jitter();
                let petal=lamina(tip+d*f32(j)*0.027,radial(az),UP,0.035+0.023*f32(j),0.22-0.024*f32(j),0.024,0.012,select(accent,vec3f(0.063,0.048,0.571),j==2u));
                ribbon(petal,8u,4u);
            }
        } else if heliconia {
            let axis=select(UP,-UP,g==f::ROSTRATA || g==f::CHARTACEA);
            let hook=tip+d*0.23;
            tube(tip,hook,0.008,0.005,base,7u);
            tube(hook,hook+axis*0.49,0.008,0.004,accent,7u);
            for(var j=0u;j<12u;j++){
                let pt=hook+axis*0.043*f32(j);
                let side=select(d,-d,j%2u==1u);
                var petal=lamina(pt,side,UP,0.137,0.069,0.024,0.012,accent*vary(0.24));
                petal.fold=1.12;petal.tile=2u;
                ribbon(petal,9u,6u);
                tube(pt+side*0.106+UP*0.057,pt+side*0.134+UP*0.091,0.009,0.003,GOLD,5u);
            }
        } else if rosette || ginger || g==f::SINNINGIA {
            bloom(tip,UP,select(0.191,0.13,ginger),accent,10u,4u,0.85,vec3f(0.352,0.133,0.701));
        } else {
            var spathe=lamina(tip,d,UP,0.131,0.19,0.092,-0.013,accent);
            spathe.fold=0.51;spathe.flare=-0.42;
            ribbon(spathe,12u,6u);
            tube(tip,tip+d*0.062+UP*0.149,0.015,0.009,vec3f(0.863,0.617,0.136),12u);
        }
    }
}
fn vine(i:u32,a:f32,h:f32,t:f32) -> vec3f {
    return vec3f((f32(i)-f32(count()-1u)*0.5)*0.068+0.077*sin(9.0*t+a)+0.035*cos(16.0*t+3.0*a),t*h,0.077*cos(7.0*t+a)+0.021*sin(23.0*t-a));
}
fn climber(i:u32) {
    let g=form();
    let a=phase+f32(i)*TURN;
    let w=width();
    let h=select(0.68+0.32*rand(),1.0,i==0u);
    var prev=vine(i,a,h,0.0);
    attach(3u,prev,vine(i,a,h,1.0));
    let r=select(0.006,0.014,g==f::LIANA);
    for(var j=1u;j<=38u;j++) {
        let t=f32(j)/38.0;
        let tip=vine(i,a,h,t);
        tube(prev,tip,r*(1.0-0.73*(t-1.0/38.0)),r*(1.0-0.73*t),WOOD,7u);
        prev=tip;
    }
    for(var j=1u;j<24u;j++){
        let t=f32(j)/24.0;
        let at=vine(i,a,h,t);
        let angle=a+f32(j)*2.93;
        let len=w*(1.27+rand());
        let tip=at+radial(angle)*len*0.43+UP*len*0.19;
        tube(at,tip,0.0018,0.001,base,4u);
        if g==f::WISTERIA || g==f::LIANA {
            let end=tip+radial(angle)*len*1.72-UP*len*0.37;
            tube(tip,end,0.002,0.001,base,7u);
            for(var k=0u;k<7u;k++){
                let side=radial(angle+select(1.0,-1.0,k%2u==1u));
                ribbon(lamina(mix(tip,end,f32(k)/7.0),side,UP,len*0.66,-len*0.23,w*0.29,len*0.066,base*vary(0.2)),5u,2u);
            }
        } else if g==f::GRAPE {
            let lobes=Lobes(5.0,1.75,0.27,1.25,0.7,0.17,3.0,2.0,0.1,0.04,1.15);
            lobed(tip,radial(angle)*(0.55+0.3*rand())-UP*0.6,radial(angle)*0.6+UP,len*0.62,lobes,4u,0.5,0.06,base);
        } else {
            var c=base;
            if g==f::POTHOS {c=mix(base,accent,rand()*0.63);}
            var b=lamina(tip,radial(angle),UP,len,-len*0.84,w,0.1*len,c*vary(0.2));
            b.flare=-0.54;b.power=0.54;b.ripple=0.12;
            ribbon(b,16u,select(4u,6u,detail()));
        }
        if t>0.42 && j%6u==0u {
            if g==f::CLIMBING_ROSE {bloom(tip,UP,0.038,accent,9u,3u,0.51,GOLD);}
            if g==f::GRAPE || g==f::WISTERIA {
                let l=select(0.241,0.115,g==f::GRAPE);
                tube(tip,tip-UP*l,0.0025,0.0012,base,7u);
                for(var k=0u;k<31u;k++){
                    let pt=tip-UP*l*f32(k)/31.0+radial(f32(k)*TURN)*0.026*(1.0-f32(k)/34.0);
                    bead(pt,UP,0.015,select(0.024,0.017,g==f::GRAPE),1.0,accent*vary(0.28),3u,5u,4u);
                }
            }
        }
    }
}
fn plantation(i:u32) {
    let g=form();
    if g==f::CANE {bamboo(i);return;}
    let tea=g==f::TEA;
    let tobacco=g==f::TOBACCO;
    let cotton=g==f::COTTON;
    let coffee=g==f::COFFEE;
    let cocoa=g==f::COCOA;
    let a=phase+f32(i)*TURN;
    let t=(f32(i)+0.5)/f32(count());
    let w=width();
    if i==0u {tube(ZERO,UP,select(0.022,0.043,cocoa),0.005,select(WOOD,base,tobacco),12u);}
    if tobacco {
        let start=UP*(0.07+0.78*t);
        var b=lamina(start,radial(a),UP,0.38-0.19*t,0.19*t-0.079,w*(1.0-0.51*t),0.15,base);
        attach(7u,start,start+b.dir*b.reach+UP*b.rise);
        b.ripple=0.16;b.twist=0.31*jitter();
        ribbon(b,12u,6u);
        if i<9u {
            let pt=radial(a)*0.058+UP*(1.0+0.085*rand());
            tube(UP,pt,0.004,0.009,base,7u);
            bloom(pt,UP,0.036,accent,5u,1u,0.57,GOLD);
        }
        return;
    }
    let start=UP*select(select(0.126+0.722*t,0.38+0.54*t,cocoa),0.031,tea);
    let end=radial(a)*select(select(0.486,0.34,cotton),0.57,tea)*(1.0-0.58*t*t*t)+UP*(select(start.y+0.106,0.81,tea)+select(0.131,0.14,tea)*rand());
    attach(3u,start,end);
    tube(start,end,select(0.012,0.016,tea),0.003,WOOD,7u);
    for(var j=1u;j<=9u;j++){
        let v=f32(j)/9.0;
        let node=mix(start,end,v);
        for(var k=0u;k<2u;k++){
            let angle=a+select(1.0,-1.0,k==1u)*(1.16-0.48*v);
            var b=lamina(node,radial(angle),UP,w*select(3.4,1.62,cotton),select(-0.083+0.05*jitter(),0.12,tea),w,0.082,mix(base,accent,select(0.0,pow(v,4.0)*0.67,tea)));
            b.ripple=select(0.057,0.116,coffee);
            ribbon(b,select(7u,13u,cotton),select(4u,6u,detail()));
            if coffee && j<8u {
                for(var m=0u;m<3u;m++){
                    let pt=node+radial(angle+f32(m))*0.021+UP*0.011*jitter();
                    bead(pt,UP,0.014,0.016,1.0,select(base,accent,rand()<0.74),3u,6u,4u);
                }
            }
        }
    }
    if cocoa {
        let pod=radial(a)*0.074+UP*(0.23+f32(i)*0.056);
        tube(UP*(pod.y+0.043),pod,0.006,0.005,WOOD,7u);
        bead(pod,unit(radial(a)*0.34-UP*0.94),0.037,0.082,1.0,accent*vary(0.28),3u,24u,11u);
    }
    if cotton {
        bloom(end,UP,0.084,base,4u,1u,0.41,GOLD);
        for(var k=0u;k<4u;k++){fruit(end+radial(f32(k)*TURN)*0.039+UP*0.038,0.044,0.055,accent*vary(0.28));}
    }
}
