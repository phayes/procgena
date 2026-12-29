// Close-up pictures of flowers, for the models in `flora_sprig_petals.wesl`,
// `flora_sprig_blooms.wesl`, `flora_sprig_wattle.wesl` and `flora_sprig_elder.wesl`. Quadrant 2 shows an open flower
// or its petal, and quadrant 3 a closed bud or the green and gold parts.

import package::flora_paint_common::{p, rand, noise, Texel};

// Grid cells across a picture. Each holds one thread's tip, or one bead of a bud.
const THREADS = 30u;
const BEADS = 9u;

// The nearest mark at one point: the distance to it in grid cells, and a number from 0 to
// 1 of its own.
struct Mark {
    distance: f32,
    roll: f32,
}

// Finds the nearest of the marks that `count` rows of cells hold. `jitter` is how far
// marks stray from the middle of their cells, and `stretch` how much longer than wide
// they are.
fn nearest_mark(uv: vec2f, count: u32, jitter: f32, stretch: f32) -> Mark {
    let at = uv * f32(count);
    let cell = vec2i(floor(at));
    var mark = Mark(8.0, 0.0);
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            // Shift every second row, so that marks pack like cells of a honeycomb.
            let near = cell + vec2i(x, y);
            let key = 3u * (u32(near.y + 1) * 256u + u32(near.x + 1));
            let shift = select(-0.25, 0.25, (near.y & 1) == 1);
            let stray = vec2f(rand(p.seed + 977u, key), rand(p.seed + 977u, key + 1u)) - 0.5;
            let away = at - vec2f(near) - 0.5 - vec2f(shift, 0) - 2.0 * jitter * stray;

            let roll = rand(p.seed + 977u, key + 2u);
            let along = vec2f(cos(6.283 * roll), sin(6.283 * roll));
            let parts = vec2f(dot(away, along) / stretch, dot(away, vec2f(-along.y, along.x)));
            let distance = length(parts);
            if distance < mark.distance {
                mark = Mark(distance, roll);
            }
        }
    }
    return mark;
}

// Leaves a transparent edge, which keeps neighbouring pictures apart at every size.
fn framed(uv: vec2f) -> f32 {
    let border = 4.0 / f32(p.size);
    return select(0.0, 1.0, all(uv >= vec2f(border)) && all(uv <= vec2f(1.0 - border)));
}

// Paints one texel of an elder's flower, seen from the front with one of its five petals
// towards +X, or of its bud. `uv` runs from 0 to 1 across quadrant 2 or 3 of the leaf
// pictures. The petals have no outline, as the model's triangles give them one.
fn paint_elder(quadrant: u32, uv: vec2f) -> Texel {
    // Keep the radius in step with `PAINTED_RADIUS` in `flora_sprig_elder.wesl`.
    let at = (uv - 0.5) / 0.45;
    let r = length(at);
    var colour = p.tips;
    var raised = 0.0;
    if quadrant == 2u {
        // Petals shade towards the gaps between them, around a pale green centre.
        let angle = atan2(at.y, at.x);
        raised = saturate(r) * abs(cos(2.5 * angle));
        let vein = exp(-14.0 * abs(sin(2.5 * angle)) * r);
        colour *= 0.88 + 0.12 * raised - 0.04 * vein;
        colour = mix(vec3f(0.8, 0.83, 0.42), colour, smoothstep(0.1, 0.32, r));
    } else {
        raised = sqrt(saturate(1.0 - r * r));
        colour *= mix(vec3f(0.84, 0.88, 0.62), vec3f(0.98, 0.98, 0.9), raised);
    }
    return Texel(
        vec4f(saturate(colour), framed(uv)), vec3f(0.85 + 0.15 * raised, 0.62, 0.0), 0.12 * raised,
    );
}

