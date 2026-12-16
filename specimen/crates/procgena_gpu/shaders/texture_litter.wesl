import package::flora_paint_common::{p, Texel, noise, rand};

// Opaque duff beneath a jumble of dry blades and broken sticks. Four
// candidates per cell share a random depth order across cell boundaries.
fn paint_litter(uv:vec2f) -> Texel {
    let n = u32(round(29.0 / p.groove_scale));
    let pos = fract(uv) * f32(n);
    let mottle = noise(uv, n, n) - 0.5;
    let crease = noise(uv, n*5u, n*5u) - 0.5;
    let speck = noise(uv, n*13u, n*13u) - 0.5;
    let grit = noise(uv, n*29u, n*29u) - 0.5;
    let chips = crease*0.42 + speck*0.53 + grit*0.32;
    let dust = p.grain * (speck*0.39 + grit*0.43);
    let aa = min(0.09, 0.42*f32(n)/f32(p.size));

    var pigment = p.bark * (0.66 + chips*0.77);
    var relief = 0.25 + chips*0.29;
    var ao = 0.73;
    var top = -1.0;
    for (var j = -1; j <= 1; j++) {
        for (var i = -1; i <= 1; i++) {
            // Wrap the hash only. Distances use the nearest periodic copy.
            let cell = floor(pos) + vec2f(f32(i), f32(j));
            let id = vec2u(cell + f32(n)) % vec2u(n);
            let key = p.seed + (id.x + id.y*n)*0x9e3779b9u;
            for (var k = 0u; k < 4u; k++) {
                let s = key + k*0x85ebca6bu;
                let depth = rand(s, 0u);
                if depth <= top || rand(s, 1u) >= p.coverage {continue;}
                let delta = (pos-cell) - vec2f(rand(s, 2u), rand(s, 3u));
                let radius = 0.44 + 0.55*rand(s, 4u);
                if dot(delta, delta) >= radius*radius {continue;}
                let theta = 6.2831853*rand(s, 5u);
                let axis = vec2f(cos(theta), sin(theta));
                let x = dot(delta, axis)/radius;
                let y = dot(delta, vec2f(-axis.y, axis.x))/radius;
                let bend = rand(s, 6u)-0.5;
                let twig = rand(s, 7u) < p.cracks;
                let across = y - bend*(0.8-x*x)*select(0.52, 0.18, twig);
                let a = abs(across);
                let t = (x+0.87)/1.85;
                let variation = rand(s, 8u);
                var edge = (0.031 + 0.085*variation)*(1.0-0.31*x) - a;
                var fold = 0.08;
                var vein = 0.0;
                if !twig {
                    // Broad base, tapering tip, irregular teeth and a short petiole.
                    let profile = pow(max(0.0, 4.0*t*(1.0-t)), 0.64)*(1.2-0.46*t);
                    let wave = sin(15.0*x + 4.0*y + variation*5.0);
                    let width = (0.37+0.45*variation)*profile;
                    let torn = chips*p.weathering + 0.066*wave + 0.028*sin(52.0*x);
                    edge = max(width*(1.0+torn)-a, 0.024-a);
                    let rib = 1.0-smoothstep(0.0, 0.035+aa, a);
                    let branch = abs(fract((x-0.72*a+0.11*wave)*3.5)-0.5);
                    vein = rib + 0.47*(1.0-smoothstep(0.0, 0.16, branch));
                    fold = 0.15*abs(x*bend + y) + 0.048*wave + 0.054*vein;
                }
                edge = min(edge, 0.94-dot(delta,delta)/(radius*radius));
                if edge < -aa {continue;}
                let mask = smoothstep(-aa, aa, edge);
                let fade = rand(s, 9u);
                let dry = smoothstep(0.54, 0.94, fade);
                let hue = select(mix(p.bark, p.highlight, dry), p.accent, fade < 0.15 && !twig);
                let rot = p.weathering*smoothstep(0.22, 0.43, -chips+0.12*bend);
                let light = 0.64 + 0.46*rand(s, 10u) + 0.16*depth
                          + 0.29*crease + 0.10*vein - 0.68*rot;
                pigment = mix(pigment, hue*light, mask);
                relief = mix(relief, 0.24 + 0.26*depth + fold - 0.08*rot, mask);
                ao = mix(ao, 0.85 + 0.15*depth, mask);
                top = depth;
            }
        }
    }
    let dyed = pigment*(1.0 + dust + 0.23*mottle);
    let srgb = saturate(mix(p.bark, dyed, p.contrast));
    let height = relief + mottle*0.15 + crease*0.19 + dust*0.38;
    return Texel(vec4f(srgb, 1.0), vec3f(ao, saturate(p.roughness + dust*0.27), 0.0), height*p.ridges);
}
