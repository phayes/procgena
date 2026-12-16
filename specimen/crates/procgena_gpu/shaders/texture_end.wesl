import package::flora_paint_common::{p, Texel, PI, noise, rand};

// Deadwood maps one cut to a disc of radius 0.48. Keep the bark colour
// outside the cut so that filtering at the rim still samples wood.
fn paint_end(uv:vec2f)->Texel {
    let xy = (uv-0.5)/0.48;
    let radius = length(xy);
    let wood = xy-vec2f(0.135,0.012);
    let r = length(wood);
    let a = atan2(wood.y,wood.x)/(2.0*PI)+0.5;
    let cloud = noise(uv,6u,6u)-0.5;
    let ripple = noise(uv,17u,17u)-0.5;
    let fine = noise(uv,87u,87u)-0.5;
    let grit = rand(p.seed+79u,u32(uv.y*f32(p.size))*p.size+u32(uv.x*f32(p.size)))-0.5;

    // Annual growth varies over time and bends around the offset pith.
    let growth = r+(0.072*cloud+0.019*ripple)*smoothstep(0.0,0.6,r)+0.002*fine;
    let year = (45.0*growth+1.35*noise(vec2f(growth,0.37),9u,1u))/p.groove_scale;
    let late = 1.0-smoothstep(0.0,0.24,abs(fract(year)-0.5));
    let rings = p.contrast*((late-0.24)*0.14+0.085*(noise(vec2f(year/128.0,0.0),128u,1u)-0.5));
    let saw = noise(vec2f(uv.x,uv.y-0.51*uv.x),7u,239u)-0.5;
    let rays = noise(vec2f(a,r),256u,6u)-0.5;
    let grain = p.grain*(0.23*grit+0.14*saw+0.12*fine+0.085*rays);

    // Each angular sector can carry a check, widest at the circumference.
    let sector = a*52.0;
    let id = u32(sector);
    let depth = rand(p.seed+31u,id);
    let start = 1.0-p.cracks*(0.1+0.39*depth*depth*depth);
    let aperture = smoothstep(start,start+0.12,radius)*smoothstep(0.34,0.61,rand(p.seed+137u,id));
    let gap = abs(fract(sector)-0.2-0.6*rand(p.seed+71u,id)+0.11*fine+0.24*ripple+0.016*grit);
    let checks = aperture*(1.0-smoothstep(0.0,0.032+0.053*depth,gap));

    // A longer fracture tapers in both directions from the heart.
    let offset = dot(wood,vec2f(0.82,-0.57))+r*(0.053*ripple+0.012*fine)+0.002*grit;
    let split = (1.0-smoothstep(0.0,0.007,abs(offset)))*(1.0-smoothstep(0.14,0.52,r));
    let crack = max(checks*(1.0-smoothstep(0.94,1.01,radius)),p.scars*split);

    let edge = radius+0.092*cloud+0.036*ripple+0.019*fine+0.012*grit;
    let rim = 1.0-0.105*p.coverage;
    let bark = smoothstep(rim-0.036,rim+0.018,edge+0.042*rays);
    let sap = smoothstep(0.42,0.89,r)*(0.28+0.36*cloud);
    let shade = p.weathering*(0.19*cloud+0.063*ripple-0.126*(1.0-smoothstep(0.0,0.43,r)));
    let face = mix(p.bark,p.highlight,sap)+shade-rings+grain;
    let rind = p.accent+0.17*rays+0.12*fine+0.11*grit;
    let fade = smoothstep(0.98,1.13,radius);
    let padding = p.accent * (1.0 - p.coverage);
    let rgb = mix(mix(face,rind,bark)*(1.0-0.93*crack),padding,fade);
    let h = mix(0.5+grain*0.55-rings*0.47+0.04*cloud-0.32*crack+bark*(0.25*rays+0.15*grit-0.09),0.41,fade);
    let orm = vec3f(1.0-0.58*crack-0.12*bark,p.roughness+0.075*bark+0.1*crack-grain*0.3,0.0);
    return Texel(vec4f(saturate(rgb),1.0),mix(saturate(orm),vec3f(0.88,p.roughness,0.0),fade),h*p.ridges);
}
