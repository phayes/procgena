// TreeGen 2.17.2 plants/crop-geometry.js and crop-surfaces.js.
// See flora/LICENSE-TreeGen. Distances here are in units of mature height.
import package::flora_common::{p, UP, PI, unit, radial, reserve};
import package::flora_plants_forms as f;
import package::flora_leaf_halves::Serrate;
import package::flora_plants_leaves::spray;
import package::flora_plants_surfaces::{attach, base, accent, STEP, TURN, TAU, phase, state, rand, jitter, vary, form, count, variant, spread, tube, part, sample_at, Sample, quad, lamina, ribbon, bead, ring, bloom};

const ZERO=vec3f(0.0);
const GOLD=vec3f(0.865,0.462,0.038);
fn young() -> bool {return variant()==11u;}
fn ripe() -> bool {return variant()==12u;}
struct Arc {start:vec3f, end:vec3f, bow:vec3f}
fn point(arc:Arc,t:f32) -> vec3f {return mix(arc.start,arc.end,t)+arc.bow*(4.0*t*(1.0-t));}
fn stem(a:vec3f,b:vec3f,r:f32,s:f32,c:vec3f,bow:vec3f,n:u32) -> Arc {
    let arc=Arc(a,b,bow);
    var prev=a;
    var w=r;
    for(var i=1u;i<=n;i++){
        let t=f32(i)/f32(n);
        let tip=point(arc,t);
        let size=mix(r,s,t);
        tube(prev,tip,w,size,c,6u);
        prev=tip;
        w=size;
    }
    return arc;
}

struct Produce {
    at:vec3f, axis:vec3f, r:f32, h:f32, colour:vec3f, g:u32, lobes:f32, depth:f32, inset:f32,
}
fn produce_point(b:Produce,u:f32,v:f32) -> Sample {
    let g=b.g;
    let buried=g==f::ONION || g==f::BEET || g==f::CARROT || g==f::RADISH;
    let start=select(-PI*0.5,asin(clamp((-b.at.y-0.001)/b.h,-1.0,1.0)),buried);
    let z=sin(mix(start,PI*0.5,v));
    let r=sqrt(max(0.0,1.0-z*z));
    var w=r;
    switch g {
        case f::STRAWBERRY:{w=pow(r,1.18)*(1.0+0.39*z);}
        case f::EGGPLANT:{w=r*(0.91-0.34*z+0.13*cos(PI*(z+0.45)));}
        case f::PEPPER:{w=pow(r,0.55)*(1.0+0.13*z);}
        case f::CUCUMBER,f::MAIZE:{w=pow(r,0.57);}
        case f::TOMATO:{w=pow(r,0.85);}
        case f::COURGETTE:{w=pow(r,0.76)*(1.0-0.25*z);}
        case f::ONION:{w=r*(1.0-0.21*z)+0.13*pow(max(z,0.0),5.0);}
        default:{}
    }
    let a=u*TAU;
    let wave=cos(a*b.lobes+0.13*sin(4.0*z));
    let x=b.r*w*(1.0+b.depth*wave);
    let y=b.h*z*(1.0-b.inset*pow(abs(z),10.0)+b.inset*0.42*wave*pow(abs(z),4.0));
    let dir=ring(b.axis,a);
    let q=b.at+b.axis*y+dir*x;
    var c=b.colour*((0.84+0.19*z)*(1.0+wave*b.depth*1.58));
    if buried {c*=0.66+0.46*saturate((q.y/b.h)*1.53)+0.043*sin(a*28.0+v);}
    if g==f::WATERMELON {
        let band=sin(10.0*a+sin(29.0*z+cos(4.0*a))*0.68+sin(13.0*z+3.0*a)*0.43);
        c=mix(c,vec3f(0.0065,0.0273,0.0097),saturate(0.46+band*1.07)*0.93);
    }
    let pale=vec3f(0.708,0.847,0.287);
    if g==f::TOMATO || g==f::PEPPER {c=mix(c,pale,0.055*pow(max(0.0,z),6.0));}
    if g==f::ONION {c=mix(c,pale,0.78*pow(max(0.0,z),3.0));}
    let normal=unit((dir+cross(b.axis,dir)*b.depth*b.lobes*sin(a*b.lobes))*w*b.h+b.axis*z*b.r);
    return sample_at(q,normal,c,3u,u,v);
}
fn produce(at:vec3f,axis:vec3f,r:f32,h:f32,c:vec3f) {
    let g=form();
    var b=Produce(at,axis,r,h,c,g,0.0,0.0,0.0);
    var cols=20u;
    var rows=16u;
    switch g {
        case f::PUMPKIN:{b.lobes=12.0;b.depth=0.095;b.inset=0.19;cols=48u;}
        case f::TOMATO:{b.lobes=7.0;b.depth=0.043;b.inset=0.16;}
        case f::PEPPER:{b.lobes=4.0;b.depth=0.13;b.inset=0.135;cols=28u;}
        case f::COURGETTE:{b.lobes=9.0;b.depth=0.037;}
        case f::ONION:{b.lobes=14.0;b.depth=0.012;}
        case f::STRAWBERRY:{b.lobes=6.0;b.depth=0.016;cols=32u;}
        case f::WATERMELON:{cols=64u;rows=24u;}
        default:{}
    }
    var start=reserve(6u*rows*cols);
    part(9u);
    for(var j=0u;j<rows;j++) {
        let lo=(f32(j)+0.002)/(f32(rows)+0.004);
        let hi=(f32(j)+1.002)/(f32(rows)+0.004);
        var a=produce_point(b,0.0,lo);
        var d=produce_point(b,0.0,hi);
        for(var i=1u;i<=cols;i++){
            let u=f32(i)/f32(cols);
            let e=produce_point(b,u,lo);
            let v=produce_point(b,u,hi);
            quad(start,a,e,v,d);
            start+=6u;
            a=e;
            d=v;
        }
    }
    if g==f::STRAWBERRY {
        for(var i=0u;i<78u;i++){
            let z=((f32(i)+0.5)/78.0)*1.76-0.88;
            let pos=at+axis*h*z+ring(axis,f32(i)*TURN)*r*0.996*pow(1.0-z*z,0.59)*(1.0+0.39*z);
            bead(pos,axis,0.031*r,0.056*r,1.0,vec3f(0.888,0.687,0.279),3u,4u,3u);
        }
    }
}
fn broad(at:vec3f,d:vec3f,l:f32,r:f32,h:f32,bow:f32,c:vec3f) {
    var b=lamina(at,d,UP,l,h,r,bow,c*vary(0.32));
    b.twist=jitter()*0.22;
    b.fold=0.26;
    b.ripple=0.09;
    b.flare=0.13;
    b.power=0.71;
    switch form() {
        case f::CABBAGE,f::LETTUCE:{b.ripple=0.25;b.fold=0.51;b.flare=0.82;b.power=0.45;}
        case f::PUMPKIN,f::COURGETTE,f::CUCUMBER,f::WATERMELON:{
            let melon=form()==f::WATERMELON;
            let lobes=select(5u,7u,melon);
            for(var j=0u;j<lobes;j++){
                let a=(f32(j)/f32(lobes-1u)-0.5)*2.7;
                let scale=1.0-0.36*abs(a);
                b.dir=d*cos(a)+cross(d,UP)*sin(a);
                b.side=unit(cross(b.dir,UP));
                b.reach=l*scale;
                b.width=r*select(0.36,0.19,melon);
                b.rise=h*scale;
                b.power=select(0.55,0.82,melon);
                ribbon(b,9u,4u);
            }
            return;
        }
        default:{}
    }
    ribbon(b,8u,4u);
}

