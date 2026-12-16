import package::flora_paint_common::{p, Texel, noise, rand, cells};

// Tilt the hollows independently so adjacent walls meet in curved folds.
// The lower bound on the distance outside a unit radius limits the search.
fn glacial_basin(uv: vec2f, dim: vec2u) -> vec3f {
    let pos = fract(uv) * vec2f(dim);
    var depth = 1.0;
    var tint = 0.5;
    var bevel = 0.5;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let offset = vec2i(x,y);
            let id = vec2u(vec2i(pos) + offset + vec2i(dim)) % dim;
            let key = p.seed + (id.x + id.y*dim.x)*317u;
            let q = fract(pos) - vec2f(offset) - 0.12 - 0.76*vec2f(rand(key,0u),rand(key,1u));
            let v = vec2f(q.x + (rand(key,2u)-0.5)*1.25*q.y, q.y);
            let radius = mix(max(abs(v.x),abs(v.y)),length(v),p.weathering);
            let d = max(2.0*length(q)-1.0, radius + 0.28*(rand(key,3u)-0.5));
            let weight = saturate(0.5 + (depth-d)*5.0);
            depth = mix(depth,d,weight) - 0.1*weight*(1.0-weight);
            tint = mix(tint,rand(key,4u),weight);
            bevel = mix(bevel,abs(v.x)-abs(v.y),weight);
        }
    }
    return vec3f(depth,tint,bevel);
}

fn paint_glacial(uv: vec2f) -> Texel {
    let dim = vec2u(round(vec2f(16.,11.) / p.groove_scale));
    let n = dim.x;
    let mist = noise(uv,n,n);
    let warp = vec2f(noise(uv.yx,n*2u,n),noise(uv,n,n*2u)) - 0.5;
    let at = uv + 0.24*p.weathering*warp/vec2f(dim);
    let pool = glacial_basin(at,dim);
    let frost = noise(at,n*3u,n*3u);
    // Bend the smaller fracture planes around the walls of each hollow.
    let bent = at + vec2f(pool.x*0.42, pool.z*0.26)/vec2f(dim);
    let grit = noise(bent,n*15u,n*15u)-0.5;
    let ripple = noise(bent.yx,n*6u,n*7u)-0.5;
    let grain = noise(bent*2.,n*19u,n*19u)-0.5;
    let shard = cells(bent + vec2f(0.012,0.03),n*2u,n*2u);
    let band = pool.z + 0.1*ripple + 0.02*grit + 0.23*(shard-0.3);
    let fold = band / sqrt(band*band + 0.00035);
    let edge = 1. - smoothstep(0.,0.068,abs(band));
    // Fissures are visible only where the glass is disturbed.
    let fracture = smoothstep(0.48,0.81,frost+0.47*ripple+0.31*grit);
    let facet = 1.0 - fracture*(1.0-smoothstep(0.015,0.073,shard));
    let chip = smoothstep(0.59,0.81,frost)*smoothstep(0.49,0.71,pool.x)*facet;
    let sheen = p.cracks*(0.12 + 1.26*frost*frost)*(fold + 1.3*edge + 0.95*(facet-0.85));
    let fine = p.grain*(grit + ripple + 0.72*grain)*(0.24 + edge + frost*frost);
    let body = pool.x-0.41 + 0.52*(mist-0.5) + 0.21*(pool.y-0.5);
    let shade = p.contrast*(0.414*body + 0.136*sheen + 0.126*fine + 0.65*chip
        + 0.042*(facet-0.97) + 0.065*(pool.y-0.5));
    let inclusion = smoothstep(0.5,0.95,1.0-pool.x)*p.coverage;
    let base = mix(p.bark,p.accent,inclusion);
    let rgb = mix(base,p.highlight,saturate(1.7*shade))*max(0.,1.+2.1*min(shade,0.));
    let h = 0.5 + 1.46*body + 0.055*sheen + 0.033*fine + 0.23*chip + 0.023*(facet-0.85);
    let rough = p.roughness + 0.18*sheen + 0.32*fine + 0.12*(facet-0.85) - 0.2*edge - 0.4*chip;
    return Texel(vec4f(rgb,1.),vec3f(1.,rough,0.),h*p.ridges);
}
