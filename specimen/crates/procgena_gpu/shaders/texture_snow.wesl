import package::flora_paint_common::{p, Texel, noise, rand, PI};

// Return exposed plant material and the softer hollow around it.
fn snow_debris(uv:vec2f, count:i32, needle:bool, crust:f32) -> vec2f {
    let at = fract(uv) * f32(count);
    var mask = vec2f(0.0);
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let offset = vec2i(x,y);
            let cell = (vec2i(at) + offset + vec2i(count)) % vec2i(count);
            let seed = p.seed + u32(cell.y * count + cell.x) * 719u + u32(count);
            if rand(seed,0u) >= p.coverage { continue; }
            let center = vec2f(rand(seed,1u),rand(seed,2u));
            let delta = fract(at) - vec2f(offset) - center;
            let angle = PI * rand(seed,3u);
            let axis = vec2f(cos(angle),sin(angle));
            let along = dot(delta,axis);
            let across = dot(delta,vec2f(-axis.y,axis.x));
            let span = select(0.19,0.37,needle) * (0.38 + 0.62 * rand(seed,4u));
            let width = select(0.22 + 0.45 * rand(seed,5u),0.11,needle);
            let bend = 0.17 * abs(along);
            let d = length(vec2f(along,(across - bend) / width)) / span;
            let depth = rand(seed,6u);
            let edge = d + depth + crust * select(1.1,0.35,needle);
            let exposed = 1.0 - smoothstep(0.68,1.18,edge);
            let hollow = 1.0 - smoothstep(0.0,2.2,length(vec2f(along,across*1.9))/span + 0.25*crust);
            mask = max(mask,vec2f(exposed,hollow));
        }
    }
    return mask;
}

fn paint_snow(uv:vec2f) -> Texel {
    let n = u32(round(4.0 / p.groove_scale));
    let drift = noise(uv,n,n) - 0.5;
    let swell = noise(uv,3u*n,4u*n) - 0.5;
    let ripple = noise(uv,9u*n,8u*n) - 0.5;
    let pixel = vec2u(fract(uv)*f32(p.size));
    let dust = rand(p.seed,pixel.y*p.size + pixel.x) - 0.5;
    let crust = noise(uv,233u,249u) - 0.5 + 0.76*dust;
    var debris = vec2f(0.0);
    if p.coverage > 0.0 {
        let cells_per_side = i32(round(10.0 / p.groove_scale));
        let leaves = snow_debris(uv,cells_per_side,false,crust);
        let needles = snow_debris(uv,3*cells_per_side,true,crust);
        debris = max(leaves,needles * vec2f(0.72,0.35));
    }
    let grain = crust * p.grain;
    let tone = 0.035*drift + 0.043*swell + 0.046*ripple + 0.045*grain;
    let powder = p.bark + vec3f(tone*p.contrast - debris.y*(0.16 + 0.22*crust));
    let plant = mix(p.accent,p.highlight,saturate(0.24 + crust));
    let color = mix(powder,plant,debris.x);
    let ao = 1.0 - p.weathering * max(0.0,0.047 - tone) - 0.21*debris.y;
    let rough = p.roughness + 0.085*grain - 0.032*swell + 0.21*debris.x;
    let h = 0.54 + 0.72*drift + 0.17*swell + 0.063*ripple + 0.043*grain - 0.08*debris.y;
    return Texel(vec4f(color,1.0),vec3f(ao,rough,0.0),h*p.ridges);
}
