// TreeGen 2.17.2 plants/flowers.js, wildflowers.js, field-flowers.js and
// herb.js. See flora/LICENSE-TreeGen. One invocation per flowering shoot.
import package::flora_common::{reserve,p, radial, unit, PI, UP};
import package::flora_plants_forms as f;
import package::flora_leaf_halves::Serrate;
import package::flora_plants_leaves::spray;
import package::flora_plants_surfaces::{Sample,quad,part,attach, base, accent, TURN, TAU, phase, rand, jitter, vary, form, count, variant, width, ring, tube, lamina, ribbon, bead, bloom};

fn core() -> vec3f {return bitcast<vec3f>(p.plant[4].xyz);}
fn head() -> u32 {return p.plant[3].z;}
fn wild() -> u32 {return p.plant[6].z;}
fn rays() -> u32 {return p.plant[3].y;}
struct Stem {
    dir:vec3f, bend:vec3f, h:f32, reach:f32, extent:vec2f,
}
fn point(s:Stem,t:f32) -> vec3f {
    let bow=sin(t*PI);
    var q=s.dir*(s.reach*(s.extent.x+s.extent.y*t)+0.026*bow)+s.bend*bow+UP*(s.h*t-0.014);
    if variant()==7u {q.x+=0.21*t*t;}
    return q;
}
// Herb lengths and diameters are specified in metres at native height.
fn herb_scale() -> f32 {return select(1.0,1.0/bitcast<f32>(p.plant[1].w),head()!=0u);}