fn panicle(at:vec3f,d:vec3f) {
    let g=form();
    let barley=g==f::BARLEY;
    let rye=g==f::RYE;
    let rice=g==f::RICE;
    let oats=g==f::OATS;
    let millet=g==f::MILLET;
    let maize=g==f::MAIZE;
    let sorghum=g==f::SORGHUM;
    var len=0.126;
    var n=21u;
    switch g {
        case f::BARLEY,f::RYE:{len=0.139;}
        case f::OATS:{len=0.158;n=9u;}
        case f::RICE:{len=0.196;n=11u;}
        case f::MAIZE:{len=0.123;n=12u;}
        case f::SORGHUM:{len=0.161;n=16u;}
        case f::MILLET:{len=0.193;n=96u;}
        default:{}
    }
    len*=vary(0.154);
    let reach=select(0.16,0.87,barley||rice||rye);
    let rise=select(select(select(0.94,0.42,rye),-0.27,rice),-0.42,barley);
    let bend=select(select(select(0.003,0.028,rye),0.062,barley),0.093,rice);
    let arc=stem(at,at+len*(d*reach+UP*rise),select(0.003,0.009,millet),0.001,accent,UP*bend,9u);
    for(var j=0u;j<n;j++){
        let t=f32(j)/f32(n);
        let node=point(arc,t);
        let axis=unit(point(arc,t+0.015)-node);
        let dir=ring(axis,TURN*f32(j));
        let c=accent*vary(0.38);
        if oats || rice || maize || sorghum {
            let span=select(select(select(0.097,0.034,sorghum),0.133,oats),0.072,rice)*(1.0-0.78*t)*vary(0.24);
            let fork=node+dir*span+UP*select(select(span*1.21,0.019,oats),-0.069,rice)*vary(0.24);
            let path=stem(node,fork,0.0017,0.0007,c,UP*select(select(0.002,0.021,rice),0.032,oats),3u);
            let seeds=select(select(select(10u,7u,maize),3u,oats),8u,rice);
            for(var k=0u;k<seeds;k++){
                let pos=point(path,0.43+0.56*f32(k)/f32(seeds));
                let outward=unit(UP+ring(axis,TURN*f32(k))*select(select(0.5,0.68,rice),0.37,oats));
                let size=select(select(0.008,0.009,rice),0.016,oats);
                let centre=pos+outward*select(1.0,-1.0,oats||rice)*size*0.88;
                bead(centre,outward,select(select(0.0039,0.008,sorghum),0.0057,oats),size,1.0,c*vary(0.21),3u,5u,3u);
            }
        } else {
            let q=select(ring(axis,f32(j)*(PI+0.134)),dir,millet);
            let centre=node+q*select(0.0047,0.009,millet)*(0.61+0.39*sin(PI*t));
            bead(centre,unit(axis+q*0.28),select(0.0057,0.006,millet),select(0.012,0.008,millet),1.0,c,3u,6u,4u);
            if !millet {
                let hair=select(select(0.016,0.051,rye),0.106,barley)*vary(0.24);
                for(var k=0u;k<2u;k++){
                    let end=centre+hair*(axis+q*0.18+vec3f(select(-0.087,0.087,k==1u),0.0,0.0));
                    tube(centre,end,0.00084,0.00012,c,3u);
                }
            }
        }
    }
}

