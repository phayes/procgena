// The inside of a fruit or vegetable, seen on a cut: flesh, stones, seeds, chambers and rings.
// Lengths are in centimetres. After ProcThreeTree 2.31.0, nature/produce-flesh.js. See
// fruit/LICENSE-TreeGen.
import package::produce_figure::{f, core, nearest, ramp, read, skin_point, solid, WEDGE, ACROSS, PI, TAU, APPLE,
    PEAR, PEACH, MANGO, AVOCADO, ORANGE, LEMON, PUMPKIN, CUCUMBER, BEETROOT, ONION};
import package::produce_paint::{look, ink, relief, rough, fill, to, light, hex, squared, fbm, unit, Painted};
import package::produce_cut_shape::{has_bed, has_hole, hole, pierced, squash, stone, wall_ends};

// A point of the cut.
struct Inside {
    // Place on the cut. On one from end to end, Y runs along the axis.
    p: vec2f,
    // 0 in the middle, 1 at the skin.
    s: f32,
    // Distance to the skin.
    e: f32,
    // Distance from the axis, and the place around it on a cut across.
    r: f32,
    a: f32,
    // Place along the outline of the skin beside it.
    t: f32,
    // Whether it lies on the wall of a hole through a slice.
    ring: bool,
}
var<private> o: Inside;

// Whether the cut runs from end to end.
fn long() -> bool { return f.around > 0.0; }

struct Corner {
    @builtin(position) position: vec4f,
    // The lowest and highest point of the wall that a wedge shows.
    @location(0) @interpolate(flat) ends: vec2f,
}
@vertex
fn cut_cover(@builtin(vertex_index) i: u32) -> Corner {
    var ends = vec2f(0.0);
    if f.cut == WEDGE && has_bed() { ends = wall_ends(); }
    return Corner(vec4f(f32(i & 1u) * 4.0 - 1.0, f32(i >> 1u) * 4.0 - 1.0, 0.0, 1.0), ends);
}

fn begin(corner: Corner) {
    relief = 0.0;
    rough = 0.4;
    let at = saturate((corner.position.xy / look.size - look.flesh.xy) / look.flesh.zw);
    var span: f32;
    if long() {
        // Two faces meet on the middle line.
        o.t = at.y;
        let skin = read(o.t);
        var middle = core(o.t);
        if f.cut == WEDGE && has_bed() { middle = mix(corner.ends.x, corner.ends.y, 0.5 - 0.5 * cos(PI * o.t)); }
        o.s = 1.0 - abs(2.0 * at.x - 1.0);
        o.p = vec2f(select(skin.x, -skin.x, at.x > 0.5) * o.s, mix(middle, skin.y, o.s));
        o.r = abs(o.p.x);
        span = length(vec2f(skin.x, skin.y - middle));
    } else {
        o.t = select(f.end, f.start, f.keeps_top > 0.0 && f.cut == ACROSS);
        o.a = at.x;
        o.s = 1.0 - at.y;
        span = length(skin_point(o.a, o.t).xz);
        o.r = span * o.s;
        let way = vec2f(cos(o.a * TAU), sin(o.a * TAU));
        o.p = o.r * way;
        if pierced() {
            // The middle of the disc lines the hole, so depth takes the place of the radius.
            let wall = hole(read(o.t).y, span, 0.0);
            if o.r < wall {
                let deep = (1.0 - o.r / wall) * (read(f.end).y - read(f.start).y) * 0.5;
                o.ring = true;
                o.s = 0.98 * wall / span;
                o.r = 0.98 * wall;
                o.p = o.r * way + vec2f(1.0, 0.6) * deep;
            }
        }
    }
    o.e = span * (1.0 - o.s);
}
fn finish() -> Painted {
    // Air turns a cut brown, and old flesh sooner.
    if f.old > 0.0 {
        let stain = f.old * (0.3 + 0.7 * ramp(0.35, 0.65, solid(vec3f(o.p * 0.9, 21.0))));
        to(hex(0x8a5c30u), 0.42 * stain);
        rough += 0.12 * stain;
    }
    // The relief is scaled for the skin. Half a turn of it covers this part of the maps.
    return Painted(vec4f(saturate(ink), 1.0), vec4f(relief * unit() * 0.6, clamp(rough, 0.16, 1.0),
        clamp(1.0 + 1.6 * min(0.0, relief), 0.6, 1.0), 0.0));
}

// Noise around 0, and from 0 to 1, at a point of the cut.
fn cloud(p: vec2f, z: f32) -> f32 { return fbm(vec3f(p, z)); }
fn grain(p: vec2f, z: f32) -> f32 { return solid(vec3f(p, z)); }

// 1 in the middle of an oval, 0 on its rim and less outside.
fn oval(p: vec2f, size: vec2f) -> f32 { return 1.0 - length(p / size); }

