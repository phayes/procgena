// The shapes that bark takes as it grows, cracks and peels.
//
// `flora_maps/barks.rs` picks the shape of a species' bark, `p.bark_form.shape`, and the
// numbers that vary it, `p.bark_form.numbers`. Each function here says what it reads.
import package::flora_paint_common::{p, noise, sample_noise, cells};
import package::flora_bark_fields::{
    TAU, BarkSample, Fractures, bark_fields, fracture, smooth_unit, ridge, cut, band, wrap, period,
    structure_period, field_noise,
};

// Values of `p.bark_form.shape`, in the order of `Shape` in `flora_maps/barks.rs`.
const FRACTURED: u32 = 1u;
const WARTY: u32 = 2u;
const CORKY: u32 = 3u;
const HICKORY: u32 = 4u;
const TILED: u32 = 5u;
const FLUTED: u32 = 6u;
const STRIPED: u32 = 7u;
const POLISHED: u32 = 8u;
const BANDED: u32 = 9u;
const PLATED: u32 = 10u;
const FINE_GRAINED: u32 = 11u;
const BIRCH: u32 = 12u;
const ASPEN: u32 = 13u;
const STRINGY_FURROWS: u32 = 14u;
const NODULES: u32 = 15u;
const FLAKING_SCALES: u32 = 16u;
const LARCH: u32 = 17u;
const BLOCKS: u32 = 18u;
const HORIZONTAL: u32 = 19u;
const STRIPS: u32 = 20u;
const FIBROUS: u32 = 21u;
const SCALY: u32 = 22u;
const CHERRY: u32 = 23u;
const LENTICELS: u32 = 24u;
const POPLAR: u32 = 25u;
const TERRACES: u32 = 26u;
const SHED: u32 = 27u;
const SHEETS: u32 = 28u;
const FLAKES: u32 = 29u;
const CANE: u32 = 30u;
const ROOT_MAT: u32 = 31u;
const LEAF_BASES: u32 = 32u;
const LEAF_RINGS: u32 = 33u;
const FOLDS: u32 = 34u;
const HAMMERED: u32 = 35u;
const OCHRE_FLAKES: u32 = 36u;
const LEAF_SHEATHS: u32 = 37u;
const YEW: u32 = 38u;
const FIBRE_RIDGES: u32 = 39u;
const FROND_SCARS: u32 = 40u;
const FROND_FIBRES: u32 = 41u;

// Bits of `p.bark_form.traits`. See `Trait` in `flora_maps/barks.rs`.
const SPINES: u32 = 4u;
const GIRDLED: u32 = 8u;

// Values of the first number of `SHEETS` and `SHED`.
const OVERLAPPING: u32 = 1u;
const CURLING: u32 = 2u;
const SPOTTED: u32 = 1u;
const POWDERY: u32 = 2u;

// Fills in the surface from the depth of its cracks and the height between them.
fn carve(base: BarkSample, channel: f32, lift: f32, stain: f32, fleck: f32) -> BarkSample {
    var s = base;
    s.groove = saturate(channel);
    s.relief = s.scar + p.groove_depth * (lift - 0.56 * channel + 0.1 * (s.face - 0.5));
    s.stain = stain;
    s.fleck = fleck;
    return s;
}

// As `carve`, for the stems of palms, tree ferns and other evergreens.
fn press(base: BarkSample, channel: f32, lift: f32, stain: f32, fleck: f32) -> BarkSample {
    var s = base;
    s.groove = saturate(channel);
    s.relief = s.scar + p.groove_depth * (lift - 0.57 * channel);
    s.stain = stain;
    s.fleck = fleck;
    return s;
}

// A period of bark that peels in sheets or flakes.
fn sheet_period(count: f32) -> u32 {
    return min(period(count), 239u);
}

// A period of the bark of evergreens.
fn evergreen_period(count: f32) -> u32 {
    return min(period(count), 253u);
}

fn evergreen_noise(pos: vec2f, w: f32, h: f32) -> f32 {
    return noise(pos, evergreen_period(w), evergreen_period(h));
}

// Random value `k` of cell `id`. `spread` and `first` keep the values of different marks
// apart.
fn mark_rand(id: u32, k: u32, spread: u32, first: u32) -> f32 {
    return sample_noise(id % 241u, (k * spread + first + id / 241u) % 239u);
}

// The number of a cell on a grid that repeats every `size` cells.
fn cell_id(cell: vec2f, size: vec2u) -> u32 {
    let grid = vec2f(size);
    return u32(wrap(cell.x, grid.x)) + size.x * u32(wrap(cell.y, grid.y));
}

// Horizontal pores with tapered ends. Each cell of the grid holds at most one, clear of the
// cell's boundary, which keeps every mark whole. `density` is the share of cells with one.
fn lenses(uv: vec2f, cols: u32, rows: u32, density: f32) -> f32 {
    let at = uv * vec2f(f32(cols), f32(rows));
    let cell = floor(at);
    let id = cell_id(cell, vec2u(cols, rows));
    if mark_rand(id, 1u, 7u, 0u) > density {
        return 0.0;
    }
    let half = 0.17 + 0.29 * pow(mark_rand(id, 2u, 7u, 0u), 1.2);
    let place = at - cell;
    let dx = (place.x - half - 0.03 - (0.94 - 2.0 * half) * mark_rand(id, 3u, 7u, 0u)) / half;
    let dy = (place.y - 0.36 - 0.28 * mark_rand(id, 4u, 7u, 0u))
        / (0.13 + 0.17 * mark_rand(id, 5u, 7u, 0u));
    return smooth_unit(1.9 * (1.0 - dx * dx - abs(dy)));
}

// Separate marks scattered over a grid of cells: 1 at the centre of a mark and 0 outside it.
// A diamond has straight sides and pointed ends, and the others are round.
fn marks(uv: vec2f, cols: u32, rows: u32, density: f32, diamond: bool) -> f32 {
    let at = uv * vec2f(f32(cols), f32(rows));
    let cell = floor(at);
    let id = cell_id(cell, vec2u(cols, rows));
    if mark_rand(id, 1u, 11u, 5u) > density {
        return 0.0;
    }
    let half = 0.2 + 0.27 * mark_rand(id, 2u, 11u, 5u);
    let jitter = vec2f(mark_rand(id, 3u, 11u, 5u), mark_rand(id, 4u, 11u, 5u));
    let away = abs(at - cell - half - 0.02 - (0.96 - 2.0 * half) * jitter) / half;
    return max(0.0, 1.0 - select(length(away), away.x + away.y, diamond));
}

// Long splits, with narrower forks and cracks across. Reads `Fractures` from the first 15
// numbers. The next three colour the edges of the splits, their wander and the splinters,
// the one after that the cracks across, and the last says what shows inner bark: 0 for the
// cracks across, 1 for the edges, and 2 for the edges and the forks of deep cork ridges.
fn split_bark(base: BarkSample) -> BarkSample {
    var s = base;
    let n = p.bark_form.numbers;
    let f = Fractures(
        n[0].x, n[0].y, n[0].z, n[0].w, n[1].x, n[1].y, n[1].z, n[1].w, n[2].x, n[2].y,
        n[2].z, n[2].w, n[3].x, n[3].y, n[3].z,
    );
    let c = fracture(s, f);
    let depth = p.groove_depth;
    s.edge = c.gap;
    s.groove = c.channel;
    s.relief = s.scar + depth * (c.lift + 0.18 * (s.face - 0.5) - 0.64 * c.channel);
    s.stain = 0.17 * s.grain + 0.12 * s.drift
        + n[3].w * c.lip + n[4].x * c.bend + n[4].y * c.splinter + n[4].z * (c.crossing - 0.5);
    s.fleck = select(c.check * f.checks, c.lip, n[4].w == 1.0);
    if n[4].w == 2.0 {
        s.relief += depth * (0.17 * c.lip - 0.21 * c.seam);
        s.fleck = saturate(c.lip + 0.45 * c.branch);
        s.stain += 0.17 * c.lip - 0.18 * c.seam;
    }
    return s;
}

