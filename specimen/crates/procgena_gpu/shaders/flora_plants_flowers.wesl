// Grows the meadow flowers that have no plan. After ProcThreeTree 2.31.0, plants/flowers.js,
// wildflowers.js and field-flowers.js. See flora/LICENSE-TreeGen. One invocation per flowering
// shoot.
import package::flora_common::{p, radial, unit, PI, UP};
import package::flora_plants_forms as f;
import package::flora_leaf_halves::Serrate;
import package::flora_plants_leaves::spray;
import package::flora_plants_surfaces::{attach, base, accent, TURN, TAU, phase, rand, jitter, vary, form, count, variant, width, ring, tube, lamina, ribbon, bead, bloom};

fn core() -> vec3f {return bitcast<vec3f>(p.plant[4].xyz);}
// Virginia Wild Strawberry, the only one of these plants that is measured in metres at its
// native height.
fn strawberry() -> bool {return p.plant[3].z!=0u;}
fn metres() -> f32 {return select(1.0,1.0/bitcast<f32>(p.plant[1].w),strawberry());}
// The shape of the leaves of a wildflower, see `plants::words`. 0 for all other flowers.
fn wild() -> u32 {return p.plant[6].z;}
const SPOON=1u;
const ROUGH=3u;
const LANCE=4u;
const ROSETTE=7u;
const THREAD=8u;
const BROAD=9u;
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

// Three toothed leaflets on an upright stalk, for each leaf.
fn strawberry_leaves(s:Stem,i:u32) {
    for(var j=0u;j<3u;j++) {
        let t=f32(j)/3.0;
        let d=radial(f32(i)*TURN+f32(j)*TURN);
        let node=point(s,0.035);
        rand();
        let shade=base*(0.71+0.46*rand()+0.19*t);
        let span=width()*(0.9+0.17*rand())*metres()*0.5;
        let top=node+d*(0.25+0.3*t)*(0.8+0.4*rand())+UP*(0.42+0.22*rand()-0.2*t);
        tube(node,top,0.0011*metres(),0.0008*metres(),base,5u);
        let leaflets=Serrate(7u,1u,0.22,0.0,0.72,1.1,0.55,0.35,0.32,0.9,0.7,0.12);
        spray(top,d+UP*(0.35-0.3*t),span*(1.0-0.15*t),0.27,3u,0.04,leaflets,shade);
    }
}

fn foliage(s:Stem,i:u32) {
    let g=form();
    let w=wild();
    let fan=g==f::IRIS || g==f::BELLS || g==f::TORCH;
    let basal=p.plant[6].w!=0u || fan || w==ROSETTE || g==f::EYE;
    let whorl=g==f::WHORL || g==f::BUNCHBERRY;

    var n=select(8u,6u,basal);
    if g==f::BRACT {n=4u;}
    if g==f::TORCH {n=11u;}
    if g==f::TROUT {n=2u;}
    if w==ROSETTE {n=10u;}
    if w==BROAD {n=9u;}
    if w==LANCE {n=12u;}
    if whorl {n=select(3u,6u,g==f::BUNCHBERRY);}
    for(var k=0u;k<n;k++) {
        // Where the leaf grows.
        let t=f32(k)/f32(n);
        var a=f32(i)*TURN+f32(k)*TURN;
        if fan || g==f::TROUT {a=f32(i)*TURN+PI*f32(k)+0.2*rand();}
        var u=select(0.08+t*0.73,0.035,basal);
        if w!=0u {
            a+=0.21*rand();
            u=0.029+select(0.78,0.39,basal)*pow(t,1.5);
        }
        if whorl {u=0.87;a=f32(i)*TURN+TAU*t;}
        let d=radial(a);
        let node=point(s,u);

        var len=bitcast<f32>(p.plant[5].x)*(0.83+0.36*rand())*(1.0-select(0.48,0.14,basal)*t);
        if w!=0u {len=(0.126+0.121*rand())*(1.0-0.6*t);}
        let shade=base*(0.71+0.46*rand()+0.19*t);
        let span=width()*(1.0-0.36*t);

        // A leaf divided into threads or lobes.
        if w==THREAD || g==f::TICKSEED {
            let end=node+d*len*0.79+UP*0.067;
            tube(node,end,0.0023,0.0011,shade,4u);
            let cuts=select(1u,3u,w==THREAD);
            for(var k2=0u;k2<=cuts*2u;k2++){
                let v=f32(k2/2u)/f32(cuts);
                let side=radial(a+select(select(-1.1,1.1,k2%2u==1u),0.0,k2==cuts*2u));
                ribbon(lamina(mix(node,end,0.19+0.81*v),side,UP,len*(0.53-0.23*v),0.034,span,0.012,shade),4u,2u);
            }
            continue;
        }

        // A simple leaf.
        var b=lamina(node,d,UP,len,0.057+0.1*t,span,0.026,shade);
        if fan {
            b.reach=0.06+0.33*t;b.rise=0.86-0.69*t+0.11*rand();b.width=0.018;
            b.arch=0.24*t;b.power=0.34;b.flare=-0.83;
        }
        if g==f::BRACT {b.reach=0.34;b.width=0.061;b.rise=0.493;b.arch=0.075;}
        if g==f::TROUT {b.reach=0.29;b.width=0.093;b.rise=0.22;b.arch=0.08;}
        if w==SPOON {b.flare=0.83;}
        if w==ROSETTE {b.rise=0.05;b.flare=0.69;}
        if basal && !fan && w==0u && len>0.3 {b.reach=len*(0.16+0.58*t);b.rise=len*(1.0-0.69*t);b.arch=0.15*t;}
        if whorl {b.rise=0.064;b.arch=0.033;}
        b.twist=0.23*jitter();b.ripple=0.068;
        ribbon(b,8u,4u);
    }
}

