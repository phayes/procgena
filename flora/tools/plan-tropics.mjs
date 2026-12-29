// Plans for large-leaved plants of the tropics, after src/nature/{tropics,canopy}.js of
// ProcThreeTree. `flora_plan_tropics.wesl` draws them.
import { all, grid, herb, nothing, times } from './plan-layout.mjs'
import { ball, corolla, leaf, net, petalsOf, strap, traced, trumpet } from './plan-growth.mjs'
import { egg, heart, hood, lamina, lance, pulp } from './plan-flesh.mjs'

const tube = (rows, cols) => net(rows, cols, (rows + 1) * cols)

/**
 * A clump of heart-shaped leaves on stalks. `long` is the length of a leaf, `high` and `wide` the
 * place of the leaves, `pitch` how steep the outermost and the innermost ones stand, and `stalk`
 * the radius of a stalk. Leaves with `lobes` are cut into that many on each side.
 */
const clumps = {
    ear: { long: 0.5, high: 0.66, wide: 0.44, pitch: [-0.8, 1.3], shape: { lobe: 0.33, width: 0.5, sharp: 0.85, gap: 0.03 }, stalk: 0.02, rows: 36, cols: 14, wave: 0.07, droop: 0.16, quilt: 0.006, look: 'faintRibs' },
    taro: { long: 0.52, high: 0.66, wide: 0.42, pitch: [-0.75, 0.5], shape: { lobe: 0.34, width: 0.42, sharp: 0.7, gap: 0.03 }, stalk: 0.021, rows: 36, cols: 14, wave: 0.07, droop: 0.2 },
    caladium: { long: 0.37, high: 0.66, wide: 0.5, pitch: [-0.85, 0.05], shape: { lobe: 0.5, width: 0.54, sharp: 1.5, gap: 0.12, shoulder: 0.02 }, stalk: 0.007, rows: 27, cols: 16, wave: 0.05, droop: 0.12, tile: 3, fold: 0.1, bunched: 0.78, look: 'panelled' },
    anthurium: { long: 0.36, high: 0.56, wide: 0.42, pitch: [-0.6, 0.3], shape: { lobe: 0.3, width: 0.36, sharp: 0.9, gap: 0.02 }, stalk: 0.0075, rows: 28, cols: 12, wave: 0.03, droop: 0.16 },
    monstera: { long: 0.5, high: 0.66, wide: 0.5, pitch: [-0.85, 0.2], shape: { lobe: 0.3, width: 0.56, sharp: 0.42, gap: 0.02 }, stalk: 0.013, lobes: 8, cleftRows: 12, bow: 0.1, sway: 0.025, droop: 0.24 },
    split: { long: 0.5, high: 0.62, wide: 0.52, pitch: [-0.6, 0.5], shape: { lobe: 0.36, width: 0.52, sharp: 0.85, gap: 0.03 }, stalk: 0.0125, lobes: 9, cleftRows: 16, bow: 0.12, sway: 0.06, droop: 0.24 },
}
const clump = ({ long, high, wide, pitch, stalk, lobes = 0, cleftRows = 0, bow = 0, sway = 0 }) =>
    [long, high, wide, ...pitch, stalk, lobes, cleftRows, bow, sway]
const heartLeaf = ({ shape, rows = 12, cols = 4, look = 'ribbed', ...s }) =>
    lamina({ outline: heart(shape), rows, cols, look, fold: 0.2, quilt: 0.012, veined: true, ...s })

// Tables of every form. Those in `own` take the place of these.
const tables = {
    clump: clump(clumps.ear), broad: heartLeaf(clumps.ear),
    hood: lamina({ outline: heart({ lobe: 0.3, width: 0.46, sharp: 0.62, gap: 0.015, shoulder: 0.1 }), rows: 20, cols: 8, tile: 3, droop: 0.1, fold: 0.24, quilt: 0.022, look: 'waxy' }),
    strap: strap({ rows: 14, cols: 6, fold: 0.5, power: 0.3, flare: -0.3, look: 'lighter' }),
    bract: strap({ rows: 10, cols: 6, tile: 3, fold: 0.55, power: 0.62, flare: -0.35, look: 'glowing' }),
    tongue: strap({ rows: 6, cols: 4, tile: 3, fold: 1, power: 0.4, flare: 0.9 }),
    berry: pulp({ rows: 4, cols: 6, keel: 0, neck: 0.8 }),
    skirt: corolla({ width: 0.36, round: 5, curl: 0.5 }), collar: corolla({ width: 0.32, round: 5, curl: 0.5 }),
}
const own = {
    banana: { berry: pulp({ rows: 5, cols: 5, outline: 'finger', keel: 0, neck: 0.5, bend: 0.38 }) },
    vase: {
        strap: strap({ rows: 20, cols: 8, fold: 0.75, power: 0.3, flare: 0.1, look: 'powderBands' }),
        bract: strap({ rows: 5, cols: 4, tile: 3, fold: 0.7, power: 0.5, flare: -0.9, look: 'rising' }),
    },
    paradise: {
        broad: lamina({ outline: egg({ width: 0.2, waist: 0.72, blunt: 0.72, start: 0.06, ahead: 0.05 }), rows: 12, cols: 8, droop: 0.16, fold: 0.42, wave: 0.05, quilt: 0.006, veined: true }),
        bract: strap({ rows: 7, cols: 4, tile: 3, fold: 0.7, power: 0.62, flare: -0.2, look: 'bright' }),
    },
    peace: {
        broad: lamina({ outline: lance({ width: 0.2, waist: 0.72, blunt: 0.85, ahead: 0.07 }), rows: 14, cols: 6, droop: 0.5, fold: 0.34, wave: 0.1, quilt: 0.01, veined: true }),
        hood: lamina({ outline: hood({ width: 0.4, waist: 0.68, blunt: 0.7, start: 0.05, ahead: 0.02 }), rows: 12, cols: 8, tile: 3, droop: -0.12, fold: 0.5, quilt: 0, look: 'hooded' }),
    },
    croton: { strap: strap({ rows: 9, cols: 6, fold: 0.4, power: 0.62, look: 'croton' }) },
    prayer: {
        broad: lamina({ outline: egg({ width: 0.31, waist: 0.85, blunt: 0.55, ahead: 0.02 }), rows: 21, cols: 8, droop: 0.14, fold: 0.18, quilt: 0.008, bunched: 0.72, sweep: 0.15, look: 'painted' }),
    },
    ginger: {
        strap: strap({ rows: 8, cols: 4, fold: 0.4, power: 0.6, look: 'paleRib' }),
        bract: strap({ rows: 3, cols: 4, tile: 3, fold: 0.2, power: 0.4, flare: 0.3, look: 'waxTip' }),
    },
    pandanus: { strap: strap({ rows: 9, cols: 4, fold: 0.85, power: 0.3, flare: -1.25, look: 'toothedRim' }) },
    ti: { strap: strap({ rows: 30, cols: 14, fold: 0.33, flare: 0.035, ripple: 0.074 }) },
}
for (const [form, s] of Object.entries(clumps)) own[form] = { clump: clump(s), broad: heartLeaf(s) }