// native-leaves.js uses the same folded 10x4 cutout grid for both
// geranium and milkweed. The figure is painted in the opaque quadrant.
fn fold_point(q:vec3f,d:vec3f,side:vec3f,len:f32,w:f32,c:vec3f,u:f32,t:f32) -> Sample {
    let x=2.0*u-1.0;
    let n=unit(cross(side,d));
    let z=w*0.19*abs(x)+len*0.068*sin(PI*t);
    let pos=q+d*len*t+side*x*w+n*z;
    let norm=unit(n-side*0.21*sign(x)-d*0.21*cos(PI*t));
    return Sample(pos,norm,vec2f(0.502+0.246*u,0.53+0.215*t),c);
}
fn folded(q:vec3f,d:vec3f,side:vec3f,len:f32,w:f32,c:vec3f) {
    var first=reserve(240u);
    part(7u);
    for(var row=0u;row<10u;row++){
        let t=f32(row)*0.1;
        var a=fold_point(q,d,side,len,w,c,0.0,t);
        var b=fold_point(q,d,side,len,w,c,0.0,t+0.1);
        for(var col=1u;col<=4u;col++){
            let u=f32(col)*0.25;
            let h=fold_point(q,d,side,len,w,c,u,t);
            let k=fold_point(q,d,side,len,w,c,u,t+0.1);
            quad(first,a,h,k,b);
            first+=6u;
            a=h;b=k;
        }
    }
}
fn foliage(s:Stem,i:u32) {
    let g=form();
    let w=wild();
    let fan=g==f::IRIS || g==f::BELLS || g==f::TORCH;
    let basal=p.plant[6].w!=0u || fan || w==7u || g==f::GERBERA || g==f::WOOD_POPPY || g==f::ANEMONE || g==f::MARSH || g==f::EYE || g==f::WOOL;
    let compound=w==2u || w==6u || w==8u || w==10u;
    let palm=w==5u || p.plant[7].w>1u;
    let herb=head()!=0u;
    let whorl=max(1u,p.plant[6].x);
    var n=select(8u,6u,basal);
    if g==f::RACEME {n=13u;}
    if g==f::BRACT {n=4u;}
    if g==f::TORCH {n=11u;}
    if g==f::TROUT {n=2u;}
    if w==7u {n=10u;}
    if w==5u {n=6u;}
    if w==9u {n=9u;}
    if w==4u {n=12u;}
    if herb {n=max(3u,p.plant[3].w);}
    if g==f::WHORL || g==f::BUNCHBERRY {n=select(3u,6u,g==f::BUNCHBERRY);}
    for(var j=0u;j<n*whorl;j++) {
        let k=j/whorl;
        let t=f32(k)/f32(n);
        var a=f32(i)*TURN+f32(k)*select(TURN,PI*0.5,herb && whorl==2u)+TAU*f32(j%whorl)/f32(whorl);
        if fan || g==f::TROUT {a=f32(i)*TURN+PI*f32(k)+0.2*rand();}
        var u=select(0.08+t*0.73,0.035,basal);
        if w!=0u {
            a+=0.21*rand();
            u=0.029+select(select(0.78,0.54,palm),0.39,basal)*pow(t,1.5);
        }
        if g==f::WHORL || g==f::BUNCHBERRY {u=0.87;a=f32(i)*TURN+TAU*t;}
        let d=radial(a);
        let node=point(s,u);
        var len=bitcast<f32>(p.plant[5].x)*(0.83+0.36*rand())*(1.0-select(0.48,0.14,basal)*t);
        if w!=0u {len=(0.126+0.121*rand())*(1.0-0.6*t);}
        let shade=base*(0.71+0.46*rand()+0.19*t);
        var span=width()*(1.0-0.36*t);
        if herb {
            let factor=(0.9+0.17*rand())*select(1.0-0.18*t*t,1.0,basal || head()==f::AXILLARY)*herb_scale();
            len=bitcast<f32>(p.plant[5].x)*factor;
            span=width()*factor*0.5;
            if head()==f::STRAWBERRY {
                // Three leaflets on an upright stalk, toothed towards their tips.
                let top=node+d*(0.25+0.3*t)*(0.8+0.4*rand())+UP*(0.42+0.22*rand()-0.2*t);
                tube(node,top,0.0011*herb_scale(),0.0008*herb_scale(),base,5u);
                let leaflets=Serrate(7u,1u,0.22,0.0,0.72,1.1,0.55,0.35,0.32,0.9,0.7,0.12);
                spray(top,d+UP*(0.35-0.3*t),span*(1.0-0.15*t),0.27,3u,0.04,leaflets,shade);
                continue;
            }
            if p.plant[7].y==5u {
                let axis=d+UP*(-0.22+0.28*t+0.13*jitter());
                let yaw=jitter()*0.21;
                let side=radial(a+PI*0.5);
                let crosswise=side*cos(yaw)+cross(unit(axis),side)*sin(yaw);
                tube(node,node+axis*len*0.103,0.0027*herb_scale(),0.002*herb_scale(),base,4u);
                folded(node,axis,crosswise,len,span,shade);
                continue;
            }
            if p.plant[7].y==6u {
                let tier=rand();
                let hub=node+d*len*(2.7-1.7*tier)+UP*(0.1+0.66*tier);
                let axis=d+UP*0.14;
                tube(node,hub,0.0014*herb_scale(),0.001*herb_scale(),base,4u);
                folded(hub-axis*0.74*len,axis,radial(a+PI*0.5),2.0*len,1.08*len,shade);
                continue;
            }
        }
        if palm {
            let top=node+d*len*0.57+UP*(0.054+0.051*rand());
            tube(node,top,0.0026,0.0017,shade,4u);
            let fingers=select(p.plant[7].w,8u+u32(rand()*4.0),w==5u);
            for(var k2=0u;k2<fingers;k2++){
                let az=a+TAU*f32(k2)/f32(fingers);
                var b=lamina(top,radial(az),UP,len*(0.43+0.15*rand()),0.023+0.024*cos(az-a),span,0.012,shade);
                b.fold=0.51;b.flare=0.4;b.power=0.62;
                ribbon(b,7u,4u);
            }
        } else if compound || head()==f::SENNA || g==f::TICKSEED || g==f::TORMENTIL || g==f::OXALIS {
            let end=node+d*len*0.79+UP*0.067;
            tube(node,end,0.0023,0.0011,shade,4u);
            let cuts=select(select(3u,6u,w==10u || head()==f::SENNA),1u,!compound && head()!=f::SENNA);
            for(var k2=0u;k2<=cuts*2u;k2++){
                let v=f32(k2/2u)/f32(cuts);
                let side=radial(a+select(select(-1.1,1.1,k2%2u==1u),0.0,k2==cuts*2u));
                ribbon(lamina(mix(node,end,0.19+0.81*v),side,UP,len*(0.53-0.23*v),0.034,span,0.012,shade),4u,2u);
            }
        } else {
            var b=lamina(node,d,UP,len,0.057+0.1*t,span,0.026,shade);
            if fan {
                b.reach=0.06+0.33*t;b.rise=0.86-0.69*t+0.11*rand();b.width=0.018;
                b.arch=0.24*t;b.power=0.34;b.flare=-0.83;
            }
            if g==f::BRACT {b.reach=0.34;b.width=0.061;b.rise=0.493;b.arch=0.075;}
            if g==f::TROUT {b.reach=0.29;b.width=0.093;b.rise=0.22;b.arch=0.08;}
            if g==f::ICE {b.width=0.032;b.fold=0.9;b.power=0.45;}
            if w==1u {b.flare=0.83;}
            if w==7u {b.rise=0.05;b.flare=0.69;}
            if basal && !fan && w==0u && len>0.3 {b.reach=len*(0.16+0.58*t);b.rise=len*(1.0-0.69*t);b.arch=0.15*t;}
            if head()==f::MAYAPPLE || head()==f::BLOODROOT || head()==f::GINGER {b.reach=0.31;b.width=0.151;b.rise=0.19;b.arch=0.094;}
            if g==f::WHORL || g==f::BUNCHBERRY {b.rise=0.064;b.arch=0.033;}
            b.twist=0.23*jitter();b.ripple=0.068;
            ribbon(b,select(8u,6u,herb),select(4u,2u,herb));
        }
    }
}

