// The far canopy: tree crowns baked top-down into tiles, laid over a
// Biome's ground when the specimens are too small to draw one by one.

import package::camera::{camera, magnification, toward_eye};
import package::light::lit;
import package::maps::{leaf, repeat_sampler, secondary};
import package::shading::{Lit, Substance};

// Returns how much the tiles replace the cover drawn one by one at `p`, a
// position in metres, from 0 to 1. Keep in step with `Canopy::fraction`.
fn canopy_share(p: vec3f) -> f32 {
    if camera.lod.y == 0.0 { return 0.0; }

    // The smaller cover is on screen, the more of it the tiles show, except at
    // grazing angles.
    let place = p / camera.entry.w;
    let small = saturate(1.8 - 1.8 * magnification(place) / camera.tile.w);
    let steep = saturate((asin(toward_eye(place).y) - 0.3) / 0.35);
    let share = small * small * (3.0 - 2.0 * small) * steep;

    // Beyond the square with separate cover, there is nothing else to show.
    let beside = abs(p.xz - camera.cover.xy);
    let edge = max(beside.x, beside.y) / max(camera.cover.z, 1e-6);
    return max(share, smoothstep(0.85, 1.0, edge) * camera.cover.w);
}

// Returns the light from the ground at `p`, in metres, with the tiles over it.
// `soil` is the light from the ground alone.
//
// Trilinear sampling merges the 128 m pages into 256 m, 512 m and
// larger groups. Offset the eye ray with the canopy's local height.
fn canopy_light(p: vec3f, soil: Lit) -> Lit {
    let share = canopy_share(p);
    if share == 0.0 { return soil; }
    let place = p / camera.entry.w;
    let eye = toward_eye(place);
    let uv = (p.xz - camera.tile.xy) / camera.tile.z;
    let level = max(log2(camera.tile.w / max(magnification(place), 0.0001)), 0.);
    let a = textureSampleLevel(leaf, repeat_sampler, uv, level);
    let d = textureSampleLevel(secondary, repeat_sampler, uv, level);
    let height = d.a * 64.0 / max(0.15,a.a);
    let offset = eye.xz * height / (camera.tile.z * max(eye.y,0.1));
    let b = textureSampleLevel(leaf, repeat_sampler, uv + offset, level);
    let e = textureSampleLevel(secondary, repeat_sampler, uv + offset, level);
    let albedo = mix(a,b,0.45);
    let surface_data = mix(d,e,0.45) / max(albedo.a, 0.01);
    let n = normalize(surface_data.xyz * 2.0 - 1.0 + vec3f(0,0.001,0));
    // The tiles' colours are already multiplied by how much they cover.
    let crowns = lit(Substance(albedo.rgb / max(albedo.a, 0.01), 0.9, 0.0, 0.0), n, eye, 1.0);
    let below = share * (1.0 - (1.0 - a.a * 0.45) * (1.0 - albedo.a));
    let above = share * albedo.a;
    return Lit(
        vec4f(
            soil.direct.rgb * (1.0 - below) + crowns.direct.rgb * above,
            mix(soil.direct.a, crowns.direct.a, above),
        ),
        vec4f(
            soil.ambient.rgb * (1.0 - below) + crowns.ambient.rgb * above,
            mix(soil.ambient.a, crowns.ambient.a, above),
        ),
    );
}
