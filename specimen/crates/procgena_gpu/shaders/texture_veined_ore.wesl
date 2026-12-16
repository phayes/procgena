import package::flora_paint_common::{p, Texel, noise, rand, cells};

fn ore_warp(uv:vec2f, n:u32)->vec2f {
    return vec2f(noise(uv,n,n),noise(uv.yx+0.37,n,n))-0.5;
}

// Two intersecting sets of fractures cut through the same mineral deposit.
fn paint_veined_ore(uv:vec2f)->Texel {
    let n=u32(round(5.0/p.groove_scale));
    let q=uv+(0.37*ore_warp(uv,n)+0.125*ore_warp(uv,n*4u)
        +0.041*ore_warp(uv,n*12u)+0.013*ore_warp(uv,n*31u))/f32(n);
    let field=0.54*noise(q,n,n)+0.29*noise(q.yx+0.17,n*2u,n*2u)
        +0.17*noise(q,n*5u,n*5u)+0.5*(p.coverage-0.8);
    let mass=saturate((field-0.31)*1.86);
    let joint=cells(q,n*2u,n*2u);
    let split=cells(q.yx+0.43,n*5u,n*5u);
    let seam=(1.0-smoothstep(0.0,0.115,joint))
        +0.58*(1.0-smoothstep(0.0,0.15,split));
    let facets=0.23*(joint-0.27)+0.16*(split-0.27)-0.17*p.cracks*seam;
    let chips=noise(q,n*10u,n*10u)-0.5;
    let dust=noise(q,n*23u,n*23u)-0.5;
    let edge=mass+0.43*facets+0.12*chips+0.055*dust;
    let stone=smoothstep(0.015,0.15,edge);
    let grit=smoothstep(0.53,0.8,noise(q.yx+0.31,n*3u,n*3u)+0.22*dust);
    let pixel=vec2u(fract(uv)*f32(p.size));
    let speck=rand(p.seed,pixel.x+pixel.y*p.size);
    let grain=p.grain*(speck-0.5)*(0.11+grit);
    let ore=saturate(0.36+(mass-0.4)*0.79+0.69*facets+0.31*chips+0.14*dust+0.83*grain);
    let metal=smoothstep(0.85,0.99,speck)*ore;
    let rgb=mix(p.bark,p.accent,ore*p.contrast)+p.highlight*metal*0.055;
    let h=max(0.0,edge)+grain*0.41+0.22*facets+0.034*dust;
    let rough=p.roughness+stone*(facets+0.31*chips+0.17*dust)-0.3*metal+grain;
    return Texel(vec4f(rgb,1.0),vec3f(1.0-0.14*seam*stone,rough,metal),h*p.ridges);
}