// Rounded knobs of every size, close together.
fn warty(base: BarkSample, uv: vec2f) -> BarkSample {
    var s = base;
    let at = uv + 0.05 * s.drift
        + vec2f(0.022 * s.grain + 0.006 * s.chip, 0.024 * s.grain + 0.006 * s.grit);
    let sizes = vec3u(structure_period(13.0), structure_period(23.0), structure_period(41.0));
    var dome = 0.0;
    for (var i = 0u; i < 3u; i++) {
        let k = f32(i);
        let rows = u32(floor(1.6 * f32(sizes[i]) + 0.5));
        let rest = 1.0 - marks(at + k * vec2f(0.19, 0.27), sizes[i], rows, 0.86, false);
        dome = max(dome, (1.0 - 0.2 * k) * (1.0 - rest * rest));
    }
    let foot = cut(dome - 0.12, 0.12);
    s.groove = saturate(0.42 * foot + 0.3 * cut(s.grain + 0.6 * s.chip, 0.05));
    s.relief = s.scar
        + p.groove_depth * (0.4 * dome + 0.09 * s.chip + 0.05 * s.grit - 0.14 * foot);
    s.stain = 0.16 * (s.face - 0.5) + 0.2 * (dome - 0.4) + 0.08 * s.chip;
    return s;
}

// Separate corky warts, stacks of thin layers that often run together into short upright
// ridges, on a much smoother trunk.
fn corky(base: BarkSample, uv: vec2f) -> BarkSample {
    var s = base;
    let columns = structure_period(15.0);
    let rows = structure_period(9.0);
    let at = uv + vec2f(
        0.03 * s.drift + 0.02 * s.grain + 0.03 * s.chip + 0.008 * s.grit,
        0.02 * s.drift + 0.034 * s.chip + 0.012 * s.grit,
    );
    let d = max(
        marks(at, columns, rows, 0.62, false),
        0.9 * marks(at + vec2f(0.31, 0.43), 2u * columns, 2u * rows, 0.42, false),
    );
    let wart = saturate(3.0 * d + 0.9 * s.chip * saturate(9.0 * d));
    let crest = saturate(1.7 * d);
    let layers = f32(structure_period(43.0));
    let step = cut(ridge(layers * uv.y + 1.4 * s.grain + 0.4 * s.chip), 0.42) * wart;
    let foot = select(0.0, cut(wart - 0.22, 0.22), d > 0.0);
    s.groove = saturate(0.4 * step + 0.5 * foot);
    s.relief = s.scar + p.groove_depth
        * (0.55 * wart + 0.4 * crest + 0.07 * s.chip - 0.2 * step - 0.16 * foot);
    s.stain = 0.14 * (s.face - 0.5) + 0.09 * s.grain + 0.07 * crest - 0.08 * foot;
    s.fleck = 0.14 * wart;
    return s;
}

// Long straight plates that hold on near the top and lift at their lower end.
fn hickory(base: BarkSample, uv: vec2f) -> BarkSample {
    var s = base;
    let columns = structure_period(11.0);
    let rows = structure_period(3.0);
    let wander = noise(uv, columns, rows * 3u) - 0.5;
    let col = f32(columns) * uv.x + 0.11 * s.drift + 0.62 * wander + 0.13 * s.chip + 0.05 * s.grit;
    let strip = floor(col);
    let pick = noise(vec2f(wrap(strip, f32(columns)) / f32(columns), 0.37), columns, 9u);
    let end = f32(rows) * uv.y + pick * 5.0 + 0.09 * s.chip + 0.22 * wander + 0.12 * s.grain;
    let step = fract(end);
    let side = min(col - strip, 1.0 - col + strip);
    let gap = cut(side, 0.15) * saturate(0.75 + 1.3 * s.grain + 0.5 * s.chip);
    let foot = cut(step, 0.055);
    let fibre = noise(uv + vec2f(0.004 * s.grain, 0.0), 91u, 9u) - 0.5;
    s.edge = side;
    s.groove = saturate(max(0.95 * gap, foot) + 0.25 * cut(fibre - 0.2, 0.1));
    // Each lower end stands proud of the plate that begins beneath it.
    s.relief = s.scar + p.groove_depth
        * (0.34 * (1.0 - step) * (1.0 - step) + 0.24 * fibre + 0.1 * s.chip
            + 0.12 * cut(side - 0.17, 0.12) - 0.66 * max(gap, foot));
    s.stain = 0.16 * (pick - 0.5) + 0.13 * s.drift + 0.16 * fibre + 0.17 * cut(step - 0.1, 0.09);
    s.fleck = 0.1 * cut(step - 0.1, 0.09);
    return s;
}

// Small, squarish blocks in broken courses. The first number is how many courses.
fn tiled(base: BarkSample) -> BarkSample {
    var s = base;
    let columns = structure_period(17.0);
    let rows = structure_period(p.bark_form.numbers[0].x);
    let width = f32(columns);
    let height = f32(rows);
    let row = height * s.position.y + 0.5 * (noise(s.position, columns, 5u) - 0.5)
        + 0.16 * s.chip + 0.05 * s.grit;
    let course = floor(row);
    let shift = noise(vec2f(wrap(course, height) / height, 0.31), rows, 7u);
    let col = width * s.position.x + 1.4 * shift + 0.7 * s.grain + 0.2 * s.chip;
    let a = abs(col - round(col));
    let b = abs(row - course - 0.5);
    let gap = max(cut(a, 0.2), cut(0.5 - b, 0.19) * saturate(0.75 + 1.4 * s.grain + s.chip));
    let dome = saturate(2.4 * a) * saturate(2.4 * (0.5 - b));
    s.edge = a;
    s.groove = gap;
    s.relief = s.scar
        + p.groove_depth * (0.3 * dome + 0.12 * s.chip + 0.09 * shift - 0.62 * gap);
    let tone = noise(vec2f(col / width, course / height), columns, rows) - 0.5;
    s.stain = 0.22 * dome + 0.3 * tone + 0.1 * s.drift;
    return s;
}

// Shallow vertical folds under a smooth outer skin. Reads how many there are around and
// along the trunk, how dark and how high they are, and the strength of pale blotches.
fn fluted(s: BarkSample, uv: vec2f) -> BarkSample {
    let n = p.bark_form.numbers;
    let flutes = field_noise(s.position, n[0].x, n[0].y);
    let wrinkle = field_noise(uv + vec2f(0.0, 0.012 * s.drift + 0.004 * s.grain), 13.0, 85.0);
    let fold = cut(flutes - 0.23, 0.22);
    let line = saturate((wrinkle + 0.065 * s.grit - 0.76) * 7.0);
    let mottling = field_noise(s.position, 13.0, 16.0);
    let stain = 0.24 * (flutes - 0.5) + 0.153 * (mottling - 0.5) - 0.117 * line
        + n[1].x * cut(mottling - 0.68, 0.19);
    let lift = n[0].w * (flutes - 0.5) + 0.039 * wrinkle;
    return carve(s, 0.18 * line + n[0].z * fold, lift, stain, 0.0);
}

// Narrow pale streaks that break along the trunk. Reads how many there are around it and
// how whole they are.
fn striped(s: BarkSample, uv: vec2f) -> BarkSample {
    let n = p.bark_form.numbers[0];
    let column = uv.x + 0.021 * s.drift + 0.006 * s.grain + 0.002 * s.chip;
    let gap = cells(vec2f(column, s.position.y), structure_period(n.x), structure_period(2.0));
    let fleck = cut(gap, 0.19) * saturate(n.y + 1.6 * s.grain + 0.4 * s.chip);
    return carve(s, 0.0, 0.055 * fleck + 0.04 * s.grain, 0.89 * fleck + 0.23 * (s.face - 0.5), fleck);
}

