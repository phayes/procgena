// ProcThreeTree v2.17.2 src/rocks/material.js, paintStone on a periodic
// field. All maps share the same mineral boundaries and weathering.
import package::flora_paint_common::{p, Texel, cells};
import package::texture_rock_field::{rock_field, rock_noise, lattice};

fn rock_edge(x:f32, k:f32) -> f32 {
    let a = saturate(1.0 - abs(x) * k);
    return a * a;
}

// A radius of at most .5 and jitter of at most .29 leave only eight
// possible inclusions touching the sample.
fn rock_cells(pos:vec3f, freq:f32) -> f32 {
    let q = pos * freq;
    var best = 0.0;
    for (var i = 0u; i < 8u; i++) {
        let corner = vec3u(i, i >> 1u, i >> 2u) & vec3u(1u);
        let c = vec3i(floor(q)) + vec3i(corner);
        let jitter = vec3f(lattice(c), lattice(c + vec3i(31,0,0)), lattice(c - vec3i(0,11,0)));
        let d = q - vec3f(c) - 0.29 * jitter;
        let r = 0.35 + 0.15 * lattice(c + vec3i(0,0,71));
        best = max(best, 1.0 - dot(d,d) / (r*r));
    }
    return best;
}

fn rock_face(uv:vec2f) -> Texel {
    let s = rock_field(uv);
    let q = s.pos;
    let warped = q + vec3f(s.warp,0,0);
    // A square tile samples more densely than a face in the 3x2 atlas.
    let grit = 0.5 + p.grain;
    let freq = min(158.0, f32(p.size) * 0.17) * grit;
    let grain = rock_noise(q, freq) * grit;
    let chips = rock_noise(q, 32.0 * grit);
    let wash = rock_noise(warped, 7.0);
    let fine = rock_noise(q, freq * 2.16) * grit;
    let dust = rock_noise(q + vec3f(5.6,s.warp,0), 2.98) + 0.44*wash + 0.21*chips + 0.14*grain;
    var shade = 0.96 + 0.115*s.macro_noise + 0.11*wash + 0.078*chips + 0.1*grain + 0.075*fine;
    var cavity = s.pit * 0.47 + p.scars * saturate((-chips - 0.36) * 3.2);
    var inclusion = 0.0;
    var relief = 0.0;
    var gloss = 0.0;
    var metal = 0.0;
    let strength = 2.0 * p.coverage;
    switch p.pattern {
        case 12u: { // Marble
            let seams = rock_noise(warped, 2.06) + s.warp*0.89 + wash*0.17 + chips*0.047;
            inclusion = 0.33*rock_edge(seams,3.0) + 0.49*rock_edge(seams,22.0)
                      + 0.4*rock_edge(seams + wash*0.29,34.0);
            shade = 0.95 + 0.073*wash + 0.035*chips + 0.038*grain + 0.065*s.macro_noise;
            shade += 0.057*grain + 0.041*fine;
            relief = -0.047 * inclusion * strength;
        }
        case 13u: { // Granite
            let fleck = 0.27*chips + 0.88*grain + 0.56*fine;
            let feldspar = saturate((fleck - 0.13 + 0.24*wash) * 3.1);
            let mica = saturate((-fleck - 0.41 - 0.16*s.macro_noise) * 4.8);
            inclusion = 0.49*feldspar + 0.19*saturate(dust + 0.1);
            shade *= 1.0 - mica*0.4;
            gloss = 0.18*feldspar + 0.23*mica;
            relief = 0.019*feldspar - 0.021*mica;
        }
        case 14u: { // Clasts
            let coarse_cells = rock_cells(vec3f(q.x + s.warp*0.53, q.y*1.51 + chips*0.006, q.z + wash*0.017), 3.9);
            let fine_cells = rock_cells(vec3f(warped.x,q.y*1.19,q.z), 11.6);
            let clast = select(fine_cells*0.76, coarse_cells, coarse_cells > 0.04);
            let pebble = saturate((clast + chips*0.115 - 0.1) * 8.0);
            let kind = rock_noise(q + vec3f(1.32,0,0), 4.78) + 0.22*wash;
            inclusion = pebble * saturate(0.22 + kind*1.26);
            shade *= 1.0 - pebble*saturate(0.27 - kind*1.6)*0.53;
            relief = clast*0.22;
            cavity += saturate(1.0 - abs(clast - 0.08)*14.0)*0.27;
        }
        case 15u, 16u: { // Iron and strata share bedding in paintStone.
            let line = s.bed + 0.011*wash + 0.004*chips + 0.002*grain;
            let lamina = rock_noise(vec3f(0.73,line,2.72),32.0);
            let thin = rock_noise(vec3f(0.4,line,3.57),92.0);
            let ribbon = 0.6*s.band + 0.39*lamina + 0.21*thin;
            inclusion = saturate(0.23 + ribbon + 0.11*dust)*0.56;
            shade += strength*(0.11*ribbon + 0.085*thin - 0.09*s.lip);
            relief = strength*(0.045*ribbon + 0.027*thin - 0.083*s.lip);
            gloss = 0.075 * inclusion * strength;
            if p.pattern == 15u {
                // Red oxide accumulates along broken, exposed layers.
                inclusion = saturate(0.68*inclusion + 0.18*dust + 0.12*wash + 0.08);
            }
            if p.pattern == 16u {
                // Thin mineral seams run along the bedding planes.
                let line_uv = uv.y + 0.039 + 0.016*s.warp + 0.003*wash + 0.001*chips;
                let slit = rock_edge(fract(line_uv*round(8.0/p.groove_scale) + 0.5)-0.5, 43.0);
                let seam = slit*p.cracks*saturate(0.33 + wash + 0.51*grain);
                inclusion += seam;
                relief -= seam*0.18;
                shade += seam;
            }
        }
        case 17u: { // Ore extends the quartz vein with metallic grains.
            let vein = dot(q,vec3f(0.87,-0.49,0.38)) + s.warp*1.46 + wash*0.046 + chips*0.014;
            inclusion = saturate(0.23 + wash*0.39 + grain*0.18) + 0.42*rock_edge(vein,6.0);
            metal = smoothstep(0.3,0.58,inclusion*strength);
            gloss = 0.32*metal;
            relief = 0.137*metal;
            shade = mix(1.0,shade,0.64);
        }
        default: { // Weathered matrix
            inclusion = saturate(s.macro_noise + wash*0.66 + 0.14)*0.58;
            // In a heavily broken surface, smaller fractures join the
            // plane cuts. Follow the same warped tile in every channel.
            if p.cracks > 0.5 {
                let count = u32(round(6.0 / p.groove_scale));
                let at = uv + vec2f(s.warp,0.37*wash)*0.074 + vec2f(chips,grain)*0.003;
                let distance = cells(at, count, count);
                let joints = (1.0 - smoothstep(0.0,0.07,distance))
                    * smoothstep(0.5,1.0,p.cracks) * saturate(0.68 + wash*0.88 + 0.36*grain);
                cavity += 0.65*joints;
                relief -= 0.054*joints;
                shade *= 1.0 - 0.24*joints;
            }
        }
    }

    let colony = 0.64*rock_noise(q + vec3f(4,0,0),4.9) + 0.39*chips + 0.33*grain + 0.29*fine
        + 0.28*rock_noise(q + vec3f(0.2,0.45,0.1),14.7) + 0.08*q.y;
    let bloom = saturate((colony - 0.24)*7.0)*p.lichen;
    let rim = saturate(1.0 - abs(colony - 0.38)*11.0)*bloom;
    let stain = saturate(dust + 0.05 + 0.39*s.cut - 0.19*q.y);
    let occlusion = saturate(p.weathering*(0.29*s.cut + 0.63*s.crack + 0.19*s.lip + 0.52*cavity));
    let height_grain = select(1.0, 1.94, p.pattern == 16u || p.pattern == 17u);
    let h = 0.55 + p.weathering*(relief + (grain*0.031 + fine*0.017 + chips*0.042 + wash*0.044)*height_grain
          - 0.14*s.cut - 0.16*s.crack - 0.23*cavity + 0.075*bloom + 0.04*rim);
    let matrix = mix(p.bark,p.accent,saturate(inclusion*strength));
    let oxide = matrix * (vec3f(1.0) - stain*vec3f(0.057,0.113,0.169));
    let colour = mix(oxide,p.highlight*(0.99 + 0.38*chips + 0.21*fine + 0.5*rim),bloom);
    let srgb = colour * mix(0.96,shade,p.contrast) * (1.0 - occlusion*0.73);
    let rough = clamp(p.roughness - gloss + grain*0.095 + 0.18*bloom + 0.22*cavity,0.12,1.0);
    return Texel(vec4f(saturate(srgb),1.0),vec3f(1.0-occlusion,rough,metal*(1.0-bloom)),saturate(h)*p.ridges);
}

// Close both axes of the tile. Only the borders need more than one
// evaluation. Blend height before the shared normal and occlusion passes.
fn paint_rock(uv:vec2f) -> Texel {
    let weight = smoothstep(vec2f(0.88),vec2f(1.0),uv);
    let steps = select(vec2u(1u),vec2u(2u),weight > vec2f(0.0));
    var result: Texel;
    for (var y = 0u; y < steps.y; y++) {
        for (var x = 0u; x < steps.x; x++) {
            let at = vec2u(x,y);
            let w = select(vec2f(1.0)-weight,weight,at != vec2u(0u));
            let value = rock_face(uv - vec2f(at));
            result.albedo += value.albedo * (w.x*w.y);
            result.orm += value.orm * (w.x*w.y);
            result.height += value.height * (w.x*w.y);
        }
    }
    return result;
}
