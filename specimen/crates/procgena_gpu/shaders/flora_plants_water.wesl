// TreeGen 2.17.2 nature/water.js, marsh.js and madagascar-water.js.
// See flora/LICENSE-TreeGen.
import package::flora_common::{p, UP, PI, radial, unit, reserve};
import package::flora_plants_forms as f;
import package::flora_plants_canopy::tropical;
import package::flora_plants_surfaces::{attach, part, base, accent, TURN, TAU, phase, rand, jitter, vary, form, count, width, detail, tube, bead, fruit, bloom, blade, lamina, ribbon, sample_at, Sample, quad};

const ZERO=vec3f(0);
const GOLD=vec3f(0.947,0.565,0.031);
const LEAF=1u;
const TRAP=2u;
const LIP=3u;
struct Disk {centre:vec3f,a:f32,r:f32,angle:f32,tint:vec3f,style:u32}
fn sample_disk(b:Disk,u:f32,t:f32) -> Sample {
    let g=form();
    if b.style==TRAP {
        let side=radial(b.a+0.5*PI);
        let edge=side*cos(b.angle)+UP*sin(b.angle);
        let q=b.centre+radial(b.a)*b.r*(1.89-1.87*cos(PI*u))+edge*1.55*b.r*t*sin(PI*u);
        let normal=unit(UP*abs(cos(b.angle))-side*sign(cos(b.angle))*sin(b.angle));
        return sample_at(q,normal,mix(accent,base,pow(t,4.0)),2u,u,t);
    }
    if b.style==LIP {
        let d=radial(u*TAU);
        let n=d*cos(t*TAU)+UP*sin(t*TAU);
        return sample_at(b.centre+b.r*(d+0.13*n),n,accent,2u,u,t);
    }
    let floating=g!=f::LOTUS;
    let white=g==f::WHITE_LOTUS;
    let theta=b.a+u*select(TAU-0.365,TAU,g==f::DUCKWEED || !floating || g==f::VICTORIA);
    let dir=radial(theta);
    let span=b.r*(0.006+0.994*t)*(1.0+0.033*sin(8.0*theta)+select(0.0,0.033*sin(19.0*theta),white));
    let cup=select(0.34,0.073,floating);
    let y=b.r*(cup*t*t+(0.03*sin(7.0*theta)+0.023*sin(theta*3.0))*t+select(0.0,0.185*pow(t,29.0),g==f::VICTORIA));
    let c=b.tint*(0.87+0.23*t+0.09*cos(18.0*(theta-b.a)));
    return sample_at(b.centre+dir*span+UP*y,unit(UP-dir*2.0*cup*t),c,1u,u,t);
}
fn disk(b:Disk,rows:u32,cols:u32) {
    var first=reserve(6u*rows*cols);
    part(7u);
    for(var j=0u;j<rows;j++){
        let lo=f32(j)/f32(rows);
        let hi=f32(j+1u)/f32(rows);
        var a=sample_disk(b,0.0,lo);
        var d=sample_disk(b,0.0,hi);
        for(var k=1u;k<=cols;k++){
            let u=f32(k)/f32(cols);
            let e=sample_disk(b,u,lo);
            let h=sample_disk(b,u,hi);
            quad(first,a,e,h,d);
            first+=6u;
            a=e;d=h;
        }
    }
}
fn carnivore(i:u32) {
    let a=phase+f32(i)*TURN;
    let g=form();
    let d=radial(a);
    let side=radial(a+PI*0.5);
    let h=0.65+0.35*rand();
    let w=width();
    if g==f::PITCHER || g==f::YELLOW_PITCHER || g==f::RED_PITCHER {
        let top=d*(0.05+0.33*f32(i)/f32(count()))+UP*h*select(1.0,0.53,g==f::RED_PITCHER);
        attach(7u,ZERO,top);
        var prev=ZERO;
        var r=w*0.22;
        for(var j=1u;j<=18u;j++){
            let t=f32(j)/18.0;
            let next=top*t;
            let size=w*(0.22+0.62*t+0.22*pow(t,14.0)+select(0.0,0.46*sin(PI*t),g==f::RED_PITCHER));
            let c=mix(base,accent,0.31*pow(t,9.0)+select(0.0,0.38,g==f::RED_PITCHER));
            tube(prev,next,r,size,c,select(12u,24u,detail()));
            if j>14u {tube(prev,next,r*0.89,size*0.89,accent*0.28,12u);}
            prev=next;r=size;
        }
        disk(Disk(top,a,w,0.0,accent,LIP),7u,18u);
        var lid=lamina(top-d*w,d,UP,w*1.91,w*0.66,w*1.19,w*0.65,base);
        lid.fold=-0.26;lid.ripple=0.12;
        ribbon(lid,select(7u,12u,detail()),select(4u,6u,detail()));
        return;
    }
    let rise=h*(0.39+0.63*jitter());
    let tip=d*h+UP*rise;
    attach(7u,ZERO,tip);
    var petiole=lamina(ZERO,d,UP,h,rise,w*0.87,0.14,base);
    petiole.fold=0.24;
    ribbon(petiole,select(7u,12u,detail()),select(4u,6u,detail()));
    if g==f::SUNDEW || g==f::ISLAND_SUNDEW {
        bead(tip,UP,w*1.28,w*0.36,select(1.0,0.75,g==f::ISLAND_SUNDEW),base,1u,9u,6u);
        for(var j=0u;j<35u;j++){
            let dir=radial(TURN*f32(j));
            let pt=tip+dir*w*sqrt(f32(j)/35.0);
            let end=pt+dir*w*0.49+UP*w*(0.73+0.29*rand());
            tube(pt,end,w*0.047,w*0.029,accent,3u);
            bead(end,UP,w*0.105,w*0.128,1.0,vec3f(0.87,0.171,0.095),3u,5u,3u);
        }
    } else {
        let angle=0.29+rand()*0.94;
        for(var k=0u;k<2u;k++){
            let jaw=Disk(tip,a,w,select(PI-angle,angle,k==1u),accent,TRAP);
            disk(jaw,6u,select(12u,20u,detail()));
            for(var j=1u;j<14u;j++){
                let pt=sample_disk(jaw,f32(j)/14.0,1.0).pos;
                let end=pt+UP*w*0.55+side*select(1.0,-1.0,k==1u)*w*0.21*sin(angle);
                tube(pt,end,w*0.048,w*0.001,base,3u);
            }
        }
    }
}
fn lily(i:u32,a:f32) {
    let g=form();
    let star=g==f::NOUCHALI;
    let white=g==f::WHITE_LOTUS;
    let tiny=g==f::DUCKWEED;
    let floating=g!=f::LOTUS;
    let w=width();
    let r=w*(0.78+0.29*rand());
    let q=sqrt(f32(i))*w*select(select(1.44,1.17,star||white),1.21,tiny);
    let root=radial(a)*q;
    let centre=root+UP*(select(0.29,0.0,floating)+select(0.43,0.024,floating)*rand());
    attach(7u,root,centre);
    if !floating {tube(root,centre,0.008,0.006,base,7u);}
    let rows=select(select(10u,19u,detail()),4u,tiny);
    let cols=select(select(select(24u,48u,detail()),72u,white),12u,tiny);
    disk(Disk(centre,a,r,0.0,base*vary(0.28),LEAF),rows,cols);
    if tiny {
        bead(centre+radial(a)*r*0.78,UP,r*0.62,r*0.12,1.0,accent,3u,6u,3u);
    } else if i==0u {
        let at=UP*select(select(select(0.86,0.18,floating),0.114,white),0.316,star);
        tube(ZERO,at,w*0.049,w*0.026,base,7u);
        bloom(at,UP,w*0.72,accent,13u,3u,0.64,GOLD);
        fruit(at+UP*0.24*w,0.132*w,0.159*w,GOLD);
    }
}
fn water_point(i:u32,root:vec3f,d:vec3f,l:f32,t:f32) -> vec3f {
    return root+UP*l*t+d*0.21*t*t+radial(phase)*0.063*sin(t*7.0+f32(i))*t;
}
fn wrack(root:vec3f,a:f32,l:f32) {
    for(var k=1u;k<16u;k++){
        let level=31u-countLeadingZeros(k);
        var dir=a;
        var pos=root;
        var h=l*0.38;
        for(var j=0u;j<level;j++){
            pos+=radial(dir)*h*0.51+UP*h;
            dir+=select(-0.88,0.88,(k&(1u<<(level-1u-j)))!=0u);
            h*=0.81;
        }
        var b=lamina(pos,radial(dir),UP,h*0.51,h,width(),0.051*h,base);
        b.power=0.27;b.twist=jitter()*0.62;b.ripple=0.19;
        ribbon(b,select(7u,12u,detail()),select(4u,6u,detail()));
        if level==2u {
            let end=pos+b.dir*b.reach+UP*h;
            for(var j=0u;j<2u;j++){
                bead(end+radial(dir+select(-0.5,0.5,j==1u)*PI)*0.025,UP,0.029,0.043,1.0,accent,3u,6u,4u);
            }
        }
    }
}
fn water(i:u32) {
    let g=form();
    let a=phase+TURN*f32(i);
    let d=radial(a);
    let w=width();
    switch g {
        case f::LILY,f::LOTUS,f::DUCKWEED,f::WHITE_LOTUS,f::NOUCHALI,f::VICTORIA,f::HYDROCLEYS:{lily(i,a);return;}
        case f::WATER_LETTUCE:{tropical(i);return;}
        case f::UMBRELLA_SEDGE:{marsh(i);return;}
        default:{}
    }
    let l=0.66+0.34*rand();
    let kelp=g==f::KELP;
    let foot=d*sqrt(f32(i)/f32(count()))*select(0.31,0.092,kelp);
    let end=water_point(i,foot,d,l,1.0);
    attach(3u,foot,end);
    if g==f::LETTUCE || g==f::EELGRASS {
        let lettuce=g==f::LETTUCE;
        var b=lamina(foot,d,UP,0.21,l,w,0.0,base);
        b.twist=jitter()*2.74;b.fold=0.26;b.ripple=select(0.1,0.51,lettuce);b.power=0.32;b.flare=select(0.0,1.06,lettuce);
        b.curve=0.063*sin(7.0+f32(i));
        ribbon(b,select(16u,24u,detail()),select(2u,10u,lettuce));
    } else if kelp || g==f::HORNWORT {
        var prev=foot;
        for(var j=1u;j<=22u;j++){
            let tip=water_point(i,foot,d,l,f32(j)/22.0);
            tube(prev,tip,0.004,0.004,base,7u);
            prev=tip;
            if kelp {bead(tip,UP,0.011,0.023,1.0,accent,3u,6u,4u);}
            for(var k=0u;k<select(6u,1u,kelp);k++){
                let side=radial(a+f32(j)*TURN+f32(k)*TAU/6.0);
                let rise=select(0.043,0.1*jitter(),kelp);
                var b=lamina(tip,side,UP,select(0.081,0.16,kelp),rise,select(0.006,w,kelp),select(0.021,0.068,kelp),base*vary(0.28));
                b.twist=jitter();b.ripple=0.341;
                ribbon(b,select(4u,11u,kelp),select(2u,4u,kelp));
            }
        }
    } else if g==f::WRACK {wrack(foot,a,l);}
    else if g==f::HYACINTH {
        let tip=d*0.48+UP*(0.38+0.19*rand());
        tube(ZERO,tip,0.049,0.025,base,7u);
        bead(tip*0.49,unit(tip),0.079,0.137,1.0,base,3u,8u,5u);
        var b=lamina(tip,d,UP,0.166,0.172,0.147,0.0166,base);
        b.fold=0.44;b.power=0.44;
        ribbon(b,12u,6u);
        if i<2u {
            let top=d*0.13+UP*0.98;
            tube(ZERO,top,0.017,0.009,base,7u);
            for(var k=0u;k<13u;k++){bloom(top-UP*f32(k)*0.026,radial(TURN*f32(k))*0.8+UP*0.6,0.086,accent,6u,1u,0.35,GOLD);}
        }
    } else if g==f::CATTAIL || g==f::BULRUSH {
        var prev=foot;
        for(var j=1u;j<=9u;j++){
            let t=f32(j)/9.0;
            let tip=water_point(i,foot,d,l,t);
            tube(prev,tip,w*(0.83-0.4*(t-1.0/9.0)),w*(0.83-0.4*t),base,6u);
            prev=tip;
        }
        if g==f::CATTAIL {
            tube(water_point(i,foot,d,l,0.81),water_point(i,foot,d,l,0.984),0.019,0.017,accent,10u);
            fruit(water_point(i,foot,d,l,0.98),0.017,0.019,accent);
            for(var j=0u;j<4u;j++){
                var b=lamina(foot,radial(a+f32(j)*TURN),UP,0.33,0.51+0.37*rand(),0.021,0.14,base);
                b.power=0.49;b.twist=jitter();
                ribbon(b,select(7u,12u,detail()),select(4u,6u,detail()));
            }
        } else {
            for(var k=0u;k<4u;k++){
                let pt=water_point(i,foot,d,l,0.91)+radial(f32(k)*TURN)*0.028;
                tube(water_point(i,foot,d,l,0.88),pt,0.002,0.001,base,6u);
                bead(pt,UP,0.011,0.021,1.0,accent,3u,5u,3u);
            }
        }
    } else {
        let lace=g==f::LACE_PLANT;
        let arrow=g==f::SAGITTARIA;
        let giant=g==f::TYPHONODORUM || g==f::MAURITIANUS;
        let root=foot*0.46;
        let at=mix(root,end,select(0.61,0.11,lace));
        tube(root,at,select(0.011,0.039,giant),0.008,base,7u);
        var b=lamina(at,d,UP,0.33,l*select(0.25,0.84,lace),w,0.12,base*vary(0.3));
        b.flare=select(-0.29,-1.31,arrow);b.ripple=0.15;b.twist=jitter()*0.41;
        if lace {
            for(var j=0u;j<16u;j++){
                let t=f32(j)/16.0;
                let centre=at+d*b.reach*t+UP*(b.rise*t+0.48*t*(1.0-t));
                let side=b.side*w*sin(PI*t);
                tube(centre-side,centre+side,0.002,0.002,base,4u);
                for(var k=0u;k<7u;k++){
                    let x=f32(k)/3.0-1.0;
                    let v=t+1.0/16.0;
                    let tip=at+d*b.reach*v+UP*(b.rise*v+0.48*v*(1.0-v))+b.side*w*sin(PI*v)*x;
                    tube(centre+side*x,tip,0.0026,0.0024,base,4u);
                }
            }
        } else {ribbon(b,18u,8u);}
        if i<2u && !giant && !lace {
            tube(root,end,0.011,0.004,base,7u);
            let n=select(5u,24u,g==f::PONTEDERIA);
            for(var j=0u;j<n;j++){
                let dir=radial(a+f32(j)*TURN);
                let pt=mix(root,end,0.78+0.22*f32(j)/f32(n))+dir*0.017;
                bloom(pt,unit(UP+dir),select(0.042,0.018,g==f::PONTEDERIA),accent,select(5u,3u,arrow),1u,0.49,GOLD);
            }
        }
    }
}