// Polished skin between tan, corky bands. Thin ribbons lift beside them.
fn polished(s: BarkSample, uv: vec2f) -> BarkSample {
    let at = uv + vec2f(0.0, 0.009 * s.drift + 0.003 * s.grain + 0.001 * s.grit);
    let pore = lenses(at, structure_period(4.0), structure_period(31.0), 0.6);
    let small = lenses(at + vec2f(0.31, 0.17), structure_period(13.0), structure_period(57.0), 0.34);
    let film = field_noise(at, 3.0, 37.0) - 0.5;
    let sheet = field_noise(at, 4.0, 13.0) + 0.05 * s.chip;
    let torn = saturate((sheet - 0.71) * 26.0);
    let rim = cut(sheet - 0.71, 0.035);
    return carve(
        s,
        0.12 * pore + 0.36 * rim,
        0.2 * pore + 0.1 * small + 0.1 * rim - 0.08 * torn + 0.05 * film,
        0.26 * film + 0.22 * pore + 0.12 * small + 0.14 * torn - 0.13 * rim,
        saturate(pore + 0.62 * small + 0.34 * rim),
    );
}

// Thin smooth bark with short dashes across it. Reads the strength of its cracks, height,
// colour and exposed inner bark, and how much its colour follows the grain.
fn banded(s: BarkSample, uv: vec2f) -> BarkSample {
    let n = p.bark_form.numbers;
    let at = uv + vec2f(0.0, 0.009 * s.drift + 0.003 * s.grain + 0.001 * s.grit);
    let mark = field_noise(at, 21.0, 109.0);
    let dash = saturate((mark + 0.039 * s.grit - 0.703) * 9.0);
    let lip = cut(mark - 0.694, 0.091);
    if p.bark_form.shape == PLATED {
        // Older trunks break into long plates.
        let seam = ridge(
            s.position.x * f32(structure_period(19.0))
                + 0.82 * s.grain + 0.27 * s.chip + 0.09 * s.grit
        );
        let crack = cut(seam, 0.22)
            * saturate(0.57 - 0.91 * s.drift + 0.59 * s.grain + 0.46 * s.chip);
        return carve(
            s,
            0.094 * dash + crack,
            0.12 * cut(seam - 0.24, 0.24) + 0.17 * s.grain,
            0.22 * (s.face - 0.5) + 0.16 * s.chip - 0.09 * dash - 0.12 * crack,
            0.23 * lip,
        );
    }
    let stripe = field_noise(at, 3.0, 31.0) - 0.5;
    return carve(
        s,
        n[0].x * 0.38 * dash,
        n[0].y * (0.13 * lip + 0.12 * stripe + 0.06 * s.grain),
        n[0].z * (0.136 * stripe + 0.17 * lip - 0.26 * dash) + n[1].x * s.grain,
        n[0].w * lip,
    );
}

// Tight bark with fine cracks and short dark dashes.
fn fine_grained(s: BarkSample, uv: vec2f) -> BarkSample {
    let crack = cells(s.position, structure_period(28.0), structure_period(9.0));
    let slit = field_noise(uv + vec2f(0.0, 0.01 * s.grain), 28.0, 118.0);
    let dash = saturate((slit - 0.78) * 8.0);
    return carve(
        s,
        0.39 * cut(crack, 0.16) * saturate(0.58 + 0.93 * s.drift) + 0.19 * dash,
        0.09 * s.grain + 0.051 * s.chip,
        -0.2 * dash + 0.12 * s.grain + 0.19 * (s.face - 0.5),
        0.0,
    );
}

// Pores that follow the circumference, even where a knot bends the grain. Reads how many
// there are around the trunk.
//
// On birches the skin also tears away in staggered sheets: these are how many there are around
// and along the trunk, how much the noise tears their edges and how far it bends them, the
// level where they tear, how dark the bare bark is, and the strength of the torn edge and of
// the lip above it.
fn pores(s: BarkSample, uv: vec2f) -> BarkSample {
    let n = p.bark_form.numbers;
    let aspen = p.bark_form.shape == ASPEN;
    let along = uv.y + 0.016 * s.drift + 0.006 * s.grain + 0.0018 * s.grit;
    let lenticel = field_noise(vec2f(uv.x, along), n[0].x, 134.0);
    let dash = saturate((lenticel + 0.078 * s.chip - select(0.735, 0.77, aspen)) * 9.0);
    let lift = 0.047 * cut(lenticel - 0.71, 0.09) + 0.025 * s.chip;
    if aspen {
        let eye = saturate(s.wound + s.core);
        return carve(
            s, 0.26 * dash + 0.39 * eye, lift, -0.29 * dash - 0.54 * eye - 0.21 * s.collar, 0.0,
        );
    }
    let sheet = field_noise(vec2f(s.position.x, along + n[1].x * s.chip), n[0].y, n[0].z)
        + n[0].w * s.chip + 0.096 * s.grit;
    let tear = n[1].y;
    let dark = n[1].z;
    let peeled = saturate((sheet - tear) * 18.0);
    let edge = cut(sheet - tear, 0.053);
    let lip = cut(sheet - tear + 0.07, 0.086);
    return carve(
        s,
        0.39 * dash + n[1].w * edge + dark * 0.53 * peeled,
        lift + n[2].x * lip - 0.067 * peeled,
        -dark * peeled - 0.3 * dash + 0.1 * lip - 0.047 + 0.12 * (sheet - 0.5),
        peeled,
    );
}

// Deep, long furrows that divide into narrow stringy splinters. Reads how many furrows there
// are around the trunk and how often they wander along it, the same for the splinters, and
// the width of a furrow.
fn stringy_furrows(s: BarkSample) -> BarkSample {
    let n = p.bark_form.numbers;
    let pos = s.position;
    let columns = structure_period(n[0].x);
    let line = noise(pos, columns, structure_period(n[0].y)) - 0.5;
    let ribs = field_noise(pos + vec2f(0.006 * s.chip, 0.0), n[0].z, n[0].w);
    let grooves = ridge(f32(columns) * pos.x + 0.78 * line + 0.29 * (ribs - 0.5) + 0.14 * s.chip);
    let seam = cut(grooves, n[1].x) * saturate(0.79 + s.grain + 0.54 * s.chip);
    let split = cut(ribs - 0.78, 0.17);
    return carve(
        s,
        saturate(0.91 * seam + 0.33 * split),
        0.14 * cut(grooves - 0.31, 0.3) + 0.34 * (ribs - 0.5),
        0.18 * s.grain + 0.26 * (ribs - 0.5) - 0.08 * seam,
        0.0,
    );
}

// Soft rounded nodules of uneven size.
fn nodules(s: BarkSample) -> BarkSample {
    let bumps = field_noise(s.position + vec2f(0.004 * s.chip, 0.0), 53.0, 46.0);
    let dome = smooth_unit((bumps - 0.37 + 0.13 * s.grain) * 2.2);
    return carve(
        s,
        0.39 * (1.0 - dome) * saturate(1.0 - 1.42 * bumps),
        0.41 * dome + 0.095 * s.chip,
        0.19 * s.grain + 0.23 * (dome - 0.5) + 0.22 * s.chip,
        0.0,
    );
}

// Overlapping scales with a broken lip on just one side of a flake. Reads how many there are
// around and along the trunk.
fn flaking_scales(s: BarkSample) -> BarkSample {
    let n = p.bark_form.numbers[0];
    let layer = field_noise(s.position, n.x, n.y);
    let scale = field_noise(s.position, 39.0, 51.0) - 0.5;
    let margin = layer + 0.32 * scale + 0.16 * s.chip + 0.06 * s.grit - 0.49;
    let worn = saturate(0.47 + 1.46 * s.grain + 1.27 * scale + 0.84 * s.chip);
    return carve(
        s,
        0.73 * cut(margin, 0.11) * worn + 0.21 * cut(scale, 0.1),
        0.23 * cut(margin - 0.14, 0.16) * worn + 0.34 * scale,
        0.17 * s.grain + 0.24 * s.chip + 0.23 * scale + 0.16 * (s.face - 0.5),
        0.0,
    );
}

// Plates that shed small flakes. Reads how many plates there are around and along the trunk,
// the width of the cracks between them, and how far their edges lift.
fn larch(s: BarkSample) -> BarkSample {
    let n = p.bark_form.numbers[0];
    let edge = field_noise(s.position, n.x, n.y) + 0.25 * s.chip + 0.09 * s.grit - 0.51;
    let crack = cut(edge, n.z) * saturate(0.71 + s.grain + 0.58 * s.chip);
    let flake = saturate((field_noise(s.position, 14.0, 21.0) + 0.1 * s.grit - 0.61) * 7.0);
    return carve(
        s,
        saturate(crack * 0.91 + 0.27 * flake),
        0.16 * s.face + 0.11 * s.chip + n.w * cut(edge - 0.12, 0.13),
        0.24 * s.grain + 0.16 * s.chip - 0.17 * flake,
        flake,
    );
}

