// Lights an impostor texel that stands for many small surfaces facing
// different ways, such as the leaves and twigs of a far tree.
//
// An impostor stores, for each texel, the average of the normals of the
// surfaces it covers. Where those surfaces agree, the average is a unit
// vector; where they disagree, it is shorter. Lighting the average as if it
// were one smooth surface makes spread-out surfaces too bright where the
// light is in front of them and too dark where it is behind them. The
// functions here light the whole spread instead: they return about what
// Bevy's standard lighting would give, averaged over the surfaces.
//
// Light a texel in two steps: `spread_surface` once, with everything that
// doesn't depend on the light, then `spread_light` for each directional
// light and `spread_ambient` for ambient light. Add the results, each
// times its light's colour.
//
// The spread is taken to be even over a cone of directions around the
// average, as wide as the stored length says: a length of 1 is a single
// direction, and a length of one half is every direction facing the
// average. With a length of 1 the result is Bevy's standard lighting for
// a directional light, or for ambient light, to within rounding.
//
// Where it is weak:
//
// - **Metals.** A spread of shiny metal reflects a pattern of sharp
//   highlights; the functions give one blurred highlight instead, which can
//   be off by a third of a fully lit white surface's brightness.
// - **Sharp highlights at grazing angles.** On smooth materials (roughness
//   below about 0.5), a light and a viewer both near the edge of the spread
//   can catch a mirror-like glint from a few surfaces, which the functions
//   miss or blur. Polished objects show this most.
// - **Light from behind the surfaces.** Little light then reaches the
//   viewer, and for a widely spread texel the functions can give from half
//   to twice that little. Next to a sunlit texel it is a small error in
//   brightness, but a large one in proportion.
// - **A cone reaching past the viewer's horizon.** A wide cone, or one
//   tilted from the viewer, includes directions the viewer couldn't see,
//   and they are lit like the rest. An atlas's average is taken over the
//   surfaces its own camera saw, so cutting them off would count the
//   viewer's horizon twice; the functions don't.
//
// Matte, non-metal materials, as most foliage, bark, stone and fungi are,
// are where it is accurate. The functions use no loops and read no
// textures.
//
// An atlas that stores normals in 8 bits per axis shortens unit normals a
// little; pass such lengths through `stored_length` before lighting, or
// smooth surfaces lose their highlights.

/// How a surface reflects light: Bevy's `StandardMaterial` settings of the
/// same names. `base_color` is linear; the others run from 0 to 1.
struct SpreadMaterial {
    base_color: vec3<f32>,
    perceptual_roughness: f32,
    reflectance: f32,
    metallic: f32,
}

/// A texel's surfaces as one viewer sees them, ready to be lit by any
/// number of lights: make it with `spread_surface`, pass it to
/// `spread_light` and `spread_ambient`, and don't change its fields.
struct SpreadSurface {
    /// The average normal, unit length: the axis of the cone.
    direction: vec3<f32>,
    /// From the surface towards the viewer.
    to_viewer: vec3<f32>,
    /// The cone of the surfaces' directions.
    cone: Cone,
    /// The average squared cosine between the cone's directions and its
    /// axis.
    second: f32,
    /// Half the width of the even spread of cosines to the viewer that has
    /// the cone's variance.
    view_half_width: f32,
    /// The cosine between the axis and the viewer, as Bevy clamps it.
    NdotV: f32,
    perceptual_roughness: f32,
    roughness: f32,
    /// The highlight's roughness widened by the spread.
    wide: f32,
    /// The perceptual roughness that `wide` corresponds to.
    wide_perceptual: f32,
    /// How far the surfaces that reflect a highlight lie from the axis
    /// towards the half vector, from 0 to 1.
    share: f32,
    diffuse_color: vec3<f32>,
    f0: vec3<f32>,
    f90: f32,
}