fn blossom(at:vec3f,axis:vec3f,r:f32,c:vec3f,mini:bool) {
    let g=form();
    let z=wild();
    let profile=bitcast<vec4f>(p.plant[2]);
    let n=select(select(rays(),5u,g==f::UMBEL),3u,g==f::SPIRE);
    let angle=rand()*PI;
    let poppy=z==2u;
    let susan=z==3u;
    let cup=g==f::CUP;
    let cone=g==f::CONE;
    let iris=g==f::IRIS;
    let lily=g==f::LILY;
    let layered=g==f::ICE || g==f::GERBERA;
    bead(at-axis*0.08*r,axis,0.21*r,0.16*r,1.0,base,3u,6u,3u);
    for(var j=0u;j<n;j++){
        let a=angle+TAU*(f32(j)+0.09*sin(13.0*f32(j)+angle))/f32(n);
        let inner=j%2u==1u;
        let d=ring(axis,a);
        let reach=r*(0.88+0.21*rand());
        let marked=(poppy && inner) || g==f::FIVE_SPOT || (iris && !inner) || (lily && inner) || g==f::EYE;
        var w=profile.x*r;
        var rise=profile.y*r;
        var l=reach;
        var arch=profile.z*r;
        if z!=0u && !mini {
            if cup {
                w=r*select(0.67,0.82,poppy);rise=r*select(0.84,0.29,poppy)*select(0.89,1.16,inner);
                arch=r*select(-0.18,-0.035,poppy);l*=select(1.02,0.89,inner);
            } else if g==f::DAISY || cone {
                w*=select(select(1.12,0.91,cone),1.21,susan);
                rise=r*(select(select(0.018,-0.12,susan),-0.39,cone)+0.18*sin(a*2.0));
                arch=r*select(0.093,0.18,susan);
            } else if g==f::STAR {l*=0.92;w*=1.18;rise=r*0.46;}
            else if g==f::FRINGE {rise=r*select(0.31,0.59,inner);w*=0.84;arch=-0.08*r;}
        }
        if layered {
            let tier=f32(j%3u);l*=1.0-tier*0.17;rise+=r*tier*select(0.081,0.17,g==f::ICE);
        }
        if iris {
            w=r*select(0.385,0.135,inner);l=reach*select(1.0,0.37,inner);
            rise=r*select(-0.54,0.86,inner);arch=r*select(0.44,-0.1,inner);
        }
        var shade=c*(0.9+rand()*0.25);
        if g==f::SPIRE {
            if j==0u {shade=mix(shade,core(),0.49);}
            w=r*select(0.36,0.63,j==0u);rise=r*select(0.41,0.88,j==0u);l=r*select(0.71,0.58,j==0u);
        }
        var b=lamina(at,d,axis,l,rise+(0.13*rand()-0.06)*r,w,arch,shade);
        b.tile=select(1u,2u,marked);
        b.power=select(select(select(0.62,0.5,cup),0.86,g==f::WOOL || g==f::EYE),1.15,z!=0u && g==f::STAR);
        b.flare=select(select(0.82,0.58,cup),0.29,z!=0u && g==f::STAR);
        b.fold=select(0.21,0.51,cup);
        b.ripple=select(select(select(0.095,0.21,cup),0.087,z!=0u&&cup),0.25,poppy);
        ribbon(b,select(12u,5u,mini || layered),select(select(select(8u,4u,mini),3u,layered),16u,g==f::DIANTHUS));
        if g==f::FRINGE {
            for(var k=0u;k<2u;k++){
                b.dir=ring(axis,a+select(-0.12,0.12,k==1u));b.side=unit(cross(b.dir,axis));
                b.reach=reach*1.14;b.width=w*0.41;b.rise=0.18*r;b.arch=0.0;
                ribbon(b,5u,2u);
            }
        }
    }
    if iris {return;}
    if g==f::WOOL {
        for(var j=0u;j<7u;j++){
            let centre=at+ring(axis,f32(j)*PI/3.0)*select(0.205*r,0.0,j==6u)+axis*r*0.12;
            bead(centre,axis,r*0.113,r*0.125,1.0,core()*0.9,3u,8u,4u);
            for(var k=0u;k<5u;k++){
                bead(centre+ring(axis,f32(k)*TURN)*r*0.069+axis*0.106*r,axis,0.029*r,0.052*r,1.0,vec3f(0.71,0.418,0.037),3u,4u,2u);
            }
        }
        return;
    }
    let h=r*select(select(select(0.14,0.24,susan),0.37,cone),0.67,g==f::HAT);
    let centre=at+axis*r*select(0.074,0.59,g==f::HAT);
    let disc=r*profile.w;
    bead(centre,axis,disc,h,1.0,select(core(),vec3f(0.361,0.31,0.047),poppy),3u,select(16u,6u,mini),select(7u,3u,mini));
    if mini {return;}
    if g==f::WHORL || g==f::GOBLET || g==f::CHALICE {
        for(var j=0u;j<6u;j++){
            let tip=at+axis*r*select(0.64,0.24,g==f::WHORL)+ring(axis,f32(j)*PI/3.0)*0.11*r;
            tube(at,tip,0.015*r,0.012*r,core(),5u);
            bead(tip,axis,0.033*r,0.11*r,1.0,core(),3u,7u,4u);
        }
        return;
    }
    let filaments=lily || poppy || cup || g==f::MARSH || g==f::PASQUE || g==f::ANEMONE || g==f::FIVE_SPOT || g==f::BUTTERCUP;
    let m=select(select(select(94u,117u,cone || susan),27u,filaments),6u,lily);
    for(var j=0u;j<m;j++){
        let d=ring(axis,f32(j)*TURN+0.075*sin(f32(j)*7.3));
        var t=sqrt((f32(j)+0.5+0.23*sin(f32(j)*2.88))/f32(m));
        if poppy {t=0.88+0.11*rand();}
        var pt=centre+d*disc*t+axis*h*sqrt(1.0-t*t);
        if cone || g==f::FRINGE {
            let dir=unit(axis+d*t);
            let tip=pt+dir*r*select(0.29,0.115,cone)*(0.63+0.57*rand());
            tube(pt,tip,0.034*r,0.008*r,core(),4u);
            bead(tip,dir,0.015*r,0.034*r,1.0,select(vec3f(0.715,0.65,0.974),vec3f(0.87,0.258,0.01),cone),3u,4u,2u);
            continue;
        }
        if filaments {
            let tip=pt+axis*r*select(0.14,0.59,lily)*(0.72+0.42*rand())+d*r*select(0.092,0.2,lily);
            tube(pt,tip,0.009*r,0.007*r,select(core(),c,lily),4u);
            pt=tip;
        }
        bead(pt,axis,r*(0.023+0.009*sin(f32(j)*1.81)),r*select(0.041,0.069,lily),1.0,core()*(0.88+rand()*0.5),3u,5u,3u);
    }
}