// Blocks between crossing cracks.
fn blocks(s: BarkSample) -> BarkSample {
    let columns = structure_period(13.0);
    let col = s.position.x * f32(columns) + 0.21 * s.grain + 0.06 * s.chip;
    let place = vec2f(floor(col) / f32(columns), s.position.y);
    let row = s.position.y * f32(structure_period(9.0)) + 0.54 * noise(place, columns, 3u)
        + 0.075 * s.chip;
    return carve(
        s,
        max(cut(ridge(col), 0.25), cut(ridge(row), 0.21)),
        0.18 * min(ridge(col), ridge(row)),
        0.0,
        0.0,
    );
}

// Outer bark that splits across the trunk between smooth patches.
fn horizontal(s: BarkSample) -> BarkSample {
    let line = field_noise(s.position + vec2f(0.0, 0.012 * s.drift), 9.0, 57.0) + 0.09 * s.grit;
    let channel = 0.74 * cut(line - 0.52, 0.16) * saturate(0.52 + 1.68 * s.grain + s.chip);
    return carve(s, channel, 0.085 * s.grain + 0.14 * s.chip, 0.21 * s.drift - 0.13 * channel, 0.0);
}

// Long, torn strips of inner bark with finer fibres inside each strip.
fn strips(s: BarkSample) -> BarkSample {
    let strand = vec2f(s.position.x + 0.009 * s.grain + 0.002 * s.grit, s.position.y);
    let split = cells(strand, structure_period(21.0), structure_period(2.0));
    let fibre = field_noise(strand, 108.0, 6.0) - 0.5;
    let loose = cut(fibre + 0.09 * s.grit, 0.12) * saturate(0.62 + s.grain + 0.6 * s.chip);
    return carve(
        s,
        saturate(0.84 * cut(split, 0.18) + 0.42 * loose),
        0.56 * fibre + 0.16 * cut(split - 0.22, 0.21),
        0.33 * s.drift + 0.22 * s.grain + 0.28 * fibre,
        saturate(0.47 + 1.45 * fibre - 0.6 * s.drift),
    );
}

// Fibres between long gaps. The first number tells the kinds apart: 0 for soft fibres, 1 for
// the long strings of a stringybark, 2 for the hard ridges of an ironbark and 3 for the short
// fibres of a box.
fn fibrous(s: BarkSample) -> BarkSample {
    let kind = u32(p.bark_form.numbers[0].x);
    let stringy = kind == 1u;
    let iron = kind == 2u;
    let box = kind == 3u;
    let pos = s.position;
    let size = select(select(vec2f(31.0, 3.0), vec2f(23.0, 8.0), box), vec2f(17.0, 4.0), iron);
    let seam = cells(pos, structure_period(size.x), structure_period(size.y));
    let strand = select(vec2f(64.0, 9.0), vec2f(118.0, 4.0), stringy);
    let fibres = field_noise(pos + vec2f(0.002 * s.grit, 0.0), strand.x, strand.y);
    let row = pos.y * f32(structure_period(9.0));
    let tear = cut(ridge(3.0 * row + 0.5 * s.grain + 0.1 * s.chip), 0.18);
    let channel = cut(seam, select(select(0.2, 0.24, box), 0.38, iron));
    if iron {
        return carve(
            s,
            saturate(channel + 0.3 * cut(fibres - 0.41, 0.18) + 0.26 * tear),
            0.26 * s.face + 0.12 * s.chip,
            -0.16 + 0.2 * s.grain,
            0.0,
        );
    }
    if box {
        return carve(
            s,
            max(channel, 0.65 * tear),
            0.16 * s.chip + 0.12 * fibres,
            0.1 * s.grain + 0.11 * s.face,
            0.0,
        );
    }
    let loose = cut(fibres - 0.53, select(0.24, 0.12, stringy));
    return carve(
        s,
        saturate(channel * select(0.35, 0.62, stringy) + 0.37 * loose),
        select(0.29, 0.49, stringy) * (fibres - 0.5) + 0.09 * s.face,
        select(0.14 * s.face, 0.31 * s.grain + 0.22 * loose, stringy),
        0.0,
    );
}

// Staggered scales with raised lips and narrow gaps between them.
fn scaly(s: BarkSample) -> BarkSample {
    let v = s.position.y * f32(structure_period(9.0));
    let side = ridge(s.position.x * f32(structure_period(13.0)) + 0.26 * sin(TAU * v));
    let lip = ridge(v + 0.39 * (side * side) + 0.22 * s.chip);
    let channel = max(cut(lip, 0.26), 0.62 * cut(side, 0.23));
    let lift = 0.19 * s.face + 0.17 * cut(lip - 0.32, 0.31);
    return carve(s, channel, lift, 0.14 * cos(TAU * v), 0.0);
}

// Corky tan pores in short horizontal rows on a tight skin. With a first number of 1 the
// pores are long and pale, and ring a darker skin.
fn cherry(s: BarkSample, uv: vec2f) -> BarkSample {
    let at = uv + vec2f(0.0, 0.009 * s.drift + 0.003 * s.grain);
    let pore = lenses(at, structure_period(7.0), structure_period(23.0), 0.6);
    let small = lenses(at + vec2f(0.37, 0.21), structure_period(17.0), structure_period(67.0), 0.3);
    let film = field_noise(at, 4.0, 43.0) - 0.5;
    if p.bark_form.numbers[0].x != 0.0 {
        let long = lenses(at + vec2f(0.11, 0.4), structure_period(5.0), structure_period(43.0), 0.5);
        let line = max(max(pore, 0.8 * small), long);
        return carve(
            s, 0.1 * line, 0.17 * line + 0.05 * film, 0.14 * film + 0.08 * s.drift + 0.85 * line,
            0.5 * line,
        );
    }
    return carve(
        s,
        0.15 * pore,
        0.15 * pore + 0.07 * small + 0.05 * film + 0.05 * s.grain,
        0.17 * film + 0.14 * s.drift + 0.4 * pore + 0.2 * small,
        0.45 * pore + 0.2 * small,
    );
}

// Dark horizontal pores on a plain skin. Reads how many cells for them there are around and
// along the trunk, the share of cells with one, and their strength.
fn lenticels(s: BarkSample, uv: vec2f) -> BarkSample {
    let n = p.bark_form.numbers[0];
    let at = uv + vec2f(0.0, 0.01 * s.drift + 0.004 * s.grain + 0.001 * s.grit);
    let pore = lenses(at, structure_period(n.x), structure_period(n.y), n.z);
    let wrinkle = field_noise(at, 9.0, 83.0) - 0.5;
    return carve(
        s,
        0.3 * pore * n.w,
        n.w * (0.09 * pore + 0.06 * wrinkle) + 0.065 * s.grain,
        0.12 * s.drift + 0.1 * s.grain + 0.11 * wrinkle - 0.31 * pore * n.w,
        0.0,
    );
}

// Dark diamonds in loose rows, and small dashes, on a clean pale skin. Reads how many cells
// for diamonds there are around and along the trunk.
fn poplar(s: BarkSample, uv: vec2f) -> BarkSample {
    let n = p.bark_form.numbers[0];
    let at = uv + vec2f(0.0, 0.01 * s.drift + 0.004 * s.grain + 0.001 * s.grit);
    let wrinkle = field_noise(at, 9.0, 83.0) - 0.5;
    let diamond = marks(
        at + vec2f(0.006 * s.chip, 0.0), structure_period(n.x), structure_period(n.y), 0.33, true,
    );
    let eye = saturate(3.0 * diamond);
    let mark = max(eye, 0.75 * lenses(at, structure_period(17.0), structure_period(57.0), 0.36));
    return carve(
        s,
        0.42 * mark,
        0.05 * cut(eye - 0.35, 0.35) + 0.03 * wrinkle + 0.03 * s.grain,
        0.09 * s.drift + 0.06 * s.grain + 0.05 * wrinkle - 0.52 * mark,
        0.0,
    );
}

