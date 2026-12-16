// TreeGen plants/flower-surface.js and crop-surfaces.js.
// One quarter of the atlas is a four-panel material palette. The three
// cutout views and the close-up mesh both sample these pigments.
import package::flora_native_leaf::native_leaf;
import package::flora_paint_common::{PI,Texel,p,noise};

fn crop_finish(uv:vec2f, skin:bool)->Texel {
    let grain=noise(uv,161u,132u)-0.5;
    let mottle=noise(uv,9u,12u)-0.5;
    let detail=noise(uv,39u,44u)-0.5;
    var shade:f32;
    var relief:f32;
    var roughness:f32;
    var chlorosis:f32;
    if skin {
        let spots=pow(saturate((detail+0.13)*1.85),6.0);
        let stripes=noise(uv,61u,4u)-0.5;
        let stipple=(p.crop_flags&4u)!=0u;
        let speckle=select(0.033*detail,0.17*spots+0.094*stripes,stipple);
        shade=0.93+0.067*mottle+0.048*grain+speckle;
        chlorosis=0.02*grain+0.022*detail;
        relief=0.006*grain+0.005*detail+select(0.003*stripes,0.029*spots,stipple);
        roughness=select(0.29,0.13,(p.crop_flags&2u)!=0u)+0.39*p.roughness+0.075*detail;
    }else{
        let h=abs(uv.x-0.5)*2.0;
        let rib=exp(-h*(31.0+22.0*uv.y))*(1.0-0.78*uv.y);
        let branch=select(7.0*(uv.y-0.234*h-0.073*h*h),uv.x*14.0,p.straight!=0u)+0.12*mottle;
        let vein=pow(abs(cos(branch*PI)),17.0)*(1.0-0.41*h);
        let net=pow(abs(cos(PI*(branch*3.7+h*7.0+0.41*detail))),9.0);
        let mottling=select(0.022,0.25*saturate(3.0*mottle+0.37),(p.crop_flags&8u)!=0u)*net;
        chlorosis=0.025*detail+0.046*mottle;
        shade=0.857+0.133*mottle+0.065*grain+0.085*detail+0.16*vein+0.24*rib+mottling;
        relief=0.012*grain+0.026*detail+0.032*vein+0.087*rib+0.009*net;
        roughness=select(0.32,0.22,(p.crop_flags&1u)!=0u)+0.5*p.roughness+0.087*detail;
    }
    let pigment=vec3f(shade+chlorosis,shade,shade-chlorosis);
    return Texel(vec4f(saturate(pigment),1.0),vec3f(245.0/255.0,saturate(roughness),0.0),relief);
}

fn cover_panel(panel:u32,uv:vec2f,ij:vec2f)->Texel {
    if panel==0u && p.close!=0u && uv.y>=0.1 && (p.cover_leaf==1u||p.cover_leaf==2u) {
        return native_leaf(0u,uv,ij,f32(p.size/4u));
    }
    if p.plant_kind==5u && (panel==0u || panel==3u) {return crop_finish(uv,panel==3u);}
    let u=(uv.x-0.5)*2.2;
    let v=uv.y;
    let grain=sin(ij.x*259.3+ij.y*126.1+f32(p.seed))*sin(66.0*ij.x-97.0*ij.y);
    let rib=exp(-abs(u)*33.0);
    let veins=cos((u+0.028*sin(10.0*v+u*5.0))*44.0+sin(u*31.0));
    var shade=0.91+0.041*veins+0.041*grain+0.032*sin(12.0*v+u*6.0);
    var depth=0.01*veins+0.01*grain;
    var mark=0.0;
    if panel==0u {
        let side=pow(abs(sin(select(v*11.0-abs(u)*3.0,u*8.0,p.straight!=0u)*PI)),10.0);
        shade=0.83+0.14*rib+0.11*side+0.05*grain+0.04*veins;
        depth=0.13*rib+0.038*side+0.008*grain;
        if p.plant_kind==3u {
            let fibre=sin(103.0*u+0.7*sin(29.0*u+f32(p.seed))+0.31*sin(v*12.0));
            let rim=min(1.0,pow(abs(u),12.0));
            shade*=(0.7+0.36*sqrt(v))*(1.0+0.066*fibre+0.12*rim);
            depth+=0.014*fibre-0.045*rim;
        }
        if p.cover_form==4u && sin(u*9.0+v*7.0)*cos(v*23.0+sin(u*13.0))>0.38 {shade*=0.65;}
    }else if panel==2u {
        switch p.cover_form {
            case 1u:{
                let line=abs(v-0.32-0.18*u*u-0.015*cos(u*34.0));
                mark=min(0.94,0.62*exp(-line*71.0)+0.85*exp(-line*8.0)*pow(max(0.0,veins),3.0));
            }
            case 2u:{
                let streak=pow(abs(sin(u*19.0+1.3*sin(6.0*v+u*2.0))),12.0);
                if v>0.11 && v<0.74 && sin(v*27.0+cos(u*18.0)*6.0)>0.05 {mark=0.95*streak;}
            }
            case 3u:{mark=saturate((1.0-length(vec2f(u*2.55,(v-0.51)*7.3)))*13.0);}
            case 4u:{mark=0.82*exp(-abs(v-0.21-0.09*abs(u))*43.0);}
            case 5u:{
                if v<0.42+0.04*cos(u*4.0){mark=0.95;}
                if abs(u)<0.3 && v>0.29 && v<0.4 {mark=0.0;}
            }
            case 8u:{mark=0.94*exp(-((v-0.21)*(v-0.21)*81.0+u*u*3.7));}
            default:{}
        }
    }else if panel==3u {
        let spot=sin(u*32.0)*cos(v*82.0);
        let bump=select(spot*spot,0.35+0.48*grain+0.16*sin(17.0*u+sin(29.0*u)+v*3.0),
            p.cover_form==6u || p.cover_form==7u);
        shade=0.85+0.14*bump+0.055*grain;
        depth=0.076*bump;
    }
    let pigment=shade*(1.0-vec3f(0.83,0.98,0.94)*mark);
    let rough=select(0.25+0.55*p.roughness,p.leaf_roughness,p.leaf_roughness!=0.0);
    return Texel(vec4f(saturate(pigment),1.0),vec3f(245.0/255.0,saturate(rough+0.06*grain),0.0),depth);
}