const stalk = (cols) => grid(6, cols)
const hearts = (n, trunk = nothing) => (count, t) => [count + n, all(times(count + n, all(grid(7, 6), leaf(t.broad))), trunk)]
const cleft = (n, form, trunk = nothing) => (count) => [count + n, all(
    times(count + n, all(grid(7, 6), times(2 * clumps[form].lobes, net(clumps[form].cleftRows, 4)), traced(7, 4))), trunk)]
// For each form the leaves and stalks that bend on their own, and the space for all of them.
const forms = {
    ear: hearts(0, tube(12, 14)),
    taro: hearts(0),
    caladium: hearts(0),
    anthurium: (count, t) => [count + 8, all(hearts(3)(count, t)[1], times(5, all(stalk(5), leaf(t.hood), tube(8, 8))))],
    monstera: cleft(3, 'monstera'),
    split: cleft(0, 'split', tube(12, 14)),
    banana: (n, t) => [n, all(
        tube(14, 14), times(n - 2, all(stalk(6), net(44, 12))), traced(5, 6), traced(12, 6), times(45, leaf(t.berry)), ball(7, 10))],
    bromeliad: (n, t) => [n + 1, all(times(n, leaf(t.strap)), grid(1, 7), times(23, leaf(t.bract)), times(9, leaf(t.berry)))],
    vase: (n, t) => [n + 1, all(times(n, leaf(t.strap)), grid(1, 7), times(84, leaf(t.bract)), times(11, trumpet(3, 6)))],
    paradise: (n, t) => [n + 5, all(
        times(n, all(stalk(6), leaf(t.broad))), times(5, all(stalk(6), tube(9, 10), times(6, leaf(t.bract)), times(2, leaf(t.tongue)))))],
    peace: (n, t) => [n + 9, all(
        times(n + 3, all(stalk(5), leaf(t.broad))), times(6, all(stalk(5), leaf(t.hood), grid(1, 7), ball(10, 9))))],
    croton: (n, t) => [8, times(8, all(traced(7, 6), times(19, leaf(t.strap))))],
    prayer: (n, t) => [n + 1, times(n + 1, all(stalk(5), leaf(t.broad)))],
    ginger: (n, t) => [11, all(
        times(7, all(traced(9, 6), times(11, leaf(t.strap)))),
        times(4, all(stalk(6), times(petalsOf(7, 1), leaf(t.skirt)), times(petalsOf(8, 1), leaf(t.collar)), ball(6, 10), times(48, leaf(t.bract)))))],
    pandanus: (n, t) => [19, all(tube(18, 11), times(13, tube(7, 6)), times(5, all(tube(9, 9), times(48, leaf(t.strap)))))],
    ti: (n, t) => [n + 1, all(tube(32, 10), times(n, leaf(t.strap)))],
}

const names = Object.keys(forms)
const species = ['Elephant Ear', 'Giant Water Taro', 'White Caladium', 'Flamingo Lily', 'Monstera', 'Split Leaf Philodendron',
    'Banana', 'Scarlet Bromeliad', 'Silver Vase Bromeliad', 'Bird of Paradise', 'Peace Lily', 'Croton', 'Prayer Plant',
    'Torch Ginger', 'Screw Pine', 'Red Ti Plant']
export const tropics = (nature) => Object.fromEntries(species.map((name) => {
    const s = nature[name], shapes = { ...tables, ...own[s.form] }
    return [name, herb('tropics', s, names.indexOf(s.form), ...forms[s.form](s.count, shapes), { tables: shapes })]
}))
