// ProcThreeTree src/rocks/field.js, stoneField. The baked triplanar tile
// needs the interior material field, independent of the specimen silhouette.
import package::flora_paint_common::{p, rand};

struct RockField {
    pos:vec3f, warp:f32, band:f32, bed:f32, macro_noise:f32,
    lip:f32, cut:f32, crack:f32, pit:f32,
}

// Address the original 65536 Mulberry32 draws directly.
fn lattice(cell:vec3i)->f32 {
    let id = cell.x + 157*cell.y + 4751*cell.z;
    return rand(p.seed, u32(id & 65535))*2.0 - 1.0;
}

fn rock_slice(i:vec3i, t:vec2f)->f32 {
    return mix(mix(lattice(i), lattice(i + vec3i(1,0,0)), t.x),
               mix(lattice(i + vec3i(0,1,0)), lattice(i + vec3i(1,1,0)), t.x), t.y);
}

fn rock_noise(pos:vec3f, frequency:f32)->f32 {
    let q = pos * frequency;
    let i = vec3i(floor(q));
    let f = fract(q);
    let t = f*f*(3.0-2.0*f);
    return mix(rock_slice(i, t.xy), rock_slice(i + vec3i(0,0,1), t.xy), t.z);
}

fn rock_field(uv:vec2f)->RockField {
    // Intersect the 3D field with a flat, oblique face. Orthogonal unit
    // vectors keep grains the same size at the centre and rim of the tile.
    let plane = (uv - 0.44) * (3.25 / p.groove_scale);
    let pos = plane.x * vec3f(0.8, 0.0, 0.6) + plane.y * vec3f(-0.168, 0.96, 0.224);

    let broad = rock_noise(pos, 1.54);
    let chip = rock_noise(pos, 4.4);
    let grit = rock_noise(pos, 12.2);
    let warp = broad*0.126 + chip*0.044 + grit*0.015;

    // Skip the phase, twelve pairs of plane draws and two lean draws
    // to recover the joint offsets from the original non-column stone.
    let strike = rand(p.seed, 65536u)*6.28318530718 + 0.63;
    let axis = vec2f(cos(strike), sin(strike));
    let split = rand(p.seed, 65563u)*0.84 - 0.42;
    let secondary = rand(p.seed, 65564u)*0.76 - 0.38;
    let along = dot(pos.xz, axis) + pos.y*0.26 + warp*1.03 - split;
    let across = pos.z*axis.x - pos.x*axis.y - pos.y*0.65 + warp*0.59 - secondary;
    let joint = min(min(abs(along), abs(across)*1.55 + saturate(0.11-along)*0.36),
                    abs(along + 0.72 + 0.09*pos.y)*1.74);
    let damage = p.cracks*saturate(0.56 + 0.93*chip + 0.64*broad + 0.47*grit);
    let shoulder = saturate(1.0 - joint*7.4);
    let cut = damage*shoulder*shoulder;
    let crack = damage*saturate(1.0 - joint*46.0);
    let offset = saturate(0.5 - along*16.0) - 0.5;
    let slab = p.pattern == 15u || p.pattern == 16u;
    let bed = pos.y + pos.x*0.126 + pos.z*0.054
            + warp*select(0.54, 0.26, slab) + offset*p.cracks*0.075;
    let band = rock_noise(vec3f(0.47, bed, 1.93), 7.65);
    // Bedding strengths follow catalog.js for the named lithologies.
    var layers = 0.17;
    switch p.pattern {
        case 12u: { layers = 0.32; }
        case 13u: { layers = 0.04; }
        case 15u: { layers = 0.54; }
        case 16u: { layers = 0.92; }
        default: {}
    }
    let lip = saturate((-band - 0.18)*2.85 + grit*0.24)*layers;
    let pit = saturate((-grit - 0.31)*2.6)*p.scars;
    return RockField(pos, warp, band, bed, broad, lip, cut, crack, pit);
}
