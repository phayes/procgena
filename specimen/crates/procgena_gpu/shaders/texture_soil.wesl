import package::flora_paint_common::{p, Texel, noise, rand, PI};

struct Deposit {
    colour: vec3f,
    height: f32,
    shadow: f32,
}

// The nearest nine cells cover the full extent of each curled fragment,
// including its contact shadow. Wrap the seed address, keeping offsets local.
fn scatter(uv: vec2f, count: i32, seed: u32, greens: bool, grit: f32, density: f32) -> Deposit {
    let at = fract(uv) * f32(count);
    var layer = Deposit(vec3f(0.0), 0.0, 0.0);
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let offset = vec2i(x, y);
            let cell = (vec2i(at) + offset + vec2i(count)) % vec2i(count);
            let key = seed + u32(cell.y * count + cell.x) * 7919u;
            if rand(key, 0u) >= density { continue; }
            let delta = fract(at) - vec2f(offset) - vec2f(rand(key, 1u), rand(key, 2u));
            let q = delta / (0.14 + 0.31 * rand(key, 3u));
            if dot(q, q) > 1.7 { continue; }
            let angle = 2.0 * PI * rand(key, 4u);
            let kind = rand(key, 5u);
            let tone = rand(key, 6u);
            var colour = mix(p.accent, p.highlight, tone * tone);
            var d = 0.0;
            var edge = 0.14;
            if greens {
                // Uneven whorl of lobed blades with pale central ribs.
                let r = length(q);
                let a = atan2(q.y, q.x + 0.00001) + angle;
                let phase = a * 4.0 + 0.7 * sin(3.0 * a) + r * (kind - 0.5);
                let along = r / (0.76 + 0.24 * sin(5.0 * a + angle));
                let across = abs(sin(phase)) * r;
                let width = 0.021 + 0.119 * smoothstep(0.22, 0.6, along)
                    * (1.0 + 0.24 * sin(32.0 * along));
                d = max(along, across / width);
                colour = vec3f(0.32, 0.335, 0.115) * (0.6 + 0.7 * tone + 0.28 * sin(a * 6.0));
                colour += vec3f(0.16, 0.13, 0.075) * (1.0 - smoothstep(0.0, 0.018, across));
            } else {
                let axis = vec2f(cos(angle), sin(angle));
                let u = dot(q, axis);
                let v = dot(q, vec2f(-axis.y, axis.x));
                let bend = (rand(key, 7u) - 0.5) * (u * u - 0.35);
                let stone = kind < 0.23;
                let width = select(0.12 + 0.34 * kind, 0.74, stone);
                let across = select(v + bend, v, stone) / width;
                d = length(vec2f(u, across));
                if stone {
                    d *= 1.38;
                    colour = mix(colour, vec3f(dot(colour, vec3f(0.333))), 0.32);
                }
                edge = 0.24;
            }
            d += grit * 0.48;
            layer.shadow = max(layer.shadow, 1.0 - smoothstep(0.84, 1.32, d));
            let mask = 1.0 - smoothstep(1.0 - edge, 1.0 + edge, d);
            let h = mask * (1.0 - 0.36 * d);
            if h > layer.height {
                layer.height = h;
                layer.colour = colour * (1.07 - 0.17 * d + 0.37 * grit);
            }
        }
    }
    return layer;
}

fn paint_soil(uv: vec2f) -> Texel {
    let width = u32(round(12.0 / p.groove_scale));
    let warp = noise(uv, 4u, 5u) - 0.5;
    let at = uv + vec2f(warp, noise(uv, 5u, 4u) - 0.5) * 0.06;
    let cloud = noise(at, width, width) - 0.5;
    let grit = noise(at, 7u * width, 7u * width) - 0.5;
    let dust = noise(uv, 241u, 243u) - 0.5;
    let pixel = vec2u(fract(uv) * f32(p.size));
    let sand = rand(p.seed + 831u, pixel.y * p.size + pixel.x) - 0.5;
    let fine = p.grain * (sand + dust);
    let broad = p.weathering * (warp + 1.7 * cloud);
    var h = 0.51 + 0.49 * broad + 0.23 * grit + 0.054 * fine;
    var colour = p.bark + vec3f(p.contrast * (0.115 * broad + 0.104 * grit + 0.154 * fine));
    var ao = 0.84 + 0.13 * broad + 0.17 * grit + 0.12 * fine;
    for (var i = 0; i < 3; i++) {
        let greens = i == 2;
        let count = select(select(93.0, 42.0, i == 1), 8.0, greens);
        let density = select(p.coverage * (0.83 - cloud - grit * 0.55), p.lichen, greens);
        let layer = scatter(uv, i32(round(count / p.groove_scale)), p.seed + u32(i) * 1171u,
                            greens, sand + dust, density);
        let mask = smoothstep(0.0, 0.65, layer.height);
        let shadow = layer.shadow * (1.0 - mask);
        colour = mix(colour * (1.0 - 0.47 * shadow), layer.colour, mask);
        h += 0.125 * layer.height - 0.027 * shadow;
        ao += 0.065 * mask - 0.15 * shadow;
    }
    return Texel(vec4f(saturate(colour), 1.0),
                 vec3f(saturate(ao), p.roughness + 0.021 * grit, 0.0), saturate(h) * p.ridges);
}
