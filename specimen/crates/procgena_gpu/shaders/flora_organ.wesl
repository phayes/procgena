// ProcThreeTree 2.17.2 src/maps.js, paintLeaves. Flowers and fruit occupy
// tiles 2 and 3 of the host atlas. The lower mesh uses their silhouettes
// even where the close geometry has individual anthers or petals.
import package::flora_paint_common::{p,PI};

struct Organ {
    inside:bool, vein:f32, tint:f32, pollen:f32,
}
fn shape(inside:bool,vein:f32)->Organ {
    return Organ(inside,vein,0.0,0.0);
}
// Number of flower models on a plant where `varied_flowers` holds. Plants with heads on
// long stalks have fewer, to leave room for their finely divided leaves. Flowers with
// petals have one for each picture.
fn flower_models()->u32 {
    return select(4u,2u,p.blossom==WATTLE_HEADS || p.blossom==PETALS);
}
// Whether the plant's modelled flowers come in several shapes, and its flower pictures
// show their parts close up. Flat cards keep a picture of a whole flower.
fn varied_flowers()->bool {
    return p.blossom!=0u;
}
// Values of `p.blossom`, which match `Blossom` in `src/flora_maps/profile.rs`.
const WATTLE_SPRAYS = 1u;
const WATTLE_HEADS = 2u;
const WATTLE_SPIKES = 3u;
const ELDER_HEADS = 4u;
const PETALS = 5u;
const BLOOMS = 6u;
fn fruit()->bool {
    return p.organ==2u || p.organ==3u || (p.organ_flags&1u)!=0u;
}
fn calyx(q:f32)->bool {
    return p.organ==1u && q==3.0 && (p.bloom_style==1u || p.bloom_style==3u || p.cutout==6u);
}
// An open flower seen from above. Its rim lies `petal_rim` from the centre, at an
// angle `a` whose place in the ring of petals is `petal_wave`.
fn petal_count()->f32 {
    if p.bracts>0.0 {return p.bracts;}
    if p.cutout==12u {return 4.0;}
    if p.cutout==6u {return 14.0;}
    return select(5.0,8.0,p.organ==8u);
}
fn petal_wave(a:f32,q:f32)->f32 {
    return a*petal_count()+0.105*sin(a*5.0+q);
}
fn petal_rim(wave:f32)->f32 {
    if p.bracts>0.0 {
        return 0.638+0.25*cos(wave)-select(0.0,0.091*cos(2.0*wave),p.cutout==11u);
    }
    return 0.693+0.132*cos(wave)-0.038*cos(2.0*wave);
}
fn paint_organ(u:f32,v:f32,f:f32,q:f32,stem:bool,rib:f32,grain:f32,speck:f32)->Organ{
    let x=abs(u);
    let blade=f>0.0 && f<1.0;
    let tile=v>0.0 && v<1.0;
    let lobes=max(0.0,sin(PI*f));
    let id=p.cutout;
    if p.head!=0u {
        let h=(f-0.71)/select(0.29,0.155,p.head==3u);
        var edge=0.94*sqrt(max(0.0,1.0-h*h));
        if p.head==4u {edge=0.8*(1.0-f*f);}
        if p.head==1u {edge=0.48+0.25*sin(f*31.0);}
        return shape((x<0.03 && f<0.77) || (f>0.13 && x<edge+0.15*(speck-0.5) && edge>0.0),0.4*speck);
    }
    if p.organ==4u {
        let phase=PI*(f*9.0+0.22*cos(u*14.0));
        let r=0.73*pow(lobes,0.53)*(1.26-0.74*f)+0.055*cos(phase*2.0);
        return shape(stem || (blade && x<r),0.36+0.26*cos(phase*2.0)+0.16*cos(u*23.0+phase));
    }
    if fruit() {
        let r=length(vec2f(u,(f-0.54)*2.19));
        var rim=0.932;
        if id==1u {rim=0.52+0.014*cos(f*22.0);}
        else if id==2u {rim=0.86+0.046*cos(f*36.0);}
        else if p.custom_organ==0u && p.organ==2u {rim=0.955-0.16*exp(-x*8.0)+0.075*sin(f*6.0);}
        return shape(stem || (tile && r<rim),1.32*saturate(1.0-r*r)+0.22*grain);
    }
    if (p.organ_flags&4u)!=0u {
        let y=(f-0.27)*1.92;
        let a=atan2(u,y);
        let r=length(vec2f(u,y));
        let ray=round(a*8.0);
        let extent=1.14-0.21*abs(a)+0.107*sin(13.0*ray+1.43*q);
        let offset=abs(a*8.0-ray);
        let cup=f>0.055 && f<0.31 && x<f*0.9;
        let pollen=abs(extent-r)<0.048 && offset<0.41;
        let fan=abs(a)<1.49 && (pollen || (r<extent && offset<0.5-0.29*r));
        return Organ(stem || cup || fan,0.39+0.32*cos(50.0*a)+0.18*grain,0.0,select(0.0,0.69,pollen));
    }
    if p.organ==6u {
        if id==3u {
            let r=length(vec2f(u,(f-0.64)*2.92));
            return shape(stem || (blade && (x<0.041 || r<0.79+0.2*speck)),0.76*(1.0-saturate(r))+0.34*grain);
        }
        let row=floor(f*5.0);
        let r=length(vec2f((u-select(-0.27,0.27,row%2.0!=0.0))*2.35,(f*5.0-row-0.5)*1.47));
        return shape(stem || (blade && (x<0.033 || r<0.77+0.18*speck)),0.6*(1.0-saturate(r))+0.28*grain);
    }
    if p.organ==12u {
        let y=(f-0.07)*1.7;
        let a=atan2(u,y);
        let r=length(vec2f(u,y));
        let delta=a-0.37*round(a/0.37);
        let extent=1.28-0.57*abs(a)+0.11*sin(17.0*a+q);
        let strand=abs(a)<1.23 && r<extent && abs(delta*r)<0.074+0.055*pow(r/extent,4.0);
        return shape(stem || strand,0.67*exp(-abs(delta)*16.0));
    }
    if p.organ==10u || p.organ==13u {
        if id==4u || id==5u {
            let edge=select(0.77,0.93-0.34*f*f,id==5u)+0.09*sin(f*139.0+q)+0.054*grain;
            let r=edge*pow(saturate(sin((f-0.1)*PI/0.9)),0.16);
            return shape(stem || (f>0.1 && f<1.0 && x<r),0.4+0.23*cos(f*163.0+3.0*x)+0.26*(1.0-x));
        }
        let dy=(f-0.1)*1.23;
        let r=length(vec2f(u,dy));
        let a=atan2(u,dy);
        let phase=a*select(25.0,33.0,p.organ==13u)+0.18*sin(15.0*r+q);
        let rim=0.86+0.093*sin(round(phase)*18.13+q);
        let strand=abs(phase-round(phase));
        let tip=abs(r-rim)<0.022;
        return shape(stem || (abs(a)<1.38 && r<rim+0.014 && strand<select(0.46-0.15*r,0.47,tip)),0.5*(1.0-strand));
    }

    if p.organ==1u {
        let style=p.bloom_style;
        if calyx(q) {return shape(tile && x<0.47-0.21*f,rib);}
        if style==1u || style==2u {
            let neck=select(0.26+0.62*f*f,0.38+0.51*pow(lobes,0.67),style==1u);
            let lip=0.048*cos(u*PI*2.6+q);
            return shape(v>0.0 && v<0.955+lip && x<neck,0.39*rib+0.17*cos(u*11.0));
        }
        if style==4u {
            return shape(tile && x<select(0.63+0.21*lobes,pow(lobes,0.61),q==3.0),rib*0.6);
        }
        if style==5u {return shape(tile && x<0.82*pow(lobes,0.69),rib);}
        if id==7u {return shape(tile && x<0.68*pow(lobes,0.54)+0.12*speck,0.43*rib);}
        if style==6u {
            var r=select(0.92*pow(lobes,0.46),0.9*pow(lobes,0.78),q==2.0);
            if (p.organ_flags&2u)!=0u { r=0.179+0.274*f+0.512*pow(f,4.0); }
            return shape(tile && x<r,0.33*rib);
        }
        if id==8u {
            let filaments=x<0.12 || length(vec2f(u,(f-0.93)*7.0))<0.33 || (f<0.55 && x<0.87);
            return shape(tile && filaments,0.6*rib);
        }
        if id==9u && p.custom_organ==0u {
            let w=pow(lobes,0.761)*(1.15-0.41*f)*(1.0+0.094*sin(f*PI*6.0));
            return shape(stem || (tile && x<w),exp(-x*41.0)+0.41*exp(-abs(sin(f*18.0-x*4.0))*8.0));
        }
        if id==10u {
            let r=select(0.94*pow(lobes,0.7)*(1.3-0.72*f),0.91-0.16*f,q==3.0);
            return shape(tile && x<r,select(0.35*rib+0.2*(1.0-x),0.39*pow(abs(cos(18.0*x)),4.0),q==3.0));
        }
        if (p.organ_flags&8u)!=0u {
            let r=length(vec2f(u*0.5,v-0.86))/0.097;
            return shape((v>=0.0 && v<0.86 && x<0.027) || r<1.0,sqrt(saturate(1.0-r*r)));
        }
        if (p.organ_flags&16u)!=0u {
            let y=(f-0.5)*1.86;
            let a=atan2(u,y)+q*0.51;
            let r=length(vec2f(u,y));
            let lobe=max(abs(cos(a)),abs(sin(a)));
            let t=r*lobe/0.91;
            let s=r*sqrt(max(0.0,1.0-lobe*lobe));
            let rim=0.348*pow(max(0.0,sin(PI*saturate(t))),0.54)*(0.55+0.93*t);
            return Organ(stem || r<0.21 || s<rim,0.23*exp(-abs(sin(a*12.0))*r*8.0),0.0,
                select(0.0,1.0,r<0.29+0.026*sin(a*31.0)));
        }
    }
    let dy=(f-0.5)*1.74;
    let a=atan2(u,dy);
    let n=petal_count();
    let wave=petal_wave(a,q);
    let r=length(vec2f(u,dy));
    let rim=petal_rim(wave);
    let vein=0.48*exp(-abs(sin(wave*0.5))*r*39.0)+0.23*exp(-abs(sin(a*n*4.0))*r*8.0);
    return Organ(stem || (blade && r<rim),vein,0.31*saturate(r*1.45),0.0);
}