// Layers of shed bark, like the contours of a map. The first number tells the kinds apart:
// 0 for spots, 1 for small islands, 2 for long ribbons, and 3 for spots on pale bark with the
// wandering tunnels of moth larvae.
fn terraces(s: BarkSample) -> BarkSample {
    let kind = u32(p.bark_form.numbers[0].x);
    let lace = kind == 1u;
    let long = kind == 2u;
    let pale = kind == 3u;
    let pos = s.position;
    let columns = structure_period(13.0);
    let rows = structure_period(9.0);
    let size = select(vec2f(8.0, 7.0), vec2f(21.0, 3.0), long);
    var age = field_noise(pos, size.x, size.y) + 0.18 * s.chip + 0.07 * s.grit;
    if lace {
        age = cells(pos, columns, rows) * 0.48 + 0.3 * s.face + 0.14 * s.grain;
    }
    let terrace = age * select(4.0, 6.0, lace);
    let layer = saturate((floor(terrace) + 0.5) / 4.0);
    var channel = cut(ridge(terrace), 0.2) * select(0.115, 0.39, long);
    let lift = select(0.062, 0.18, long) * layer + 0.12 * cut(ridge(terrace) - 0.27, 0.2);
    var stain = (layer - 0.45) * select(select(1.12, 0.87, long), 0.32, pale);
    if pale {
        let v = pos.y * f32(rows);
        let line = pos.x * f32(columns) + 0.32 * sin(TAU * v) + 0.085 * sin(3.0 * TAU * v)
            + 0.4 * s.grain;
        let track = cut(ridge(line), 0.1) * saturate((noise(pos, columns, 4u) - 0.62) * 10.0);
        stain -= track * 0.73;
        channel += track * 0.24;
    }
    return carve(s, channel, lift, stain, 1.0 - layer);
}

// Gum bark that sheds in patches of several ages. Reads a kind, how many patches there are
// around and along the trunk, and how far the layers differ.
fn shed(base: BarkSample, uv: vec2f) -> BarkSample {
    var s = base;
    let n = p.bark_form.numbers[0];
    let kind = u32(n.x);
    let nx = period(n.y);
    let ny = period(n.z);
    let contrast = n.w;
    let at = uv + vec2f(
        0.058 * s.drift + 0.018 * s.grain + 0.008 * s.chip,
        0.074 * s.grain + 0.028 * s.chip,
    );
    let breakup = smooth_unit(0.46 + 1.23 * s.drift + 0.24 * s.grain);
    let age = (0.64 - 0.3 * breakup) * noise(at, nx, ny)
        + (0.36 + 0.3 * breakup) * noise(at, nx * 2u, ny * 2u)
        + 0.052 * s.chip + 0.024 * s.grit;
    let layer = 0.41 * smooth_unit((age - 0.33) * 19.0) + 0.38 * smooth_unit((age - 0.55) * 23.0)
        + 0.21 * smooth_unit((age - 0.71) * 26.0);
    let peel = min(min(abs(age - 0.35), abs(age - 0.57)), abs(age - 0.73));
    let edge = smooth_unit(1.0 - 30.0 * peel) * smooth_unit(0.7 + 0.9 * s.grain + 0.75 * s.chip);

    // Ribbons still hang from the broad patches.
    var ribbon = 0.0;
    var lip = 0.0;
    if kind == 0u {
        let half = max(u32(floor(f32(ny) / 2.0 + 0.5)), 2u);
        let seam = noise(at, nx * 4u, half) + 0.13 * s.grain;
        ribbon = smooth_unit((seam - 0.72) * 12.0) * smooth_unit(0.75 + 1.5 * s.drift);
        lip = ribbon * smooth_unit(1.0 - abs(seam - 0.78) * 17.0);
    }
    var powder = 0.0;
    if kind == POWDERY {
        powder = smooth_unit(0.52 + 0.74 * s.chip + 0.58 * s.grit + 0.3 * s.drift);
    }
    // Old bark clings in separate, upright flakes on the pale new skin.
    var spot = 0.0;
    if kind == SPOTTED {
        let cover = 0.62 * noise(at, nx, ny) + 0.38 * noise(at, nx * 3u, ny * 3u) + 0.06 * s.chip;
        spot = smooth_unit((cover - 0.57) * 26.0);
    }

    s.groove = contrast * (edge * 0.26 + 0.21 * ribbon) + 0.1 * s.ink;
    s.relief = s.scar + p.groove_depth
        * (0.029 * s.drift + 0.016 * s.grain
            + contrast * (0.081 * layer + 0.086 * edge + 0.17 * lip - 0.038 * ribbon)
            - 0.015 * s.ink + 0.05 * spot + 0.021 * powder);
    s.stain = contrast * (layer - 0.5 - 0.1 * edge - 0.12 * ribbon)
        - 0.3 * s.ink - 0.44 * spot + 0.043 * powder;
    s.fleck = select(layer, spot, kind == SPOTTED);
    s.rough = 0.13 * layer + 0.12 * powder + 0.046 * ribbon;
    return s;
}

// Bark that sheds in thin layers. Torn edges are saw-toothed steps, so each layer has a lit
// lip above the skin that it has exposed.
//
// Reads a kind, how many sheets there are around and along the trunk, the share that has
// come away and the contrast. The first two tones colour the skin below a sheet and the dry
// curled edge.
fn sheets(base: BarkSample, uv: vec2f) -> BarkSample {
    var s = base;
    let n = p.bark_form.numbers;
    let kind = u32(n[0].x);
    let layers = kind == OVERLAPPING;
    let curl = kind == CURLING;
    let nx = sheet_period(n[0].y);
    let ny = sheet_period(n[0].z);
    let shed = n[0].w;
    let contrast = n[1].x;
    let at = uv + vec2f(0.022, 0.012) * s.drift + 0.004 * s.chip;

    // One sheet spans a period of `phase`; its free margin lies at the wrap.
    let ragged = 0.18 * s.chip + 0.09 * s.grit;
    var phase = f32(ny) * at.y;
    var reach = 0.0;
    var offset = 0.2;
    if layers {
        // Long papery slabs split up the trunk and overlap sideways.
        phase = f32(nx) * at.x + 1.7 * (noise(at, nx, ny * 2u) - 0.5) + 0.9 * s.grain + 1.4 * ragged;
        reach = noise(at, nx, ny * 4u);
        offset = 0.33;
    } else if curl {
        phase += 1.7 * (noise(at, nx, ny) - 0.5) + 0.8 * s.grain + 1.2 * ragged;
        reach = noise(at, nx * 2u, ny);
        offset = 0.14;
    } else {
        // Broad sheets loosen in patches around an otherwise unbroken skin.
        let age = 0.7 * noise(at, nx, ny) + 0.3 * noise(at, nx * 3u, ny * 3u);
        phase += 3.4 * (age - 0.5) + 1.1 * s.grain + 1.7 * ragged;
        reach = noise(at, nx * 2u, ny * 2u);
    }
    let step = fract(phase);
    let torn = smooth_unit((reach - 1.0 + shed + offset + 0.4 * s.chip) * 7.0);
    let edge = torn * smooth_unit(1.0 - step * select(11.0, 9.0, layers));
    let bright = torn
        * smooth_unit(1.0 - abs(step - select(0.9, 0.86, layers)) * select(12.0, 9.0, layers));
    // The youngest skin is strongest beside the edge and weathers away from it.
    let bare = torn * smooth_unit(select(1.25, 1.05, layers) - step * 1.6)
        * (0.6 + 0.6 * noise(at, nx, ny));

    var pore = 0.0;
    if curl {
        let place = uv + vec2f(0.01 * s.grain, 0.007 * s.drift);
        pore = lenses(place, sheet_period(9.0), sheet_period(46.0), 0.55);
    } else if !layers {
        let place = uv + vec2f(0.0, 0.007 * s.drift);
        pore = 0.42 * lenses(place, sheet_period(11.0), sheet_period(41.0), 0.3);
    }
    let film = noise(vec2f(uv.x, at.y), 4u, sheet_period(select(37.0, 53.0, curl))) - 0.5;
    var lamina = 0.0;
    if layers {
        lamina = noise(at + vec2f(0.01 * s.chip, 0.0), sheet_period(67.0), 6u) - 0.5;
    }
    let bloom = noise(at, 9u, 7u) - 0.5;
    // Broad worn panes sit between the torn margins of loose sheets.
    var pane = 0.0;
    if !curl && !layers {
        let worn = noise(at, nx, ny * 2u) + 0.16 * s.chip + 0.1 * s.grit;
        pane = smooth_unit((worn - 0.56) * 13.0);
    }

    s.groove = saturate(contrast * (0.74 * edge + 0.13 * bare) + 0.3 * pore);
    s.relief = s.scar + p.groove_depth
        * (contrast * (0.19 * torn * step + 0.17 * bright - 0.3 * edge)
            + 0.045 * film + 0.24 * lamina + 0.05 * s.grain - 0.05 * pore);
    s.stain = 0.12 * bloom + 0.07 * pane + 0.09 * film + 0.2 * lamina - 0.24 * edge * contrast
        - select(0.16, 0.27, curl) * pore;
    let under = p.bark_form.tones[0].xyz;
    let dry = p.bark_form.tones[1].xyz;
    s.tint = 1.0 + contrast * (max(bare, 0.6 * pane) * (under - 1.0) + bright * (dry - 1.0));
    s.rough = 0.06 * bright - 0.11 * bare;
    return s;
}

