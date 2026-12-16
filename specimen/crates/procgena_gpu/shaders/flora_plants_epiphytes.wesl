// TreeGen 2.17.2 nature/epiphytes.js, ecuador-epiphytes.js,
// ecuador-orchids.js, madagascar-flowers.js and ecuador-ferns.js.
// See flora/LICENSE-TreeGen.
import package::flora_common::{p, UP, PI, radial, unit, reserve};
import package::flora_plants_forms as f;
import package::flora_plants_surfaces::{attach, part, sample_at, quad, base, accent, TURN, TAU, phase, rand, jitter, vary, form, count, width, detail, tube, bead, fruit, bloom, blade, lamina, ribbon};

const ZERO=vec3f(0);
const VIOLET=vec3f(0.136,0.038,0.407);
const GOLD=vec3f(0.947,0.565,0.031);

fn fern(i:u32) {
    let g=form();
    let tall=g==f::CARACASANA;
    let tree=tall || g==f::ARBOREA;
    let low=g==f::LOPHOSORIA;
    let red=g==f::BRASILIENSE;
    let fans=g==f::MACROPHYLLUM;
    let whole=g==f::SERRATUM;
    let trunk=radial(phase)*0.023+UP*select(select(select(0.056,0.188,low),0.693,tree),0.976,tall);
    if tree && i==0u {
        tube(ZERO,trunk,0.028,0.036,vec3f(0.093,0.042,0.021),12u);
        for(var j=0u;j<122u;j++){
            let pos=trunk*f32(j)/122.0+radial(phase+TURN*f32(j))*0.028;
            bead(pos,UP,0.008,0.023,0.693,accent,0u,5u,4u);
        }
        for(var k=0u;k<3u;k++){
            let dir=radial(phase+TURN*f32(k));
            let end=trunk+dir*0.07+UP*(0.146+0.03*jitter());
            tube(trunk,end,0.008,0.005,accent,6u);
            var prev=end;
            for(var j=1u;j<=18u;j++){
                let t=f32(j)/18.0;
                let pt=end+dir*0.029*(1.0-(1.0-t)*cos(8.0*t))+UP*0.029*(1.0-t)*sin(8.0*t);
                tube(prev,pt,0.004,0.004,accent,6u);
                prev=pt;
            }
        }
    } else if !tree && !whole && i==0u {tube(ZERO,trunk,0.039,0.031,base,7u);}
    let a=phase+f32(i)*TURN;
    let t=(f32(i)+0.5)/f32(count());
    let theta=select(select(0.056,-0.274,low),-0.625,tree)+t*select(select(1.389,1.44,low),1.826,tree);
    let len=select(select(select(0.796,0.827,low),0.563,tree),0.424,tall)*(0.91+0.14*rand());
    let axis=radial(a)*len*cos(theta)+UP*len*sin(theta);
    if whole {
        attach(7u,ZERO,axis);
        var b=lamina(ZERO,radial(a),UP,len*cos(theta),len*sin(theta),width(),0.161,base);
        b.twist=jitter()*0.428;b.power=0.548;b.ripple=0.157;b.flare=0.482;
        ribbon(b,27u,8u);
        return;
    }
    attach(11u,trunk,trunk+axis);
    let c=select(base,accent,(red && t>0.812) || (fans && t>0.887));
    var prev=trunk;
    for(var j=1u;j<=17u;j++){
        let u=f32(j)/17.0;
        let tip=trunk+axis*u+UP*len*0.769*u*(1.0-u);
        tube(prev,tip,0.006-0.0049*(u-1.0/17.0),0.006-0.0049*u,select(select(c,vec3f(0.034,0.019,0.01),fans),accent,tree),5u);
        prev=tip;
    }
    let pairs=select(select(28u,19u,tree||low),7u,fans);
    for(var j=0u;j<2u*pairs;j++){
        let side=select(-1.0,1.0,j%2u==1u);
        let u=(f32(j/2u)+0.48+0.236*side)/f32(pairs);
        let s=0.201+0.796*u;
        let d=radial(a+side*(1.418-0.555*u));
        let l=width()*select(1.05,0.864,fans)*sqrt(1.0-pow(u,1.87))*select(1.0,1.31-0.54*u,low);
        let root=trunk+axis*s+UP*len*0.769*s*(1.0-s);
        var b=lamina(root,d,UP,l,select(-0.127,-0.257,fans)*l,select(select(0.021,0.018,red),0.063,fans),l*0.197,c);
        b.fold=0.245;b.power=select(0.711,0.48,fans);b.flare=select(0.039,0.62,fans);
        ribbon(b,select(6u,19u,tree||low),2u);
    }
}