fn blossom(at:vec3f,axis:vec3f,r:f32,c:vec3f) {
    let g=form();
    let profile=bitcast<vec4f>(p.plant[2]);
    let n=rays();
    let angle=rand()*PI;
    let susan=wild()==ROUGH;
    let cup=g==f::CUP;
    let cone=g==f::CONE;
    let iris=g==f::IRIS;
    let star=wild()!=0u && g==f::STAR;
    bead(at-axis*0.08*r,axis,0.21*r,0.16*r,1.0,base,3u,6u,3u);
    for(var j=0u;j<n;j++){
        let a=angle+TAU*(f32(j)+0.09*sin(13.0*f32(j)+angle))/f32(n);
        let inner=j%2u==1u;
        let d=ring(axis,a);
        let reach=r*(0.88+0.21*rand());
        var w=profile.x*r;
        var rise=profile.y*r;
        var l=reach;
        var arch=profile.z*r;
        if wild()!=0u {
            if g==f::DAISY || cone {
                w*=select(select(1.12,0.91,cone),1.21,susan);
                rise=r*(select(select(0.018,-0.12,susan),-0.39,cone)+0.18*sin(a*2.0));
                arch=r*select(0.093,0.18,susan);
            } else if g==f::STAR {l*=0.92;w*=1.18;rise=r*0.46;}
            else if g==f::FRINGE {rise=r*select(0.31,0.59,inner);w*=0.84;arch=-0.08*r;}
        }
        if iris {
            w=r*select(0.385,0.135,inner);l=reach*select(1.0,0.37,inner);
            rise=r*select(-0.54,0.86,inner);arch=r*select(0.44,-0.1,inner);
        }
        let shade=c*(0.9+rand()*0.25);
        var b=lamina(at,d,axis,l,rise+(0.13*rand()-0.06)*r,w,arch,shade);
        b.tile=select(1u,2u,g==f::FIVE_SPOT || (iris && !inner) || g==f::EYE);
        b.power=select(select(select(0.62,0.5,cup),0.86,g==f::EYE),1.15,star);
        b.flare=select(select(0.82,0.58,cup),0.29,star);
        b.fold=select(0.21,0.51,cup);
        b.ripple=select(0.095,0.21,cup);
        ribbon(b,12u,8u);
        if g==f::FRINGE {
            for(var k=0u;k<2u;k++){
                b.dir=ring(axis,a+select(-0.12,0.12,k==1u));b.side=unit(cross(b.dir,axis));
                b.reach=reach*1.14;b.width=w*0.41;b.rise=0.18*r;b.arch=0.0;
                ribbon(b,5u,2u);
            }
        }
    }
    if iris {return;}

    // The disc, and the stamens or florets on it.
    let h=r*select(select(select(0.14,0.24,susan),0.37,cone),0.67,g==f::HAT);
    let centre=at+axis*r*select(0.074,0.59,g==f::HAT);
    let disc=r*profile.w;
    bead(centre,axis,disc,h,1.0,core(),3u,16u,7u);
    if g==f::WHORL || g==f::GOBLET || g==f::CHALICE {
        for(var j=0u;j<6u;j++){
            let tip=at+axis*r*select(0.64,0.24,g==f::WHORL)+ring(axis,f32(j)*PI/3.0)*0.11*r;
            tube(at,tip,0.015*r,0.012*r,core(),5u);
            bead(tip,axis,0.033*r,0.11*r,1.0,core(),3u,7u,4u);
        }
        return;
    }
    let filaments=cup || g==f::FIVE_SPOT;
    let m=select(select(94u,117u,cone || susan),27u,filaments);
    for(var j=0u;j<m;j++){
        let d=ring(axis,f32(j)*TURN+0.075*sin(f32(j)*7.3));
        let t=sqrt((f32(j)+0.5+0.23*sin(f32(j)*2.88))/f32(m));
        var pt=centre+d*disc*t+axis*h*sqrt(1.0-t*t);
        if cone || g==f::FRINGE {
            let dir=unit(axis+d*t);
            let tip=pt+dir*r*select(0.29,0.115,cone)*(0.63+0.57*rand());
            tube(pt,tip,0.034*r,0.008*r,core(),4u);
            bead(tip,dir,0.015*r,0.034*r,1.0,select(vec3f(0.715,0.65,0.974),vec3f(0.87,0.258,0.01),cone),3u,4u,2u);
            continue;
        }
        if filaments {
            let tip=pt+axis*r*0.14*(0.72+0.42*rand())+d*r*0.092;
            tube(pt,tip,0.009*r,0.007*r,core(),4u);
            pt=tip;
        }
        bead(pt,axis,r*(0.023+0.009*sin(f32(j)*1.81)),r*0.041,1.0,core()*(0.88+rand()*0.5),3u,5u,3u);
    }
}