fn grain(i:u32,n:u32,a:f32,d:vec3f) {
    let g=form();
    let maize=g==f::MAIZE;
    let rice=g==f::RICE;
    let wide=maize || g==f::SORGHUM || g==f::MILLET;
    let bent=g==f::BARLEY || rice || g==f::RYE;
    let radius=spread()*sqrt(f32(i)/f32(n));
    let root=d*radius*0.33;
    var stalk=0.788;
    if i>0u {stalk=0.72*vary(0.14);}
    let top=root+d*radius*select(0.19,0.27,bent)+UP*(stalk+select(0.0,0.076,bent));
    let w=select(select(0.0033,0.007,g==f::SORGHUM),0.011,maize);
    let c=mix(base,accent,select(0.42,0.0,young()||wide||rice));
    attach(3u,root,top);
    let path=stem(root,top,w,w*0.63,c,-spread()*0.052*d,12u);
    let blades=select(select(select(6u,8u,wide),9u,rice),14u,maize);
    for(var j=0u;j<blades;j++) {
        let t=(f32(j)+0.48+jitter()*0.28)/f32(blades);
        let node=point(path,0.042+0.84*t);
        let side=radial(select(a,phase+1.21,maize)+PI*f32(j)+0.48*sin(f32(i)*3.0+f32(j)*1.45)+rand()*0.79);
        let len=spread()*select(select(0.576,0.422,rice),0.937,wide)*vary(0.49)*(1.0-0.41*t*t);
        let width=select(select(select(0.009,0.011,rice),0.026,wide),0.032,maize)*(1.0-0.39*t)*vary(0.27);
        let rise=max(0.006-node.y,select(0.27,0.238,wide)*t-0.088+jitter()*0.0845);
        let bow=0.127*vary(0.39);
        let twist=jitter()*1.8;
        var b=lamina(node,side,UP,len,rise,width,bow,mix(c,base,t)*vary(0.36));
        b.twist=twist;b.fold=0.53;b.flare=-0.56;b.ripple=0.21;b.power=0.57;
        ribbon(b,12u,select(2u,4u,wide));
    }
    if young() {return;}
    if maize {
        let node=point(path,0.475);
        let axis=unit(UP+radial(phase+1.56)*0.65);
        let centre=node+axis*0.064;
        produce(centre,axis,0.026,0.073,base*1.9);
        for(var j=0u;j<6u;j++){
            var b=lamina(node,ring(axis,f32(j)*TURN),axis,0.034,0.14,0.02,0.019,base*1.72);
            b.fold=0.62;
            ribbon(b,8u,4u);
        }
        let silk=centre+axis*0.076;
        for(var j=0u;j<23u;j++){
            var end=silk+radial(f32(j)*TURN)*0.022*vary(0.24);
            end.y-=0.028*vary(0.24);
            stem(silk,end,0.001,0.00035,vec3f(0.84,0.64,0.23),0.018*UP,4u);
        }
    }
    panicle(top,radial(a+0.48*sin(f32(i))));
}

