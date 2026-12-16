struct Sample {
    @builtin(position) position: vec4f,
    @location(0) normal: vec3f,
    @location(1) tint: vec3f,
    @location(2) uv: vec2f,
    @location(3) tangent: vec4f,
}

@vertex fn vertex(@location(0) p: vec3f, @location(1) n: vec3f,
    @location(2) uv: vec2f, @location(3) tangent: vec4f, @location(4) color: vec4f,
    @location(5) right: vec4f, @location(6) up: vec4f, @location(7) back: vec4f,
    @location(8) sphere: vec4f) -> Sample {
    let offset = (p - sphere.xyz) / sphere.w;
    let clip = vec4f(dot(right.xyz,offset),dot(up.xyz,offset),0.5-0.5*dot(back.xyz,offset),1.);
    return Sample(clip,n,color.rgb,uv,tangent);
}

// The part's material, as `bake.rs` describes it.
const DOUBLE_SIDED: u32 = 1u;
const NORMAL_MAP: u32 = 2u;
const TWO_COMPONENT: u32 = 4u;
struct Shading { cutoff: f32, flags: u32 }

@group(0) @binding(0) var albedo: texture_2d<f32>;
@group(0) @binding(1) var filtered: sampler;
@group(0) @binding(2) var normal_map: texture_2d<f32>;
@group(0) @binding(3) var<uniform> shading: Shading;

struct Output {
    @location(0) colour: vec4f,
    @location(1) normal: vec4f,
}

// The object-space normal, decoded as Bevy's `apply_normal_mapping` does
// with mikktspace tangents: N and T are used unnormalised, and on the back
// of a double-sided surface the whole tangent-space normal is negated.
fn mapped_normal(s: Sample, encoded: vec3f, back_face: bool) -> vec3f {
    var nt = encoded * 2. - 1.;
    if (shading.flags & TWO_COMPONENT) != 0u {
        nt = vec3f(encoded.rg * 2. - 1., 0.);
        nt.z = sqrt(1. - nt.x * nt.x - nt.y * nt.y);
    }
    if back_face {nt = -nt;}
    let b = s.tangent.w * cross(s.normal, s.tangent.xyz);
    return normalize(nt.x * s.tangent.xyz + nt.y * b + nt.z * s.normal);
}

@fragment fn fragment(s:Sample,@builtin(front_facing) front:bool) -> Output {
    let color = textureSample(albedo,filtered,s.uv);
    let encoded = textureSample(normal_map,filtered,s.uv).rgb;
    if color.a < shading.cutoff {discard;}
    let back_face = !front && (shading.flags & DOUBLE_SIDED) != 0u;
    var n = normalize(select(s.normal,-s.normal,back_face));
    if (shading.flags & NORMAL_MAP) != 0u {
        n = mapped_normal(s, encoded, back_face);
    }
    return Output(vec4f(color.rgb*s.tint,1.),vec4f(n*0.5+0.5,1.-s.position.z));
}
