import package::flora_paint_common::{p, Texel, noise, rand};

struct Crystal {
    level: f32,
    joint: f32,
    ridge: f32,
    tint: f32,
    face: f32,
}

// Upper envelope of independently rotated, tilted crystal points. Each
// point fades into the matrix within one cell, bounding the search to 3x3.
fn crystals(uv: vec2f, count: u32, salt: u32) -> Crystal {
    let pos = fract(uv) * f32(count);
    let cell = vec2i(floor(pos));
    var best = Crystal(0., 0., 0., 0.5, 0.5);
    var second = 0.;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let offset = vec2i(x,y);
            let id = vec2u(cell + offset + vec2i(i32(count))) % vec2u(count);
            let key = p.seed + salt + (id.x + count * id.y) * 7919u;
            let delta = fract(pos) - vec2f(offset) - 0.09 -
                0.82 * vec2f(rand(key,0u), rand(key,1u));
            let r = length(delta);
            if (r >= 1.) { continue; }
            let axis = normalize(vec2f(rand(key,2u), rand(key,3u)) - vec2f(0.5001));
            let q = vec2f(dot(delta,axis), dot(delta,vec2f(-axis.y,axis.x)));
            let sides = abs(q) * vec2f(0.94,1.15);
            let plane = max(sides.x,sides.y);
            let slope = mix(plane + 0.13*q.y, r, p.weathering);
            let level = min(2. * (1. - r), 0.80 + 0.32*rand(key,4u) - slope);
            if (level > best.level) {
                second = best.level;
                let side = select(0u,2u,sides.y > sides.x);
                let sign_bit = select(0u,1u,select(q.x,q.y,side == 2u) > 0.);
                best = Crystal(level, 0., abs(sides.x-sides.y), rand(key,5u),
                    rand(key,6u + side + sign_bit));
            } else {
                second = max(second, level);
            }
        }
    }
    best.joint = best.level - second;
    return best;
}

fn paint_facets(uv: vec2f) -> Texel {
    let n = u32(round(14. / p.groove_scale));
    let cloud = noise(uv,n,n);
    let mist = noise(uv + vec2f(0.31,0.18),n*3u,n*3u);
    let grit = noise(uv,n*9u,n*9u);
    let dust = noise(uv*2.,n*11u,n*11u);
    let warp = (0.012 + 0.24*p.weathering*p.weathering) / f32(n);
    let at = uv + warp * (vec2f(mist,noise(uv.yx,n*4u,n*4u)) - 0.5);
    let tip = crystals(at,n,139u);
    let chip = crystals(at + vec2f(0.42,0.23),n*3u,3789u);
    let clear = 1. - p.weathering;
    let edge = min(tip.joint, tip.ridge);
    let line = 1. - smoothstep(0.,0.045,edge);
    let splinter = 1. - smoothstep(0.,0.11,min(chip.joint,chip.ridge));
    let fine = p.grain * (0.21*(grit-0.5) + 0.17*(dust-0.5) + 0.16*(chip.face-0.5));
    let body = mix(0.58 - tip.level, 0.5 - cloud, 0.53);
    let shade = body*(0.42 + 0.55*p.weathering) + 0.17*(mist-0.5)
        + 0.16*(tip.tint-0.5) + (0.08 + 0.18*clear)*(tip.face-0.5) + fine;
    let inclusion = smoothstep(1.-p.coverage,1.15-p.coverage,
        tip.tint*0.58 + chip.tint*0.27 + grit*0.15);
    let base = mix(p.bark,p.accent,inclusion);
    let gleam = p.cracks * (line*smoothstep(0.35,0.94,mist)*0.55 +
        splinter*smoothstep(0.58,0.87,grit)*0.48);
    let flash = smoothstep(0.95,1.,tip.face) * smoothstep(0.41,0.86,mist);
    let light = p.contrast * (shade + gleam + 0.44*flash);
    let srgb = mix(base, p.highlight, clamp(light*1.85,0.,1.)) *
        clamp(1. + 1.85*min(light,0.),0.,1.);
    let crevice = 1. - smoothstep(0.,0.16,tip.joint);
    let ao = 1. - 0.26*crevice - 0.10*p.grain*splinter;
    let roughness = clamp(p.roughness - 0.55*light,0.,1.);
    let height = 0.5 + 0.46*(tip.level-0.58) + 0.23*(mist-0.5)
        + p.grain*(0.26*(chip.level-0.58) + 0.23*(grit-0.5)) - 0.07*p.cracks*crevice;
    return Texel(vec4f(srgb,1.),vec3f(ao,roughness,0.),(0.5 + (height-0.5)*mix(2.5,4.0,p.weathering))*p.ridges);
}
