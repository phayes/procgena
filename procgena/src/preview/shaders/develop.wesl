// Turns the light of a scene into the colours of the picture.
import package::camera::camera;

// The light that falls straight onto things, then the light from all around
// them, which their surroundings can block.
@if(multisampled) @group(1) @binding(0) var direct: texture_multisampled_2d<f32>;
@if(multisampled) @group(1) @binding(1) var ambient: texture_multisampled_2d<f32>;
@if(!multisampled) @group(1) @binding(0) var direct: texture_2d<f32>;
@if(!multisampled) @group(1) @binding(1) var ambient: texture_2d<f32>;
@group(1) @binding(2) var occlusions: texture_2d<f32>;

@if(multisampled) const SAMPLES = 4;
@if(!multisampled) const SAMPLES = 1;

@vertex
fn whole_view(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    return vec4f(array<vec2f, 3>(vec2f(-1, -1), vec2f(3, -1), vec2f(-1, 3))[i], 0, 1);
}

// Returns how much of the sky the pixel sees. Averages the 4 by 4 pixels that
// each looked in other directions, but leaves out those that differ too much to
// belong to the same surface.
fn sky_share(at: vec2i) -> f32 {
    let last = vec2i(camera.settings.xy) - 1;
    let own = textureLoad(occlusions, at, 0).r;
    var sum = 0.0;
    var weights = 0.0;
    for (var y = -2; y < 2; y++) {
        for (var x = -2; x < 2; x++) {
            let beside = clamp(at + vec2i(x, y), vec2i(0), last);
            let other = textureLoad(occlusions, beside, 0).r;
            let weight = max(1.0 - 1.6 * abs(other - own), 0.05);
            sum += weight * other;
            weights += weight;
        }
    }
    return sum / weights;
}

// Returns what is left of the light from all around where only `share` of the sky
// is open. `ambient` is as `Lit` stores it. Light that bright things pass on to
// each other makes up for some of it, in their own colour. After Jimenez et al.,
// "Practical Realtime Strategies for Accurate Indirect Occlusion".
fn blocked(ambient: vec4f, share: f32) -> vec3f {
    let brightest = max(max(ambient.r, ambient.g), max(ambient.b, 1e-4));
    let colour = ambient.a * ambient.rgb / brightest;
    let a = 2.0404 * colour - 0.3324;
    let b = -4.7951 * colour + 0.6417;
    let c = 2.7552 * colour + 0.6903;
    return ambient.rgb * max(vec3f(share), ((share * a + b) * share + c) * share);
}

// Compresses light into colours from 0 to 1 the way film does: bright colours
// fade towards white instead of clipping. This is the AgX curve by Troy Sobotka,
// in the approximation by Benjamin Wrensch.
fn film(light: vec3f) -> vec3f {
    let inset = mat3x3f(
        0.842479062253094, 0.0423282422610123, 0.0423756549057051,
        0.0784335999999992, 0.878468636469772, 0.0784336,
        0.0792237451477643, 0.0791661274605434, 0.879142973793104,
    );
    let outset = mat3x3f(
        1.19687900512017, -0.0528968517574562, -0.0529716355144438,
        -0.0980208811401368, 1.15190312990417, -0.0980434501171241,
        -0.0990297440797205, -0.0989611768448433, 1.15107367264116,
    );
    let stops = log2(max(inset * light, vec3f(1e-10)));
    let x = saturate((stops + 12.47393) / 16.5);
    let x2 = x * x;
    let x4 = x2 * x2;
    var c = 15.5 * x4 * x2 - 40.14 * x4 * x + 31.96 * x4 - 6.868 * x2 * x + 0.4298 * x2
        + 0.1191 * x - 0.00232;

    // Add some contrast and colour back.
    c = pow(max(c, vec3f(0)), vec3f(CONTRAST));
    let grey = dot(c, vec3f(0.2126, 0.7152, 0.0722));
    c = grey + SATURATION * (c - grey);
    return pow(saturate(outset * c), vec3f(2.2));
}
const CONTRAST = 1.15;
const SATURATION = 1.3;
const EXPOSURE = 0.85;

@fragment
fn develop(@builtin(position) pixel: vec4f) -> @location(0) vec4f {
    let at = vec2i(pixel.xy);
    var colour = vec3f(0);
    if camera.settings.z != 0.0 {
        for (var i = 0; i < SAMPLES; i++) { colour += textureLoad(direct, at, i).rgb; }
        return vec4f(colour / f32(SAMPLES), 1);
    }

    // Corners of a lens get a little less light.
    let side = (pixel.xy / camera.settings.xy - 0.5) * 2.0;
    let vignette = 1.0 - 0.3 * smoothstep(0.35, 2.0, dot(side, side));
    // The screen and the grid can see the same foliage. Use the more
    // occluded estimate for each light, then account for bounce just once.
    @if(multisampled) let grid = vec2f(1.0);
    @if(!multisampled) let grid = 1.0 - textureLoad(occlusions, at, 0).gb;
    let share = min(pow(sky_share(at), 1.35), grid.x);
    for (var i = 0; i < SAMPLES; i++) {
        let own = blocked(textureLoad(ambient, at, i), share);
        let beam = textureLoad(direct, at, i);
        // Direct light already includes the shadow map (beam.a). Reduce it
        // only by the additional shadow. Zero also protects unlit pixels.
        var keep = 1.0;
        if beam.a > grid.y { keep = grid.y / beam.a; }
        colour += film(EXPOSURE * vignette * (beam.rgb * keep + own));
    }
    return vec4f(colour / f32(SAMPLES), 1);
}
