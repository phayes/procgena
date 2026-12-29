// Roots that clasp the trunk of a tree which began its life on the branches of another, such
// as a rata. Each climbs the trunk in a slow twist, now sinking into the wood and now standing
// clear of it.
import package::flora_common::{axes, p, rng, PI, UP};
import package::flora_limb::{axis_at, limb, Limb};

const ROPE_SEGMENTS: u32 = 18u;

// Grows the plant's roots as the axes from `first`, `p.s.ropes` of them.
fn grow_ropes(first: u32, state: ptr<function, u32>) {
    // Their paths have a stream of their own, so that the crown does not depend on them.
    var own = p.seed + 5531u;
    for (var k = 0u; k < p.s.ropes; k++) {
        let around = (f32(k) + 0.7 * rng(&own)) / f32(p.s.ropes) * 2.0 * PI;
        let much = 0.5 + 0.9 * rng(&own);
        let twist = much * select(-1.0, 1.0, rng(&own) < 0.5);
        let top = p.start * (0.62 + 0.5 * rng(&own));
        let radius = p.radius * (0.17 + 0.17 * rng(&own));
        let wave = 2.0 * PI * rng(&own);

        // Keep the thickness of an ordinary limb, but follow the surface of the trunk. A path
        // that is already known takes a single draw.
        let id = first + k;
        var unused = *state;
        _ = rng(state);
        limb(id, &unused, Limb(0u, 0.004, vec3f(0.0), UP * p.height * top, radius, ROPE_SEGMENTS, 9u, 2u, 0.0, 0.62));
        for (var i = 0u; i <= ROPE_SEGMENTS; i++) {
            let u = f32(i) / f32(ROPE_SEGMENTS);
            let t = 0.002 + top * pow(u, 1.25);
            let bole = p.radius * pow(1.0 - t, 0.76);
            let flare = 1.75 * exp(-9.0 * u) + 0.5 * exp(-3.0 * u);
            let sunk = radius * (0.35 + 1.2 * pow(u, 6.0));
            let depth = bole * (0.96 + flare + 0.16 * sin(7.0 * u + wave)) - sunk;
            let angle = around + twist * u + 0.13 * sin(9.0 * u + wave);

            var at = axis_at(0u, t) + depth * vec3f(cos(angle), 0.0, sin(angle));
            if i == 0u {
                at.y = -0.02 * p.height;
            }
            axes[id].points[i] = vec4f(at, 0.0);
        }
    }
}
