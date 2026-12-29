// A mesh surface's colour and fine normal, shared by the mesh pass and the
// impostor bake.

import package::camera::camera;
import package::maps::{
    bark_detail, leaf, leaf_detail, repeat_sampler, secondary, secondary_detail, surface,
};
import package::pattern::{Pattern, patterned};

// Values marked `centroid` are read where the triangle covers the pixel. At the pixel's
// centre, a triangle smaller than the pixel can have another part's colour.
struct Varyings {
    @builtin(position) clip: vec4f,
    @location(0) p: vec3f,
    @location(1) @interpolate(perspective, centroid) normal: vec3f,
    @location(2) @interpolate(perspective, centroid) colour: vec3f,
    @location(3) bary: vec3f,
    @interpolate(flat)
    @location(4) part: u32,
    @interpolate(flat)
    @location(5) material: u32,
    @location(6) @interpolate(perspective, centroid) uv: vec2f,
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
    } else if v.material == 3u {
        detail = textureSampleGrad(secondary_detail,repeat_sampler,v.uv,du,dv);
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
        if camera.surface.x < 0.0 {
            // The rings of a plant's cut wood are too fine to read from afar.
            texture = textureSampleGrad(secondary, repeat_sampler, v.uv, dx, dy).rgb;
        } else {
            texture = textureSampleLevel(secondary, repeat_sampler, v.uv, 0.0).rgb;
        }
    }
    // Positions in the mesh's own coordinates keep the pattern fixed to it.
    let own = Pattern(camera.pattern_colour, camera.pattern, camera.surface.xy, camera.stem.xyz);
    return patterned(
        own, v.material, v.colour * texture, v.local, n, v.uv.x, surface, secondary, repeat_sampler,
    );
}