// Small brittle scales that fall from smooth bark and leave scars like a jigsaw. Reads the
// size of the scales and the depth of their edges. The tones colour the old skin, fresh scars
// and worn ones.
fn flakes(base: BarkSample, uv: vec2f) -> BarkSample {
    var s = base;
    let scale = p.bark_form.numbers[0].x;
    let depth = p.bark_form.numbers[0].y;
    let count = array<vec2u, 4>(
        flake_period(vec2f(6.0, 5.0), scale), flake_period(vec2f(15.0, 12.0), scale),
        flake_period(vec2f(31.0, 25.0), scale), flake_period(vec2f(13.0, 11.0), scale),
    );
    let at = uv + vec2f(
        0.024 * s.drift + 0.017 * s.grain + 0.011 * s.chip,
        0.021 * s.grain + 0.013 * s.chip,
    );
    let age = 0.5 * noise(at, count[0].x, count[0].y) + 0.35 * noise(at, count[1].x, count[1].y)
        + 0.15 * noise(at, count[2].x, count[2].y) + 0.07 * s.chip + 0.05 * s.grit;
    let fresh = smooth_unit((age - 0.565) * 34.0);
    let worn = smooth_unit((age - 0.45) * 30.0) * (1.0 - fresh);
    let rim = max(
        smooth_unit(1.0 - abs(age - 0.565) * 46.0),
        0.7 * smooth_unit(1.0 - abs(age - 0.45) * 52.0),
    );
    let lip = smooth_unit(1.0 - abs(age - 0.541) * 50.0);
    // Thin cracks mark the next scales to lift inside the persistent skin.
    let seam = smooth_unit(1.0 - 7.0 * cells(at, count[3].x, count[3].y)) * (1.0 - fresh)
        * saturate(0.3 + 2.0 * s.grain);

    s.groove = 0.42 * rim + 0.33 * seam;
    s.relief = s.scar + depth
        * (0.13 * (1.0 - fresh) - 0.05 * worn + 0.08 * lip + 0.05 * s.chip - 0.17 * rim
            - 0.1 * seam);
    s.stain = 0.12 * s.drift + 0.09 * s.chip + 0.05 * lip - 0.1 * rim;
    let tones = p.bark_form.tones;
    s.tint = (1.0 - worn - fresh) * tones[0].xyz + fresh * tones[1].xyz + worn * tones[2].xyz;
    s.rough = -0.1 * fresh;
    return s;
}

fn flake_period(count: vec2f, scale: f32) -> vec2u {
    return vec2u(clamp(floor(count / scale + 0.5), vec2f(2.0), vec2f(239.0)));
}

// A cane-like stem, smooth between narrow leaf scars. Reads how many scars there are along
// it and how dark they are.
fn cane(base: BarkSample, uv: vec2f) -> BarkSample {
    var s = base;
    let n = p.bark_form.numbers[0];
    let rows = sheet_period(n.x);
    // Scars tilt a little and thicken where the sheath joined the stem.
    let ring = f32(rows) * uv.y + 0.16 * s.drift + 0.045 * s.grain + 0.016 * s.chip;
    let step = fract(ring);
    let width = 0.05 + 0.045 * noise(uv, 5u, rows);
    let scar = smooth_unit(1.0 - min(step, 1.0 - step) / width);
    let collar = smooth_unit(1.0 - abs(step - 0.17) * 9.0);
    let checks = noise(uv + vec2f(0.004 * s.grain, 0.0), 71u, rows) - 0.5;
    let bloom = noise(uv, 7u, 5u) - 0.5;
    s.groove = n.y * 0.62 * scar;
    s.relief = p.groove_depth * (0.12 * collar - 0.2 * scar + 0.05 * checks + 0.03 * s.grain);
    s.stain = -0.32 * n.y * scar + 0.1 * collar + 0.17 * bloom + 0.1 * checks + 0.05 * s.chip
        + 0.04 * s.grit;
    return s;
}

// A dense mat of roots that covers the old leaf bases.
fn root_mat(s: BarkSample) -> BarkSample {
    let pos = s.position;
    let strands = evergreen_noise(pos + vec2f(0.013 * s.grain, 0.0), 97.0, 19.0) - 0.5;
    let tangle = evergreen_noise(pos + vec2f(0.018 * s.chip, 0.0), 53.0, 35.0) - 0.5;
    return press(
        s,
        0.46 * band(strands + 0.17 * s.grit, 0.17) + 0.21 * band(tangle, 0.13),
        0.31 * strands + 0.29 * tangle + 0.21 * s.chip,
        0.49 * strands + 0.37 * tangle + 0.12 * s.drift - 0.12,
        0.0,
    );
}

// Staggered leaf bases. Two crossing families of diagonals give a continuous spiral of
// sockets without a step at a texture boundary.
//
// Reads how many bases there are around and along the stem, how far they bow, the depth of
// the gaps between them, the scale and offset of their colour, and 1 where pale stalks
// project from darker fibres.
fn leaf_bases(s: BarkSample, uv: vec2f) -> BarkSample {
    let n = p.bark_form.numbers;
    let across = f32(evergreen_period(n[0].x)) * (uv.x + 0.074 * s.grain + 0.037 * s.chip)
        + 0.06 * s.grit + 0.14 * s.drift;
    let along = f32(evergreen_period(n[0].y))
        * (uv.y + 0.034 * s.drift + 0.021 * s.grain + 0.011 * s.chip) + 0.05 * s.grit;
    let bow = n[0].z * cos(2.0 * TAU * across) + 0.041 * sin(TAU * along);
    let a = across + along + bow;
    let b = along - across + bow;
    let outer = max(band(a, 0.14), band(b, 0.14));
    let bevel = max(band(a - 0.1, 0.18), band(b - 0.1, 0.18));
    let top = fract(a) + fract(b) - 1.0;
    let bend = vec2f(0.015 * sin(2.0 * TAU * s.position.y), 0.0);
    let fibres = evergreen_noise(s.position + bend, 85.0, 7.0) - 0.5;
    if n[1].z != 0.0 {
        let foot = band(a - 0.48, 0.44) * band(b - 0.48, 0.46);
        let stub = saturate(2.7 * foot + 0.48 * s.chip - 0.16) * saturate(0.81 + s.grain + s.drift);
        return press(
            s,
            0.31 * outer * saturate(0.4 + s.grain + s.chip) + 0.2 * band(fibres, 0.16),
            0.42 * stub + 0.37 * fibres + 0.16 * s.chip,
            0.65 * fibres + 0.54 * stub + 0.23 * s.grain,
            stub,
        );
    }
    let colour = 0.27 * top + 0.31 * bevel - 0.24 * outer + 0.43 * fibres + 0.53 * s.drift;
    return press(
        s,
        n[0].w * outer,
        0.186 * bevel + 0.194 * top + 0.19 * fibres,
        n[1].x * colour + n[1].y,
        saturate(0.5 + 0.46 * top - outer),
    );
}

