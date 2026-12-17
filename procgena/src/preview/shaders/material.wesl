// A mesh surface's colour and fine normal, shared by the mesh pass and the
// impostor bake.

import package::camera::camera;
import package::cap_hash::hash3;
import package::maps::{bark_detail, leaf, leaf_detail, repeat_sampler, secondary, surface};

struct Varyings {
    @builtin(position) clip: vec4f,
    @location(0) p: vec3f,
    @location(1) normal: vec3f,
    @location(2) colour: vec3f,
    @location(3) bary: vec3f,
    @interpolate(flat)
    @location(4) part: u32,
    @interpolate(flat)
    @location(5) material: u32,
    @location(6) uv: vec2f,
    @location(7) local: vec3f,
    @location(8) @interpolate(flat) fade: f32,
}

fn cutout(material: u32, uv: vec2f) -> vec3f {
    let dx = dpdx(uv);
    let dy = dpdy(uv);
    if material == 2u {
        let sample = textureSampleGrad(leaf, repeat_sampler, uv, dx, dy);
        if sample.a < camera.selection.x {
            discard;
        }
        return sample.rgb;
    }
    return vec3f(1);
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

/// Returns how much of the pattern colour shows at `p`, a position in the
/// mesh's coordinates, from 0 to 1. Using mesh coordinates keeps the
/// pattern fixed to the mushroom as it moves.
fn pattern_cover(p: vec3<f32>) -> f32 {
    let q = p * camera.pattern.y;
    switch u32(camera.pattern.x) {
        case 1u { return step(0.88, hash3(floor(q * 4.0)).x); }
        case 2u {
            let d = voronoi(q);
            return 1.0 - smoothstep(0.02, 0.06, d.y - d.x);
        }
        case 3u { return 1.0 - smoothstep(0.24, 0.3, voronoi(q).x); }
        default { return 0.0; }
    }
}

fn projected(map: texture_2d<f32>, p: vec3f, n: vec3f, size: f32) -> vec3f {
    let w = pow(abs(n), vec3f(4));
    let uvw = p / max(size, 0.0001);
    return (textureSampleLevel(map, repeat_sampler, uvw.zy, 0.0).rgb * w.x
            + textureSampleLevel(map, repeat_sampler, uvw.xz, 0.0).rgb * w.y
            + textureSampleLevel(map, repeat_sampler, uvw.xy, 0.0).rgb * w.z)
        / max(w.x + w.y + w.z, 0.001);
}

// Generated maps pack tangent normal XY, roughness and occlusion. Build
// the frame after instancing so it also works on mirrored leaf charts.
struct Finish { n: vec3f, rough: f32, ao: f32 }
fn finish(v: Varyings, n: vec3f) -> Finish {
    let dx = dpdx(v.p);
    let dy = dpdy(v.p);
    let du = dpdx(v.uv);
    let dv = dpdy(v.uv);
    if camera.surface.x >= 0.0 {
        return Finish(n, camera.surface.z, 1.0);
    }
    var detail = vec4f(0);
    if v.material == 2u {
        detail = textureSampleGrad(leaf_detail,repeat_sampler,v.uv,du,dv);
    } else {
        detail = textureSampleGrad(bark_detail,repeat_sampler,v.uv,du,dv);
    }
    let a = cross(dy,n);
    let b = cross(n,dx);
    let t = a * du.x + b * dv.x;
    let h = a * du.y + b * dv.y;
    let scale = inverseSqrt(max(max(dot(t,t),dot(h,h)),1e-24));
    let xy = detail.xy*2.0-1.0;
    let z = sqrt(max(0.01,1.0-dot(xy,xy)));
    return Finish(normalize(n*z + scale*(t*xy.x+h*xy.y)),detail.z,detail.w);
}

fn pigment(v: Varyings, n: vec3f) -> vec3f {
    let dx = dpdx(v.uv);
    let dy = dpdy(v.uv);
    var texture = cutout(v.material, v.uv);
    if v.material == 1u {
        texture = textureSampleGrad(surface, repeat_sampler, v.uv, dx, dy).rgb;
    }
    if v.material == 3u {
        texture = textureSampleLevel(secondary, repeat_sampler, v.uv, 0.0).rgb;
    }
    var albedo = v.colour * texture;
    if v.material == 4u && camera.pattern.x > 0.0 {
        albedo = mix(
                albedo,
                camera.pattern_colour.rgb,
                pattern_cover(v.local) * camera.pattern_colour.a,
            );
    }
    if v.material == 5u && camera.pattern.z > 0.0 {
        albedo *= 1.0
            - camera.pattern.w * pow(abs(sin(v.uv.x * 3.14159265 * camera.pattern.z)), 6.0);
    }
    if v.material == 6u {
        albedo = projected(surface, v.local, n, camera.surface.x);
    }
    if v.material == 7u {
        albedo = clamp(
                albedo * projected(secondary, v.local, n, camera.surface.y)
                / max(camera.stem.xyz, vec3f(0.0001)),
                vec3f(0),
                vec3f(1),
            );
    }
    if v.material == 8u {
        albedo *= projected(surface, v.local, n, camera.surface.x);
    }
    return albedo;
}
