// Paints the wood that shows where the stems of a tree or shrub are cut: yearly rings around the
// pith, heartwood and sapwood, rays, drying splits, the marks of the saw and the edge of the
// bark. ProcThreeTree 2.31.0 src/cut-wood.js.
//
// The map is an atlas of round slices. The trunk's fills three quarters of its width, and seven
// small ones for other stems lie around it. `flora_maps/cut_ends.rs` chooses all random numbers
// that need an order, draws the splits and packs the settings. Colours are in sRGB from 0 to 255.
import package::flora_paint_common::{rand, PI};

@group(0) @binding(0) var colour: texture_storage_2d<rgba8unorm,write>;
// Light that reaches the wood, roughness, nothing, and height.
@group(0) @binding(1) var fields: texture_storage_2d<rgba16float,write>;
@group(0) @binding(2) var field: texture_2d<f32>;
@group(0) @binding(3) var normal: texture_storage_2d<rgba8unorm,write>;
@group(0) @binding(4) var orm: texture_storage_2d<rgba8unorm,write>;
@group(0) @binding(5) var detail: texture_storage_2d<rgba8unorm,write>;

struct Cuts {
    // Colours of the old wood in the middle and of the young wood around it.
    heart: vec3f, size: u32,
    sap: vec3f,
    // How clearly the end of each year shows, how many pores its start has, and how clearly the
    // rays between the rings show.
    late: f32, pores: f32, rays: f32,
    // How far the wood has weathered and burnt, from 0 to 1.
    age: f32, char: f32,
    // 1 for the strands of a palm in place of yearly rings, for moss, and for snow.
    strands: u32, moss: u32, snow: u32,
    tiles: array<Tile, 8>,
}

struct Tile {
    // Colour of the bark.
    bark: vec3f,
    // The seed of the noise.
    seed: u32,
    // First pixel and width of the tile.
    corner: vec2u, width: u32,
    // 1 where snow can lie on the cut.
    level: u32,
    // Middle of the rings, and the direction in which the saw moved. Both on a slice of radius 1.
    pith: vec2f, saw: vec2f,
    // How much the marks of the saw curve, and how clearly they show.
    arc: f32, bite: f32,
    // How many fine and coarse marks there are.
    teeth: u32, strokes: u32,
    // Share of the radius that is heartwood, width of the bark, and of the seam under it.
    share: f32, rind: f32, edge: f32,
    // Size of the soft core.
    core: f32,
}

@group(0) @binding(6) var<storage, read> cuts: Cuts;

// The rings of each tile from the pith outwards. `x` holds how dark the wood is and how many
// pores it has, as two half floats, and `y` counts the years.
const RADII = 8192u;
@group(0) @binding(7) var<storage, read> rings: array<vec2u>;
// Splits, or the strands of a palm: how much of each pixel they cover, one byte each.
@group(0) @binding(8) var<storage, read> marks: array<u32>;

// Share of a tile's width that the radius of its slice takes up. Keep in step with `next_face`
// in `flora_saw.wesl`.
const REACH = 0.47;

// Noise that is read along the outline has this many steps.
const ANGLES = 2048.0;

const RIND = vec3f(150.0, 98.0, 62.0);
const SILVER = vec3f(156.0, 150.0, 141.0);

var<private> seed: u32;

fn noise(uv: vec2f, w: u32, h: u32) -> f32 {
    let at = fract(uv) * vec2f(f32(w), f32(h));
    let cell = min(vec2u(at), vec2u(w - 1u, h - 1u));
    let next = (cell + 1u) % vec2u(w, h);
    let f = at - vec2f(cell);
    let s = f * f * (3.0 - 2.0 * f);
    let low = mix(rand(seed, cell.y * 256u + cell.x), rand(seed, cell.y * 256u + next.x), s.x);
    let high = mix(rand(seed, next.y * 256u + cell.x), rand(seed, next.y * 256u + next.x), s.x);
    return mix(low, high, s.y);
}

fn step_of(turn: f32) -> f32 {
    return (floor(fract(turn) * ANGLES) + 0.5) / ANGLES;
}

fn light_of(tone: vec3f) -> f32 {
    return dot(tone, vec3f(0.3, 0.59, 0.11));
}

// One pixel: its colour, how much light reaches it, its roughness and its height.
struct Wood {
    tone: vec3f,
    light: f32,
    rough: f32,
    height: f32,
}

// Noise that several layers share.
struct Grain {
    fine: f32,
    coarse: f32,
    blotch: f32,
}