/// Prepares a texel to be lit, for one viewer.
///
/// - `direction` is the average normal made unit length, and `mean_length`
///   the length it had before (0 to 1; larger values count as 1).
/// - `to_viewer` is a unit vector from the surface towards the viewer, in
///   the same space as `direction`.
fn spread_surface(
    direction: vec3<f32>,
    mean_length: f32,
    to_viewer: vec3<f32>,
    material: SpreadMaterial,
) -> SpreadSurface {
    var out: SpreadSurface;
    out.direction = direction;
    out.to_viewer = to_viewer;
    out.cone = make_cone(clamp(mean_length, 0.0, 1.0));
    let c = out.cone.edge;
    out.second = (1.0 + c + c * c) / 3.0;

    // The cosines to the viewer, spread evenly over an interval with the
    // cone's mean and variance.
    let t_view = dot(out.direction, to_viewer);
    out.view_half_width = sqrt(3.0 * spread_variance(t_view, out.cone.length, out.second));
    out.NdotV = max(t_view, 0.0001);

    // The material, as Bevy derives it. The highlight is widened by the
    // variance of the surfaces' tilt from the axis: in GGX's units the
    // spread adds twice that variance to the squared roughness.
    let tilt = (1.0 - c) * (2.0 + c) / 3.0;
    out.perceptual_roughness = material.perceptual_roughness;
    out.roughness = perceptual_to_roughness(material.perceptual_roughness);
    out.wide = sqrt(min(out.roughness * out.roughness + 2.0 * tilt, 1.0));
    out.wide_perceptual = material.perceptual_roughness + sqrt(out.wide) - sqrt(out.roughness);
    out.share = select(0.0, 2.0 * tilt / (2.0 * tilt + out.roughness * out.roughness), tilt > 0.0);
    out.diffuse_color = material.base_color * (1.0 - material.metallic);
    out.f0 = mix(vec3<f32>(0.16 * material.reflectance * material.reflectance), material.base_color, material.metallic);
    out.f90 = saturate(dot(out.f0, vec3<f32>(50.0 * 0.33)));
    return out;
}

/// The light reflected towards the viewer by `surface` lit by one
/// directional light of unit colour and brightness, before exposure:
/// multiply by the light's colour (Bevy's `color` times `illuminance`), its
/// shadow and the view's exposure. `to_light` is a unit vector from the
/// surface towards the light.
///
/// Each surface is lit only on the side its normal shows, as Bevy lights
/// it: light from behind a surface doesn't pass through. With a length of
/// 1 this is Bevy's `directional_light` for an ordinary `StandardMaterial`
/// (no clearcoat, anisotropy or transmission, white specular tint) without
/// Bevy's DFG lookup table, which is off unless the `dfg_lut` feature is
/// on.
fn spread_light(surface: SpreadSurface, to_light: vec3<f32>) -> vec3<f32> {
    let direction = surface.direction;
    let to_viewer = surface.to_viewer;
    let cone = surface.cone;
    let h = normalize(to_light + to_viewer);
    let LdotH = saturate(dot(to_light, h));
    let t_light = dot(direction, to_light);
    let t_view = dot(direction, to_viewer);

    // Diffuse: the cosine with the light averaged over the cone, times
    // Bevy's Burley term averaged over the cone's cosines to the light and
    // to the viewer.
    let lit = cone_cosine(t_light, cone);
    let boost = 2.0 * surface.roughness * LdotH * LdotH - 0.5;
    let light_side = 1.0 + boost * light_grazing(t_light, cone.length, surface.second);
    // The cosines to the viewer of the surfaces the light reaches: their
    // mean, weighted by how much light each gets.
    let first = t_view * t_light;
    let product = surface.second * first + 0.5 * (1.0 - surface.second) * (dot(to_light, to_viewer) - first);
    let unlit = lit - cone.length * t_light;
    let view_mean = (product + cone.length * t_view * unlit) / max(lit, 1e-6);
    let view_side = 1.0 + boost * view_grazing(view_mean, surface.view_half_width);
    let diffuse = surface.diffuse_color * (light_side * view_side * (1.0 / PI)) * lit;

    // Specular: the surfaces that reflect the light towards the viewer are
    // those in the cone whose own highlight reaches the half vector. Taking
    // both spreads as Gaussian in angle, they centre a share of the way
    // from the axis towards the half vector, never outside the cone. Their
    // highlight's visibility and cosine are taken there; its shape is the
    // widened one around the axis.
    let c = cone.edge;
    var facing = normalize(mix(direction, h, surface.share));
    if dot(facing, direction) < c {
        let aside = h - direction * dot(direction, h);
        let aside_length = length(aside);
        let sideways = select(vec3<f32>(0.0), aside / aside_length, aside_length > 1e-6);
        facing = direction * c + sideways * sqrt(max(1.0 - c * c, 0.0));
    }
    let facing_NdotV = max(dot(facing, to_viewer), 0.0001);
    let facing_NdotL = saturate(dot(facing, to_light));
    let D = D_GGX(surface.wide, saturate(dot(direction, h)));
    let V = V_SmithGGXCorrelated(surface.wide, facing_NdotV, facing_NdotL);
    let F = F_Schlick(surface.f0, surface.f90, LdotH);
    let f_ab = F_AB(surface.wide_perceptual, facing_NdotV);
    let specular = (D * V) * F * (1.0 + surface.f0 * (1.0 / (f_ab.x + f_ab.y) - 1.0)) * facing_NdotL;

    return diffuse + specular;
}