fn orchid(at:vec3f,a:f32,radius:f32) {
    let g=form();
    let dancing=g==f::ONCIDIUM;
    let moth=g==f::MOTH;
    let corsage=g==f::CATTLEYA || g==f::PURPURATA || g==f::MAXIMA || g==f::SOBRALIA;
    let spider=g==f::CAUDATA || g==f::ARCUIGERA;
    let slipper=g==f::BESSEAE || g==f::LONGIFOLIUM;
    let r=radius*(1.0+0.12*jitter());
    let axis=unit(radial(a)+UP*(0.18+0.16*jitter()));
    let right=radial(a+0.5*PI);
    let top=unit(cross(right,axis));
    var lip=vec3f(0.451,0.004,0.141);
    if g==f::COCCINEA {lip=vec3f(0.965,0.127,0.012);}
    if g==f::PURPURATA {lip=vec3f(0.314,0.015,0.109);}
    if moth {lip=vec3f(1.0,0.546,0.025);}
    if dancing {lip=vec3f(1.0,0.708,0.021);}
    let throat=select(vec3f(0.947,0.468,0.04),vec3f(0.376,0.05,0.01),dancing);
    let angles=array<f32,6>(0.0,-2.29,2.29,-1.25,1.25,PI);
    for(var j=0u;j<6u;j++){
        let lower=j==5u;
        let sepal=j<3u;
        let d=top*cos(angles[j])+right*sin(angles[j]);
        var size=r*select(select(1.0,0.89,sepal),select(select(0.48,0.9,corsage),1.08,dancing),lower);
        var w=size*select(select(select(0.38,0.59,corsage),0.618,moth),select(0.234,0.34,moth),sepal);
        if lower {w=size*select(0.61,0.79,dancing);}
        if spider || (g==f::NOCTURNUM && !lower) {size*=2.38;w*=0.35;}
        if (g==f::VAMPIRA && sepal) || (g==f::LONGIFOLIUM && (j==3u || j==4u)) {size*=2.81;w*=0.51;}
        if g==f::VEXILLARIA || g==f::MACROPHYLLA {w*=1.36;}
        let root=at+axis*f32(j)*0.033*r;
        if slipper && lower {
            bead(root+axis*0.31*r-top*0.28*r,axis,r*0.43,r*0.51,0.96,accent,2u,14u,8u);
            continue;
        }
        let c=select(select(accent,accent*0.84,sepal),lip,lower);
        var b=lamina(root,d,axis,size,select(0.17,0.48,lower)*r,w,select(0.066,0.126,lower)*r,c);
        b.tile=2u;b.flare=select(0.61,1.43,lower);b.fold=select(0.15,0.82,lower);
        b.power=select(0.65,0.42,lower);b.ripple=select(0.052,0.162,corsage);b.twist=jitter()*0.19;
        if g==f::GONGORA {b.arch*=4.0;b.twist+=0.38;}
        ribbon(b,select(8u,14u,detail()),select(4u,8u,detail()));
        if lower && g==f::MEDUSAE {
            for(var k=0u;k<29u;k++){
                let pt=root+right*r*(f32(k)/29.0-0.5);
                tube(pt,pt-UP*r*(0.8+rand())+axis*r*0.63,0.018*r,0.005*r,accent,3u);
            }
        }
    }
    bead(at+axis*r*0.238,axis,r*0.123,r*0.172,1.0,throat,3u,8u,5u);
    bead(at+axis*r*0.373,axis,r*0.086,r*0.114,1.0,vec3f(1.0,0.895,0.54),3u,6u,4u);
}
fn madagascar(i:u32) {
    let g=form();
    let tiny=g==f::CITRATA;
    let chain=tiny || g==f::FASTUOSA || g==f::ARTICULATA;
    let fan=g==f::LEONIS;
    let erect=g==f::EBURNEUM;
    let low=g==f::MAGDALENAE;
    let n=select(select(select(11u,15u,erect),6u,chain),7u,fan);
    let top=UP*select(select(0.556,0.22,fan||low),0.101,chain);
    attach(3u,ZERO,top);
    if i==0u {
        tube(ZERO,top,0.031,0.023,base,7u);
        for(var j=0u;j<n;j++){
            let q=f32(j)/f32(n);
            let at=top*(0.126+0.874*q);
            let a=phase+f32(j%2u)*PI+0.265*jitter()+0.24*sin(f32(j)*0.7)+select(0.0,1.09,erect||g==f::ARTICULATA);
            let len=select(select(0.562,0.424,fan),0.381,chain)*(1.0-0.48*q*q+0.11*jitter());
            let rise=len*(q*select(1.14,1.67,fan)-select(0.235,0.437,chain));
            var b=lamina(at,radial(a),UP,len,rise,len*select(select(0.142,0.231,fan),0.302,chain),len*select(0.244,0.36,fan),base);
            b.flare=select(select(0.107,0.43,chain),-0.448,fan);b.fold=0.39;b.twist=0.266*jitter();b.power=select(0.326,0.759,fan);
            ribbon(b,14u,6u);
        }
    }
    for(var j=0u;j<select(select(1u,2u,chain||erect),3u,tiny);j++){
        let a=phase+1.19+f32(j)*2.32+select(0.0,1.786,low);
        let start=top*select(0.758,0.402,chain);
        let reach=select(select(select(select(0.479,0.494,erect),0.353,fan),0.433,chain),0.26,tiny);
        let rise=select(select(select(select(0.19,0.551,erect),-0.083,low),-0.45,chain),-0.697,tiny);
        if i==0u {
            var prev=start;
            for(var k=1u;k<=15u;k++){
                let v=f32(k)/15.0;
                let pt=start+radial(a)*(reach*pow(v,0.786)+0.121*sin(PI*v))+UP*(rise*v+0.181*sin(PI*v));
                tube(prev,pt,0.014-0.008*(v-1.0/15.0),0.014-0.008*v,base,6u);
                prev=pt;
            }
        }
        let t=1.0-f32(i)/f32(count())*select(select(0.486,0.734,erect),0.873,chain);
        let facing=a+select(-1.0,1.0,i%2u==1u)*(select(0.518,0.735,tiny)+0.204*jitter());
        let node=start+radial(a)*(reach*pow(t,0.786)+0.121*sin(PI*t))+UP*(rise*t+0.181*sin(PI*t));
        let centre=node+radial(facing)*0.052+UP*0.016;
        tube(node,centre,0.006,0.008,base,7u);
        let spur=select(select(select(select(select(0.214,0.104,erect),0.296,fan),0.053,tiny),0.297,g==f::ARTICULATA),0.578,g==f::SESQUIPEDALE);
        var prev=centre;
        for(var k=1u;k<=12u;k++){
            let v=f32(k)/12.0;
            let pt=centre-radial(facing)*spur*(0.38*v+0.123*sin(PI*v))-UP*spur*v;
            tube(prev,pt,0.007*(1.1-v),0.007*(1.0-v)+0.0003,accent,5u);
            prev=pt;
        }
        orchid(centre,facing,width()*(1.0+0.072*jitter()));
    }
}
fn spray(i:u32) {
    let g=form();
    let moth=g==f::MOTH;
    let cane=g==f::COOKTOWN;
    let dancing=g==f::ONCIDIUM;
    let hanging=g==f::GONGORA || g==f::VAMPIRA;
    let erect=g==f::SOBRALIA || g==f::NOCTURNUM || g==f::MEDUSAE;
    let a=phase+f32(i)*TURN;
    let r=select(0.148*sqrt(f32(i)/f32(count())),0.0,moth);
    let foot=radial(a)*r;
    var h=0.273+0.074*rand();
    if moth {h=0.078;}
    if cane {h=0.38+0.29*rand();}
    if dancing {h=0.145;}
    if erect {h=(0.88+0.161*jitter())*select(1.0,0.476,g==f::MEDUSAE);}
    let tip=foot+radial(a)*h*0.32+UP*h;
    attach(3u,foot,tip);
    if !moth || i==0u {
        if cane || erect {
            var prev=foot;
            for(var k=1u;k<=32u;k++){
                let t=f32(k)/32.0;
                let pt=mix(foot,tip,t);
                let size=0.022*(0.75+0.39*sin(PI*t)+0.131*cos(16.0*PI*t));
                tube(prev,pt,size,size*0.98,base,8u);
                prev=pt;
            }
        } else if !moth {bead((foot+tip)*0.5,unit(tip-foot),h*0.243,h*0.55,1.0,base,1u,9u,6u);}
        let leaves=select(select(select(select(2u,4u,dancing),6u,cane || erect),7u,moth),1u,g==f::PURPURATA || g==f::COCCINEA);
        for(var j=0u;j<leaves;j++){
            let dir=a+f32(j)*PI+0.237*jitter();
            let len=select(select(select(0.278,0.428,dancing),0.224,cane),0.362,moth)*(0.82+0.31*rand());
            let start=mix(foot,tip,select(select(0.91,0.02+f32(j)*0.16,moth),0.31+f32(j)*0.125,cane||erect));
            let rise=len*select(select(select(0.8,0.92,dancing),0.32,cane||erect),0.13*f32(j)-0.19,moth);
            let span=len*select(select(select(0.244,0.066,dancing),0.151,cane||erect),0.31,moth);
            var b=lamina(start,radial(dir),UP,len,rise,span,len*0.28,base);
            b.fold=0.32;b.flare=0.36;b.twist=0.38*jitter();b.power=select(0.67,0.48,moth);
            ribbon(b,select(10u,16u,detail()),select(4u,6u,detail()));
        }
        for(var j=0u;j<select(3u,8u,moth);j++){
            let dir=a+f32(j)*TURN;
            var prev=foot;
            for(var k=1u;k<=10u;k++){
                let t=f32(k)*0.1;
                let pos=foot+radial(dir+sin(t*7.0+f32(i))*0.24)*t*0.236+UP*0.064*t*sin(t*PI);
                tube(prev,pos,0.012*(1.0-0.87*(t-0.1)),0.012*(1.0-0.87*t),vec3f(0.314,0.418,0.25),5u);
                prev=pos;
            }
        }
    }
    if erect {orchid(tip,a,select(select(0.165,0.152,g==f::MEDUSAE),0.11,g==f::SOBRALIA));return;}
    if i>=select(3u,4u,dancing||cane) && !moth {return;}
    let dir=a+0.31*jitter();
    let reach=select(select(select(0.21,0.27,cane),0.31,dancing),0.53,moth)*(0.93+0.19*jitter());
    let rise=select(select(select(select(0.33,0.38,cane),0.86,dancing),0.79,moth),-0.55,hanging)*(0.94+0.16*jitter());
    let axis=radial(dir)*reach;
    let power=select(1.66,2.58,moth);
    let curve=select(0.19,0.64,moth);
    var prev=tip;
    for(var j=1u;j<=14u;j++){
        let t=f32(j)/14.0;
        let pos=tip+axis*pow(t,power)+UP*rise*t*(1.0+curve*(1.0-t));
        tube(prev,pos,0.0094*(1.0-0.75*(t-1.0/14.0)),0.0094*(1.0-0.75*t),base*0.69,6u);
        prev=pos;
    }
    let levels=select(select(select(select(3u,5u,cane),8u,dancing),7u,moth),2u,g==f::COCCINEA);
    for(var k=0u;k<levels;k++){
        let t=0.39+0.59*f32(k)/f32(levels-1u);
        let node=tip+axis*pow(t,power)+UP*rise*t*(1.0+curve*(1.0-t));
        let facing=dir+select(-1.0,1.0,k%2u==1u)*(0.93+0.29*jitter());
        let len=select(width()*0.72,0.209*(1.0-0.54*t),dancing);
        let end=node+radial(facing)*len+UP*0.44*len;
        tube(node,end,0.004,0.0023,base,7u);
        if k+1u==levels {
            bead(end,radial(facing)*0.8+UP*0.6,width()*0.24,width()*0.37,1.0,mix(base,accent,0.56),3u,8u,5u);
        } else if dancing {
            for(var m=0u;m<3u;m++){
                let root=mix(node,end,0.33+f32(m)*0.33);
                let d=facing+select(-1.14,1.14,m%2u==1u);
                let pt=root+radial(d)*0.041+UP*0.024;
                tube(root,pt,0.0025,0.001,base,5u);
                orchid(pt,d,width()*0.72);
            }
        } else {orchid(end,facing,width()*(1.0-0.23*t));}
    }
}