// Rings where old leaves or branches stood.
//
// Reads how many rings there are along the stem, their width, depth and height, how many
// checks there are around it and their depth, how far the rings swing up and down, 1 where
// they are broken, and 1 where resin has sealed long cracks.
fn leaf_rings(s: BarkSample, uv: vec2f) -> BarkSample {
    let n = p.bark_form.numbers;
    let interruption = evergreen_noise(uv, 9.0, 14.0);
    let lines = f32(evergreen_period(n[0].x)) * uv.y + 0.31 * s.grain + 0.096 * s.chip
        + 0.042 * s.grit + 0.23 * s.drift + n[1].z * cos(TAU * uv.x);
    let coverage = select(
        0.67 + 0.46 * interruption, saturate(6.0 * interruption - 3.51), n[1].w != 0.0,
    );
    let scar = band(lines, n[0].y) * coverage;
    let lip = band(lines - 0.105, 0.125) * coverage;
    let columns = f32(evergreen_period(n[1].x));
    let checks = band(columns * s.position.x + 0.18 * s.chip, 0.119) * saturate(3.0 * s.drift + 0.22);
    var channel = n[0].z * scar + n[1].y * checks;
    var colour = 0.17 * lip - 0.22 * scar + 0.142 * s.drift + 0.19 * (interruption - 0.5)
        - 0.1 * checks;
    if n[2].x != 0.0 {
        let fissure = cells(s.position, evergreen_period(12.0), evergreen_period(4.0));
        let seam = saturate(1.0 - 6.0 * fissure) * saturate(0.48 - 1.62 * s.drift);
        channel += 0.68 * seam;
        colour -= 0.19 * seam;
    }
    return press(s, channel, n[0].w * lip + 0.058 * s.grain + 0.075 * s.drift, colour, lip);
}

// Interrupted folds around the stem, left by old whorls of branches.
fn folds(s: BarkSample, uv: vec2f) -> BarkSample {
    let crease = evergreen_noise(s.position, 6.0, 23.0) - 0.5;
    let line = f32(evergreen_period(11.0)) * uv.y + 0.58 * s.grain + 0.31 * s.chip + 0.31 * crease
        + 0.12 * s.grit;
    let fold = band(line, 0.21) * saturate(0.63 + 1.36 * crease + 0.79 * s.grain);
    let scale = band(crease + 0.22 * s.chip, 0.13) * saturate(0.39 + 1.26 * s.drift);
    return press(
        s,
        0.73 * fold + 0.46 * scale,
        0.18 * band(line - 0.17, 0.18) + 0.21 * crease + 0.13 * s.chip,
        0.29 * s.grain + 0.25 * crease - 0.2 * fold,
        scale,
    );
}

// Skin dimpled as if by a hammer. Small round flakes drop from it and leave darker or rusty
// scars. The first tone colours the skin, and the second is added where a scar is rusty.
fn hammered(base: BarkSample, uv: vec2f) -> BarkSample {
    let at = uv + vec2f(0.02 * base.grain + 0.004 * base.chip, 0.016 * base.drift + 0.004 * base.grit);
    let dent = saturate(1.7 * cells(at, evergreen_period(24.0), evergreen_period(27.0)));
    let plate = max(
        marks(at, evergreen_period(12.0), evergreen_period(16.0), 0.36, false),
        marks(at + vec2f(0.27, 0.41), evergreen_period(25.0), evergreen_period(32.0), 0.3, false),
    );
    let scar = saturate(6.0 * plate + 1.3 * base.chip);
    let rim = select(0.0, band(saturate(plate) - 0.1, 0.1), plate > 0.0);
    let rust = scar * saturate(2.6 * evergreen_noise(at, 12.0, 16.0) - 0.9);
    let rows = evergreen_period(9.0);
    let line = band(f32(rows) * uv.y + 0.4 * base.drift + 0.1 * base.grain, 0.022)
        * saturate(3.0 * noise(uv, 7u, rows) - 1.2);
    var s = press(
        base,
        0.3 * rim + 0.3 * line,
        -0.07 * dent - 0.05 * scar + 0.05 * base.chip,
        0.1 * base.drift + 0.08 * base.chip - 0.07 * dent - 0.12 * scar - 0.16 * line,
        0.0,
    );
    s.tint = p.bark_form.tones[0].xyz + rust * p.bark_form.tones[1].xyz;
    return s;
}

// Thin sheets that flake away. Reads how many there are around and along the trunk and the
// depth of their edges.
fn ochre_flakes(s: BarkSample) -> BarkSample {
    let n = p.bark_form.numbers[0];
    let islands = evergreen_noise(s.position, n.x, n.y) + 0.12 * s.chip + 0.049 * s.grit;
    let plate = islands * 3.1;
    let seam = band(plate, 0.112);
    let lip = band(plate - 0.09, 0.108);
    let age = floor(plate) / 3.0;
    return press(
        s,
        n.z * seam,
        0.155 * lip + 0.14 * age + 0.09 * s.chip,
        (age - 0.5) * 0.46 + 0.23 * lip - 0.21 * seam,
        saturate(age + lip * 0.41),
    );
}

// The fibres shared by torn leaf sheaths, yews and ridged fibrous bark.
fn long_fibre(s: BarkSample) -> f32 {
    return evergreen_noise(s.position + vec2f(0.013 * s.grain, 0.0), 82.0, 6.0) - 0.5;
}

// Interlaced remnants of torn leaf sheaths.
fn leaf_sheaths(s: BarkSample) -> BarkSample {
    let pos = s.position;
    let fibre = long_fibre(s);
    let line = f32(evergreen_period(18.0)) * pos.x + 0.43 * s.drift + 0.083 * s.chip;
    let locks = band(37.0 * pos.x + 15.0 * pos.y + 0.48 * s.drift, 0.22)
        + band(48.0 * pos.x - 17.0 * pos.y + 0.64 * s.grain, 0.18);
    let split = band(line, 0.175) * saturate(0.93 + 1.15 * s.grain);
    return press(
        s,
        0.34 * split + 0.13 * locks,
        0.25 * fibre + 0.13 * locks,
        0.52 * fibre + 0.19 * locks + 0.18 * s.grain - 0.15,
        0.0,
    );
}

// Flaps of thin bark over broad ridges.
fn yew(s: BarkSample) -> BarkSample {
    let fibre = long_fibre(s);
    let line = f32(evergreen_period(7.0)) * s.position.x + 0.43 * s.drift + 0.083 * s.chip;
    let split = band(line, 0.175) * saturate(0.93 + 1.15 * s.grain);
    let rim = band(line - 0.136, 0.19);
    let skin = 2.67 * (evergreen_noise(s.position, 13.0, 3.0) + 0.088 * s.chip);
    let flap = band(skin - 0.105, 0.135);
    let flake = saturate(floor(skin) * 0.45);
    return press(
        s,
        0.44 * band(skin, 0.14) + 0.33 * split,
        0.21 * flap + 0.19 * rim,
        0.31 * flap + 0.46 * fibre + 0.41 * (flake - 0.48),
        flake,
    );
}

// Ridges of fibrous bark with cracks across them. Reads how many ridges there are around the
// trunk, how often they wander along it, how many cracks there are along it, how often those
// are open, and the depth of the splits and of the cracks.
fn fibre_ridges(s: BarkSample) -> BarkSample {
    let n = p.bark_form.numbers;
    let fibre = long_fibre(s);
    let columns = evergreen_period(n[0].x);
    let bend = noise(s.position, columns, evergreen_period(n[0].y)) - 0.5;
    let line = f32(columns) * s.position.x + 0.43 * s.drift + 0.083 * s.chip + 0.95 * bend
        + 0.22 * fibre + 0.12 * s.grit;
    let open = saturate(0.62 + 1.2 * s.grain + 0.72 * s.chip);
    let split = band(line, 0.175) * open;
    let rim = band(line - 0.136, 0.19) * open;
    let scale = noise(s.position, columns, evergreen_period(n[0].z)) - 0.5;
    let crossing = band(scale + 0.19 * s.chip + 0.08 * s.grit, 0.12)
        * saturate(n[0].w - 1.27 * s.drift);
    return press(
        s,
        n[1].x * split + n[1].y * crossing,
        0.17 * rim + 0.29 * fibre + 0.17 * bend + 0.22 * scale,
        0.12 * rim + 0.46 * fibre + 0.21 * s.drift - 0.21 * crossing + 0.16 * s.chip,
        rim,
    );
}