// The bracts of a heliconia in two rows, each with a smaller one inside and a small flower.
fn bracts(top:vec3f,c:vec3f) {
    let h=0.22;
    let dir=radial(rand()*TAU);
    let axis=unit(dir*(0.08+0.2*rand())+UP);
    tube(top,top+axis*h,0.004,0.0015,c,6u);
    for(var k=0u;k<5u;k++){
        let t=(f32(k)+0.5)/5.0;
        let side=ring(axis,f32(k)*PI);
        let root=top+axis*t*h;
        var b=lamina(root,side,axis,0.098*(1.0-0.31*t),0.165,0.021,0.005,c);
        b.tile=1u;b.fold=0.78;b.power=1.24;b.flare=-0.53;
        ribbon(b,11u,4u);
        b.reach=0.094*(1.0-0.31*t);b.width=0.012;b.rise=0.157;b.fold=-0.25;b.colour*=0.82;
        ribbon(b,8u,4u);
        let tip=root+axis*0.15+side*0.024;
        tube(root,tip,0.009,0.005,core(),6u);
        bead(tip,axis,0.005,0.009,1.0,vec3f(0.067,0.021,0.042),3u,7u,4u);
    }
}

// Grouped florets retain their own stem and axis as the inflorescence
// changes from an upright spike to a globe or hanging cluster.
fn field(top:vec3f,d:vec3f,r:f32,c:vec3f,g:u32) {
    let globe=g==f::WHORL_TUBE || g==f::LILY_GLOBE;
    let droop=g==f::TWIN || g==f::SNOWDROP || g==f::TROUT || g==f::CORONA;
    let flat=g==f::MEADOW_RUE || g==f::VERBENA;
    var n=rays();
    if droop {n=select(1u,2u,g==f::TWIN);}
    if g==f::CANDELABRA {n=24u;}
    let h=select(bitcast<f32>(p.plant[3].x),0.0,flat || globe || droop);
    if h>0.0 {tube(top,top+UP*h,0.0041,0.0015,base,6u);}
    for(var j=0u;j<n;j++){
        // Where the floret sits and faces.
        let t=(f32(j)+0.5)/f32(n);
        let a=f32(j)*TURN+phase;
        let side=radial(a);
        let root=top+UP*h*t;
        var axis=unit(side+UP*(0.14+t));
        var pos=root+axis*r*0.61;
        var size=r*(1.0-0.43*t);
        var petals=5u;
        if globe {
            let y=1.0-select(1.34,0.76,g==f::WHORL_TUBE)*t;
            axis=side*sqrt(1.0-y*y)+UP*y;
            pos=top+axis*r*0.89;
            size=r*select(0.39,0.26,n>25u);
            if g==f::LILY_GLOBE {petals=6u;}
        } else if droop {
            let out=select(d,radial(phase+PI*f32(j)),g==f::TWIN);
            let hook=top+out*r*0.57+UP*r*0.34;
            tube(top,hook,0.003,0.0026,base,5u);
            pos=hook+out*r*0.36-UP*r*0.28;
            tube(hook,pos,0.0026,0.0019,base,5u);
            axis=unit(out*select(0.24,1.21,g==f::CORONA)-UP);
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

        if g==f::TORCH {
            let w=r*0.115;
            let tip=pos+axis*w*1.8;
            tube(pos,tip,w*0.66,w,c*vary(0.27),5u);
            bead(tip,axis,w,w*0.66,1.0,mix(c,core(),0.24),3u,5u,3u);
        } else {
            let cup=select(select(0.13,0.81,g==f::LILY_GLOBE),1.25,g==f::SNOWDROP || g==f::BELLS);
            bloom(pos,axis,size,c,petals,1u,cup,core());
            if g==f::CORONA {tube(pos,pos+axis*r*0.61,r*0.22,r*0.36,core(),16u);}
        }
    }
}

fn flowers(i:u32) {
    let g=form();
    let small=strawberry();
    let abundance=select(select(1.0,select(1.55,1.3,small),variant()==9u),select(0.5,0.55,small),variant()==1u);
    let n=max(1u,u32(floor(0.5+f32(count())*p.density*abundance)));
    if p.density<=0.0 || i>=n {return;}
    if variant()==10u {
        base=mix(base,vec3f(0.503,0.279,0.05),0.55);
        accent=mix(accent,vec3f(0.716,0.474,0.254),0.55);
    }

    // The stem and its leaves.
    let a=f32(i)*TURN+phase;
    let dir=radial(a+0.23*rand());
    let reach=sqrt((f32(i)+0.2)/f32(n))*p.spread;
    let stature=bitcast<f32>(p.plant[4].w);
    let h=stature*(0.82+0.32*rand())-0.14*reach;
    let curve=0.5*jitter()*select(0.093,0.183,wild()!=0u)*p.variation;
    var extent=vec2f(0.25,0.54);
    if p.plant[7].y==1u {extent=vec2f(0.37,0.065);}
    if wild()!=0u {extent=vec2f(0.23,0.42);}
    if g==f::TWIN {extent=vec2f(0.84,0.0);}
    if small {extent=vec2f(0.13,0.22);}
    let s=Stem(dir,radial(a+0.5*PI)*curve,h,reach,extent);
    let root=point(s,0.0);
    let top=point(s,1.0);
    let girth=select(bitcast<f32>(p.plant[5].y)*metres(),0.01,g==f::BRACT || g==f::TORCH);
    attach(3u,root,top);
    for(var j=0u;j<12u;j++){
        let u=f32(j)/12.0;
        let v=f32(j+1u)/12.0;
        tube(point(s,u),point(s,v),girth*(1.0-u/3.0),girth*(1.0-v/3.0),base,6u);
    }
    if small {strawberry_leaves(s,i);} else {foliage(s,i);}

    // The flower, or a bud on most stems of a plant in bud.
    let r=bitcast<f32>(p.plant[5].z)*metres()*(0.9+rand()*0.34)*select(1.0,1.14,wild()!=0u && g==f::DAISY);
    let c=accent*vary(0.34);
    if variant()==8u && i%4u!=0u {
        bead(top,UP,r*0.27,r*0.52,1.0,c,3u,7u,4u);
        bead(top-UP*r*0.27,UP,r*0.29,r*0.32,1.0,base,3u,7u,4u);
        return;
    }
    if small {
        tube(point(s,0.7),top,0.0022,0.0012,base,4u);
        bloom(top,UP,r,c,5u,1u,0.11,core());
        return;
    }
    switch g {
        case f::BRACT: {bracts(top,c);}
        case f::BELLS,f::TORCH,f::TROUT,f::TWIN,f::SNOWDROP,f::CORONA,f::WHORL_TUBE,f::LILY_GLOBE,
             f::LILY_STAR,f::MAYFLOWER,f::ORCHID,f::LIP,f::CANDELABRA,f::MEADOW_RUE,f::VERBENA: {
            field(top,dir,r,c,g);
        }
        case f::PETUNIA: {
            let axis=unit(UP+dir*0.74);
            tube(top,top+axis*r*0.56,0.13*r,0.49*r,c,16u);
            bloom(top+axis*r*0.56,axis,r,c,5u,1u,0.29,core());
        }
        default: {
            let pitch=select(0.19,0.27,wild()!=0u)+rand()*select(0.77,1.16,wild()!=0u);
            blossom(top,unit(dir*pitch+UP),r,c);
        }
    }
}
