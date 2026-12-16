import package::flora_paint_common::{p, Texel, surface_noise, stretched_noise, cells};

// The stone wears away in thin layers along irregular bands of softer minerals.
fn spall_field(uv:vec2f)->vec4f {
    let bend=vec2f(surface_noise(uv,8.),surface_noise(uv.yx+0.13,13.));
    let chips=vec2f(surface_noise(uv,53.),surface_noise(uv+0.52,71.));
    let grit=vec2f(surface_noise(uv,179.),surface_noise(uv.yx,211.));
    let q=uv+p.groove_scale*(0.038*bend+0.014*chips+0.005*grit);
    let axis=vec2f(q.x-q.y,q.y+q.x);
    let streak=stretched_noise(axis,11.,49.)+0.57*stretched_noise(axis,24.,93.);
    let mottle=surface_noise(q,17.);
    let field=surface_noise(q+0.32,31.)+0.39*streak+0.54*mottle+0.26*grit.x;
    let edge=field+0.38*p.scars-0.57;
    let chip=smoothstep(-0.054,0.054,edge);
    let grain=surface_noise(q,99.)+0.67*grit.y+0.86*p.grain*surface_noise(uv,343.);
    let n=max(2u,u32(round(3./p.groove_scale)));
    let seam=(1.-smoothstep(0.,0.022,cells(q,n,n)))*smoothstep(-0.12,0.24,bend.x+0.3*mottle)*p.cracks;
    let layer=0.051*mottle+0.035*streak+0.024*chips.y+0.022*grain
        -0.056*p.weathering*chip-0.13*seam;
    return vec4f(layer,streak,grain,seam);
}

fn paint_spalled(uv:vec2f)->Texel {
    let face=spall_field(uv);
    let slope=face.x-spall_field(uv+p.groove_scale*vec2f(0.001,0.002)).x;
    let mass=surface_noise(uv,4.)+0.49*surface_noise(uv+0.3,8.);
    let stain=surface_noise(uv,39.)+0.32*face.y-0.51*face.z;
    let mineral=smoothstep(0.14,0.69,stain);
    let colony=surface_noise(uv+0.8,9.)+0.59*surface_noise(uv,33.)+0.32*face.z;
    let moss=smoothstep(0.77,0.91,colony+p.coverage)*min(1.,2.*p.lichen);
    let tone=1.37*slope+0.102*face.z+0.066*face.y+0.056*mass-0.34*face.w;
    let rock=mix(p.bark,p.accent,0.56*mineral)+0.016+p.contrast*tone;
    let rgb=mix(rock,p.highlight+0.35*tone,moss);
    let h=0.51+0.69*mass+face.x+0.013*moss;
    let ao=0.976+0.43*face.x-0.39*face.w-0.038*mineral;
    let rough=p.roughness-0.68*tone+0.048*mineral;
    return Texel(vec4f(saturate(rgb),1.),vec3f(saturate(ao),saturate(rough),0.),h*p.ridges);
}