// Paints one texel of the pictures for `flora_sprig_petals.wesl`. Quadrant 2 is a petal,
// with its base at `uv.y = 0`. The left half of quadrant 3 is for stalks where `uv.y` is
// below a half, and for sepals and bracts above that. Both are green unless the species
// colours them. Its right half has the colour of anthers or of a daisy's disc. Neither
// quadrant has an outline, as the model's triangles give the parts theirs.
fn paint_petal(quadrant: u32, uv: vec2f) -> Texel {
    let throat = unpack4x8unorm(p.throat).zyx;
    let clump = noise(uv, 9u, 9u) - 0.5;
    if quadrant == 2u {
        // Fine veins fan out from the base, whose colour fades into the petal's.
        let hue = select(p.tips, p.organ_colour, p.custom_organ != 0u);
        let across = 2.0 * uv.x - 1.0;
        let fan = across * (1.35 - 0.5 * uv.y);
        let vein = exp(-9.0 * abs(sin(17.0 * fan))) * smoothstep(0.95, 0.3, uv.y);
        var colour = hue * (0.93 + 0.1 * uv.y + 0.07 * clump - 0.09 * vein);
        colour = mix(colour, vec3f(1), 0.08 * smoothstep(0.7, 1.0, uv.y));
        colour = mix(throat, colour, smoothstep(0.05, 0.36, uv.y + 0.05 * clump));
        return Texel(vec4f(saturate(colour), framed(uv)), vec3f(1.0, 0.55, 0.0), 0.06 * vein);
    }
    var colour = mix(p.leaf, vec3f(0.5, 0.62, 0.3), 0.45);
    let own = select(p.stem, p.bract, uv.y > 0.5);
    if own != 0u {
        colour = unpack4x8unorm(own).zyx;
    }
    if uv.x > 0.5 {
        let disc = (p.flower & 15u) == 4u;
        colour = select(vec3f(0.93, 0.74, 0.25), throat, disc);
    }
    colour *= 1.0 + 0.15 * clump;
    return Texel(vec4f(saturate(colour), framed(uv)), vec3f(1.0, 0.68, 0.0), 0.0);
}

// Paints one texel of the pictures for `flora_sprig_blooms.wesl`, whose triangles bring the
// colours. So these are nearly white. Quadrant 2 has the veins of a petal, with its base at
// `uv.y = 0`. The left half of quadrant 3 has the ribs of stalks, and the right half the grain
// of pollen and rind. ProcThreeTree 2.31.0 src/plants/flower-surface.js.
fn paint_bloom(quadrant: u32, uv: vec2f) -> Texel {
    let half = quadrant == 3u && uv.x > 0.5;
    let u = 2.2 * select(uv.x, fract(2.0 * uv.x), quadrant == 3u) - 1.1;
    let v = uv.y;
    let grain = 2.0 * noise(uv, 97u, 83u) - 1.0;
    let veins = cos((u + 0.028 * sin(10.0 * v + 5.0 * u)) * 44.0 + sin(31.0 * u));
    var shade = 0.91 + 0.041 * veins + 0.041 * grain + 0.032 * sin(12.0 * v + 6.0 * u);
    var raised = 0.01 * veins + 0.01 * grain;
    if half {
        let wave = sin(32.0 * u) * cos(82.0 * v);
        let bump = wave * wave;
        shade = 0.85 + 0.14 * bump + 0.055 * grain;
        raised = 0.076 * bump;
    } else if quadrant == 3u {
        let rib = exp(-33.0 * abs(u));
        let side = pow(abs(sin((11.0 * v - 3.0 * abs(u)) * 3.14159265)), 10.0);
        shade = 0.83 + 0.14 * rib + 0.11 * side + 0.05 * grain + 0.04 * veins;
        raised = 0.13 * rib + 0.038 * side + 0.008 * grain;
    }
    let roughness = p.leaf_roughness + 0.06 * grain;
    return Texel(vec4f(vec3f(saturate(shade)), framed(uv)), vec3f(0.96, roughness, 0.0), raised);
}

// Paints one texel of a wattle's head. `uv` runs from 0 to 1 across quadrant 2 or 3 of the
// leaf pictures. Neither picture has an outline or a direction, so a model can use any
// part of them.
fn paint_wattle(quadrant: u32, uv: vec2f) -> Texel {
    let gold = select(p.tips, p.organ_colour, p.custom_organ != 0u);
    let clump = noise(uv, 7u, 7u) - 0.5;
    var colour: vec3f;
    var raised: f32;
    if quadrant == 2u {
        // Bright, pollen-dusted tips of threads above a shaded middle.
        let mark = nearest_mark(uv, THREADS, 0.42, 1.7);
        raised = 1.0 - smoothstep(0.08, 0.62, mark.distance);
        colour = mix(gold * vec3f(0.93, 0.86, 0.66), gold, raised);
        colour = mix(colour, vec3f(1, 0.98, 0.62), 0.55 * raised * (0.4 + 0.6 * mark.roll));
        colour *= 1.0 + 0.2 * clump;
    } else {
        // Packed beads that have yet to turn fully gold.
        let mark = nearest_mark(uv, BEADS, 0.1, 1.0);
        raised = sqrt(saturate(1.0 - pow(mark.distance / 0.6, 2.0)));
        let green = mix(gold, 1.5 * p.leaf, 0.24 + 0.2 * mark.roll);
        colour = green * (0.5 + 0.55 * raised);
    }

    return Texel(
        vec4f(saturate(colour), framed(uv)),
        vec3f(0.75 + 0.25 * raised, 0.82 - 0.2 * raised * f32(quadrant - 2u), 0.0),
        select(0.14, 0.35, quadrant == 3u) * raised,
    );
}
