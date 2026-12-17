// The drawn first level: a colour target (alpha is coverage) and a normal
// and depth target, with one sample per texel or several.

@if(multisampled) @group(0) @binding(1) var drawn_colour: texture_multisampled_2d<f32>;
@if(multisampled) @group(0) @binding(2) var drawn_detail: texture_multisampled_2d<f32>;
@if(!multisampled) @group(0) @binding(1) var drawn_colour: texture_2d<f32>;
@if(!multisampled) @group(0) @binding(2) var drawn_detail: texture_2d<f32>;

// One finished texel: linear colour with coverage in alpha, and the normal
// packed into 0–1 with depth in alpha.
struct Texel { colour: vec4f, detail: vec4f }

// Whether anything was drawn into texel `p`: any sample with alpha above 0.
@if(multisampled)
fn covered(p: vec2i) -> bool {
    for (var s = 0u; s < textureNumSamples(drawn_colour); s++) {
        if textureLoad(drawn_colour, p, i32(s)).a > 0. {return true;}
    }
    return false;
}
@if(!multisampled)
fn covered(p: vec2i) -> bool {
    return textureLoad(drawn_colour, p, 0).a > 0.;
}

// Texel `p` with its samples resolved. Colour, normal and depth average the
// samples weighted by their alpha, and the normal is made unit length;
// alpha is the samples' mean alpha. Where no sample has any alpha, every
// value is the plain mean of the samples.
@if(multisampled)
fn resolved(p: vec2i) -> Texel {
    let samples = textureNumSamples(drawn_colour);
    var weight = 0.;
    var colour = vec3f(0.);
    var normal = vec3f(0.);
    var depth = 0.;
    var plain_colour = vec4f(0.);
    var plain_detail = vec4f(0.);
    for (var s = 0u; s < samples; s++) {
        let c = textureLoad(drawn_colour, p, i32(s));
        let d = textureLoad(drawn_detail, p, i32(s));
        weight += c.a;
        colour += c.rgb * c.a;
        normal += (d.rgb * 2. - 1.) * c.a;
        depth += d.a * c.a;
        plain_colour += c;
        plain_detail += d;
    }
    let count = f32(samples);
    if weight <= 0. {
        return Texel(plain_colour / count, plain_detail / count);
    }
    let mean = normal / weight;
    let size = length(mean);
    let unit = select(mean, mean / size, size > 0.);
    return Texel(vec4f(colour / weight, weight / count), vec4f(unit * .5 + .5, depth / weight));
}
@if(!multisampled)
fn resolved(p: vec2i) -> Texel {
    return Texel(textureLoad(drawn_colour, p, 0), textureLoad(drawn_detail, p, 0));
}
