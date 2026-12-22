import package::sample::Sample;

struct Rule {
    size: vec2u,
    accept: u32,
    required: u32,
    excluded: u32,
    taps: u32,
    forms: u32,
    weight: f32,
    // The only region the rule covers, unless every region counts.
    region: vec2i,
    regional: u32,
    pad: u32,
}

@group(0) @binding(0) var<uniform> rule: Rule;
@group(0) @binding(1) var<storage, read> samples: array<Sample>;
// Each signed offset is followed by its negotiated share for each form pair.
@group(0) @binding(2) var<storage, read> stencil: array<u32>;
@group(0) @binding(3) var<storage, read_write> density: array<f32>;

@compute @workgroup_size(64)
fn coverage(@builtin(global_invocation_id) gid: vec3u) {
    let i = gid.x;
    let count = rule.size.x * rule.size.y;
    // The flag after the densities distinguishes missing samples from valid
    // ground with zero density. The first water distance is positive for valid
    // samples and zero in an unwritten buffer.
    if i == 0u && arrayLength(&density) > count {
        density[count] = select(0., 1., samples[0].water_distance > 0.);
    }
    if i >= count { return; }
    let site = samples[i];
    let elsewhere = rule.regional != 0u && any(site.region != rule.region);
    if elsewhere || (site.flags & rule.required) != rule.required || (site.flags & rule.excluded) != 0u {
        density[i] = 0.;
        return;
    }
    let here = site.landform;
    let cell = vec2i(i32(i % rule.size.x), i32(i / rule.size.x));
    var penetration = 0.;
    for (var tap = 0u; tap < rule.taps; tap++) {
        let base = tap * (2u + rule.forms * rule.forms);
        let delta = bitcast<vec2i>(vec2u(stencil[base], stencil[base + 1u]));
        let pos = vec2u(clamp(cell + delta, vec2i(0), vec2i(rule.size) - 1));
        let there = samples[pos.x + rule.size.x * pos.y].landform;
        penetration = max(penetration, bitcast<f32>(stencil[base + 2u + here * rule.forms + there]));
    }
    let inside = (rule.accept & (1u << here)) != 0u;
    density[i] = rule.weight * select(penetration, 1. - penetration, inside);
}
