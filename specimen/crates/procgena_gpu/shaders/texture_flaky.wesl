import package::flora_paint_common::{p, Texel, stretched_noise, noise};

fn paint_flaky(uv:vec2f)->Texel {
    let grit = noise(uv,503u,499u)-0.5;
    let fibre = stretched_noise(uv,205.0,34.0);
    let chip = stretched_noise(uv,56.0,91.0);
    let fine = stretched_noise(uv,147.0,173.0);
    let warp = vec2f(stretched_noise(uv,15.0,12.0),stretched_noise(uv,19.0,26.0));
    let q = uv + p.groove_scale*(0.025*warp + 0.008*vec2f(fine,chip));
    let exposure = stretched_noise(q+vec2f(0.33),4.0,3.0);
    let torn = smoothstep(-0.28,0.31,exposure);
    let patina = stretched_noise(q,5.0,7.0);
    let mottling = stretched_noise(q,24.0*p.aspect,41.0/p.aspect);

    // Successive layers break up into shorter horizontal tears in exposed areas.
    let broad = stretched_noise(q,3.0*p.aspect,2.0/p.aspect);
    let sheet = stretched_noise(q,8.0*p.aspect,15.0/p.aspect);
    let tear = stretched_noise(q,17.0*p.aspect,32.0/p.aspect);
    let field = 0.81*broad + 0.47*sheet + (0.10+0.69*torn)*tear
        + 0.127*chip + 0.053*fine + (p.coverage-0.5)*1.38;
    let softness = mix(0.21,0.022,smoothstep(0.0,0.4,p.cracks));
    let face = smoothstep(-softness,softness,field);
    let curl = p.cracks*smoothstep(-0.11,0.28,mottling+0.24*chip+0.27*exposure);
    let lip = curl*(1.0-smoothstep(0.0,0.059,abs(field-0.036)));
    let seam = (0.25+0.75*p.cracks)*(1.0-smoothstep(0.0,0.031,abs(field+0.015)));
    // Remnants of the older skin cling to both sides of a torn edge.
    let wear = p.cracks*p.cracks*(0.26+0.74*torn)
        * (1.0-smoothstep(0.08,0.42,abs(field)));
    let remnant = mottling+0.32*chip+0.12*fine-0.13;
    let fleck = wear*smoothstep(-0.035,0.035,remnant);
    let rim = wear*(1.0-smoothstep(0.0,0.075,abs(remnant-0.045)));
    let split = smoothstep(0.33,0.44,stretched_noise(q,77.0,5.0)+0.22*fibre)
        * smoothstep(0.12,0.34,patina)*p.scars;
    let pore = smoothstep(0.412,0.476,stretched_noise(q,13.0,13.0)+0.055*chip);
    let knot = p.scars*pore*smoothstep(-0.23,0.18,patina);
    let ring = 4.0*knot*(1.0-pore);
    let grain = p.grain*(0.14*fibre+0.17*grit+0.081*fine)*(0.48+face);
    let stain = p.weathering*(0.22*patina+0.16*mottling-0.21*exposure);
    let moss = smoothstep(0.51-0.62*p.lichen,0.61-0.62*p.lichen,
        patina+0.32*chip+0.14*grit)*min(1.0,3.0*p.lichen);

    let tint = mix(p.bark,p.accent,mix(face,1.0-face,fleck));
    var rgb = mix(tint,p.highlight,max(lip,rim));
    rgb = mix(rgb,vec3f(0.32,0.35,0.28),0.55*moss);
    rgb += vec3f(p.contrast*(grain+stain-0.132*seam-0.28*split-0.33*ring+0.14*knot));
    let ao = 1.0-0.16*rim-0.26*seam-0.32*split-0.38*ring;
    let rough = p.roughness+0.09*face+0.14*lip+0.15*rim+0.17*seam+grain+0.26*ring+0.13*moss;
    let h = 0.375+(0.115+0.08*patina)*face+0.18*lip-0.042*seam
        +0.11*fleck+0.14*rim+0.074*sheet+0.09*patina
        +0.48*grain+0.036*chip+0.38*knot-0.13*ring-0.17*split+0.04*moss;
    return Texel(vec4f(rgb,1.0),vec3f(ao,rough,0.0),h*p.ridges);
}
