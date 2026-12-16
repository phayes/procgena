import package::flora_paint_common::{p, Texel, cells, surface_noise, rand};

fn paint_weathered_marble(uv:vec2f)->Texel {
    // Keep the shear integral so opposite edges join. Disturb the fracture
    // planes by only a few grains, leaving their long runs straight.
    let warp=vec2f(surface_noise(uv,15.0),surface_noise(uv+0.38,17.0))*0.014
        +vec2f(surface_noise(uv,96.0),surface_noise(uv+0.21,93.0))*0.006;
    let q=uv+warp*p.groove_scale;
    let n=max(2u,u32(round(5.0/p.groove_scale)));
    let plane=cells(q,n,n);
    let branch=cells(vec2f(q.x+q.y,q.y)+0.27,n+2u,n*2u);
    let wash=surface_noise(q,6.0);
    let cloud=surface_noise(q+0.26,11.0);
    let grit=surface_noise(q,165.0);
    let count=u32(round(512.0/p.groove_scale));
    let grain_id=vec2u(fract(uv)*f32(count));
    let dust=rand(p.seed,grain_id.y*count+grain_id.x)-0.5;
    let chips=surface_noise(q,54.0)+0.45*grit+0.19*dust;
    let wear=p.weathering*smoothstep(-0.45,0.37,cloud+chips*0.48);
    let joint=p.cracks*smoothstep(-0.27,0.22,wash+0.36*cloud+0.37*chips);
    let split=p.scars*smoothstep(-0.08,0.29,surface_noise(q,8.0)+chips*0.42);
    let cut=joint*(1.0-smoothstep(0.0,0.026+0.086*wear,plane));
    let fissure=split*(1.0-smoothstep(0.0,0.075,branch));
    let bevel=joint*(1.0-smoothstep(0.0,0.25,plane));
    let pits=wear*smoothstep(0.39,0.71,chips+0.18*grit);
    let stain=p.coverage*wear*smoothstep(-0.15,0.42,chips);
    let dark=saturate(1.05*cut+1.65*fissure+0.24*bevel+0.72*stain+1.15*pits);
    let tone=mix(p.bark,p.highlight,wear*0.43);
    let fleck=p.grain*(0.17*grit+0.21*dust+0.075*chips);
    let rgb=mix(tone,p.accent,dark)+p.contrast*(fleck+0.075*wash-0.048*cloud-0.018);
    // Broad ledges carry the height. Only deep inclusions break their faces.
    let h=0.561+0.21*wash-0.10*cloud+0.088*surface_noise(q,19.0)-0.032*chips
        -0.245*cut-0.135*bevel-0.175*fissure-0.125*pits-0.014*stain+0.061*fleck;
    let ao=1.0-0.39*cut-0.23*fissure-0.24*pits-0.09*bevel;
    let rough=saturate(p.roughness+0.13*(wear-0.5)+0.12*dark+0.28*fleck);
    return Texel(vec4f(saturate(rgb),1.0),vec3f(ao,rough,0.0),h*p.ridges);
}