// Rows of six-sided frond scars, each with a pale rim and small pits.
fn frond_scars(s: BarkSample, uv: vec2f) -> BarkSample {
    let along = uv.y * 6.0 + 0.05 * s.chip;
    let foot = floor(along);
    var hex = 9.0;
    var d = vec2f(0.0);
    for (var i = 0; i < 2; i++) {
        let row = foot + f32(i);
        let across = uv.x * 6.0 + wrap(row, 2.0) * 0.5 + 0.06 * s.grain;
        let away = vec2f(fract(across) - 0.5, along - row);
        let near = 2.0 * max(abs(away.x), 0.5 * abs(away.x) + 0.75 * abs(away.y));
        if near < hex {
            hex = near;
            d = away;
        }
    }
    let scar = saturate((0.66 - hex) * 9.0);
    let rim = saturate(1.0 - abs(hex - 0.7) * 8.0);
    let gap = saturate((hex - 0.86) * 7.0);
    let nearest = min(length(d + vec2f(0.0, 0.12)), length(vec2f(abs(d.x) - 0.17, d.y - 0.04)));
    let pit = saturate(1.0 - 8.0 * nearest);
    let fibre = noise(s.position, 97u, 23u) - 0.5;
    return press(
        s,
        0.62 * gap + 0.34 * pit,
        0.38 * rim + 0.12 * scar + 0.24 * fibre + 0.1 * s.grit,
        0.75 * rim + 0.42 * scar - 0.28 * gap - 0.4 * pit + 0.4 * fibre + 0.2 * s.drift,
        0.0,
    );
}

// Matted roots and fibres of tree ferns. Reads how many strands there are around and along
// the stem, and how many tangles there are along it.
fn frond_fibres(s: BarkSample) -> BarkSample {
    let n = vec4u(p.bark_form.numbers[0]);
    let strands = noise(s.position + vec2f(0.013 * s.grain, 0.0), n.x, n.y) - 0.5;
    let tangle = noise(s.position + vec2f(0.03 * s.chip, 0.0), 47u, n.z) - 0.5;
    let line = saturate(1.0 - abs(strands + 0.15 * s.grit) * 7.0);
    let knot = saturate(1.0 - abs(tangle) * 9.0);
    return press(
        s,
        0.42 * line + 0.24 * knot,
        0.42 * strands + 0.3 * tangle + 0.2 * s.chip,
        0.7 * strands + 0.42 * tangle + 0.2 * s.drift - 0.08,
        0.0,
    );
}

// Fine horizontal lines that wrap swollen, water-storing trunks.
fn girdle(base: BarkSample, uv: vec2f) -> BarkSample {
    var s = base;
    let strength = 0.7;
    let rows = structure_period(5.0);
    let line = f32(rows) * uv.y + 0.34 * s.drift + 0.06 * s.grain;
    let near = abs(line - round(line));
    let mark = smooth_unit(1.0 - near / (0.035 + 0.05 * noise(uv, 6u, rows)))
        * smooth_unit(0.4 + 2.4 * noise(uv, 4u, rows));
    s.groove = saturate(s.groove + 0.5 * strength * mark);
    s.relief += strength * (0.12 * smooth_unit(1.0 - abs(near - 0.1) * 11.0) - 0.17 * mark);
    s.stain -= 0.24 * strength * mark;
    return s;
}

// The broad bases of thorns, which stand proud of the bark around them.
fn thorn_bases(base: BarkSample, uv: vec2f) -> BarkSample {
    var s = base;
    let count = f32(p.bark_form.thorns);
    let at = (uv + vec2f(s.drift * 0.084 + s.chip * 0.006, s.grain * 0.047)) * count;
    let cell = floor(at);
    let id = cell_id(cell, vec2u(p.bark_form.thorns));
    if sample_noise(id % 97u, 1u) < 0.3 {
        return s;
    }
    let size = 0.105 + 0.143 * sample_noise(id % 97u, 2u);
    // Each fits inside its cell, so even the raised outer collar has no seam.
    let pad = 1.23 * size;
    let place = vec2f(sample_noise(id % 97u, 3u), sample_noise(id % 97u, 4u));
    let d = length(at - cell - pad - (1.0 - 2.0 * pad) * place) / size;
    let spines = (p.bark_form.traits & SPINES) != 0u;
    let boss = max(0.0, 1.0 - d);
    let collar = 1.0 - smooth_unit(abs(d - 0.87) * 5.0);
    let rim = 1.0 - smooth_unit(abs(d - 1.02) * 5.0);
    let cover = smooth_unit(boss * 4.0);
    s.relief = s.relief * (1.0 - cover) + 0.91 * boss + 0.17 * collar;
    s.groove = max(s.groove * (1.0 - cover), 0.86 * rim);
    s.stain += 0.21 * collar - select(0.36, 0.62, spines)
        * smooth_unit((boss - select(0.66, 0.05, spines)) * 4.0);
    return s;
}

// The bark at `uv`. `ink` is the share of it that a moth larva's tunnel covers.
fn sample_bark(uv: vec2f, ink: f32) -> BarkSample {
    var s = bark_fields(uv);
    s.ink = ink;
    switch p.bark_form.shape {
        case FRACTURED: { s = split_bark(s); }
        case WARTY: { s = warty(s, uv); }
        case CORKY: { s = corky(s, uv); }
        case HICKORY: { s = hickory(s, uv); }
        case TILED: { s = tiled(s); }
        case FLUTED: { s = fluted(s, uv); }
        case STRIPED: { s = striped(s, uv); }
        case POLISHED: { s = polished(s, uv); }
        case BANDED, PLATED: { s = banded(s, uv); }
        case FINE_GRAINED: { s = fine_grained(s, uv); }
        case BIRCH, ASPEN: { s = pores(s, uv); }
        case STRINGY_FURROWS: { s = stringy_furrows(s); }
        case NODULES: { s = nodules(s); }
        case FLAKING_SCALES: { s = flaking_scales(s); }
        case LARCH: { s = larch(s); }
        case BLOCKS: { s = blocks(s); }
        case HORIZONTAL: { s = horizontal(s); }
        case STRIPS: { s = strips(s); }
        case FIBROUS: { s = fibrous(s); }
        case SCALY: { s = scaly(s); }
        case CHERRY: { s = cherry(s, uv); }
        case LENTICELS: { s = lenticels(s, uv); }
        case POPLAR: { s = poplar(s, uv); }
        case TERRACES: { s = terraces(s); }
        case SHED: { s = shed(s, uv); }
        case SHEETS: { s = sheets(s, uv); }
        case FLAKES: { s = flakes(s, uv); }
        case CANE: { s = cane(s, uv); }
        case ROOT_MAT: { s = root_mat(s); }
        case LEAF_BASES: { s = leaf_bases(s, uv); }
        case LEAF_RINGS: { s = leaf_rings(s, uv); }
        case FOLDS: { s = folds(s, uv); }
        case HAMMERED: { s = hammered(s, uv); }
        case OCHRE_FLAKES: { s = ochre_flakes(s); }
        case LEAF_SHEATHS: { s = leaf_sheaths(s); }
        case YEW: { s = yew(s); }
        case FIBRE_RIDGES: { s = fibre_ridges(s); }
        case FROND_SCARS: { s = frond_scars(s, uv); }
        case FROND_FIBRES: { s = frond_fibres(s); }
        default: {}
    }
    if (p.bark_form.traits & GIRDLED) != 0u { s = girdle(s, uv); }
    if p.bark_form.thorns != 0u { s = thorn_bases(s, uv); }
    return s;
}
