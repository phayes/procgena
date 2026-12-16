import package::flora_paint_common::{p, Texel, stretched_noise, rand};

fn paint_striated(uv:vec2f)->Texel {
    let cloud=stretched_noise(uv,6.0,7.0);
    let mottle=stretched_noise(uv+0.41,17.0,18.0);
    let chip=stretched_noise(uv,64.0,69.0);
    let grit=stretched_noise(uv,187.0,193.0);
    let count=u32(round(512.0/p.groove_scale));
    let id=vec2u(fract(uv)*f32(count));
    let dust=rand(p.seed,id.y*count+id.x)-0.5;

    // Integral slopes keep the long, dipping beds periodic across both edges.
    let bend=p.weathering*p.groove_scale*(0.031*mottle+0.014*chip+0.006*grit);
    let q=vec2f(2.0*uv.x-uv.y+bend,uv.y);
    let bed=stretched_noise(q,5.0,6.0)+0.53*stretched_noise(q+0.23,11.0,9.0)
        +0.26*stretched_noise(q,23.0,10.0)+0.14*stretched_noise(q,47.0,19.0);
    let pits=p.scars*smoothstep(0.39,0.68,chip+0.55*grit+0.23*mottle);
    // Polished areas retain a fine tooth between pockets of exposed crystals.
    let worn=smoothstep(0.24-p.coverage,1.02-p.coverage,0.43*cloud+0.84*mottle+0.68*chip);
    let grain=p.grain*(0.48+0.74*worn)*(0.15*dust+0.175*grit+0.102*chip);
    let rust=p.weathering*smoothstep(0.55,0.89,mottle+chip+0.47*dust);
    let crystal=worn*smoothstep(0.42,0.74,dust+0.65*grit);
    let stone=mix(mix(p.bark,p.accent,rust),p.highlight,crystal);
    let rgb=stone+p.contrast*(grain+0.029*cloud+0.014*bed-0.21*pits);
    let h=0.55+0.29*bed+0.16*cloud+0.05*mottle+0.029*chip+0.20*grain-0.14*pits;
    let ao=saturate(0.94+0.12*bed+0.36*grain-0.22*pits);
    let rough=saturate(p.roughness+0.07*mottle-0.45*grain+0.12*pits);
    return Texel(vec4f(saturate(rgb),1.0),vec3f(ao,rough,0.0),h*p.ridges);
}
