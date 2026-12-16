// plants/native-leaves.js. The close-up panel has analytic coverage over
// one texel at its edge. Herbs reserve a narrow opaque strip for sepals.
import package::flora_paint_common::{p,Texel,PI};
fn native_leaf(tile:u32,uv:vec2f,ij:vec2f,size:f32)->Texel {
    let milk=p.cover_leaf==1u;
    let geranium=p.cover_leaf==2u;
    let herb=milk||geranium;
    let tri=p.cover_leaf==3u;
    let sumac=p.cover_leaf==4u;
    let divided=sumac&&tile==0u;
    let x=(uv.x-0.5)*2.0;
    let y=select(uv.y,(uv.y-0.12)/0.86,herb);
    let pixel=2.0/size;
    let a=abs(x);
    var root=0.1;
    if milk {root=0.09;}else if tri {root=0.16;}else if sumac {root=select(0.055,0.14,divided);}
    var v=(y-root)/(1.0-root);
    var u=a;
    var edge=-1.0;
    var rib=0.0;
    var vein=0.0;
    if geranium {
        let z=y-0.37;
        let r=length(vec2f(x*0.61,z));
        let angle=atan2(x*0.61,z)/1.12;
        let k=round(angle);
        let f=abs(angle-k)*2.0;
        let radius=(0.55-0.05*abs(k))*(1.0-0.65*pow(f,2.4)+0.057*cos(5.0*PI*f)+0.032*cos(13.0*PI*f));
        if abs(k)<=2.0 {edge=radius-r;rib=saturate(1.0-r*sin(f*0.56)/0.019);}
        vein=saturate(1.0-abs(sin(32.0*r-2.0*f))*5.0)*0.42;
    }else{
        if divided {
            let step=0.66/7.0;
            let k=round((y-root-0.27*a)/step);
            let z=y-root-clamp(k,0.0,7.0)*step;
            v=(a-0.021)/(0.47-0.095*(k/7.0)*(k/7.0));
            u=abs(z-0.27*a)/0.043;
            if y>0.8 && a<0.087 {v=(y-0.8)/0.18;u=a/0.09;}
            if y<=0.815 {edge=0.012-a;}
            if a<0.035 {edge=max(edge,0.007-abs(z-0.27*a));}
            rib=saturate(1.0-a/0.019);
        }else if y<=root+0.02 {edge=0.012-a;rib=saturate(1.0-a/0.018);}
        if v>=0.0 && v<=1.0 {
            let wave=max(0.0,sin(PI*v));
            let tooth=select((fract(v*select(11.0,21.0,sumac))-0.5)*0.16,0.0,milk||tri);
            var width=select(select(0.88,0.65,tri),0.94,milk)*pow(wave,select(select(0.63,0.84,tri||sumac),0.39,milk))
                *(1.0+select(select(-0.25,0.03,milk),0.52,tri)*(v-0.5))+tooth*wave;
            if tri && (tile==2u || (tile==1u&&x>0.0)){
                width*=0.69;
                let h=v-0.17-0.56*a;
                edge=max(edge,(0.159*pow(max(0.0,sin(PI*saturate((a-0.08)/0.85))),0.42)-abs(h))*0.86);
                vein=saturate(1.0-abs(h)/0.016);
            }
            edge=max(edge,min(width-u,min(v,1.0-v)*4.0)*select(0.8,0.043,divided));
            rib=max(rib,saturate(1.0-u/(select(0.022,0.036,milk)*(1.0-0.7*v)+pixel)));
            let f=u/max(0.01,width);
            let dist=select(v+0.17*(1.0-select(u,f,p.cover_leaf==5u)),v-0.045*f-0.06*pow(f,5.0),milk);
            let pairs=select(select(select(11.0,10.0,sumac),6.0,tri),13.0,milk);
            let lines=abs(sin(PI*(dist*pairs-select(0.98,0.0,milk||tri))));
            vein=max(vein,saturate(1.0-lines/0.33)*select(0.62,0.75,milk)*(1.0-0.35*f));
            if milk {vein=max(vein,0.42*saturate(1.0-abs(f-0.936)/0.028));}
        }
    }
    let alpha=saturate(0.5+edge/pixel);
    let grain=0.035*sin(ij.x*93.0+ij.y*17.0)*cos(ij.y*33.0+ij.x*11.0);
    let light=0.94+0.075*uv.y+0.04*cos(6.0*x)+grain+select(0.49,0.28,milk)*vein+0.64*rib;
    let tint=select(p.leaf*vec3f(1.16,1,1),vec3f(202.0/255.0),herb);
    let rough=array<f32,6>(0.0,0.93,0.8,0.57,0.74,0.52)[p.cover_leaf];
    return Texel(vec4f(saturate(tint*light),alpha),vec3f(1,rough+grain,0),0.08*vein+0.19*rib+grain*0.3);
}
