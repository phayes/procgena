import package::flora_paint_common::{p, Texel, noise, rand, PI};

// Overlapping rosettes with tapered radial leaves. Hash the wrapped cell
// but measure each leaf from its local copy, including across tile edges.
fn moss_tufts(uv:vec2f, n:u32) -> f32 {
    let pos = fract(uv)*f32(n);
    var tuft = 0.0;
    for (var j = -1; j <= 1; j++) {
        for (var i = -1; i <= 1; i++) {
            let offset = vec2i(i,j);
            let cell = (vec2i(pos)+offset+vec2i(i32(n))) % vec2i(i32(n));
            let seed = p.seed + (u32(cell.x)+n*u32(cell.y))*0x9e3779b9u;
            let center = vec2f(offset) + vec2f(rand(seed,0u),rand(seed,1u));
            let d = fract(pos) - center;
            let r = length(d)/(0.43+0.32*p.coverage);
            if (r < 1.0) {
                let count = 5.0 + floor(4.0*rand(seed,2u));
                let angle = atan2(d.y,d.x+0.00001)*count + 2.0*PI*rand(seed,3u);
                let blade = 0.5 + 0.5*cos(angle+r*1.3);
                let edge = 0.39 + 0.48*blade;
                let leaf = (1.0-smoothstep(edge-0.18,edge+0.13,r))
                         * (0.42+0.58*blade) * (0.7+0.5*rand(seed,4u));
                tuft = max(tuft,leaf);
            }
        }
    }
    return tuft;
}

fn paint_moss(uv:vec2f) -> Texel {
    let n = u32(round(10.0/p.groove_scale));
    let warp = vec2f(noise(uv,6u,9u),noise(uv,9u,7u)) - 0.5;
    let at = uv + warp*0.046;
    let mound = (noise(at,n,n)-0.5)*(0.6+p.weathering)
              + (noise(at,n*3u,n*3u)-0.5)*0.72
              + (noise(at,n*8u,n*8u)-0.5)*0.48;
    let tuft = moss_tufts(at,u32(round(86.0/sqrt(p.groove_scale))));
    let pixel = vec2u(fract(uv)*f32(p.size)) % vec2u(p.size);
    let fleck = rand(p.seed+151u,pixel.x+p.size*pixel.y)-0.5;
    let detail = (tuft-0.35+0.71*fleck)*p.grain;
    let tone = (mound*0.98+detail*1.35)*p.contrast;
    let colour = mix(p.bark,select(p.accent,p.highlight,tone>0.0),min(abs(tone),1.4));
    let height = 0.72 + mound*0.5 + detail*0.078;
    let ao = 0.53 + mound*0.25 + detail*0.16;
    let rough = p.roughness - mound*0.10 - detail*0.11;
    return Texel(vec4f(saturate(colour),1.0),vec3f(saturate(ao),saturate(rough),0.0),
                 saturate(height)*p.ridges);
}
