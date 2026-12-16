import package::flora_paint_common::{p, Texel, noise, cells};

fn strata(uv:vec2f, count:f32)->f32 {
    let stretch=mix(p.aspect,1.0,smoothstep(28.0,108.0,count));
    let n=max(vec2u(2u),vec2u(round(vec2f(stretch,1./stretch)*count/p.groove_scale)));
    return noise(uv,n.x,n.y);
}

// Return elevation, joint depth and the fraction of exposed pits.
fn stone_face(uv:vec2f)->vec3f {
    let n=u32(max(2.0,round(5.0/p.groove_scale)));
    let bend=vec2f(strata(uv,7.0),strata(uv+0.42,8.0))-0.5;
    let chip=vec2f(strata(uv,29.0),strata(uv+0.31,34.0))-0.5;
    let grit=vec2f(strata(uv,112.0),strata(uv+0.26,98.0))-0.5;
    let fines=vec2f(strata(uv+0.14,217.0),strata(uv,243.0))-0.5;
    let q=uv+(0.34*bend+0.086*chip+0.024*grit+0.008*fines)/f32(n);
    let grid=max(vec2u(2u),vec2u(round(vec2f(p.aspect,1./p.aspect)*f32(n))));
    let gap=cells(q,grid.x,grid.y);
    let fault=p.cracks*(0.48+strata(q+0.32,9.0))*exp(-28.0*gap);
    let dome=1.0-exp(-4.1*gap);
    let layer=strata(q,12.0)*0.59+strata(q,26.0)*0.27+strata(q,58.0)*0.14;
    let ledge=smoothstep(0.41,0.50,layer+0.076*grit.x+0.034*fines.x);
    let pits=(1.0-smoothstep(0.26,0.37,strata(q,42.0)+0.32*grit.y))
             *smoothstep(0.32,0.72,strata(uv,8.0));
    let rise=1.69*(strata(uv+0.17,4.0)-0.5)+0.46*smoothstep(0.0,0.82,p.cracks)*(dome-0.56)
             +1.23*(layer-0.5)+p.weathering*0.15*(ledge-0.6);
    let h=0.5+rise-0.23*fault-0.32*p.scars*pits+p.grain*(0.108*grit.x+0.073*fines.y);
    return vec3f(h,fault,pits);
}

fn paint_outcrop(uv:vec2f)->Texel {
    let face=stone_face(uv);
    let slope=face.x-stone_face(uv+vec2f(0.003,0.004)*p.groove_scale).x;
    let dust=strata(uv+0.37,419.0)-0.5;
    let grains=0.61*(strata(uv,171.0)-0.5)+0.64*dust;
    let mineral=0.45*strata(uv,10.0)+0.32*strata(uv,39.0)+0.23*strata(uv,87.0)+0.34*grains;
    let veins=smoothstep(0.56,0.82,mineral+0.22*(p.coverage-0.5));
    let moss=smoothstep(0.81,0.94,strata(uv+0.27,74.0)+0.55*grains);
    let stone=mix(mix(p.bark,p.accent,veins),p.highlight,moss*sqrt(p.lichen));
    let tone=0.071*(face.x-0.5)-0.19*face.y-0.12*face.z*smoothstep(0.01,0.4,p.scars)
             +(0.044+0.104*p.cracks)*clamp(slope*5.0,-1.0,1.0)+p.grain*(0.34*grains+0.19*(strata(uv,92.0)-0.5));
    let rgb=saturate(stone+p.contrast*tone);
    let ao=saturate(0.95-0.36*face.y-0.21*face.z+0.08*(face.x-0.5));
    let rough=saturate(p.roughness+0.18*(mineral-0.5)+0.14*face.y+0.13*grains);
    return Texel(vec4f(rgb,1.0),vec3f(ao,rough,0.0),face.x*p.ridges);
}
