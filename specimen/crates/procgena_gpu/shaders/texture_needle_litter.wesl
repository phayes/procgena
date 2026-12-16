import package::flora_paint_common::{p, Texel, noise, rand};

// Each cell deposits a handful of bent needles. The tallest cross section
// wins at crossings, so a buried needle can emerge again on the other side.
fn paint_needle_litter(uv:vec2f)->Texel {
    let count=i32(round(32.0/p.groove_scale));
    let at=fract(uv)*f32(count);
    let warp=uv+0.037*(vec2f(noise(uv,9u,8u),noise(uv.yx,11u,12u))-0.5);
    let mound=0.51*(noise(warp,5u,5u)-0.5)+0.46*(noise(warp,11u,10u)-0.5)
             +0.21*(noise(warp,21u,23u)-0.5);
    let mat=noise(warp,15u,17u);
    let dust=noise(uv,189u,173u)-0.5;
    let grit=(noise(uv,413u,431u)-0.5)*p.grain;
    let bed=p.bark+vec3f(0.09*dust+0.15*grit-0.072+0.08*(mat-0.5));
    let aa=clamp(f32(count)*8.0/f32(p.size),0.08,0.65);
    var top=0.0;
    var pigment=bed;
    var veil=0.0;
    for(var y=-1;y<=1;y++){
        for(var x=-1;x<=1;x++){
            let offset=vec2i(x,y);
            let cell=(vec2i(at)+offset+count)%vec2i(count);
            let key=p.seed+u32(cell.y*count+cell.x)*257u;
            let local=(fract(at)-vec2f(offset))*16.0;
            for(var j=0u;j<u32(26.0*p.coverage);j++){
                let k=key+j*11u;
                let delta=local-16.0*vec2f(rand(k,0u),rand(k,1u));
                let chip=rand(k,2u)<0.012*p.weathering;
                let len=mix(4.0,13.5,rand(k,3u))*select(1.0,0.19,chip);
                if dot(delta,delta)>(len+2.0)*(len+2.0){continue;}
                let theta=6.2831853*rand(k,4u);
                let axis=vec2f(cos(theta),sin(theta));
                let t=dot(delta,axis)/len;
                if abs(t)>1.12 {continue;}
                let bend=(rand(k,5u)-0.5)*0.42*len;
                let crosswise=dot(delta,vec2f(-axis.y,axis.x))-bend*t*t+0.34*dust;
                let radius=select(0.29+0.28*rand(k,6u),1.02,chip)*(1.0-0.42*t*t-0.21*t);
                let d=max(abs(crosswise)-radius,(abs(t)-1.0)*len);
                let mask=1.0-smoothstep(-aa,aa,d);
                veil=max(veil,1.0-smoothstep(0.0,1.1,d));
                let level=rand(k,7u);
                let z=mask*(0.027+0.118*level+select(0.0,0.06,chip));
                if z>top {
                    top=z;
                    let straw=mix(p.accent,p.highlight,0.22+0.38*level+0.34*rand(k,8u));
                    pigment=mix(bed,select(straw,p.highlight+0.025+0.24*level,chip),mask);
                }
            }
        }
    }
    let exposed=smoothstep(0.48,1.0,mat+0.13*dust)*p.weathering;
    let lift=top*(1.0-0.68*exposed);
    let base=mix(pigment-0.035*(veil-saturate(top*8.0)),bed+0.075,exposed);
    let colour=p.bark+p.contrast*(base-p.bark+0.05*mound+0.073*grit);
    let h=0.43+mound+0.089*dust+0.103*grit+lift;
    let ao=0.35+1.83*lift+0.40*exposed+0.12*dust+0.14*grit;
    let rough=p.roughness+0.067*(dust+grit)-0.15*(lift-0.07);
    return Texel(vec4f(colour,1.0),vec3f(ao,rough,0.0),h*p.ridges);
}
