// Draw a part of the game mesh into each view of an impostor's first
// level: its colour, its normal and depth, and its material, written with
// the impostor baker's drawing functions.
import package::impostor::drawing::{detail_texel, material_texel, view_clip, view_height};
import constants::{DOUBLE_SIDED, NORMAL_MAP, ORM_MAP, TWO_COMPONENT};

struct Sample {
    @builtin(position) position: vec4f,
    @location(0) normal: vec3f,
    @location(1) tint: vec3f,
    @location(2) uv: vec2f,
    @location(3) tangent: vec4f,
}

// The part's material, as `bake.rs` describes it: the alpha cut-off, the
// flags, the margin by which each view's frame exceeds the sphere, then
// the material's roughness, metallic and reflectance, which the ORM map
// scales where there is one.
struct Part {
    cutoff: f32,
    flags: u32,
    margin: f32,
    roughness: f32,
    metallic: f32,
    reflectance: f32,
}

@group(0) @binding(0) var albedo: texture_2d<f32>;
@group(0) @binding(1) var albedo_sampler: sampler;
@group(0) @binding(2) var normal_map: texture_2d<f32>;
@group(0) @binding(3) var normal_sampler: sampler;
@group(0) @binding(4) var orm_map: texture_2d<f32>;
@group(0) @binding(5) var orm_sampler: sampler;
@group(0) @binding(6) var<uniform> part: Part;
// The measured sphere: its centre, then its radius.
@group(0) @binding(7) var<uniform> sphere: vec4f;

@vertex fn vertex(@location(0) p: vec3f, @location(1) n: vec3f,
    @location(2) uv: vec2f, @location(3) tangent: vec4f, @location(4) color: vec4f,
    @location(5) right: vec4f, @location(6) up: vec4f, @location(7) back: vec4f) -> Sample {
    let basis = mat3x3f(right.xyz, up.xyz, back.xyz);
    let clip = view_clip(p, sphere.xyz, sphere.w * part.margin, basis);
    return Sample(clip, n, color.rgb, uv, tangent);
}

struct Output {
    @location(0) colour: vec4f,
    @location(1) detail: vec4f,
    @location(2) material: vec4f,
}

// The object-space normal, decoded as Bevy's `apply_normal_mapping` does
// with mikktspace tangents: N and T are used unnormalised, and on the back
// of a double-sided surface the whole tangent-space normal is negated.
// Unlike Bevy, a two-component normal longer than 1 gets a zero Z rather
// than NaN.
fn mapped_normal(s: Sample, encoded: vec3f, back_face: bool) -> vec3f {
    var nt = encoded * 2. - 1.;
    if (part.flags & TWO_COMPONENT) != 0u {
        nt = vec3f(encoded.rg * 2. - 1., 0.);
        nt.z = sqrt(max(0., 1. - nt.x * nt.x - nt.y * nt.y));
    }
    if back_face {nt = -nt;}
    let b = s.tangent.w * cross(s.normal, s.tangent.xyz);
    return normalize(nt.x * s.tangent.xyz + nt.y * b + nt.z * s.normal);
}

@fragment fn fragment(s: Sample, @builtin(front_facing) front: bool) -> Output {
    // Every texture is read before the cut-off, while the derivatives are
    // still defined everywhere.
    let color = textureSample(albedo, albedo_sampler, s.uv);
    let encoded = textureSample(normal_map, normal_sampler, s.uv).rgb;
    let orm = textureSample(orm_map, orm_sampler, s.uv);
    if color.a < part.cutoff {discard;}

    // The normal, as the mesh's material lights it.
    let back_face = !front && (part.flags & DOUBLE_SIDED) != 0u;
    var n = normalize(select(s.normal, -s.normal, back_face));
    if (part.flags & NORMAL_MAP) != 0u {
        n = mapped_normal(s, encoded, back_face);
    }

    // The material, as Bevy's `StandardMaterial` reads it: occlusion from
    // the map's red channel, roughness and metallic scaled by its green
    // and blue.
    var roughness = part.roughness;
    var metallic = part.metallic;
    var occlusion = 1.;
    if (part.flags & ORM_MAP) != 0u {
        occlusion = orm.r;
        roughness *= orm.g;
        metallic *= orm.b;
    }

    return Output(
        vec4f(color.rgb * s.tint, 1.),
        detail_texel(n, view_height(s.position.z)),
        material_texel(roughness, part.reflectance, metallic, occlusion),
    );
}
