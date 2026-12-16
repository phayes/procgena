import package::flora_paint_common::{p, Texel, surface_noise, noise, cells};

// Directional erosion affects the mineral bed and colonies while leaving
// the finest grit isotropic. Round both periods for repeatable boundaries.
fn bed_noise(q:vec2f, frequency:f32)->f32 {
    let ratio=vec2f(p.aspect,1.0/p.aspect);
    let period=max(vec2u(2u),vec2u(round(frequency*ratio/p.groove_scale)));
    return noise(q,period.x,period.y)-0.5;
}

fn paint_encrusted(uv:vec2f)->Texel {
    let bend=vec2f(surface_noise(uv,6.0),surface_noise(uv.yx+0.42,8.0));
    let chip=vec2f(bed_noise(uv,31.0),bed_noise(uv+0.19,40.0));
    let dust=vec2f(surface_noise(uv,156.0),surface_noise(uv.yx+0.73,201.0));
    let q=uv+p.groove_scale*(0.055*bend+0.012*chip+0.005*dust);
    let grit=surface_noise(uv+0.31,479.0);
    let flakes=bed_noise(q,91.0);
    let mottling=surface_noise(q+0.27,19.0);
    let cloud=surface_noise(q.yx+0.68,7.0);

    // Narrow, intermittently open joints crossing broader sloping faces.
    let n=max(2u,u32(round(3.0/p.groove_scale)));
    let joint=cells(vec2f(q.x-q.y,q.y),n,n);
    let opening=smoothstep(0.01,0.36,cloud+0.25*mottling+0.1*flakes);
    let fissure=p.cracks*(0.13+opening)*(1.0-smoothstep(0.004,0.019+0.031*opening,joint));
    let bevel=p.cracks*(0.35+0.80*opening)*(1.0-smoothstep(0.0,0.18,joint));
    // Broken subsidiary seams catch light on otherwise smooth faces.
    let hairline=cells(q+0.37,3u*n,4u*n);
    let seam=p.cracks*smoothstep(-0.16,0.32,mottling+0.45*chip.x)
        *(1.0-smoothstep(0.0,0.14,hairline));
    let slab=bed_noise(q+0.13,3.0);
    let shelf=saturate(1.0-p.aspect)*smoothstep(-0.11,0.09,bed_noise(q+0.28,16.0)+0.22*flakes);
    let stone=0.54+0.16*shelf+0.48*slab+0.24*bend.x+0.15*min(joint,0.5)+0.10*cloud-0.042*seam-0.12*bevel-0.15*fissure;

    // A weathered dark substrate shows through gaps between growing lobes.
    let age=p.weathering*smoothstep(-0.24,0.23,cloud+0.74*mottling+0.37*flakes);
    let lobes=bed_noise(q+0.56,44.0)+0.63*flakes+0.5*dust.x+0.34*grit;
    let field=0.51*cloud+0.57*mottling+0.76*lobes+0.48*chip.y;
    let margin=field+0.99*p.lichen-0.73-0.41*fissure;
    let worn=p.scars*smoothstep(0.04,0.24,dust.y+0.65*grit);
    let growth=smoothstep(-0.04,0.04,margin)*min(1.0,5.0*p.lichen)*(1.0-worn);
    let rim=1.0-smoothstep(0.02,0.12,abs(margin));
    let mineral=smoothstep(0.23,0.46,chip.x+0.6*dust.y+0.46*flakes+0.4*grit);
    let pits=age*smoothstep(0.21,0.52,dust.x+0.64*grit-0.58*chip.y);
    let base=mix(p.bark*(1.07-0.43*age),p.accent,0.79*mineral);
    let pale=smoothstep(-0.24,0.27,bend.y+0.42*chip.x+0.34*flakes);
    let colony=mix(p.highlight,p.accent,0.49*pale)+0.067*rim+0.045*pale;
    let grain=p.grain*(0.17*grit+0.12*dust.y+0.09*flakes);
    let tint=mix(base,colony,growth)+0.071*shelf+grain+0.087*mottling+0.066*bend.y+0.055*chip.y-0.17*pits-0.075*seam;
    let rgb=tint*(1.0-p.contrast*(0.63*fissure+0.17*bevel));
    let h=stone+0.038*chip.x+0.21*grain+(0.015+0.050*p.scars*dust.y)*growth
        +0.019*flakes-0.039*pits+0.053*p.scars*chip.y+0.081*p.scars*grit;
    let ao=1.0-0.49*fissure-0.18*bevel-0.14*seam-0.17*pits;
    let rough=p.roughness+0.14*growth+0.18*fissure+0.97*grain-0.08*age;
    return Texel(vec4f(rgb,1.0),vec3f(ao,rough,0.0),h*p.ridges);
}