/// The light reflected towards the viewer by `surface` under Bevy's ambient
/// light of unit colour, before exposure: multiply by the ambient light's
/// colour times its brightness, the surface's occlusion and the view's
/// exposure.
///
/// Bevy's ambient light reaches a surface equally from every direction, so
/// the spread changes only how much of it is reflected at grazing angles;
/// this averages that over the surfaces the viewer sees. With a length of
/// 1 it is Bevy's `ambient_light` for an ordinary `StandardMaterial`.
fn spread_ambient(surface: SpreadSurface) -> vec3<f32> {
    let rough_ab = F_AB(1.0, surface.NdotV);
    let diffuse = surface.diffuse_color * rough_ab.x + rough_ab.y;
    let f_ab = seen_f_ab(surface);
    let specular = (surface.f0 * f_ab.x + f_ab.y) * surface.f90;
    return diffuse + specular;
}

/// Bevy's `F_AB` for `surface`'s roughness, averaged over the cosines to
/// the viewer of the surfaces the viewer sees: spread evenly over the
/// interval with the cone's mean and variance, cut at 0 and 1. When the
/// interval is narrow, as at a length of 1, it is `F_AB` at the axis.
fn seen_f_ab(surface: SpreadSurface) -> vec2<f32> {
    let mean = surface.cone.length * dot(surface.direction, surface.to_viewer);
    let low = clamp(mean - surface.view_half_width, 0.0001, 1.0);
    let high = clamp(mean + surface.view_half_width, 0.0001, 1.0);
    if high - low <= 1e-3 {
        return F_AB(surface.perceptual_roughness, surface.NdotV);
    }
    // The midpoints of four equal parts of the interval.
    var sum = vec2<f32>(0.0);
    for (var k = 0; k < 4; k++) {
        let x = mix(low, high, (f32(k) + 0.5) * 0.25);
        sum += F_AB(surface.perceptual_roughness, x);
    }
    return sum * 0.25;
}

/// The length to light a texel with, from the length `raw` of its average
/// normal as read from an atlas that stores normals in 8 bits per axis
/// (packed as `n * 0.5 + 0.5`).
///
/// Rounding to 8 bits moves a vector's length by up to √3 / 255, about
/// 0.007, so a unit normal can read as 0.994. Lit as it reads, a single
/// smooth surface would count as slightly spread, and on smooth materials
/// that spread is enough to blur a sharp highlight away. This adds the
/// largest rounding error back, so every unit normal reads as 1; other
/// lengths come out at most 0.014 long, which changes their lighting very
/// little.
fn stored_length(raw: f32) -> f32 {
    return min(raw + sqrt(3.0) / 255.0, 1.0);
}

/// An even cone of directions, given by the length of their average.
struct Cone {
    /// The length of the directions' average, 0 to 1.
    length: f32,
    /// The cosine of the cone's half-angle, `2 length - 1`.
    edge: f32,
    /// The squared sine of the half-angle.
    sin2: f32,
    /// The cotangent of the half-angle of this cone, or of the cone
    /// opposite it when this one is wider than a hemisphere.
    cot: f32,
}

/// The cone whose directions' average has length `r` (0 to 1).
fn make_cone(r: f32) -> Cone {
    let c = 2.0 * r - 1.0;
    let s2 = max(4.0 * r * (1.0 - r), 0.0);
    return Cone(r, c, s2, abs(c) * inverseSqrt(max(s2, 1e-12)));
}

/// The cosine with a direction `w`, counted as 0 where negative, averaged
/// over `cone`, where `t` is the cosine between the cone's axis and `w`.
///
/// The average is exact: it is the light a surface facing `w` gets from an
/// evenly bright disc in the sky the size of the cone (Snyder, 1996),
/// divided by the cone's solid angle; a cone wider than a hemisphere is
/// the whole sky less the cone opposite it.
fn cone_cosine(t: f32, cone: Cone) -> f32 {
    let r = cone.length;
    let s2 = cone.sin2;
    let wider = cone.edge < 0.0;
    // Work with the cone that is at most a hemisphere.
    let u = select(t, -t, wider);
    let x = cone.cot;
    let sin_u = sqrt(max(1.0 - u * u, 1e-12));
    let y = clamp(-x * u / sin_u, -1.0, 1.0);
    let crossing = sin_u * sqrt(1.0 - y * y);
    // The disc partly below the horizon, wholly above it, or wholly below.
    let partial = max((u * acos(y) - x * crossing) * s2 + atan2(crossing, x), 0.0);
    let whole = PI * s2 * max(u, 0.0);
    let small = select(partial, whole, u * u >= s2);
    let integral = select(small, PI - small, wider);
    // Wholly above the horizon the average is `r t`; computing it so avoids
    // dividing by the vanishing solid angle of a narrow cone.
    let above = !wider && t * t >= s2;
    return select(integral / (4.0 * PI * max(1.0 - r, 1e-12)), r * max(t, 0.0), above);
}