struct Reed {foot:vec3f, d:vec3f, h:f32, bend:f32}
fn reed_point(b:Reed,t:f32) -> vec3f {
    return b.foot+b.d*t*t+UP*b.h*t*(1.0-b.bend*pow(t,5.0));
}
fn marsh(i:u32) {
    let g=form();
    let a=phase+TURN*f32(i);
    let d=radial(a);
    let w=width();
    let q=sqrt((f32(i)+0.5)/f32(count()));
    let rush=g==f::RUSH;
    let joint=g==f::HORSETAIL;
    let sedge=g==f::PENDULA;
    let papyrus=g==f::PAPYRUS || g==f::UMBRELLA_SEDGE || g==f::GIGANTEUS;
    let h=(0.78+0.28*rand())*(1.0-select(0.21,0.35,rush)*q);
    let foot=d*q*select(select(0.177,0.32,joint),0.114,rush);
    let b=Reed(foot,d*q*select(select(0.234,0.374,papyrus),0.572,sedge),h,select(0.092,0.53,sedge));
    let top=reed_point(b,1.0);
    attach(3u,foot,top);
    let r=select(select(select(0.009,w,joint||rush),0.005,sedge),0.0091,papyrus);
    let n=select(12u,19u,detail());
    var prev=foot;
    var radius=r;
    for(var k=1u;k<=n;k++){
        let t=f32(k)/f32(n);
        let tip=reed_point(b,t);
        let size=r*(1.0-select(0.45*t,0.99*pow(t,5.0),rush));
        tube(prev,tip,radius,size,base*(0.58+t*0.52),select(5u,8u,detail()));
        radius=size;prev=tip;
    }
    if papyrus {
        let m=select(86u,21u,g==f::UMBRELLA_SEDGE);
        for(var j=0u;j<m;j++){
            let angle=a+f32(j)*TURN;
            let k=f32(j)/f32(m);
            let len=w*(1.0-0.65*k)*(0.77+0.25*rand());
            var leaf=lamina(top,radial(angle),UP,len,w*(1.19*k-0.54),select(0.0022,0.013,g==f::UMBRELLA_SEDGE),len*(0.23+0.21*rand()),select(base,accent,j%3u==0u));
            leaf.curve=0.05*jitter();
            ribbon(leaf,select(8u,12u,detail()),2u);
            if j%4u==0u {
                let pt=top+leaf.dir*len+UP*leaf.rise+leaf.side*leaf.curve;
                for(var k2=0u;k2<3u;k2++){
                    ribbon(lamina(pt,radial(angle+0.62*(f32(k2)-1.0)),UP,0.034,0.026,0.0043,0.0034,accent),3u,2u);
                }
            }
        }
        for(var j=0u;j<4u;j++){blade(top,a+f32(j)*1.57,w,-0.25,0.014,0.071,base);}
    } else if sedge {
        for(var j=0u;j<10u;j++){
            let t=f32(j)/10.0;
            var leaf=lamina(foot,radial(a+f32(j)*TURN),UP,0.64-0.31*t,0.26*t+0.1,w,0.21+0.22*t,base);
            leaf.twist=jitter()*0.48;leaf.fold=0.73;
            ribbon(leaf,select(11u,18u,detail()),select(4u,6u,detail()));
        }
        for(var j=0u;j<5u;j++){
            let start=reed_point(b,0.672+f32(j)*0.081);
            let side=radial(a+f32(j)*TURN);
            prev=start;radius=0.002;
            let m=select(19u,31u,detail());
            for(var k=1u;k<=m;k++){
                let t=f32(k)/f32(m);
                let tip=start+side*0.103*sin(t*1.94)-UP*0.253*t*t;
                let size=0.002+0.012*pow(max(0.0,sin(PI*t)),0.69);
                tube(prev,tip,radius,size,accent*(0.78+0.26*cos(17.0*PI*t)),6u);
                prev=tip;radius=size;
            }
        }
    } else if joint {
        for(var j=1u;j<=10u;j++){
            let t=f32(j)/11.0;
            let pt=reed_point(b,t);
            tube(pt,reed_point(b,t+0.012),w,w*0.91,accent*0.55,8u);
            for(var k=0u;k<9u;k++){
                let side=radial(a+TAU*f32(k)/9.0);
                tube(pt,pt+side*0.118*(1.0-t)+UP*0.098,0.002,0.0004,base,4u);
            }
        }
    } else if rush {
        let node=reed_point(b,0.81);
        for(var k=0u;k<5u;k++){
            let tip=node+radial(a+TURN*f32(k))*0.033+UP*0.024*rand();
            tube(node,tip,0.0011,0.0005,base,4u);
            bead(tip,UP,0.005,0.012,1.0,accent,3u,4u,3u);
        }
    } else {
        for(var k=0u;k<9u;k++){
            let t=0.1+f32(k)*0.098;
            let pt=reed_point(b,t);
            let side=radial(a+TURN*f32(k));
            let tip=pt+side*0.17+UP*0.138;
            if g==f::GLASSWORT {
                for(var j=0u;j<6u;j++){
                    bead(mix(pt,tip,f32(j)/5.0),unit(tip-pt),w*0.86,0.034,1.0,mix(base,accent,t),1u,6u,4u);
                }
            } else if g==f::PURSLANE {
                bead(pt+side*w,unit(side+UP),w*0.71,w*1.8,0.41,base,1u,8u,5u);
            } else {
                tube(pt,tip,0.004,0.002,base,5u);
                if g==f::ERYNGIUM {
                    blade(pt,a+TURN*f32(k),0.21,0.016,w,0.073,base);
                    bead(tip,UP,0.031,0.049,1.0,accent,3u,8u,5u);
                } else {bloom(tip,UP,0.021,accent,5u,1u,0.37,GOLD);}
            }
        }
    }
}