fn sunflower(i:u32) {
    let top=radial(f32(i)*TURN)*f32(i)*0.16+UP*0.85*vary(0.04);
    attach(3u,ZERO,top);
    tube(ZERO,top,0.014,0.008,base,9u);
    for(var j=0u;j<14u;j++){
        let t=f32(j);
        let node=top*(0.12+0.059*t);
        let d=radial(phase+t*TURN);
        let petiole=node+d*0.067+UP*0.05;
        tube(node,petiole,0.005,0.003,base,6u);
        broad(petiole,d,(0.21-0.007*t)*vary(0.24),0.098-0.003*t,-0.077+0.007*t,0.058,base);
    }
    if young() {return;}
    let axis=unit(vec3f(0.65*sin(phase),select(0.31,-0.62,ripe()),1.0));
    bead(top,axis,0.093,0.024,1.0,base,3u,18u,6u);
    let face=top+axis*0.018;
    for(var j=0u;j<37u;j++){
        let ray=ring(axis,TURN*f32(j));
        let len=0.082*vary(0.24);
        let rise=vary(0.24)*0.009;
        var b=lamina(face+ray*0.069,ray,axis,len,rise,0.015,0.017,accent*vary(0.24));
        b.tile=1u;b.fold=0.45;
        ribbon(b,8u,4u);
    }
    bead(face,axis,0.081,0.019,1.0,vec3f(0.087,0.022,0.0024),3u,22u,8u);
    for(var j=0u;j<160u;j++){
        let t=sqrt(f32(j)/160.0);
        let pos=face+ring(axis,f32(j)*TURN)*0.077*t+axis*0.019*sqrt(1.0-t*t);
        bead(pos,axis,0.005,0.005,1.0,select(vec3f(0.122,0.038,0.005),vec3f(0.407,0.1,0.003),t>0.81),3u,4u,3u);
    }
}