// Seeds strewn between two shares of the way out. `size` is half their width and half their
// length, and their points turn towards the middle.
fn seeds(s: f32, low: f32, high: f32, gap: f32, size: vec2f, tint: u32, chance: f32, rise: f32) {
    if o.ring || s < low - 0.1 || s > high + 0.1 { return; }
    let cell = vec2f(nearest(o.p.x / gap), nearest(o.p.y / gap));
    let middle = vec2f(0.0, select(0.0, core(o.t), long()));
    let far = length(o.p - middle);
    var best = 0.0;
    for (var i = 0; i < 9; i++) {
        let at = cell + vec2f(f32(i / 3), f32(i % 3)) - 1.0;
        if solid(vec3f(at.x * 7.31 + 0.5, at.y * 5.77 + 0.5, 3.5)) > 0.25 + chance * 0.5 { continue; }
        let own = vec2f(solid(vec3f(at.x * 3.1 + 0.5, at.y * 4.7, 8.0)), solid(vec3f(at.x * 5.3, at.y * 2.9 + 0.5, 2.0)));
        let c = (at + 1.1 * (own - 0.5)) * gap;
        let away = length(c - middle);
        let share = away / select(far, 1.0, far == 0.0);
        if s * share < low || s * share > high { continue; }
        let way = (c - middle) / max(away, 1e-6);
        let d = o.p - c;
        let along = dot(d, way);
        let across = d.y * way.x - d.x * way.y;
        best = max(best, oval(vec2f(along, across * (1.0 + 0.5 * along / size.y)), size.yx));
    }
    if best <= 0.0 { return; }
    to(hex(tint), ramp(0.0, 0.18, best));
    light(0.75 + 0.45 * sqrt(best));
    relief = rise * sqrt(best);
    rough = 0.28;
}

// Five chambers with a pip in each, as apples and pears have.
@fragment
fn pome(corner: Corner) -> Painted {
    begin(corner);
    let apple = f.form == APPLE;
    let green = hex(select(0xc2b66eu, 0xb9b55eu, apple));
    let pip_tone = hex(select(0x3d2314u, 0x4a2413u, apple));
    fill(hex(select(0xf3e8c4u, 0xf4e9c0u, apple)));
    light(0.98 + 0.07 * cloud(o.p * 0.8, 2.0) + 0.04 * (grain(o.p * 12.0, 5.0) - 0.5));
    to(green, 0.35 * ramp(0.35, 0.02, o.e));

    let size = f.wide / 4.0;
    let husk = hex(0xcdba80u);
    var pip: f32;
    if long() {
        // The core line, the vessels to the stalk and two chambers with seeds.
        let y = o.p.y - f.top * select(0.38, 0.46, apple);
        let w = oval(vec2f(o.p.x, y), vec2f(1.45, 1.6) * size);
        to(green, 0.6 * exp(-squared(w / 0.045)) + 0.1 * ramp(0.0, 0.3, w));
        to(hex(0xaa965au), 0.5 * exp(-squared(o.p.x / 0.07)) * ramp(-0.1, -0.3, w));
        let x = abs(o.p.x) - 0.5 * size;
        let cell = oval(vec2f(x, y), vec2f(0.38, 0.85) * size);
        to(husk, 0.9 * ramp(0.0, 0.12, cell));
        relief = -0.14 * ramp(0.0, 0.5, cell);
        pip = oval(vec2f(x, y + 0.12 * size), vec2f(0.2 * (1.0 - 0.4 * y / size), 0.48) * size);
    } else {
        let part = o.a * 5.0;
        let way = (part - nearest(part)) / 5.0 * TAU;
        let q = o.r * vec2f(cos(way), sin(way));
        let w = oval(q - vec2f(0.75 * size, 0.0), vec2f(0.62, 0.24) * size);
        to(green, 0.45 * exp(-squared((o.r - 1.6 * size) / 0.05)) * (0.5 + 0.5 * cos(10.0 * TAU * o.a)));
        to(husk, 0.9 * ramp(0.0, 0.15, w));
        relief = -0.14 * ramp(0.0, 0.5, w);
        pip = oval(q - vec2f(0.8 * size, 0.0), vec2f(0.34, 0.15) * size);
    }
    rough = 0.36;
    if pip > 0.0 {
        fill(pip_tone);
        light(0.7 + 0.8 * sqrt(pip));
        relief = select(0.05, 0.1 * sqrt(pip), long());
        if long() { rough = 0.3; }
    }
    return finish();
}

// Flesh around one stone: peach, mango, avocado and lychee.
@fragment
fn drupe(corner: Corner) -> Painted {
    begin(corner);
    var meat = 0xf0b04eu;
    var rim = 0xd8743au;
    var pit = 0x7a4a2cu;
    if f.form == MANGO {
        meat = 0xf4a326u;
        rim = 0xe0a63au;
        pit = 0xdfc48cu;
    } else if f.form == AVOCADO {
        meat = 0xeadf8cu;
        rim = 0x8ba83fu;
        pit = 0x6e4426u;
    } else if f.form != PEACH {
        meat = 0xf0ebe2u;
        rim = 0xd98f8au;
        pit = 0x4a2212u;
    }

    // Fibres run out from the stone.
    let e = stone();
    let q = vec2f(o.p.x, o.p.y - f.top * e.z);
    let d = select(oval(o.p, vec2f(e.x, select(e.x, 0.8, f.form == MANGO))), oval(q, e.xy), long());
    fill(hex(meat));
    light(0.96 + 0.14 * cloud(o.p * 0.7, o.a) + 0.05 * (grain(o.p * 9.0, 1.0) - 0.5));
    let ray = select(vec2f(o.a * 14.0, o.r * 0.8), vec2f(atan2(q.y, q.x) * 14.0, length(q) * 0.8), long());
    light(0.97 + 0.06 * grain(ray, 4.0));
    var halo = hex(rim);
    if f.form == PEACH {
        halo = hex(0xc23a2eu);
        to(halo, 0.8 * ramp(-0.55, -0.02, d));
    }
    to(hex(rim), 0.9 * ramp(0.42, 0.02, o.e));

    let furrow = grain(o.p * vec2f(5.0, 3.0), 9.0) - 0.5;
    if d <= 0.0 {
        to(hex(0x502d14u), 0.35 * ramp(-0.09, 0.0, d));
        rough = 0.3;
    } else if f.cut == WEDGE {
        // The bed of the stone keeps its furrows.
        to(halo, 0.75 * ramp(0.0, 0.12, d));
        light(0.86 + 0.3 * furrow);
        relief = 0.05 * furrow;
        rough = 0.34;
    } else {
        fill(hex(pit));
        light(0.8 + 0.5 * furrow + 0.3 * sqrt(d));
        relief = 0.05 * furrow;
        rough = 0.6;
    }
    return finish();
}

