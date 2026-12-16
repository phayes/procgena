import package::flora_paint_common::{p, Texel, cells, surface_noise, rand};

// Track a third site beyond the two used by cells(). Where three fracture
// planes meet the stone breaks away in a wider, angular pocket.
fn fracture_distances(uv:vec2f,n:u32)->vec2f {
    let dim=vec2i(i32(n));
    let at=fract(uv)*vec2f(dim);
    var nearest=8.0;
    var third=8.0;
    var second=8.0;
    for (var y=-1;y<=1;y++) {
        for (var x=-1;x<=1;x++) {
            let offset=vec2i(x,y);
            let cell=(vec2i(at)+offset+dim)%dim;
            let k=u32(cell.y)*256u+u32(cell.x);
            let xy=vec2f(rand(p.seed+13u,k),rand(p.seed+13u,(k+8117u)&65535u));
            let delta=vec2f(offset)+xy-fract(at);
            let d=dot(delta,delta);
            third=min(third,max(second,d));
            second=min(second,max(nearest,d));
            nearest=min(nearest,d);
        }
    }
    return sqrt(vec2f(second,third))-sqrt(nearest);
}

fn paint_weathered_marble(uv:vec2f)->Texel {
    // Keep the shear integral so opposite edges join. Disturb the fracture
    // planes by only a few grains, leaving their long runs straight.
    let warp=vec2f(surface_noise(uv,15.0),surface_noise(uv+0.38,17.0))*0.009
        +vec2f(surface_noise(uv,96.0),surface_noise(uv+0.21,93.0))*0.004;
    let q=uv+warp*p.groove_scale;
    let n=max(2u,u32(round(5.0/p.groove_scale)));
    let gaps=fracture_distances(q,n);
    let plane=gaps.x;
    let branch=cells(vec2f(q.x-q.y,q.y)+0.27,n+3u,n+1u);
    let crosscut=cells(vec2f(q.x,q.y+q.x)+0.53,n+3u,n);
    let wash=surface_noise(q,6.0);
    let cloud=surface_noise(q+0.26,11.0);
    let grit=surface_noise(q,165.0);
    let count=u32(round(512.0/p.groove_scale));
    let grain_id=vec2u(fract(uv)*f32(count));
    let dust=rand(p.seed,grain_id.y*count+grain_id.x)-0.5;
    let chips=surface_noise(q,54.0)+0.45*grit;
    let wear=p.weathering*smoothstep(-0.40,0.35,cloud+chips*0.48);
    let joint=p.cracks*smoothstep(-0.31,0.30,wash+0.32*cloud+0.28*chips);
    let split=p.scars*smoothstep(-0.13,0.31,surface_noise(q,8.0)+chips*0.34);
    let corner=joint*(1.0-smoothstep(0.105,0.245,gaps.y-0.13*chips+0.022*dust-0.041*grit));
    let width=0.015+0.026*wear+0.025*chips+0.007*dust;
    let cut=joint*(1.0-smoothstep(width*0.46,width+0.016,plane));
    // Change the dominant cleavage direction across mineral patches.
    let direction=smoothstep(-0.21,0.12,surface_noise(q+0.42,4.0));
    let fissure=split*mix(1.0-smoothstep(0.009,0.053,crosscut),
        1.0-smoothstep(0.011,0.054,branch),direction);
    let bevel=joint*(1.0-smoothstep(0.0,0.27,plane));
    let broken=saturate(corner+1.7*bevel*fissure);
    let pores=surface_noise(q+0.63,120.0)+0.38*grit;
    let porous=wear*smoothstep(-0.24,0.32,surface_noise(q+0.13,5.0)+0.56*chips);
    let pits=porous*smoothstep(0.22,0.67,pores+0.29*chips+0.13*dust);
    let mineral=0.67*chips+0.61*pores-0.24*dust-0.29*grit;
    let stain=p.coverage*(0.28+0.57*wear+0.5*porous)*smoothstep(-0.15,0.65,mineral);
    let dark=saturate(0.94*cut+1.28*fissure+0.12*bevel+0.62*stain+0.89*pits+0.81*broken);
    let patina=p.weathering*smoothstep(-0.26,0.42,cloud+0.48*mineral+0.24*chips);
    let warm=mix(p.bark,p.highlight,wear*0.74);
    let ochre=p.coverage*smoothstep(-0.19,0.34,surface_noise(q+0.16,9.0)+0.55*chips);
    let earthy=warm-ochre*vec3f(0.084,0.113,0.148);
    let tone=mix(earthy,vec3f(dot(earthy,vec3f(0.3,0.6,0.1))-0.093),0.79*patina);
    let fleck=p.grain*(0.098*grit+0.068*dust-0.049*pores);
    // Mineral grains exposed by weathering leave pale facets and dark rims.
    let grains=u32(round(94.0/p.groove_scale));
    let facet=cells(q+0.19,grains,grains);
    let exposed=p.weathering*saturate(0.54*patina+0.62*stain+0.85*broken+0.42*bevel);
    let edge=1.0-smoothstep(0.035,0.15,facet+0.12*dust);
    let flake=smoothstep(0.31,0.49,facet+0.46*grit-0.26*pores);
    let etched=exposed*(0.23*edge-0.21*flake);
    let rgb=mix(tone,p.accent,saturate(dark+etched))+p.contrast*(fleck+0.062*wash-0.021*cloud+0.024);
    // Broad ledges carry the height. Only deep inclusions break their faces.
    let h=0.55+0.21*wash-0.10*cloud+0.088*surface_noise(q,19.0)-0.035*chips
        -0.16*cut-0.119*bevel-0.069*fissure-0.124*pits-0.21*broken-0.015*pores-0.012*stain;
    let ao=1.0-0.44*cut*joint-0.095*fissure-0.56*pits-0.073*bevel-0.57*broken;
    let rough=saturate(p.roughness+0.03*(wear-0.5)+0.044*ochre+0.18*dark-0.39*fleck);
    return Texel(vec4f(saturate(rgb),1.0),vec3f(ao,rough,0.0),h*p.ridges);
}
