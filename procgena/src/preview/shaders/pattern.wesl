// Patterns that mushrooms and stones get from their position on the surface
// instead of from texture coordinates.

import package::cap_hash::hash3;

// How to draw the patterns of one specimen.
struct Pattern {
    // The pattern's colour, and how strongly it shows.
    colour: vec4f,
    // Kind (1 patches, 2 cracks, 3 dots), cells per metre, number of gills and
    // how dark the gaps between them are. Zero kinds and counts draw nothing.
    shape: vec4f,
    // Width in metres of one repeat of the surface and secondary textures.
    sizes: vec2f,
    // The secondary texture's average colour.
    average: vec3f,
}

/// Returns the distances from `p` to the nearest and second-nearest of a
/// set of random points, one per grid cell. Where the two are nearly equal,
/// `p` is on a boundary between cells, which draws cracks.
fn voronoi(p: vec3<f32>) -> vec2<f32> {
    let cell = floor(p);
    var d = vec2<f32>(10.0);
    for(var z = -1; z <= 1; z++) {
        for(var y = -1; y <= 1; y++) {
            for(var x = -1; x <= 1; x++) {
                let c = cell + vec3<f32>(f32(x), f32(y), f32(z));
                let dist = length(c + hash3(c) - p);
                if dist < d.x {
                    d = vec2<f32>(dist, d.x);
                } else if dist < d.y {
                    d.y = dist;
                }
            }
        }
    }
    return d;
}

/// Returns how much of the pattern colour shows at `p`, a position in metres,
/// from 0 to 1. Pass a position that moves with the mushroom, or the pattern
/// slides over it.
fn pattern_cover(own: Pattern, p: vec3<f32>) -> f32 {
    let q = p * own.shape.y;
    switch u32(own.shape.x) {
        case 1u { return step(0.88, hash3(floor(q * 4.0)).x); }
        case 2u {
            let d = voronoi(q);
            return 1.0 - smoothstep(0.02, 0.06, d.y - d.x);
        }
        case 3u { return 1.0 - smoothstep(0.24, 0.3, voronoi(q).x); }
        default { return 0.0; }
    }
}

fn projected(map: texture_2d<f32>, around: sampler, p: vec3f, n: vec3f, size: f32) -> vec3f {
    let w = pow(abs(n), vec3f(4));
    let uvw = p / max(size, 0.0001);
    return (textureSampleLevel(map, around, uvw.zy, 0.0).rgb * w.x
            + textureSampleLevel(map, around, uvw.xz, 0.0).rgb * w.y
            + textureSampleLevel(map, around, uvw.xy, 0.0).rgb * w.z)
        / max(w.x + w.y + w.z, 0.001);
}

// Returns the colour of a surface of the material `kind`, from 4 to 8, whose
// plain colour is `albedo`. Other kinds have no pattern. `p` is a position in
// metres, `n` the normal there and `across` the texture coordinate that runs
// around a mushroom's gills.
fn patterned(
    own: Pattern,
    kind: u32,
    albedo: vec3f,
    p: vec3f,
    n: vec3f,
    across: f32,
    surface: texture_2d<f32>,
    secondary: texture_2d<f32>,
    around: sampler,
) -> vec3f {
    if kind == 4u && own.shape.x > 0.0 {
        return mix(albedo, own.colour.rgb, pattern_cover(own, p) * own.colour.a);
    }
    if kind == 5u && own.shape.z > 0.0 {
        return albedo * (1.0 - own.shape.w * pow(abs(sin(across * 3.14159265 * own.shape.z)), 6.0));
    }
    if kind == 6u {
        return projected(surface, around, p, n, own.sizes.x);
    }
    if kind == 7u {
        let stem = projected(secondary, around, p, n, own.sizes.y);
        return clamp(albedo * stem / max(own.average, vec3f(0.0001)), vec3f(0), vec3f(1));
    }
    if kind == 8u {
        return albedo * projected(surface, around, p, n, own.sizes.x);
    }
    return albedo;
}
