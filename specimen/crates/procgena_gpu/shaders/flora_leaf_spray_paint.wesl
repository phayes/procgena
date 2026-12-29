// Pictures of the leaf sprays that `flora_leaf_spray.wesl` arranges.
import package::flora_leaf_spray::{spray_bow, spray_leaf, spray_random, spray_width};
import package::flora_paint_common::{p, rand, Texel, PI};

// The spot at `uv` (0 to 1) of picture `tile`. The spray's axis runs up the middle.
fn paint_spray(tile: u32, uv: vec2f) -> Texel {
    let s = p.spray;
    let pixel = 2.0 / f32(p.size);
    let across = (uv.x - 0.5) / 0.495 * s.width;
    let up = (uv.y - 0.005) / 0.99;

    // The twig, or the stalk that all the leaves share.
    let bark = vec3f(s.twig_red, s.twig_green, s.twig_blue);
    let thick = s.twig_width * (1.0 - 0.45 * saturate(up / s.twig_end));
    var cover = 0.0;
    var light = 1.0;
    var deep = 0.0;
    var pale = 0.0;
    if up > 0.0 && up < s.twig_end {
        cover = saturate(0.5 + (thick - abs(across)) / pixel);
        light = 1.0 - 0.35 * pow(min(1.0, abs(across) / thick), 2.0);
        pale = select(0.35, 0.0, bark.r >= 0.0);
    }
    var woody = cover;

    // Later leaves lie on top of earlier ones.
    for (var i = 0u; i < s.count; i++) {
        let leaf = spray_leaf(i, tile);
        let off = vec2f(across, up - leaf.foot);
        let dir = vec2f(sin(leaf.angle), cos(leaf.angle));
        let t = dot(off, dir) / leaf.length;
        if t < 0.0 || t > 1.0 {
            continue;
        }
        let x = off.x * dir.y - off.y * dir.x - spray_bow(leaf, i, t);
        let side = select(1.0, -1.0, x < 0.0);
        var edge = leaf.half * spray_width(t);
        if s.teeth > 0.0 {
            edge *= 1.0 - s.tooth * (1.0 - fract(s.teeth * t + 0.3 * side));
        }
        let stalk = select(0.0, 0.006, t < s.stalk + 0.03);
        let here = saturate(0.5 + (max(edge, stalk) - abs(x)) / pixel);
        if here <= 0.5 * cover {
            continue;
        }

        let share = abs(x) / max(0.004, edge);
        let middle = exp(-abs(x) / (0.0045 * s.midrib * (1.15 - 0.7 * t)));
        let row = (t - 0.576 * share * leaf.half / leaf.length) * s.ribs;
        let vein = exp(-15.0 * abs(row - round(row))) * (1.0 - 0.55 * share) * s.veins;
        // A wavy edge turns towards and away from the light.
        let ripple = s.wave * pow(share, 3.0) * sin(2.0 * PI * s.waves * t + 1.3 * side + f32(i));
        let own = 0.95 + 0.13 * spray_random(i, tile, 5u) + 0.05 * sin(7.0 * t + 5.0 * x / leaf.half);
        let rim = 0.8 + 0.2 * saturate((edge - abs(x)) / pixel / 2.5);
        light = own * (1.0 + 0.16 * ripple) * (1.0 + 0.12 * vein) * rim;
        pale = min(1.0, 0.72 * middle * s.midrib + 0.1 * vein);
        deep = 0.09 * vein + 0.16 * middle + 0.03 * ripple;
        woody *= 1.0 - here;
        cover = max(cover, here);
    }

    // A clear border keeps neighbouring pictures apart.
    let clear = any(uv < vec2f(pixel)) || any(uv > vec2f(1.0 - pixel));
    let grain = 0.02 * (rand(p.seed, u32(uv.y / pixel) * p.size + u32(uv.x / pixel)) - 0.5);
    let wood = woody > 0.5;
    var colour = mix(p.leaf, p.tips, 0.16 + 0.75 * pale);
    if wood && bark.r >= 0.0 {
        colour = bark;
    } else if p.autumn > 0.0 {
        // Fade to a pale ground, so that each leaf can take the colour of its own age.
        let parchment = vec3f(0.94, 0.88, 0.69) * (0.93 + 0.17 * pale);
        colour = mix(colour, parchment, smoothstep(0.0, 0.32, p.autumn));
    }
    let rough = select(p.leaf_roughness, 0.7, wood) + grain + 0.1 * pale;
    return Texel(
        vec4f(saturate((light + grain) * colour), select(0.0, 1.0, cover >= 0.5 && !clear)),
        vec3f(1.0, saturate(rough), 0.0),
        deep + 0.2 * grain,
    );
}
