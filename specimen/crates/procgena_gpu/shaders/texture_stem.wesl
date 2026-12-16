import package::flora_paint_common::{p, Texel, noise, rand};

// ProcThreeTree's cells field. Wrap the seed address but measure the
// distance to the local copy of each site, including across the seam.
fn stem_edge(at:vec2f, period:vec2i) -> f32 {
    let cell = vec2i(floor(at));
    var first = 8.0;
    var second = 8.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let offset = vec2i(x,y);
            let id = (cell + offset + period) % period;
            let index = 2u * u32(id.y * period.x + id.x);
            let jitter = vec2f(rand(p.seed,index),rand(p.seed,index+1u));
            let delta = vec2f(offset) + 0.13 + 0.74*jitter - fract(at);
            let d = dot(delta,delta);
            second = min(second,max(first,d));
            first = min(first,d);
        }
    }
    return sqrt(second)-sqrt(first);
}

fn paint_stem(uv:vec2f) -> Texel {
    let period = vec2i(round(vec2f(35.0,10.0)/p.groove_scale));
    let w = u32(period.x);
    let h = u32(period.y);
    let cloud = noise(uv,7u,5u)-0.5;
    let sway = noise(uv,11u,8u)-0.5;
    let bend = noise(uv,w,h*2u)-0.5;
    let flow = uv + vec2f((1.45*sway+0.32*bend)/f32(w),0.026*cloud);
    let fibre = noise(flow,3u*w,h*2u)-0.5;
    let lint = noise(flow,7u*w,h*6u)-0.5;
    let dust = noise(uv,13u*w,h*47u)-0.5;
    let stain = noise(flow,w,h)-0.5;

    // Short sideways excursions split the vertical fibres. A larger
    // lengthwise displacement pulls the ends of the openings into points.
    let warp = vec2f(0.23*fibre+0.14*lint,0.62*stain+0.28*fibre+0.12*dust);
    let edge = stem_edge(fract(flow)*vec2f(period)+warp,period);
    let width = (0.034+0.105*p.coverage)*(1.0+0.65*lint+0.4*bend);
    let strength = clamp(0.88+0.42*fibre+p.weathering*(cloud+stain),0.0,1.0);
    let cord = exp(-edge/width)*strength;
    let split = p.cracks*max(0.0,-fibre-0.16);
    let grain = p.grain*(0.64*lint+0.56*dust);
    let tone = 0.78*stain+0.85*fibre+grain+0.54*cloud-1.5*split;
    let flesh = mix(p.bark,p.accent,saturate(-tone*p.contrast));
    let color = mix(flesh,p.highlight,saturate((max(tone,0.0)+cord)*p.contrast));

    let height = 0.47+0.22*cord+0.15*fibre+0.15*grain+0.08*stain-0.25*split;
    let ao = saturate(0.94+0.09*fibre+0.07*cord-0.38*split);
    let rough = saturate(p.roughness+0.09*grain-0.06*cord+0.05*stain);
    return Texel(vec4f(color,1.0),vec3f(ao,rough,0.0),height*p.ridges);
}