// Segments of juice sacs between pale walls.
@fragment
fn citrus(corner: Corner) -> Painted {
    begin(corner);
    var pulp = 0xf0921eu;
    var peel = 0xe8841au;
    var parts = 10.0;
    var thick = 0.42;
    if f.form == LEMON {
        pulp = 0xf0dc6au;
        peel = 0xe6c534u;
        parts = 9.0;
        thick = 0.4;
    } else if f.form != ORANGE {
        pulp = 0xb9cf62u;
        peel = 0x5c8a30u;
        thick = 0.2;
    }

    // Distance to the closest wall. A knife from end to end passes through one segment on each
    // side and grazes its wall.
    let heart = 0.055 * f.wide;
    var wall: f32;
    var ray: f32;
    if long() {
        let ends = exp(-squared((o.p.y - f.top) / 1.2)) + exp(-squared(o.p.y / 1.2));
        wall = min(min(abs(o.p.x) - heart * (1.0 + 1.6 * ends), o.e - thick), 0.5);
        ray = atan2(o.p.y - f.top / 2.0, abs(o.p.x) + 0.6) * 9.0;
    } else {
        let c = o.a * parts + 0.12 * sin(o.a * TAU * 2.0 + f.phase);
        let d = abs(c - nearest(c)) / parts;
        wall = min(min(d * TAU * o.r - 0.03 - 0.012 * f.wide, o.r - heart * 1.5), o.e - thick);
        ray = o.a * parts * 9.0;
    }

    fill(hex(0xfaf3deu));
    light(0.97 + 0.08 * cloud(o.p * 2.0, 1.0));
    let juice = ramp(0.0, 0.07, wall);
    let sac = solid(vec3f(ray, o.r * 1.5 + 3.0 * solid(vec3f(ray * 0.5, 2.0, 1.0)), 3.0));
    let vein = abs(2.0 * solid(vec3f(ray * 1.2, o.r * 2.2, 11.0)) - 1.0);
    to(hex(pulp), juice);
    light(1.0 + juice * (0.4 * (sac - 0.5) - 0.16 * pow(1.0 - vein, 3.0)));
    to(hex(0xfff6d6u), 0.28 * juice * ramp(0.72, 0.95, sac));
    to(hex(peel), ramp(0.13, 0.06, o.e));
    relief = juice * (0.05 * (sac - 0.5) - 0.03);
    rough = 0.5 - 0.26 * juice;

    // A few pips near the middle.
    for (var i = 0; i < select(3, 2, long()); i++) {
        let turn = f32(i) * 2.2 + f.phase;
        var w: f32;
        if long() {
            let side = select(1.0, -1.0, i > 0);
            w = oval(o.p - vec2f(side * 0.252 * f.wide, f.top * (0.45 + 0.12 * f32(i))), vec2f(0.13, 0.3));
        } else {
            w = oval(o.p - 0.36 * f.wide * vec2f(cos(turn), sin(turn)), vec2f(0.24, 0.13));
        }
        if w > 0.0 && juice > 0.9 {
            fill(hex(0xecdeb0u));
            light(0.8 + 0.3 * sqrt(w));
            relief = 0.08 * sqrt(w);
        }
    }
    return finish();
}

@fragment
fn banana(corner: Corner) -> Painted {
    begin(corner);
    fill(hex(0xf4e7bdu));
    light(0.98 + 0.08 * cloud(o.p * vec2f(1.5, 0.7), 1.0));
    to(hex(0xe0c67eu), 0.6 * ramp(0.62, 0.3, o.s));

    // Three rows of undeveloped seeds, then the peel.
    let star = select(abs(o.r - 0.32 * (1.0 + 0.35 * cos(3.0 * TAU * o.a))), abs(abs(o.p.x) - 0.13), long());
    to(hex(0x6b4a2au), 0.75 * ramp(0.05, 0.01, star) * ramp(0.62, 0.75, grain(o.p * vec2f(9.0, 5.0), 7.0)));
    to(hex(0xfbf4dau), ramp(0.36, 0.31, o.e));
    to(hex(0xb79a55u), 0.8 * exp(-squared((o.e - 0.35) / 0.03)));
    to(hex(0xdfb435u), ramp(0.08, 0.02, o.e));
    if long() { to(hex(0x9a7a3au), 0.7 * ramp(0.86, 0.93, o.t)); }
    relief = -0.05 * exp(-squared((o.e - 0.35) / 0.04));
    rough = 0.45;
    return finish();
}