fn pigment(base:vec3f,u:f32,v:f32,f:f32,q:f32,vein:f32,speck:f32,pollen:f32)->vec3f {
    if p.custom_organ!=0u {return mix(p.organ_colour,vec3f(1,0.78,0.35),pollen);}
    if p.organ==10u || p.organ==13u {
        return mix(base,vec3f(1),select(0.27,0.75,p.organ==13u)*saturate(1.0-1.53*f));
    }
    if p.organ!=1u {return base;}
    if calyx(q) {return p.leaf;}
    if (p.organ_flags&1u)!=0u {return p.tips*select(0.85,1.12,q==3.0);}
    if (p.organ_flags&8u)!=0u {return select(p.tips*(0.67+0.33*vein),p.leaf,v<0.763);}
    if (p.organ_flags&16u)!=0u && pollen>0.0 {return vec3f(0.98,0.59,0.12)*(0.78+0.36*speck);}
    if p.head!=0u {return p.tips*(0.84+0.31*speck);}
    let r=length(vec2f(u,(f-0.5)*1.74));
    let style=p.bloom_style;
    let id=p.cutout;
    var c=mix(base,vec3f(1),0.06+0.26*saturate(0.5+sin(v*8.0)*0.5));
    if p.bracts>0.0 && r<0.166 {c=vec3f(0.76,0.72,0.18);}
    if style==5u || style==7u {c=p.tips*(0.85+0.28*f);}
    if id==7u {c=select(p.tips,vec3f(1,0.73,0.096),q==3.0);}
    if id==14u {c=p.tips*(0.88+0.42*f);}
    if id==15u {c=mix(vec3f(1,0.95,0.84),p.tips,saturate((r-0.38)*3.4+0.87*exp(-r*10.0)));}
    if id==6u {c=select(p.tips,vec3f(0.66,0.32,0.042),r<0.235);}
    if id==13u && r<0.22 {c=vec3f(0.98,0.68,0.075);}
    if style==2u {c=p.tips*(0.75+0.39*f);}
    if id==16u {c=p.tips*select(1.1,0.67,q==3.0);}
    else if style==6u && (p.organ_flags&2u)!=0u {
        c=mix(select(p.tips*0.65,vec3f(0.98,0.745,0.092),id==17u),p.tips,smoothstep(0.0,1.0,f*1.65));
    } else if style==6u && q==3.0 {c=mix(c,vec3f(0.38,0.045,0.69),0.91);}
    if style==4u {c=select(p.tips*(0.76+0.35*f),vec3f(1,0.74,0.14),q==3.0);}
    if id==18u {c=select(p.tips,vec3f(0.65,0.24,0.28),q==3.0);}
    if id==10u && q==3.0 {c=mix(c,vec3f(0.91,0.89,1),0.86);}
    if id==19u {c*=0.44+0.56*smoothstep(0.0,1.0,(r-0.11)*5.0);}
    return c;
}