fn cluster(top:vec3f,r:f32,c:vec3f) {
    let g=form();
    let flat=g==f::UMBEL;
    let lily=g==f::LILY;
    let bract=g==f::BRACT;
    var n=select(select(select(select(20u,32u,g==f::SPIRE),3u,lily),14u,flat),5u,bract);
    if wild()!=0u {n=select(46u,35u,flat);}
    let h=select(select(0.31,0.0,flat || lily),0.22,bract);
    let dir=radial(rand()*TAU);
    let axis=unit(dir*(0.08+0.2*rand())+UP);
    if h>0.0 {tube(top,top+axis*h,0.004,0.0015,select(base,c,bract),6u);}
    for(var k=0u;k<n;k++){
        let t=(f32(k)+0.5)/f32(n);
        let side=ring(axis,f32(k)*select(TURN,PI,bract));
        let root=top+axis*t*h;
        if bract {
            var b=lamina(root,side,axis,0.098*(1.0-0.31*t),0.165,0.021,0.005,c);
            b.tile=1u;b.fold=0.78;b.power=1.24;b.flare=-0.53;
            ribbon(b,11u,4u);
            b.reach=0.094*(1.0-0.31*t);b.width=0.012;b.rise=0.157;b.fold=-0.25;b.colour*=0.82;
            ribbon(b,8u,4u);
            let tip=root+axis*0.15+side*0.024;
            tube(root,tip,0.009,0.005,core(),6u);
            bead(tip,axis,0.005,0.009,1.0,vec3f(0.067,0.021,0.042),3u,7u,4u);
            continue;
        }
        if flat && wild()!=0u {
            let group=f32(k/5u);
            let ray=k%5u;
            let fork=top+axis*0.006*group;
            let centre=fork+ring(axis,group*TURN)*select(r*(1.26-0.057*group),0.0,group==6.0)+axis*(0.042-0.003*group+0.008*sin(group*TURN));
            if ray==0u {tube(fork,centre,0.0023,0.0014,base,4u);}
            if k==0u {tube(top,top+axis*0.036,0.003,0.0017,base,5u);}
            let joint=centre+ring(axis,f32(ray)*PI*0.5+group)*select(r*0.35,0.0,ray==4u)+axis*select(0.022,0.029,ray==4u);
            tube(centre,joint,0.0014,0.00084,base,4u);
            blossom(joint,axis,r*0.29,c,true);
            continue;
        }
        let offset=select(select(0.041*(1.0-0.76*t),0.068,lily),r*2.35*sqrt(t),flat);
        var rise=select(0.02,0.08-0.023*t,flat);
        if lily {rise=0.083+0.043*rand();}
        let joint=root+side*offset+axis*rise;
        let outward=unit(side+axis*select(select(0.31+t,0.79,lily),4.0,flat));
        tube(root,joint,0.0023,0.0011,base,5u);
        if h>0.0 && t>0.76 {bead(joint,outward,0.006,0.013,1.0,c*0.82,3u,7u,4u);}
        else {blossom(joint,outward,r*select(select(1.0-0.5*t,0.78,lily),0.49,flat),c,!lily);}
    }
}