@fragment
fn pineapple(corner: Corner) -> Painted {
    begin(corner);
    let ray = select(solid(vec3f(o.a * 90.0, o.r * 0.5, 3.0)),
        solid(vec3f(o.p.y * 2.4 - abs(o.p.x) * 0.9, o.p.x * 0.35, 3.0)), long());
    fill(hex(0xf3c63fu));
    light(0.93 + 0.2 * (ray - 0.5) + 0.1 * cloud(o.p, 5.0));
    to(hex(0xfbe79au), 0.5 * ramp(0.6, 0.9, ray));
    let heart = 1.15 + 0.1 * sin(o.a * 30.0);
    to(hex(0xf6dd8eu), 0.85 * ramp(heart + 0.12, heart - 0.1, o.r));
    to(hex(0xd99a25u), 0.45 * exp(-squared((o.r - heart) / 0.09)));

    // The eyes reach a little way in.
    let eye = abs(fract(select(o.a * 13.0, o.p.y / 1.9, long())) - 0.5);
    to(hex(0x8a5a24u), 0.85 * ramp(0.95, 0.25, o.e + 1.2 * eye));
    to(hex(0x7c7a3cu), ramp(0.22, 0.08, o.e));
    relief = 0.05 * (ray - 0.5);
    rough = 0.33;
    return finish();
}

@fragment
fn coconut(corner: Corner) -> Painted {
    begin(corner);
    let shell = 0.42;
    let meat = 1.45;
    fill(hex(0xf5f1e6u));
    light(0.97 + 0.06 * cloud(o.p, 1.0));

    // Milk wets the hollow.
    light(1.0 - 0.12 * ramp(meat, meat + 1.2, o.e));
    to(hex(0x7a4a2au), ramp(shell + 0.1, shell + 0.03, o.e));
    to(hex(0x3e2617u), ramp(shell, shell - 0.05, o.e));
    let fibre = grain(o.p * 9.0, 4.0);
    to(hex(0x8a6238u), ramp(0.2, 0.12, o.e) * (0.4 + 0.8 * fibre));
    relief = 0.05 * (fibre - 0.5) * ramp(0.25, 0.1, o.e);
    rough = 0.32 + 0.5 * ramp(shell + 0.1, shell, o.e);
    return finish();
}

@fragment
fn pomegranate(corner: Corner) -> Painted {
    begin(corner);
    let gap = 0.62;
    let warp = 0.35 * (grain(o.p * 0.8, 2.0) - 0.5);

    // Packed seeds.
    let cell = floor(o.p / gap);
    var first = 9.0;
    var second = 9.0;
    var own = 0.0;
    for (var i = 0; i < 9; i++) {
        let at = cell + vec2f(f32(i / 3), f32(i % 3)) - 1.0;
        let c = solid(vec3f(at.x * 5.7 + 0.5, at.y * 3.3 + 0.5, 6.0));
        let site = at + 0.2 + 0.6 * vec2f(c, solid(vec3f(at.x * 2.9, at.y * 7.7 + 0.5, 1.0)));
        let d = length(o.p - site * gap);
        if d < first {
            second = first;
            first = d;
            own = c;
        } else {
            second = min(second, d);
        }
    }

    // Pale walls part the seeds into chambers.
    var wall = min(o.r * abs(sin(3.0 * PI * (o.a + 0.02 * warp))), 9.0);
    if long() { wall = min(abs(o.p.x - 0.4 * sin(o.p.y)), abs(o.p.y - 0.42 * f.top - 0.5 * warp * o.p.x)); }
    let seed = ramp(0.1, 0.22, wall) * ramp(0.42, 0.55, o.e) * ramp(0.02, 0.1, second - first);
    fill(hex(0xf1e2b4u));
    to(hex(0xa3142au), seed);
    light(1.0 - seed * (0.35 - 0.55 * own));
    to(hex(0xf2a0a0u), 0.5 * seed * ramp(0.12, 0.02, first));
    to(hex(0xa8332cu), ramp(0.1, 0.03, o.e));
    relief = seed * 0.16 * sqrt(max(0.0, 1.0 - squared(first / 0.42))) - 0.04;
    rough = 0.5 - 0.28 * seed;
    return finish();
}

@fragment
fn strawberry(corner: Corner) -> Painted {
    begin(corner);
    fill(hex(0xe0403au));
    to(hex(0xf9d9cfu), 0.9 * ramp(0.62, 0.1, o.s + 0.2 * (grain(o.p * 4.0, 1.0) - 0.5)));
    let ray = select(abs(sin(o.a * TAU * 9.0)), abs(sin((o.p.y + abs(o.p.x) * 0.7) * 7.0)), long());
    to(hex(0xfbd5ccu), 0.55 * ramp(0.3, 0.02, ray) * ramp(0.35, 0.6, o.s) * ramp(0.95, 0.8, o.s));
    to(hex(0xb3161au), 0.85 * ramp(0.2, 0.03, o.e));
    let hollow = select(1.0 - o.r / 0.18, oval(o.p - vec2f(0.0, f.top * 0.62), vec2f(0.16, 0.75)), long());
    to(hex(0xc9534au), 0.6 * ramp(0.0, 0.4, hollow));
    relief = -0.05 * ramp(0.0, 0.6, hollow);
    rough = 0.28;
    return finish();
}