fn strawberry(i:u32,n:u32,a:f32,d:vec3f) {
    let t=(f32(i)+0.4)/f32(n);
    let root=d*0.068+UP*0.012;
    if i==0u {tube(ZERO,UP*0.052,0.078,0.047,base*0.73,10u);}
    var petiole=root+d*(0.11+0.476*t)*vary(0.24);
    petiole.y+=(0.652-0.453*t)*vary(0.16);
    attach(3u,root,petiole);
    stem(root,petiole,0.012,0.006,base,UP*0.07,5u);
    // Three broad leaflets that widen from a smooth foot to a blunt, toothed end.
    let leaflets=Serrate(11u,1u,0.17,0.0,0.32,1.0,0.72,0.8,0.32,0.8,0.7,0.15);
    spray(petiole,d+UP*(0.3-0.55*t),0.34*vary(0.24),0.36,3u,0.05,leaflets,base);
    if young() || i%3u!=0u {return;}
    let stalk=root+d*0.35+UP*0.28*vary(0.24);
    stem(root,stalk,0.01,0.006,base*1.22,UP*0.11,5u);
    for(var k=0u;k<3u;k++){
        let side=radial(a+0.54*(f32(k)-1.0));
        let r=select(select(0.046,0.064,k==1u),0.081,k==0u)*vary(0.18);
        var tip=stalk+side*(0.483-0.094*f32(k));
        if k==2u && i%2u==0u {
            tip.y+=0.156;
            stem(stalk,tip,0.006,0.003,base,UP*0.046,5u);
            bloom(tip,unit(UP+d*0.91),0.098,vec3f(1.0,0.99,0.956),5u,1u,0.16,GOLD);
            continue;
        }
        tip.y=2.28*r+0.025+0.048*rand();
        stem(stalk,tip,0.006,0.004,base,UP*0.066,5u);
        let axis=unit(UP-side*0.3);
        let pale=select(select(0.0,0.084,k==1u),0.83,k==2u);
        produce(tip-axis*r*1.056,axis,r,1.21*r,mix(accent,vec3f(0.871,0.716,0.246),select(pale,0.0,ripe())));
        for(var j=0u;j<8u;j++){
            ribbon(lamina(tip,ring(axis,TURN*f32(j)),axis,r*0.85,0.008,0.019,0.015,base),4u,2u);
        }
    }
}
fn vine(i:u32,n:u32,a:f32,d:vec3f) {
    let g=form();
    let bush=g==f::COURGETTE;
    let melon=g==f::WATERMELON;
    let pumpkin=g==f::PUMPKIN;
    let side=radial(a+PI*0.5);
    let end=d*select(spread()*0.74*vary(0.18),0.087,bush)+UP*0.028;
    attach(3u,ZERO,end);
    let runner=stem(ZERO,end,0.022,0.012,base,side*select(0.17,0.018,bush),10u);
    let nodes=select(select(5u,7u,melon),1u,bush);
    for(var j=0u;j<nodes;j++){
        let v=f32(j+1u)/f32(nodes);
        let root=point(runner,v);
        let angle=a+select(select(1.46,-1.46,j%2u==1u),0.0,bush)+jitter()*select(0.34,0.195,bush);
        let dir=radial(angle);
        let t=select(0.18+0.66*v,(f32(i)+0.45)/f32(n),bush);
        let l=select(select(select(0.383,0.445,pumpkin),0.269,melon),0.442,bush);
        var petiole=root+dir*select(l*0.73,0.57*sqrt(t),bush)*vary(0.24);
        petiole.y+=(0.68-0.33*t)*vary(0.42)+select(0.0,0.11*sin(f32(i)*1.87),bush);
        stem(root,petiole,select(0.014,0.026,bush),0.008,base,UP*0.057,5u);
        broad(petiole,dir,l*vary(0.24),l*0.781,0.08-0.213*t,0.125,base);
        if !bush && j%2u==1u {
            var prev=root;
            for(var k=1u;k<=18u;k++){
                let m=f32(k);
                let pos=root+dir*0.011*m+d*0.038*sin(m*0.74)+UP*0.045*(1.0-cos(m*0.74));
                tube(prev,pos,0.003,0.0023,base,4u);
                prev=pos;
            }
            if j==3u {bloom(prev,unit(UP+d*0.35),select(0.072,0.038,melon),vec3f(1,0.52,0.004),5u,1u,0.16,GOLD);}
        }
    }
    if young() || i%select(2u,3u,bush)!=0u {return;}
    if bush || g==f::CUCUMBER {
        let root=select(point(runner,0.825),end,bush);
        let axis=unit(radial(a+select(0.37,0.89,bush))+UP*select(0.04,0.25,bush));
        let h=select(0.227,0.386,bush)*vary(0.18);
        let centre=root+axis*(h+0.057)+UP*select(0.059,0.042,bush);
        stem(root,centre-axis*h*0.88,0.022,0.016,base,UP*0.02,5u);
        produce(centre,axis,select(0.081,0.092,bush),h,accent*1.56);
        if bush {bloom(centre+axis*h,axis,0.103,vec3f(1,0.424,0.015),5u,1u,0.16,GOLD);}
    } else {
        let root=point(runner,0.79);
        let r=select(0.315,0.312,pumpkin)*vary(0.26);
        var centre=root+side*0.314;
        centre.y=r*select(0.99,0.869,pumpkin);
        produce(centre,select(d,UP,pumpkin),r,r*select(1.32,0.93,pumpkin),accent);
        if pumpkin {
            let neck=centre+d*0.057+UP*r*1.19;
            stem(centre+UP*r*0.7,neck,0.048,0.019,vec3f(0.156,0.188,0.037),d*0.032,5u);
            stem(root,neck,0.014,0.011,base,side*0.04,5u);
        } else {stem(root,centre-d*r*1.25,0.015,0.009,base,UP*0.041,5u);}
    }
}