@compute @workgroup_size(8, 8)
fn cut_ends(@builtin(global_invocation_id) id: vec3u) {
    if any(id.xy >= vec2u(cuts.size)) {
        return;
    }
    var index = 0u;
    for (var i = 0u; i < 8u; i++) {
        let tile = cuts.tiles[i];
        if all(id.xy >= tile.corner) && all(id.xy < tile.corner + tile.width) {
            index = i;
        }
    }
    let wood = paint(index, id.xy);
    textureStore(colour, id.xy, vec4f(saturate(wood.tone / 255.0), 1.0));
    textureStore(fields, id.xy, vec4f(saturate(wood.light), saturate(wood.rough), 0.0, wood.height));
}

fn paint(index: u32, pixel: vec2u) -> Wood {
    let tile = cuts.tiles[index];
    seed = tile.seed;
    let uv = (vec2f(pixel - tile.corner)) / f32(tile.width);
    let at = (uv + 0.5 / f32(tile.width) - 0.5) / REACH;
    let r = length(at);
    var g: Grain;
    g.coarse = noise(uv, 71u, 71u) - 0.5;
    if r > 1.1 {
        // No cut reaches the corners. They only keep the small mipmaps clean.
        let crust = select(0.72 * tile.bark * (1.0 + 0.4 * g.coarse),vec3f(14.0, 13.0, 12.0), cuts.char > 0.0);
        return Wood(crust, 200.0 / 255.0, 240.0 / 255.0, 0.35);
    }
    g.fine = noise(uv, 233u, 233u) - 0.5;
    g.blotch = noise(uv, 5u, 5u) - 0.5;

    // The bark is thicker in some places than in others.
    let around = atan2(at.y, at.x) / (2.0 * PI) + 0.5;
    let turn = step_of(around);
    let uneven = 0.55 * (noise(vec2f(turn, 0.13), 11u, 7u) - 0.5) + 0.5 * (noise(vec2f(turn, 0.61), 53u, 7u) - 0.5);
    let band = tile.rind * (1.0 + uneven);
    let rim = 1.0 - band;
    let skin = saturate((r - rim) / tile.edge + 0.5);
    var wood = Wood(vec3f(0.0), 1.0, 0.95, 0.5);
    if skin < 1.0 {
        wood = grow_rings(index, pixel, uv, at, rim, g);
    }
    if skin > 0.0 {
        wood = add_bark(tile, wood, r, rim, band, around, skin, g);
    }
    return add_weather(tile, wood, uv, r, around, g);
}

// The wood inside the bark, which starts at `rim`.
fn grow_rings(index: u32, pixel: vec2u, uv: vec2f, at: vec2f, rim: f32, g: Grain) -> Wood {
    // Rings centre on the pith but take on the outline of the stem.
    let tile = cuts.tiles[index];
    let inside = 1.0 - dot(tile.pith, tile.pith);
    let from_ = at / rim - tile.pith;
    let lean = dot(from_, tile.pith);
    let away = (lean + sqrt(lean * lean + inside * dot(from_, from_))) / inside;
    let turn = atan2(from_.y, from_.x) / (2.0 * PI) + 0.5;
    let wave = 0.022 * (noise(vec2f(turn, away * 0.5), 7u, 5u) - 0.5) + 0.011 * (noise(vec2f(turn, away), 23u, 9u) - 0.5);
    let q = saturate(away + wave * min(1.0, away * 4.0));
    let ring = rings[index * RADII + min(RADII - 1u, u32(q * f32(RADII)))];
    let streak = noise(vec2f(turn, (f32(ring.y) + 0.5) / 64.0), 19u, 64u);
    let place = (pixel.y * cuts.size + pixel.x);
    let mark = unpack4x8unorm(marks[place / 4u])[place % 4u];

    // Sapwood turns to heartwood, often with a darker line at the front.
    let palm = cuts.strands != 0u;
    let front = q + 0.09 * (noise(vec2f(step_of(turn), 0.3), 9u, 5u) - 0.5);
    let old = select(1.0 - smoothstep(tile.share - 0.035, tile.share + 0.025, front), 1.0 - pow(q, 1.6), palm);
    let line = (q - tile.share) / 0.028;
    var tone = mix(cuts.sap, cuts.heart, old) * (1.0 + 0.09 * g.blotch + 0.07 * g.coarse + 0.075 * g.fine);
    var dark = 0.0;
    var lift = 0.5;
    if palm {
        dark = 0.8 * mark + 0.16 * smoothstep(0.72, 1.0, q);
        lift += 0.2 * dark;
    } else {
        let grown = unpack2x16float(ring.x);
        let late = grown.x * cuts.late * (0.55 + 0.9 * streak);
        let pores = grown.y * cuts.pores * (0.35 + 1.3 * pow(saturate(g.fine + 0.5), 1.6));
        let rays = cuts.rays * (noise(vec2f(turn + 0.004 * sin(9.0 * q), 0.2 + 0.5 * q), 251u, 4u) - 0.46)
            * min(1.0, q * 3.0);
        dark = 0.5 * late + 0.36 * pores + 0.15 * old * exp(-line * line) - 0.17 * rays;
        lift += (0.06 + 0.16 * cuts.age) * late - 0.13 * pores + 0.03 * rays;

        // The pith is a small soft core, usually darker and a little sunken.
        let core = exp(-(q / tile.core) * (q / tile.core));
        dark += 0.5 * core;
        lift -= 0.3 * core;
    }
    tone *= 1.0 - vec3f(0.62, 0.8, 0.95) * dark;

    // Teeth of the saw leave shallow, slightly curved ridges across the face.
    let across = at.y * tile.saw.x - at.x * tile.saw.y;
    let pass_ = 0.5 + 0.31 * (dot(at, tile.saw) + tile.arc * across * across);
    let teeth = noise(vec2f(pass_, 0.5 + across * 0.05), tile.teeth, 5u) - 0.5;
    let stroke = noise(vec2f(pass_, 0.5 + across * 0.03), tile.strokes, 3u) - 0.5;
    let fresh = tile.bite * (1.0 - 0.75 * cuts.age);
    lift += (0.12 * teeth + 0.09 * stroke) * fresh + 0.05 * g.fine;
    tone *= 1.0 + (0.09 * teeth + 0.05 * stroke) * fresh;
    var wood = Wood(tone, 1.0, 0.86 - 0.1 * dark + 0.05 * g.fine, lift);
    if cuts.age > 0.0 {
        wood = weather(wood, uv, turn, q, streak, g);
    }

    // Drying splits.
    if !palm {
        wood.tone *= (1.0 - 0.8 * mark) * (1.0 - vec3f(0.0, 0.08, 0.14) * mark);
        wood.light *= 1.0 - 0.6 * mark;
        wood.height -= 0.42 * mark;
    }

    // Bark shields the last few millimetres, so the edge is a shade darker.
    wood.tone *= 1.0 - vec3f(0.13, 0.17, 0.21) * smoothstep(0.94, 1.0, length(at) / rim);
    return wood;
}