fn tillandsia(i:u32) {
    let g=form();
    let a=phase+f32(i)*TURN;
    let t=f32(i)/f32(count());
    let w=width();
    let red=g==f::BLUSH;
    let quill=g==f::QUILL;
    if g==f::SPANISH || g==f::BACCIFERA {
        let h=0.46+0.53*rand();
        let loops=5.0+rand()*6.0;
        let root=radial(a)*sqrt(t)*0.128+UP;
        attach(3u,root,root-UP*h);
        var prev=root;
        for(var j=1u;j<=31u;j++){
            let u=f32(j)/31.0;
            let pt=root+radial(a+loops*u)*(0.088*u+0.029*sin(u*21.0+f32(i)))-UP*h*u;
            tube(prev,pt,w*(1.0-0.79*(u-1.0/31.0)),w*(1.0-0.79*u),base,4u);
            prev=pt;
            if g==f::SPANISH && j<=24u {
                var b=lamina(pt,radial(a+f32(j)*TURN),UP,0.071,-0.128,w,0.0071,select(base,accent,j%3u==0u));
                b.twist=1.53;b.curve=0.063*sin(u*TAU);
                ribbon(b,8u,2u);
            } else if g==f::BACCIFERA && j%6u==0u {
                let tip=pt+radial(a+TURN*f32(j))*0.112-UP*0.227;
                tube(pt,tip,0.006,0.004,base,6u);
                fruit(tip,0.015,0.018,accent);
            }
        }
        return;
    }
    let c=select(base*vary(0.28),mix(base,accent,saturate((t-0.22)*1.9)),red);
    let len=(0.97-0.42*t)*(0.9+0.19*rand());
    if quill || red {
        var b=lamina(ZERO,radial(a),UP,len*(1.0-0.93*t),len*(1.33*t+0.25),w,len*(0.46-0.31*t),c);
        b.fold=0.72;b.twist=0.58*jitter();b.flare=-1.23;b.power=0.46;b.curve=0.157*jitter();
        attach(7u,ZERO,b.dir*b.reach+UP*b.rise);
        ribbon(b,select(7u,12u,detail()),select(4u,6u,detail()));
    } else {
        let curl=(1.0-t)*4.53+0.61+0.56*jitter();
        var prev_shift=ZERO;
        var prev_lift=ZERO;
        var prev=ZERO;
        let rows=select(18u,30u,detail());
        for(var k=1u;k<=rows;k++) {
            let u=f32(k)/f32(rows);
            let angle=a+curl*u*u*0.38;
            let pt=radial(angle)*len*(0.16*u+0.84*(1.0-cos(curl*u))/curl)+UP*len*(0.09*u+1.22*sin(u*curl)/curl);
            let span=w*(1.4-0.65*t)*(1.42-u)*(0.012+pow(max(0.0,sin(PI*u)),0.49)*(1.0-0.93*(u-0.5)));
            let dir=unit(vec3f(pt.x-prev.x,0.0,pt.z-prev.z));
            let side=unit(cross(dir,UP));
            let shift=side*span*cos(u*curl*0.67)+UP*span*sin(u*curl*0.67);
            let n=unit(cross(side,pt-prev));
            let edge=mix(c,accent,0.44);
            let lift=UP*span*0.62;
            let lo=f32(k-1u)/f32(rows);
            let first=reserve(12u);
            part(7u);
            let q=sample_at(prev,n,c,1u,0.5,lo);
            let v=sample_at(pt,n,c,1u,0.5,u);
            quad(first,sample_at(prev-prev_shift+prev_lift,n,edge,1u,0.0,lo),q,v,sample_at(pt-shift+lift,n,edge,1u,0.0,u));
            quad(first+6u,q,sample_at(prev+prev_shift+prev_lift,n,edge,1u,1.0,lo),sample_at(pt+shift+lift,n,edge,1u,1.0,u),v);
            prev=pt;prev_shift=shift;prev_lift=lift;
        }
        attach(7u,ZERO,prev);
    }
    if i!=0u {return;}
    if quill {
        tube(ZERO,UP,0.02,0.008,base,7u);
        for(var j=0u;j<23u;j++){
            let u=f32(j)/23.0;
            let dir=phase+PI*f32(j);
            let at=UP*(0.44+u*0.58);
            var b=lamina(at,radial(dir),UP,0.177*(1.0-0.83*u*u*u),0.153,0.086,-0.042,accent);
            b.fold=0.87;b.twist=0.49;b.tile=2u;
            ribbon(b,select(7u,12u,detail()),select(4u,6u,detail()));
            if j==10u || j==15u || j==7u {
                let axis=unit(radial(dir+0.54)*0.93+UP*0.367);
                let pt=at+axis*0.174;
                tube(at,pt,0.011,0.007,VIOLET,7u);
                bloom(pt,axis,0.11,VIOLET,3u,1u,0.21,vec3f(1,0.847,0.52));
            }
        }
    } else if red {
        for(var j=0u;j<4u;j++){
            let root=radial(f32(j)*TURN)*0.065+UP*0.57;
            let end=root+UP*(0.33+f32(j)*0.042);
            tube(root,end,0.047,0.036,VIOLET,10u);
            bloom(end,UP,0.061,VIOLET,3u,1u,0.23,GOLD);
        }
    }
}
fn bromeliad(i:u32) {
    let g=form();
    let red=g==f::SANGUINEA;
    let striped=g==f::CHANTINII;
    let pendant=g==f::COMPLANATA;
    let a=phase+TURN*f32(i);
    let t=f32(i)/f32(count());
    let tilt=select(select(select(-0.167,0.136,striped),-0.871,pendant),-0.236,red)+t*select(select(1.512,2.394,pendant),1.231,red);
    let len=select(0.676-0.131*t,0.704-0.459*t,red)*(0.867+0.228*rand());
    var b=lamina(ZERO,radial(a),UP,len*cos(tilt),len*sin(tilt),width(),0.179*(1.0-0.816*t),select(base,accent,red && t>0.484));
    b.fold=0.464;b.power=0.433;b.twist=jitter()*0.267;b.flare=-0.364;
    attach(7u,ZERO,b.dir*b.reach+UP*b.rise);
    ribbon(b,select(13u,30u,striped),6u);
    if red && i<9u {bloom(radial(a)*rand()*0.083+UP*0.283,UP,0.022,GOLD,4u,1u,0.684,GOLD);}
    else if pendant && i<10u {
        let h=0.21+jitter()*0.151;
        var prev=ZERO;
        for(var j=1u;j<=16u;j++){
            let u=f32(j)/16.0;
            let pt=radial(a)*0.66*u+UP*(h*u+0.221*sin(PI*u)-0.424*u*u);
            tube(prev,pt,0.006,0.006,accent,6u);
            prev=pt;
            if j>=11u {
                blade(pt,a+TURN*f32(j),0.053,-0.063,0.018,0.0053,accent);
                if j%3u==0u {bloom(pt,unit(radial(a)-UP),0.021,VIOLET,3u,1u,0.62,GOLD);}
            }
        }
    } else if !red && !pendant && i==0u {
        tube(ZERO,UP,0.018,0.009,base,7u);
        for(var j=0u;j<23u;j++){
            let u=f32(j)/23.0;
            let dir=radial(phase+TURN*f32(j));
            let w=select(0.084,0.039,g==f::MONOSTACHIA);
            var petal=lamina(UP*(0.62+0.35*u),dir,UP,w*(1.0-u*0.63),w,w*0.5,0.007,accent);
            petal.tile=2u;petal.fold=0.74;
            ribbon(petal,7u,4u);
        }
    }
}
fn epiphyte(i:u32) {
    switch form() {
        case f::SERRATUM:{fern(i);}
        case f::SPANISH,f::BACCIFERA,f::BLUSH,f::QUILL,f::XERIC,f::TECTORUM,f::RECURVATA:{tillandsia(i);}
        case f::SESQUIPEDALE,f::ARTICULATA,f::LEONIS,f::EBURNEUM,f::FASTUOSA,f::MAGDALENAE,f::CITRATA,f::VIGUIERI:{madagascar(i);}
        case f::CHANTINII,f::SANGUINEA,f::COMPLANATA,f::MONOSTACHIA,f::CONIFERA,f::CAROLINAE,f::CARINATA:{bromeliad(i);}
        default:{spray(i);}
    }
}