@fragment
fn watermelon(corner: Corner) -> Painted {
    begin(corner);
    let sand = grain(o.p * 5.0, 7.0) - 0.5;
    fill(hex(0xe0393fu));
    light(0.95 + 0.2 * cloud(o.p * 0.4, 2.0) + 0.12 * sand);
    to(hex(0xf07a72u), 0.4 * ramp(0.62, 0.85, grain(o.p * 1.6, 9.0)));
    rough = 0.33;
    relief = 0.03 * sand;
    seeds(o.s, 0.42, 0.78, 1.55, vec2f(0.25, 0.44), 0x23150fu, 0.75, 0.05);
    to(hex(0xf6dcc2u), ramp(1.55, 1.05, o.e));
    to(hex(0xd9e2b4u), ramp(1.0, 0.45, o.e));
    to(hex(0x3f6a33u), ramp(0.3, 0.14, o.e));
    return finish();
}

// Pumpkin and butternut have a hollow full of strings and seeds.
@fragment
fn squash_flesh(corner: Corner) -> Painted {
    begin(corner);
    let large = f.form == PUMPKIN;
    let e = squash();
    let at = select(vec2f(o.r, read(o.t).y), o.p, long());
    let inside = 1.0 - squared(at.x / (f.wide - e.x)) - squared((at.y - f.top * e.z) / e.w);
    let cave = ramp(-0.06, 0.08, inside);
    fill(hex(select(0xee9c36u, 0xeba03au, large)));
    light(0.97 + 0.12 * cloud(o.p * 0.5, 1.0) + 0.05 * (grain(o.p * 6.0, 2.0) - 0.5));
    let string = abs(2.0 * solid(vec3f(o.p.x * 0.9 + 0.5 * o.p.y, o.p.y * 1.6, 4.0)) - 1.0);
    to(hex(select(0xdd8526u, 0xe08a22u, large)), cave);
    light(1.0 - cave * 0.35 * (string - 0.4));
    rough = 0.42 - 0.08 * cave;
    relief = -cave * 0.22 * string;
    if inside > 0.05 {
        let size = select(vec2f(0.36, 0.7), vec2f(0.55, 1.05), large);
        seeds(0.5, 0.0, 99.0, select(1.1, 1.9, large), size, select(0xefdcabu, 0xf1dfb0u, large), 0.9, 0.22);
    }
    to(hex(select(0xd9a35au, 0xd8791fu, large)), ramp(0.3, 0.06, o.e));
    return finish();
}

@fragment
fn tomato(corner: Corner) -> Painted {
    begin(corner);
    let lobes = 5.0;
    var gel: f32;
    if long() {
        let side = abs(o.p.x) - 0.85 - 0.35 * solid(vec3f(o.p.y * 1.4, 2.0, 1.0));
        gel = min(min(side, o.e - 0.55), 1.5 - abs(o.p.y - f.top * 0.5) * 0.62);
    } else {
        let c = o.a * lobes + 0.1 * sin(o.a * TAU * 3.0 + f.phase);
        gel = min(min(abs(c - nearest(c)) / lobes * TAU * o.r - 0.17, o.e - 0.55), o.r - 0.75);
    }
    fill(hex(0xdc4a35u));
    light(0.97 + 0.14 * cloud(o.p * 1.5, 1.0));
    to(hex(0xee9a80u), 0.55 * ramp(0.9, 0.2, o.r));
    let wet = ramp(0.0, 0.12, gel);
    to(hex(0xc9601fu), 0.9 * wet);
    to(hex(0x8a8a28u), 0.35 * wet * grain(o.p * 2.0, 3.0));
    relief = -0.07 * wet;
    rough = 0.34 - 0.12 * wet;
    if wet > 0.6 { seeds(0.5, 0.0, 99.0, 0.5, vec2f(0.11, 0.17), 0xecd898u, 0.95, 0.06); }
    to(hex(0xb91f16u), ramp(0.09, 0.02, o.e));
    return finish();
}

@fragment
fn aubergine(corner: Corner) -> Painted {
    begin(corner);
    fill(hex(0xf0e8c6u));
    light(0.97 + 0.1 * cloud(o.p * vec2f(1.2, 0.8), 1.0) + 0.04 * (grain(o.p * 9.0, 2.0) - 0.5));
    rough = 0.55;

    // Strings of small seeds follow the outline.
    let middle = 0.56 + 0.1 * (solid(vec3f(o.p.y * 0.5, 3.0, 1.0)) - 0.5);
    let band = exp(-squared((o.s - middle) / 0.16)) * select(1.0, ramp(0.75, 0.6, o.t), long());
    to(hex(0xd9c98au), 0.5 * band);
    if band > 0.3 { seeds(o.s, 0.3, 0.8, 0.36, vec2f(0.07, 0.12), 0xb89a55u, 0.8, 0.02); }
    to(hex(0xb9b56eu), 0.6 * ramp(0.24, 0.08, o.e));
    to(hex(0x32143au), ramp(0.08, 0.03, o.e));
    return finish();
}