// Weather bleaches the face to silver. Mould darkens it in patches, the outer sapwood first.
fn weather(fresh: Wood, uv: vec2f, turn: f32, q: f32, streak: f32, g: Grain) -> Wood {
    let age = cuts.age;
    let cloud = noise(uv + 0.04 * vec2f(g.coarse, g.fine), 13u, 13u) - 0.5;
    let damp = 0.52 * q * q + 0.42 * (streak - 0.5) + 0.75 * cloud + 0.5 * g.blotch + 0.2;
    let mould = age * smoothstep(0.34, 0.8, damp);
    let bleach = 0.86 * saturate(pow(age, 0.75) * (0.86 + 0.4 * g.blotch + 0.35 * cloud));

    // Hair-fine checks open all over a face that has stood in the sun.
    let hair = 0.42 * age * smoothstep(0.7, 0.9, noise(vec2f(turn, 0.3 + 1.3 * q), 253u, 9u)) * min(1.0, q * 4.0);
    var wood = fresh;
    wood.tone = mix(wood.tone, SILVER * (light_of(wood.tone) / 196.0), bleach)
        * (1.0 - vec3f(0.5, 0.48, 0.44) * mould) * (1.0 - hair);
    wood.height -= 0.24 * hair;
    wood.rough = mix(wood.rough, 0.95, age);
    return wood;
}

// The bark's cut edge, `skin` of which covers the wood at this pixel.
fn add_bark(tile: Tile, wood: Wood, r: f32, rim: f32, band: f32, around: f32, skin: f32, g: Grain) -> Wood {
    let q = saturate((r - rim) / band);
    let crumb = noise(vec2f(around, r), 197u, 89u) - 0.5;
    let layer = noise(vec2f(around, r * 1.7), 29u, 151u) - 0.5;
    let chunk = noise(vec2f(around, 0.4 + 0.3 * r), 67u, 9u);
    let inner = select(1.0 - smoothstep(0.16, 0.42, q + 0.35 * (chunk - 0.5)), 0.0, cuts.strands != 0u);
    let crack = smoothstep(0.62, 0.9, chunk + 0.5 * crumb) * smoothstep(0.25, 0.7, q);
    let shade = (0.72 + 0.5 * crumb + 0.32 * layer + 0.16 * g.coarse) * (1.0 - 0.5 * crack);
    let cork = mix(tile.bark, mix(RIND, tile.bark, 0.35), inner) * shade;

    // A dark line where the living layer dried and pulled off the wood.
    let gap = (r - rim) / (tile.edge * 1.5);
    let seam = exp(-gap * gap) * (0.35 + 0.4 * cuts.age);
    let height = 0.4 + 0.34 * crumb + 0.18 * layer - 0.36 * crack - 0.2 * smoothstep(0.8, 1.05, r);
    return Wood(
        mix(wood.tone, cork, skin) * (1.0 - seam),
        mix(wood.light, 0.8 - 0.3 * crack, skin) * (1.0 - 0.4 * seam),
        mix(wood.rough, 0.95, skin),
        mix(wood.height, height, skin) - 0.25 * seam,
    );
}