/// The variance of a cone's cosines to a direction at cosine `t` to its
/// axis, for a cone of length `r` whose cosines to its own axis have mean
/// square `second`.
fn spread_variance(t: f32, r: f32, second: f32) -> f32 {
    let mean = r * t;
    return max(t * t * second + (1.0 - t * t) * 0.5 * (1.0 - second) - mean * mean, 0.0);
}

/// Burley's grazing term `(1 - x)^5` on the light side, averaged over a
/// cone's cosines `x` to the light, weighted by the light each direction
/// gets. The cosines are taken as spread evenly over the interval with the
/// cone's mean and variance; `t` is the cosine between the cone's axis and
/// the light.
fn light_grazing(t: f32, r: f32, second: f32) -> f32 {
    let mean = r * t;
    let half = sqrt(3.0 * spread_variance(t, r, second));
    let low = clamp(mean - half, 0.0, 1.0);
    let high = clamp(mean + half, 0.0, 1.0);
    // The integrals of (1 - x)^5 x and of x over the lit part.
    let weighted = grazing_moment(high) - grazing_moment(low);
    let spread = weighted / max(0.5 * (high * high - low * low), 1e-12);
    let one = pow(1.0 - clamp(mean, 0.0, 1.0), 5.0);
    return select(one, spread, high - low > 1e-3);
}

/// An antiderivative of `(1 - x)^5 x`.
fn grazing_moment(x: f32) -> f32 {
    let w = 1.0 - x;
    let w6 = w * w * w * w * w * w;
    return w6 * (w / 7.0 - 1.0 / 6.0);
}

/// Burley's grazing term `(1 - y)^5` on the viewer's side, averaged over
/// cosines `y` to the viewer spread evenly over the interval of half-width
/// `half` around `mean`, as Bevy clamps them.
fn view_grazing(mean: f32, half: f32) -> f32 {
    let low = clamp(mean - half, 0.0001, 1.0);
    let high = clamp(mean + half, 0.0001, 1.0);
    let a = 1.0 - low;
    let b = 1.0 - high;
    let a3 = a * a * a;
    let b3 = b * b * b;
    let spread = (a3 * a3 - b3 * b3) / max(6.0 * (high - low), 1e-12);
    let one = pow(1.0 - clamp(mean, 0.0001, 1.0), 5.0);
    return select(one, spread, high - low > 1e-3);
}

const PI: f32 = 3.141592653589793;

// Bevy's standard lighting terms, copied from `bevy_pbr`'s
// `pbr_lighting.wesl` so that a length of 1 gives Bevy's result. The
// procgena_impostor_bevy tests compare them with Bevy's own.

/// Bevy's `perceptualRoughnessToRoughness`.
fn perceptual_to_roughness(perceptual: f32) -> f32 {
    let clamped = clamp(perceptual, 0.089, 1.0);
    return clamped * clamped;
}

/// Bevy's `D_GGX`.
fn D_GGX(roughness: f32, NdotH: f32) -> f32 {
    let one_minus_squared = 1.0 - NdotH * NdotH;
    let a = NdotH * roughness;
    let k = roughness / (one_minus_squared + a * a);
    return k * k * (1.0 / PI);
}

/// Bevy's `V_SmithGGXCorrelated`.
fn V_SmithGGXCorrelated(roughness: f32, NdotV: f32, NdotL: f32) -> f32 {
    let a2 = roughness * roughness;
    let lambda_v = NdotL * sqrt((NdotV - a2 * NdotV) * NdotV + a2);
    let lambda_l = NdotV * sqrt((NdotL - a2 * NdotL) * NdotL + a2);
    return 0.5 / (lambda_v + lambda_l);
}

/// Bevy's `F_Schlick_vec`.
fn F_Schlick(f0: vec3<f32>, f90: f32, VdotH: f32) -> vec3<f32> {
    return f0 + (f90 - f0) * pow(1.0 - VdotH, 5.0);
}

/// Bevy's `F_AB` without the DFG lookup table.
fn F_AB(perceptual_roughness: f32, NdotV: f32) -> vec2<f32> {
    let c0 = vec4<f32>(-1.0, -0.0275, -0.572, 0.022);
    let c1 = vec4<f32>(1.0, 0.0425, 1.04, -0.04);
    let r = perceptual_roughness * c0 + c1;
    let a004 = min(r.x * r.x, exp2(-9.28 * NdotV)) * r.x + r.y;
    return max(vec2<f32>(-1.04, 1.04) * a004 + r.zw, vec2<f32>(0.00005));
}