// Grouped florets retain their own stem and axis as the inflorescence
// changes from an upright spike to a globe or hanging cluster.
fn field(top:vec3f,d:vec3f,r:f32,c:vec3f,g:u32) {
    let globe=g==f::BALL || g==f::WHORL_TUBE || g==f::STAR_GLOBE || g==f::LILY_GLOBE || g==f::GLOBE || g==f::MILKWEED || g==f::AXILLARY || g==f::ONION;
    let droop=g==f::TWIN || g==f::SNOWDROP || g==f::SPUR || g==f::TROUT || g==f::REFLEX || g==f::CORONA || g==f::SMOKE;
    let flat=g==f::CYME || g==f::CORYMB || g==f::FUZZ || g==f::COMPOUND || g==f::FROST || g==f::VERBENA || g==f::PHLOX || g==f::MEADOW_RUE;
    let spikes=g==f::BRUSH || g==f::BUTTON || g==f::BUTTONS || g==f::CLUB || g==f::PLUME || g==f::THIMBLE || g==f::VERVAIN;
    var n=select(rays(),p.plant[7].z,head()!=0u);
    if droop {n=select(1u,2u,g==f::TWIN);}
    if spikes {n=select(19u,48u,g==f::BRUSH);}
    if g==f::CANDELABRA {n=24u;}
    if g==f::TORCH {n=rays();}
    let h=select(bitcast<f32>(p.plant[3].x),0.0,flat || globe || droop);
    if h>0.0 {tube(top,top+UP*h,0.0041,0.0015,base,6u);}
    for(var j=0u;j<n;j++){
        let t=(f32(j)+0.5)/f32(n);
        let a=f32(j)*TURN+phase;
        let side=radial(a);
        let root=top+UP*h*t;
        var axis=unit(side+UP*(0.14+t));
        var pos=root+axis*r*0.61;
        var size=r*(1.0-0.43*t);
        var petals=5u;
        if globe {
            let y=1.0-select(select(1.34,0.76,g==f::WHORL_TUBE),1.89,g==f::BALL)*t;
            axis=side*sqrt(1.0-y*y)+UP*y;
            if g==f::AXILLARY {
                let down=unit(vec3f(0.25,-1,0.2));
                let z=1.0-1.64*t;
                axis=ring(down,a+0.18*rand())*sqrt(1.0-z*z)+down*z;
            }
            if g==f::ONION {axis.y=-axis.y;}
            pos=top+axis*r*0.89;
            size=r*select(0.39,0.26,n>25u);
            if g==f::LILY_GLOBE || g==f::STAR_GLOBE {petals=6u;}
        } else if droop {
            let out=select(d,radial(phase+PI*f32(j)),g==f::TWIN);
            let hook=top+out*r*0.57+UP*r*0.34;
            tube(top,hook,0.003,0.0026,base,5u);
            pos=hook+out*r*0.36-UP*r*0.28;
            tube(hook,pos,0.0026,0.0019,base,5u);
            axis=unit(out*select(0.24,1.21,g==f::CORONA)-UP);
            if g==f::REFLEX {axis=-axis;}
            if g==f::CORONA || g==f::TROUT {petals=6u;}
            if g==f::SNOWDROP {petals=3u;}
        } else if flat {
            pos=top+side*r*sqrt(t)+UP*r*(0.62-0.32*t);
            axis=unit(UP+side*0.45);
            size=r*0.23;
        } else if g==f::CANDELABRA {
            pos=top+UP*(0.05+f32(j/6u)*0.083)+radial(phase+f32(j)*PI/3.0)*0.065;
            axis=unit(pos-top-UP*dot(pos-top,UP)+UP*0.021);
        } else if g==f::BELLS || g==f::TORCH {
            axis=unit(side*0.69-UP*(1.1-0.84*t));
            pos=root+side*r*(0.67-0.21*t);
            size*=0.6;
        }
        if !droop {tube(root,pos,0.0023,0.001,base,4u);}
        if spikes || g==f::TORCH || g==f::FUZZ {
            let w=r*select(select(0.39,0.115,g==f::TORCH),0.056,g==f::FUZZ);
            let tip=pos+axis*w*1.8;
            tube(pos,tip,w*0.66,w,c*vary(0.27),5u);
            bead(tip,axis,w,w*0.66,1.0,mix(c,core(),0.24),3u,5u,3u);
        } else {
            let cup=select(select(0.13,0.81,g==f::LILY_GLOBE || g==f::GENTIAN),1.25,g==f::SNOWDROP || g==f::BELLS || g==f::TRUMPET);
            bloom(pos,axis,size,c,petals,1u,cup,core());
            if g==f::CORONA {tube(pos,pos+axis*r*0.61,r*0.22,r*0.36,core(),16u);}
            if g==f::SPUR {
                for(var k=0u;k<5u;k++){
                    let v=ring(axis,f32(k)*TAU/5.0);
                    tube(pos+v*r*0.27,pos+v*r*0.49-axis*r*1.04,r*0.135,r*0.02,c,6u);
                }
            }
        }
    }
}
fn flowers(i:u32) {
    let g=form();
    let herb=head()!=0u;
    let abundance=select(select(1.0,select(1.55,1.3,herb),variant()==9u),select(0.5,0.55,herb),variant()==1u);
    let n=max(1u,u32(floor(0.5+f32(count())*p.density*abundance)));
    if p.density<=0.0 || i>=n {return;}
    if variant()==10u {
        base=mix(base,vec3f(0.503,0.279,0.05),0.55);
        accent=mix(accent,vec3f(0.716,0.474,0.254),0.55);
    }
    let a=f32(i)*TURN+phase;
    let dir=radial(a+0.23*rand());
    let reach=sqrt((f32(i)+0.2)/f32(n))*p.spread;
    let stature=bitcast<f32>(p.plant[4].w);
    let h=stature*(0.82+0.32*rand())-0.14*reach;
    let curve=0.5*jitter()*select(0.093,0.183,wild()!=0u)*p.variation;
    var extent=vec2f(0.25,0.54);
    if p.plant[7].y==1u {extent=vec2f(0.37,0.065);}
    if wild()!=0u {extent=vec2f(0.23,select(0.42,0.4,g==f::SPIRE));}
    if g==f::TWIN {extent=vec2f(0.84,0.0);}
    if herb {extent=vec2f(0.13,0.22);}
    let s=Stem(dir,radial(a+0.5*PI)*curve,h,reach,extent);
    let root=point(s,0.0);
    let top=point(s,1.0);
    let girth=select(bitcast<f32>(p.plant[5].y)*herb_scale(),0.01,g==f::BRACT || g==f::TORCH);
    attach(3u,root,top);
    for(var j=0u;j<12u;j++){
        let u=f32(j)/12.0;
        let v=f32(j+1u)/12.0;
        tube(point(s,u),point(s,v),girth*(1.0-u/3.0),girth*(1.0-v/3.0),base,6u);
    }
    foliage(s,i);
    let r=bitcast<f32>(p.plant[5].z)*herb_scale()*(0.9+rand()*0.34)*select(select(1.0,1.14,wild()!=0u && g==f::DAISY),1.32,g==f::WOOL);
    let c=accent*vary(0.34);
    if variant()==8u && i%4u!=0u {
        bead(top,UP,r*0.27,r*0.52,1.0,c,3u,7u,4u);
        bead(top-UP*r*0.27,UP,r*0.29,r*0.32,1.0,base,3u,7u,4u);
        return;
    }
    if herb {
        switch head() {
            case f::RAY,f::FLAT,f::BLOODROOT,f::MAYAPPLE,f::STRAWBERRY,f::GINGER,f::SENNA: {
                let m=p.plant[6].y+1u;
                for(var k=0u;k<m;k++){
                    let t=f32(k)/f32(m);
                    let node=point(s,0.7+0.3*t);
                    let tip=top+radial(a+TURN*f32(k))*0.132*t-UP*t*0.09;
                    tube(node,tip,0.0022,0.0012,base,4u);
                    bloom(tip,UP,r,c,select(5u,rays(),head()==f::RAY),1u,0.11,core());
                }
            }
            case f::JACK: {
                let cap=top+UP*0.116;
                tube(top,cap,0.053,0.079,base,16u);
                tube(top,cap+UP*0.025,0.019,0.013,accent,9u);
                ribbon(lamina(cap-dir*0.079,dir,UP,0.209,0.025,0.076,0.067,base),12u,8u);
            }
            default:{field(top,dir,r,c,head());}
        }
        return;
    }
    switch g {
        case f::RACEME,f::SPIRE,f::BRACT,f::UMBEL,f::LILY: {cluster(top,r,c);}
        case f::BELLS,f::TORCH,f::TROUT,f::TWIN,f::SNOWDROP,f::CORONA,f::SPUR,f::REFLEX,
             f::BALL,f::WHORL_TUBE,f::LILY_GLOBE,f::STAR_GLOBE,f::LILY_STAR,f::MAYFLOWER,
             f::ORCHID,f::LIP,f::CANDELABRA,f::MEADOW_RUE,f::VERBENA: {field(top,dir,r,c,g);}
        case f::PETUNIA,f::GENTIAN: {
            let axis=unit(UP+dir*0.74);
            tube(top,top+axis*r*0.56,0.13*r,0.49*r,c,16u);
            bloom(top+axis*r*0.56,axis,r,c,5u,1u,select(0.29,1.15,g==f::GENTIAN),core());
        }
        default: {
            let pitch=select(0.19,0.27,wild()!=0u)+rand()*select(0.77,1.16,wild()!=0u);
            blossom(top,unit(dir*pitch+UP),r,c,false);
        }
    }
}