@fragment
fn pepper(corner: Corner) -> Painted {
    begin(corner);
    let wall = 0.62;
    fill(look.base * 0.72);
    to(hex(0xe8826au), 0.3);
    let cave = ramp(wall, wall + 0.1, o.e);
    light(1.0 + 0.25 * cave * cloud(o.p, 2.0));

    // White ribs inside, and the seeds crowded below the stalk.
    let rib = select(o.r * abs(sin(2.0 * TAU * o.a)),
        abs(abs(o.p.x) - 0.42 * f.wide * (0.5 + 0.5 * o.p.y / f.top)), long());
    to(hex(0xf3d9c0u), 0.8 * cave * ramp(0.32, 0.1, rib));
    let heart = select(1.0 - o.r / 1.3, oval(o.p - vec2f(0.0, f.top * 0.82), vec2f(1.45, 2.0)), long());
    to(hex(0xf1e4c4u), ramp(0.0, 0.2, heart));
    rough = 0.35;
    if heart > -0.25 { seeds(0.5, 0.0, 99.0, 0.46, vec2f(0.17, 0.2), 0xecd9a0u, 0.98, 0.1); }
    if o.e < wall { to(hex(0xd8402cu), 0.75 * ramp(wall, wall - 0.12, o.e)); }
    to(look.base, ramp(0.1, 0.03, o.e));
    return finish();
}

// Cucumber and courgette: watery flesh with three seed chambers.
@fragment
fn gourd(corner: Corner) -> Painted {
    begin(corner);
    let cucumber = f.form == CUCUMBER;
    let meat = hex(select(0xeef0ccu, 0xdfe9b4u, cucumber));
    let edge = hex(select(0xb9cd7cu, 0x8fb35au, cucumber));
    fill(meat);
    light(0.97 + 0.08 * cloud(o.p * vec2f(1.5, 1.0), 1.0));
    to(edge, 0.7 * ramp(0.45, 0.1, o.e));
    let lobe = select(0.5 + 0.09 * cos(3.0 * TAU * o.a + f.phase), 0.56, long());
    let ends = select(1.0, ramp(0.03, 0.1, o.t) * ramp(0.97, 0.9, o.t), long());
    let wet = ramp(lobe + 0.06, lobe - 0.04, o.s) * ends;
    to(edge, 0.28 * wet);
    light(1.0 - 0.05 * wet);
    rough = 0.36 - 0.1 * wet;
    if wet > 0.4 {
        seeds(o.s, 0.16, 0.52, 0.42, vec2f(0.12, 0.27), select(0xe6dfaeu, 0xe9e6bdu, cucumber), 0.95, 0.04);
    }
    if !long() { to(meat, 0.7 * ramp(0.05, 0.02, abs(sin(1.5 * TAU * o.a + f.phase / 2.0)) * o.r) * wet); }
    to(hex(select(0x2c5120u, 0x2f5a22u, cucumber)), ramp(0.08, 0.03, o.e));
    return finish();
}

@fragment
fn maize(corner: Corner) -> Painted {
    begin(corner);
    let deep = 0.75;
    fill(hex(0xf2e8c8u));
    light(0.97 + 0.1 * cloud(o.p * 3.0, 1.0));
    to(hex(0xc9a878u), 0.8 * exp(-squared((o.e - deep - 0.12) / 0.09)));

    // Kernels stand around the cob.
    let c = select(o.a * 16.0, o.p.y / 0.47 + select(0.0, 0.5, o.p.x > 0.0), long());
    let d = 1.0 - pow(abs(fract(c) - 0.5) * 2.0, 4.0);
    let kernel = d * ramp(deep, deep - 0.08, o.e) * ramp(-0.02, 0.06, o.e);
    to(hex(0xb98a30u), ramp(deep + 0.03, deep - 0.03, o.e));
    to(hex(0xf0c23cu), kernel);
    to(hex(0xfbf0c4u), 0.75 * kernel * ramp(0.42, 0.6, o.e));
    relief = 0.08 * kernel;
    rough = 0.45;
    return finish();
}

@fragment
fn potato(corner: Corner) -> Painted {
    begin(corner);
    fill(hex(0xf0dfa0u));
    light(0.98 + 0.08 * cloud(o.p, 1.0) + 0.05 * (grain(o.p * 10.0, 3.0) - 0.5));
    to(hex(0xd9c27cu), 0.55 * exp(-squared((o.e - 0.55 - 0.15 * grain(o.p, 5.0)) / 0.05)));
    to(hex(0x8a6a40u), ramp(0.07, 0.02, o.e));
    rough = 0.36;
    return finish();
}

@fragment
fn carrot(corner: Corner) -> Painted {
    begin(corner);
    let heart = 0.46 + 0.05 * cloud(o.p * vec2f(2.0, 1.0), 1.0);
    let ray = grain(select(vec2f(o.a * 70.0, o.r * 0.8), o.p * vec2f(9.0, 0.9), long()), 2.0);
    fill(hex(0xec7a1eu));
    light(0.96 + 0.16 * (ray - 0.5));
    to(hex(0xf5a03cu), 0.8 * ramp(heart + 0.03, heart - 0.05, o.s));
    to(hex(0xf8c05au), 0.7 * exp(-squared((o.s - heart) / 0.035)));
    to(hex(0xc95a14u), 0.5 * ramp(0.12, 0.02, o.e));
    relief = 0.02 * (ray - 0.5);
    rough = 0.38;
    return finish();
}