fn truss(node:vec3f,a:f32,i:u32) {
    let tomato=form()==f::TOMATO;
    let pepper=form()==f::PEPPER;
    let end=node+radial(a)*select(0.167,0.18,tomato)-UP*0.022;
    let path=stem(node,end,0.008,0.004,base,UP*0.061,5u);
    let n=select(1u,4u,tomato);
    for(var k=0u;k<n;k++){
        let branch=point(path,f32(k+1u)/f32(n));
        let side=radial(a+select(1.12,-1.12,k%2u==1u));
        let r=select(select(0.061,0.066,pepper),0.036,tomato)*vary(0.186)*(1.0-0.075*f32(k));
        let h=r*select(select(1.94,1.13,pepper),0.89,tomato);
        let tip=branch+side*select(0.023,0.049,tomato)-UP*(0.038+0.018*f32(k));
        let axis=unit(UP+side*0.14*vary(0.24));
        var unripe=select(0.008,0.98,pepper && i%3u==0u);
        if tomato {unripe=select(0.013,0.78,i%3u==1u)*f32(k)/3.0;}
        let col=mix(accent,base*1.26,select(unripe,0.0,ripe()));
        stem(branch,tip,0.005,0.004,base,UP*0.013,5u);
        produce(tip-axis*h*select(select(0.97,0.88,pepper),0.84,tomato),axis,r,h,col);
        for(var j=0u;j<6u;j++){
            let b=lamina(tip,ring(axis,f32(j)*PI/3.0),axis,r*select(0.76,0.48,pepper),-h*select(0.24,0.12,pepper),r*select(0.263,0.103,tomato),r*0.105,base*0.86);
            ribbon(b,5u,2u);
        }
    }
}
fn pinnate(node:vec3f,a:f32,dir:vec3f) {
    let g=form();
    let d=radial(a);
    var pairs=3u;
    var size=0.094;
    switch g {
        case f::PEANUT:{pairs=2u;size=0.071;}
        case f::BEAN:{pairs=1u;size=0.123;}
        case f::SOY:{pairs=1u;size=0.141;}
        case f::PEA:{pairs=2u;size=0.084;}
        case f::LENTIL:{pairs=6u;size=0.035;}
        case f::CHICKPEA:{pairs=5u;size=0.046;}
        default:{}
    }
    let r=spread()*size;
    let tip=node+d*spread()*select(0.279,0.374,pairs==3u)+UP*0.029*vary(0.24);
    let path=stem(node,tip,0.004,0.0018,base,UP*0.038,5u);
    for(var k=0u;k<2u*pairs;k++){
        let t=f32(k/2u)/f32(pairs);
        let side=radial(a+select(-1.0,1.0,k%2u==1u)*(1.46-0.41*t));
        let l=r*2.15*vary(0.24);
        broad(point(path,0.29+0.62*t),side,l,r,0.028-0.059*rand(),r*0.56,base);
    }
    if pairs!=2u && g!=f::LENTIL {broad(tip,d,r*2.59,r*1.26,-r*0.54,r*0.67,base);}
    if g==f::PEA {
        broad(node,radial(a-0.75),0.081,0.048,0.054,0.023,base);
        var prev=tip;
        for(var k=1u;k<=19u;k++) {
            let m=f32(k);
            let pos=tip+d*0.004*m+dir*0.023*sin(0.66*m)+UP*(m*0.004+0.022*(1.0-cos(m*0.66)));
            tube(prev,pos,0.0018,0.0013,base,4u);
            prev=pos;
        }
    }
}
fn pods(node:vec3f,a:f32,j:u32) {
    let g=form();
    var len=0.082;
    var n=1u;
    switch g {
        case f::BEAN:{n=3u;len=0.277;}
        case f::SOY:{n=3u;len=0.103;}
        case f::PEA:{n=2u;len=0.116;}
        case f::LENTIL:{len=0.052;}
        default:{}
    }
    for(var k=0u;k<n;k++){
        let side=radial(a+f32(k)*0.8-0.92+f32(j)*0.752);
        let top=node+side*spread()*(0.15+0.071*f32(k))+UP*0.018;
        stem(node,top,0.004,0.002,base,UP*0.025,5u);
        let l=len*vary(0.24);
        let bottom=top+side*l*0.28-UP*min(l,top.y-0.018);
        let r=select(select(0.014,0.023,g==f::CHICKPEA),0.012,g==f::BEAN);
        if n>1u {
            let arc=Arc(top,bottom,side*l*0.094);
            var prev=top;
            var w=r*0.17;
            for(var m=1u;m<=8u;m++){
                let t=f32(m)/8.0;
                let next=point(arc,t);
                let radius=r*(0.17+0.88*pow(max(0.0,sin(PI*t)),0.35))*(1.0+0.125*cos(t*PI*6.0));
                tube(prev,next,w,radius,accent*1.12,7u);
                prev=next;
                w=radius;
            }
            tube(bottom,bottom+side*0.018-UP*0.014,r*0.33,0.001,base,4u);
        } else {bead((top+bottom)*0.5,UP,r,l*0.48,1.0,mix(accent,base,0.41),3u,8u,6u);}
    }
}
fn branch(i:u32,n:u32,a:f32,d:vec3f) {
    let t=(f32(i)+0.41)/f32(n);
    let g=form();
    let fruiting=g==f::TOMATO || g==f::EGGPLANT || g==f::PEPPER;
    let bush=g==f::SOY || g==f::BEAN || g==f::POTATO || g==f::PEANUT;
    let canola=g==f::CANOLA;
    let root=d*select(0.014,0.0,fruiting||canola);
    let fork=root+d*select(spread()*0.079*t,0.0,fruiting||canola)+UP*select(select(0.038,0.21,canola),0.114,fruiting);
    let end=fork+d*spread()*select(0.451,0.524,bush)*sqrt(t)+UP*(0.87-fork.y-select(0.226,0.315,bush)*t)*vary(0.136);
    attach(3u,root,end);
    if i==0u || !(fruiting||canola) {tube(root,fork,0.014,0.011,base,6u);}
    let path=stem(fork,end,select(0.007,0.012,fruiting),0.0036,base,d*spread()*select(0.054,0.104,bush),11u);
    let nodes=select(select(6u,7u,fruiting||g==f::PEA),11u,canola);
    for(var j=0u;j<nodes;j++){
        let v=f32(j+1u)/f32(nodes);
        let angle=a+f32(j)*TURN+rand()*0.97;
        let dir=radial(angle);
        let node=point(path,v);
        if canola {
            if v<0.5 {broad(node,dir,0.187,0.046,0.061,0.032,base);}
            else {
                let tip=node+dir*0.091+UP*0.067;
                tube(node,tip,0.0028,0.0017,base,6u);
                if v<0.76 {tube(tip,tip+dir*0.031+UP*0.067,0.003,0.0019,base,6u);}
                else if !young() {
                    for(var k=0u;k<7u;k++){
                        let pos=tip+radial(TURN*f32(k))*0.026+UP*0.008*f32(k);
                        tube(tip,pos,0.0017,0.001,base,4u);
                        bloom(pos,unit(UP+dir*0.42),0.022*vary(0.24),accent,4u,1u,0.16,GOLD);
                    }
                }
            }
            continue;
        }
        if fruiting && g!=f::TOMATO {
            let tip=node+dir*spread()*0.136+UP*0.045;
            tube(node,tip,0.006,0.003,base,6u);
            let l=spread()*0.431*vary(0.24);
            broad(tip,dir,l,spread()*select(0.114,0.186,g==f::EGGPLANT),0.069-0.128*rand(),0.075,base);
        } else {pinnate(node,angle,d);}
        if young() {continue;}
        if fruiting {
            if j==2u || (j==4u && i%2u==0u) {truss(node,angle+1.24,i+j);}
            if j+1u==nodes && i%2u==0u {
                bloom(end,dir,0.017,select(vec3f(1,0.92,0.86),vec3f(1,0.61,0.015),g==f::TOMATO),5u,1u,0.16,GOLD);
            }
        } else if g==f::PEANUT || g==f::POTATO {
            if j+1u==nodes || j==2u {
                let tip=node+dir*0.07+UP*0.055;
                tube(node,tip,0.004,0.002,base,6u);
                for(var k=0u;k<select(4u,1u,g==f::PEANUT);k++){
                    let ray=radial(f32(k)*TURN);
                    let pos=tip+ray*0.04+UP*0.018*f32(k);
                    tube(tip,pos,0.002,0.001,base,6u);
                    bloom(pos,unit(UP+ray*0.93),0.035,accent,5u,1u,0.16,GOLD);
                }
            }
        } else if j%2u==1u || (g==f::PEA && j==4u) {pods(node,a,j);}
    }
}
fn rosette(i:u32,n:u32,a:f32,d:vec3f) {
    let g=form();
    let t=(f32(i)+0.5)/f32(n);
    if g==f::CABBAGE {
        if i==0u {
            tube(ZERO,UP*0.19,0.082,0.134,base*0.81,12u);
            produce(UP*0.485,UP,0.406,0.414,accent*0.98);
        }
        if i<u32(ceil(f32(n)*0.55)) {
            let v=t/0.55;
            let start=d*0.079+UP*0.135;
            attach(7u,start,start+d*(0.823-0.456*v)+UP*(0.025+0.602*v));
            broad(start,d,0.823-0.456*v,0.356+0.072*v,0.025+0.602*v,-0.055,mix(base,accent,v*0.26));
        } else {
            let v=(t-0.55)/0.45;
            let r=0.416+0.014*v;
            let top=UP*(0.485+r);
            attach(7u,d*r+UP*0.485,top);
            broad(d*r+UP*0.485,-d,r,0.15+0.39*v,r,0.41*r,mix(accent,base,0.34*v));
        }
        return;
    }
    if g==f::LETTUCE {
        if i==0u {tube(ZERO,UP*0.049,0.04,0.064,base,10u);}
        let l=(0.77-0.7*t)*vary(0.12);
        let h=(0.24+0.63*sqrt(t))*vary(0.115);
        attach(7u,ZERO,d*l+UP*h);
        broad(d*0.043+UP*0.019,d,l,0.186+0.113*(1.0-t),h,-0.043,mix(base,accent,t*0.74));
        return;
    }
    if g==f::ONION || g==f::LEEK {
        let leek=g==f::LEEK;
        let start=UP*select(0.137,0.19,leek);
        if i==0u {
            if !leek {produce(UP*0.019,UP,0.099,0.108,accent);}
            tube(UP*select(0.098,-0.022,leek),start,select(0.037,0.041,leek),0.033,select(base*1.34,mix(base,accent,0.43),leek),12u);
        }
        let side=select(d,radial(1.43+PI*f32(i)+sin(f32(i))*0.23+cos(phase)*0.19),leek);
        let root=start+side*0.019+UP*select(0.076,0.156,leek)*(1.0-t);
        tube(start,root,select(0.012,0.013,leek),0.013,base*1.22,6u);
        let reach=spread()*t*0.92*vary(0.25);
        let rise=select(0.742,0.628,leek)*vary(0.28)-0.571*t*t;
        let tip=root+side*reach+UP*rise;
        attach(7u,root,tip);
        if leek {
            var b=lamina(root,side,UP,reach,rise,0.047,0.246*t,base*vary(0.36));
            b.power=0.286;b.fold=0.63;b.ripple=0.068;
            ribbon(b,16u,4u);
        } else {stem(root,tip,0.018,0.001,base*vary(0.19),UP*0.176*t,13u);}
        return;
    }
    let carrot=g==f::CARROT;
    let beet=g==f::BEET;
    let start=UP*select(0.068,0.021,carrot);
    if i==0u {produce(-UP*select(0.05,0.044,carrot),UP,select(0.143,0.045,carrot),select(0.137,0.078,carrot),accent);}
    if carrot {
        let tip=start+d*t*spread()*0.96+UP*(0.91-0.39*t*t)*vary(0.2);
        attach(7u,start,tip);
        let path=stem(start,tip,0.008,0.001,base,UP*0.12,5u);
        for(var j=0u;j<16u;j++){
            let root=point(path,0.31+0.66*f32(j/2u)/8.0);
            let angle=a+select(-1.17,1.17,j%2u==1u);
            let len=0.215*(1.0-f32(j/2u)/10.0)*vary(0.28);
            let end=root+radial(angle)*len+UP*0.068;
            tube(root,end,0.003,0.001,base,4u);
            for(var k=0u;k<14u;k++){
                let v=f32(k/2u)/7.0;
                let side=radial(angle+select(-0.81,0.81,k%2u==1u));
                ribbon(lamina(mix(root,end,v),side,UP,0.046*(1.0-0.48*v),0.038,0.006,0.012,base*vary(0.36)),3u,2u);
            }
        }
        return;
    }
    let node=start+d*spread()*0.412*t+UP*(0.333-0.204*t)*vary(0.24);
    let vein=select(base,accent,beet);
    stem(start,node,0.016,0.008,vein,UP*0.062,5u);
    let l=spread()*(0.13+0.449*t);
    let h=0.53-0.564*t*t;
    attach(7u,start,node+d*l+UP*h);
    broad(node,d,l,select(0.139,0.145,beet),h,0.128,base);
    if beet {stem(node,node+d*l*0.86+UP*(h*0.86+0.059),0.008,0.001,vein,UP*0.091,5u);}
    else {
        for(var j=0u;j<4u;j++){
            let u=0.19*f32(j/2u)+0.05;
            let root=node+d*l*u+UP*(h*u+0.51*u*(1.0-u));
            broad(root,radial(a+select(-1.26,1.26,j%2u==1u)),0.095,0.051,0.022,0.037,base);
        }
    }
}
fn crops(i:u32) {
    let n=max(1u,u32(floor(0.5+f32(count())*p.density*select(1.0,0.53,variant()==1u))));
    if i>=n || p.density<=0.0 {return;}
    let dry=variant()==3u;
    base=mix(base,vec3f(0.597,0.352,0.084),select(select(select(0.0,0.26,ripe()),0.13,young()),0.83,dry));
    if young() {accent=mix(accent,base,0.82);}
    if dry {accent=mix(accent,vec3f(0.665,0.429,0.184),0.72);}
    let a=phase+f32(i)*TURN;
    let d=radial(a);
    switch form() {
        case f::WHEAT,f::BARLEY,f::OATS,f::RYE,f::MILLET,f::SORGHUM,f::RICE,f::MAIZE: {
            var blades=6u;
            var draws=43u;
            switch form() {
                case f::OATS:{draws=55u;}
                case f::MILLET:{blades=8u;draws=97u;}
                case f::SORGHUM:{blades=8u;draws=209u;}
                case f::RICE:{blades=9u;draws=122u;}
                case f::MAIZE:{blades=14u;draws=167u;}
                default:{}
            }
            state=p.seed+STEP*(i*(1u+blades*8u+select(draws,0u,young()))+select(0u,1u,i==0u));
            grain(i,n,a,d);
        }
        case f::SUNFLOWER:{sunflower(i);}
        case f::STRAWBERRY:{strawberry(i,n,a,d);}
        case f::PUMPKIN,f::WATERMELON,f::CUCUMBER,f::COURGETTE:{vine(i,n,a,d);}
        case f::CARROT,f::BEET,f::LEEK,f::ONION,f::CABBAGE,f::LETTUCE,f::RADISH:{rosette(i,n,a,d);}
        default:{branch(i,n,a,d);}
    }
}
