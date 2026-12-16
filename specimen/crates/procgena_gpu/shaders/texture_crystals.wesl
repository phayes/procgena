import package::flora_paint_common::{p, Texel, noise};
import package::texture_facets::crystals;

// Large translucent points reveal smaller crystals through their cloudy bases.
fn paint_crystals(uv: vec2f) -> Texel {
    let n = u32(round(11. / p.groove_scale));
    let mist = noise(uv, n*3u, n*3u);
    // Integer rotations preserve the tile while breaking up axis-aligned ridges.
    let diagonal = vec2f(uv.x + 2.*uv.y, 2.*uv.x - uv.y);
    let grit = noise(diagonal, n*3u, n*3u);
    let fracture = noise(uv + 0.015*vec2f(mist,grit)*11./f32(n), n*7u, n*7u);
    let dust = noise(uv*2., n*12u, n*12u);
    let warp = vec2f(grit, noise(uv.yx,n*7u,n*7u)) - 0.5;
    let at = uv + warp * (0.01 + 0.1*p.weathering) / f32(n);
    let tip = crystals(at,n,139u);
    let chip = crystals(at + vec2f(0.42,0.23),n*2u,3789u);
    let shard = crystals(at.yx,n*5u,913u);
    let exposed = smoothstep(0.61,0.72,chip.level - 0.54*(tip.level-0.62));
    let face = mix(tip.face,chip.face,exposed);
    let peak = mix(tip.level,chip.level,exposed);
    let edge = mix(min(tip.joint,tip.ridge),min(chip.joint,chip.ridge),exposed);
    let rim = (1. - smoothstep(0.,0.045,edge)) * smoothstep(0.39,0.91,fracture);
    let fleck = smoothstep(0.79,1.,shard.face) * smoothstep(0.49,0.84,dust);
    let inclusion = smoothstep(1.-p.coverage,1.03-p.coverage,chip.tint)
        * smoothstep(0.59,0.89,shard.tint*0.46 + dust*0.54);
    let body = mix(p.bark,p.accent,inclusion);
    let fine = p.grain * (0.13*(grit-0.5) + 0.14*(dust-0.5) + 0.11*(shard.face-0.5));
    let shade = p.contrast * (0.38*(0.71-peak) + 0.312*(face-0.5)
        + 0.17*(tip.tint-0.5) + 0.127*(mist-0.5) + fine);
    // Sparse, broad reflections on aligned faces and tiny glints in inclusions.
    let flash = smoothstep(0.945,1.,face) * smoothstep(0.32,0.72,mist);
    let shine = p.cracks * (1.28*flash + 0.79*rim + (0.78 + inclusion)*fleck);
    let srgb = mix(body + shade,p.highlight,saturate(shine));
    let roughness = saturate(p.roughness - 0.59*shade - 0.29*shine);
    let h = 0.5 + 0.78*(tip.level-0.6) + 0.57*(chip.level-0.6)
        + 0.43*(mist-0.5) + p.grain*(0.72*(grit-0.5) + 0.65*(fracture-0.5) + 0.46*(shard.level-0.6) + 0.15*(shard.face-0.5))
        - 1.18*flash*smoothstep(0.,0.12,edge);
    return Texel(vec4f(srgb,1.),vec3f(1.-0.24*flash,roughness,0.),h*p.ridges);
}