// Beetroot, onion and leek have rings around the middle.
@fragment
fn rings(corner: Corner) -> Painted {
    begin(corner);
    var pale = 0xf4f6e2u;
    var dark = 0xd9e6a8u;
    var line = 0x9ab26au;
    var count = 9.0;
    var warp = 0.03;
    if f.form == BEETROOT {
        pale = 0x8f1238u;
        dark = 0x6a0c2cu;
        line = 0xd08a9cu;
        count = 6.0;
        warp = 0.05;
    } else if f.form == ONION {
        pale = 0xf6f3e2u;
        dark = 0xe6ecc4u;
        line = 0xa9b57cu;
        count = 8.0;
    }
    let c = o.s * count + warp * 10.0 * cloud(o.p * vec2f(0.8, 0.5), o.a * 0.6);
    let d = abs(c - nearest(c));
    fill(hex(pale));
    to(hex(dark), 0.55 * ramp(0.15, 0.95, o.s) * (0.5 + 0.5 * squared(sin(nearest(c) * 2.1))));
    light(0.98 + 0.08 * cloud(o.p * 2.0, 3.0));
    to(hex(line), 0.8 * ramp(0.16, 0.02, d) * ramp(0.02, 0.16, o.s));
    if f.form != BEETROOT { to(hex(select(0xdfe89au, 0xc9d68au, f.form == ONION)), ramp(0.12, 0.0, o.s)); }
    if f.form == BEETROOT { to(hex(0x4a1a26u), ramp(0.09, 0.01, o.e)); }
    if f.form == ONION { to(hex(0xb07a3au), ramp(0.09, 0.01, o.e)); }
    relief = -0.035 * ramp(0.14, 0.02, d) * ramp(0.02, 0.16, o.s);
    rough = 0.34;
    return finish();
}

@fragment
fn cabbage(corner: Corner) -> Painted {
    begin(corner);

    // Packed leaves, crumpled where they had no room.
    let wave = 1.3 * cloud(o.p * 0.55, 3.0) + 0.5 * cloud(o.p * 1.6, 8.0);
    let c = o.s * 12.0 + wave * 1.9;
    let d = abs(c - nearest(c));
    fill(hex(0xf2f2cfu));
    to(hex(0xb9d07eu), 0.75 * ramp(0.35, 1.0, o.s));
    to(hex(0x7fa04cu), 0.85 * ramp(0.2, 0.05, d) * ramp(0.12, 0.4, o.s));
    light(1.0 - 0.25 * ramp(0.1, 0.02, d));
    let stalk = select(1.0 - o.r / 1.4, oval(o.p - vec2f(0.0, 0.6), vec2f(1.5 - 0.09 * o.p.y, f.top * 0.56)), long());
    to(hex(0xf7f4dcu), ramp(-0.05, 0.1, stalk));
    relief = -0.12 * ramp(0.16, 0.02, d) * ramp(0.05, -0.05, stalk);
    rough = 0.48;
    return finish();
}

@fragment
fn garlic(corner: Corner) -> Painted {
    begin(corner);
    var clove: f32;
    if long() {
        clove = oval(vec2f(abs(o.p.x) - 1.25, o.p.y - f.top * 0.29), vec2f(1.02, 1.75));
    } else {
        let c = o.a * 10.0;
        clove = min(min(1.0 - pow(abs(c - nearest(c)) * 2.0, 3.0), (o.r - 0.35) * 1.4), (o.e - 0.12) * 4.0);
    }
    fill(hex(0xd9c8a4u));
    light(0.9 + 0.3 * cloud(o.p * vec2f(3.0, 2.0), 1.0));
    let meat = ramp(0.0, 0.12, clove);
    to(hex(0xf7f1d8u), meat);
    to(hex(0xb08fa6u), 0.5 * exp(-squared((clove - 0.03) / 0.04)));
    to(hex(0xdfe3a4u), 0.7 * ramp(0.62, 0.85, clove));
    relief = 0.06 * meat - 0.05;
    rough = 0.6 - 0.2 * meat;
    return finish();
}

@fragment
fn kiwi(corner: Corner) -> Painted {
    begin(corner);
    let ray = grain(select(vec2f(o.a * 60.0, o.r * 0.5), o.p * vec2f(0.7, 4.5), long()), 2.0);
    fill(hex(0x7fae2cu));
    to(hex(0xb3cf55u), 0.65 * ramp(0.45, 0.8, ray) * ramp(0.2, 0.4, o.s));
    light(0.94 + 0.12 * cloud(o.p * 2.0, 1.0));
    let heart = select(1.0 - o.r / (0.55 + 0.06 * sin(o.a * 40.0)),
        oval(o.p - vec2f(0.0, f.top / 2.0), vec2f(0.5, f.top * 0.36)), long());
    rough = 0.26;
    relief = 0.02 * (ray - 0.5);
    seeds(o.s, 0.3, 0.56, 0.27, vec2f(0.055, 0.1), 0x1d1712u, 0.98, 0.05);
    to(hex(0xf1efc9u), ramp(-0.08, 0.12, heart));
    to(hex(0x5c8a22u), 0.6 * ramp(0.35, 0.1, o.e));
    to(hex(0x6d5230u), ramp(0.07, 0.02, o.e));
    return finish();
}