// What fire, moss and snow do to a cut.
fn add_weather(tile: Tile, cut: Wood, uv: vec2f, r: f32, around: f32, g: Grain) -> Wood {
    var wood = cut;
    if cuts.char > 0.0 {
        // Charcoal keeps the rings as faint relief, under thin patches of ash.
        let light = light_of(wood.tone) / 190.0;
        let burnt = saturate(cuts.char * (1.02 + 0.5 * g.blotch + 0.35 * g.coarse));
        let coal = 4.0 + 24.0 * light * light * (1.0 + 0.8 * g.fine)
            + 17.0 * smoothstep(0.1, 0.4, g.blotch + 0.45 * g.coarse);
        wood.tone = mix(vec3f(0.55, 0.42, 0.32) * wood.tone, vec3f(1.12, 1.0, 0.93) * coal, burnt);
        wood.rough = mix(wood.rough, 0.82, burnt);
    }
    if cuts.moss != 0u {
        // Moss creeps in over the bark and sits in cushions on the wood.
        let patch_ = noise(uv + 0.05 * vec2f(g.coarse, g.fine), 11u, 11u) - 0.5;
        let hold = 0.5 * smoothstep(0.4, 1.0, r) + 0.95 * patch_;
        let cushion = smoothstep(0.24, 0.44, hold + 0.4 * g.coarse + 0.3 * g.fine);
        let shade = 0.86 + 0.75 * g.fine + 0.5 * g.coarse + 0.3 * g.blotch;
        wood.tone = mix(wood.tone, vec3f(80.0, 110.0, 40.0) * shade, cushion);
        wood.height = mix(wood.height, 0.62 + 0.42 * g.fine + 0.25 * g.coarse, cushion);
        wood.rough = mix(wood.rough, 0.96, cushion);
        wood.light = mix(wood.light, 0.92 + 0.3 * g.fine, cushion);
    }
    if cuts.snow != 0u && tile.level != 0u {
        // One smooth pad that has melted back from the edge here and there.
        let hem = 0.92 + 0.15 * (noise(vec2f(around, 0.77), 9u, 7u) - 0.5)
            + 0.05 * (noise(vec2f(around, 0.31), 31u, 7u) - 0.5);
        let pad = 1.0 - smoothstep(hem - 0.022, hem + 0.012, r + 0.012 * g.fine);
        let white = 238.0 + 12.0 * g.blotch + 9.0 * g.coarse + 7.0 * g.fine;
        let swell = 0.72 - 0.22 * smoothstep(hem - 0.16, hem, r);
        wood.tone = mix(wood.tone, vec3f(0.965, 0.985, 1.012) * white, pad);
        wood.height = mix(wood.height, swell + 0.12 * g.blotch + 0.08 * g.coarse + 0.05 * g.fine, pad);
        wood.rough = mix(wood.rough, 0.93, pad);
        wood.light = mix(wood.light, 1.0, pad);
    }
    return wood;
}

fn height_at(at: vec2i) -> f32 {
    return textureLoad(field, at & vec2i(i32(cuts.size) - 1), 0).a;
}

// Turns heights into normals, and darkens hollows.
@compute @workgroup_size(8, 8)
fn finish_cuts(@builtin(global_invocation_id) id: vec3u) {
    if any(id.xy >= vec2u(cuts.size)) {
        return;
    }
    let at = vec2i(id.xy);
    let x = vec2i(1, 0);
    let y = vec2i(0, 1);
    let slope = vec2f(height_at(at - x) - height_at(at + x), height_at(at - y) - height_at(at + y));
    let n = (128.0 + 127.0 * normalize(vec3f(slope * f32(cuts.size) * 0.007, 1.0))) / 255.0;

    // Compare the height with the surface around it at three distances.
    var texel = textureLoad(field, at, 0);
    let steps = vec3i(1, max(2, i32(cuts.size >> 8u)), max(4, i32(cuts.size >> 6u)));
    var hollow = 0.0;
    for (var k = 0u; k < 3u; k++) {
        let d = steps[k];
        let near = 0.25 * (height_at(at - d * x) + height_at(at + d * x) + height_at(at - d * y) + height_at(at + d * y));
        hollow += 0.22 * saturate((near - texel.a) * f32(cuts.size) * 0.013 / f32(d));
    }
    texel.r *= 1.0 - hollow;
    textureStore(normal, at, vec4f(n, 1.0));
    textureStore(orm, at, saturate(texel));
    textureStore(detail, at, vec4f(n.xy, texel.g, texel.r));
}