@fragment
fn dragon_fruit(corner: Corner) -> Painted {
    begin(corner);
    fill(hex(0xf4f1eeu));
    light(0.97 + 0.07 * cloud(o.p, 1.0));
    rough = 0.28;
    seeds(o.s, 0.0, 0.9, 0.25, vec2f(0.05, 0.075), 0x1b1716u, 0.82, 0.02);
    to(hex(0xf3a6c4u), ramp(0.5, 0.36, o.e));
    to(hex(0xd02a6cu), ramp(0.34, 0.12, o.e));
    return finish();
}

@fragment
fn fig(corner: Corner) -> Painted {
    begin(corner);
    let q = o.p - vec2f(0.0, f.top * 0.36);
    let pulp = ramp(0.5, 0.72, o.e + 0.25 * (grain(o.p * 3.0, 1.0) - 0.5)) * select(1.0, ramp(0.72, 0.6, o.t), long());
    let thread = solid(vec3f(select(o.a * 66.0, atan2(q.y, q.x) * 11.0, long()), o.r * 1.6, 3.0));
    fill(hex(0xf3e6cdu));
    to(hex(0xb5383au), pulp * (0.6 + 0.6 * thread));
    to(hex(0xe8a48cu), 0.55 * pulp * ramp(0.6, 0.85, thread));
    rough = 0.33;
    relief = pulp * 0.07 * (thread - 0.5);
    if pulp > 0.5 { seeds(o.s, 0.15, 0.85, 0.24, vec2f(0.055, 0.08), 0xe3c184u, 0.95, 0.05); }

    // A small hollow in the middle.
    let gap = select(1.0 - o.r / 0.35, oval(q, vec2f(0.3, 0.75)), long());
    to(hex(0x5a1a22u), 0.85 * ramp(0.0, 0.4, gap));
    relief -= 0.12 * ramp(0.0, 0.6, gap);
    to(hex(0x9aa35au), 0.6 * ramp(0.14, 0.07, o.e));
    to(hex(0x3a2038u), ramp(0.06, 0.02, o.e));
    return finish();
}

@fragment
fn chilli(corner: Corner) -> Painted {
    begin(corner);
    let wall = 0.16 + 0.03 * f.wide;
    fill(look.base * 0.68);
    to(hex(0xe0603au), 0.35);
    let strip = select(abs(o.p.y), abs(o.p.x - 0.05 * sin(2.0 * o.p.y)), long());
    let white = ramp(0.2, 0.1, strip) * select(1.0, ramp(0.2, 0.4, o.t), long());
    to(hex(0xf2dcb4u), 0.9 * white);
    rough = 0.35;
    relief = 0.04 * white;
    if o.e > wall && (!long() || o.t > 0.3) {
        seeds(0.5, 0.0, 99.0, 0.34, vec2f(0.12, 0.14), 0xecd79au, 0.92, 0.08);
    }
    to(hex(0xd8301eu), ramp(wall, wall - 0.05, o.e));
    to(look.base, ramp(0.05, 0.02, o.e));
    return finish();
}

@fragment
fn bean_pod(corner: Corner) -> Painted {
    begin(corner);
    fill(hex(0xa9c46cu));
    light(0.95 + 0.1 * cloud(o.p * vec2f(4.0, 2.0), 1.0));

    // Seven beans lie in a row.
    let step = f.top * 0.66 / 7.0;
    let c = (o.p.y - f.top * 0.17) / step;
    var bean = oval(o.p, vec2f(0.32, 0.24));
    if long() {
        bean = select(-1.0, oval(vec2f(o.p.x, (fract(c) - 0.5) * step), vec2f(0.3, step * 0.4)), c > 0.0 && c < 7.0);
    }
    to(hex(0xdbe6b0u), 0.7 * ramp(0.12, 0.2, o.e));
    if bean > 0.0 {
        to(hex(0xc9dc96u), ramp(0.0, 0.1, bean));
        light(0.85 + 0.25 * sqrt(bean));
        relief = 0.1 * sqrt(bean);
    }
    to(hex(0x55842fu), ramp(0.05, 0.02, o.e));
    rough = 0.42;
    return finish();
}

@fragment
fn mushroom(corner: Corner) -> Painted {
    begin(corner);
    fill(hex(0xf5efe2u));
    light(0.98 + 0.07 * cloud(o.p * 1.5, 1.0) + 0.03 * (grain(o.p * 12.0, 4.0) - 0.5));
    let y = read(o.t).y;
    if long() {
        // Gills hang under the cap on both sides of the stem.
        let top = 3.35 - 0.12 * o.r;
        let gill = ramp(top + 0.05, top - 0.05, o.p.y) * ramp(2.35, 2.5, o.p.y) * ramp(0.95, 1.1, o.r);
        to(hex(0x8a5f4cu), gill * (0.88 + 0.12 * sin(o.p.x * 110.0)));
        to(hex(0xddd0bcu), 0.4 * exp(-squared((o.p.y - top) / 0.06)) * ramp(0.95, 1.1, o.r));
    } else if y > 2.4 && y < 3.2 {
        to(hex(0x8a5f4cu), ramp(1.0, 1.15, o.r) * (0.7 + 0.3 * sin(o.a * TAU * 90.0)));
    }
    to(hex(0xd9c9b0u), 0.6 * ramp(0.07, 0.02, o.e));
    rough = 0.7;
    return finish();
}
