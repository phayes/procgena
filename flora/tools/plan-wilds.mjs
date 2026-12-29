// Plans for wild plants of the highlands, shores and marshes, after src/nature/{wilds,marsh,
// paramo}.js of ProcThreeTree. `flora_plan_wilds.wesl` draws them.
import { all, grid, herb, times } from './plan-layout.mjs'
import { ball, bloom, fan, flower, hair, leaf, net, petal, sheet, speck, stamens, strap, traced } from './plan-growth.mjs'

const tube = (rows, cols) => net(rows, cols, (rows + 1) * cols)

// Tables of every form. Those in `own` take the place of these.
const puya = (look) => sheet({ narrow: 1, widest: 0.08, tip: 1.05, fold: 0.4, cup: 0.1, tooth: 0.26, rows: 22, cols: 4, look })
const holly = (rows) => sheet({
    narrow: 0.35, widest: 0.55, tip: 0.75, tooth: 0.55, bite: 1.6, wave: 0.16, waves: 3, fold: 0.2, cup: 0.08, rows, cols: 4,
    rib: 0.34, look: 'silverRim',
})
const tables = {
    leaf: puya('thorny'),
    // Bracts on the flower stalk, and small ones between the flowers.
    clasp: sheet({ narrow: 1, widest: 0.1, tip: 1, cup: 0.5, rows: 4, cols: 2 }),
    bract: sheet({ narrow: 0.9, widest: 0.2, tip: 1, cup: 0.35, rows: 3, cols: 2 }),
    petal: sheet({ narrow: 0.8, widest: 0.5, tip: 0.55, cup: 0.7, tile: 2, rows: 3, cols: 2, light: [0.65, 1.15] }),
    foot: fan({ lobes: 2, depth: 0.24, tooth: 0, teeth: 1, span: 2.95, basal: 0.72, round: 0.55, droop: -0.12, pleat: 0.02, rows: 3 }),
    blade: strap({ rows: 12, cols: 6, flare: 0.63, power: 0.66, fold: 0.42, ripple: 0.053, look: 'felted' }),
    skirt: strap({ rows: 10, cols: 4, fold: 0.43, ripple: 0.31, power: 0.77 }),
    ray: strap({ rows: 9, cols: 6, tile: 2, fold: 0.33, power: 0.55, flare: 0.37, ripple: 0.055 }),
}
const own = {
    vellozia: {
        leaf: sheet({ narrow: 0.9, widest: 0.2, tip: 1, fold: 0.42, cup: 0, rows: 7, cols: 2 }),
        petal: petal({ tip: 0.95, cup: 0.25, narrow: 0.35, widest: 0.5, rows: 8, look: 'paleHeart' }),
    },
    pesCaprae: { bract: sheet({ rows: 2, cols: 2, tip: 0.8 }) },
    purslane: { petal: petal({ tip: 0.95, cup: 0.25, rows: 5, cols: 2, narrow: 0.65, widest: 0.4 }) },
    eryngium: { leaf: holly(11), bract: holly(7) },
    hypoestes: {
        leaf: sheet({ narrow: 0.4, widest: 0.42, tip: 0.8, cup: 0.1, fold: 0.12, rows: 15, cols: 10, rib: 0, light: [0.92, 1.05], look: 'splashed' }),
    },
    typhonodorum: {
        leaf: sheet({
            narrow: 0.97, widest: 0.14, tip: 0.95, back: 0.5, corner: 1.1, cup: 0.1, fold: 0.16, wave: 0.045, waves: 5, rows: 14,
            cols: 10, rib: 0.1, look: 'arum',
        }),
        bract: sheet({ narrow: 1, widest: 0.2, tip: 0.9, wave: 0.15, cup: 0.4, rows: 6, cols: 4 }),
        petal: sheet({ narrow: 0.7, widest: 0.35, tip: 0.95, cup: 0.75, tile: 2, rows: 10, cols: 6, light: [0.9, 1.04] }),
    },
    limonium: { leaf: sheet({ narrow: 0.12, widest: 0.68, tip: 0.6, cup: 0.12, fold: 0.14, wave: 0.06, rows: 8, cols: 4, rib: 0.3 }) },
    pendula: { blade: strap({ rows: 18, cols: 6, fold: 0.73 }) },
}

// A puya has `bracts` small bracts, and `flowers` flowers between them.
const puyas = (bracts, flowers) => (n, t) => [n + 1, all(
    times(n, leaf(t.leaf)), traced(9, 8), times(22, leaf(t.clasp)), tube(20, 12),
    times(bracts, all(leaf(t.bract), times(4, hair(1)))), times(flowers,all(times(3, leaf(t.petal)), hair(1))))]
const espeletia = (skirt) => (n, t) => [n + 6, all(
    traced(10, 12), times(skirt, leaf(t.skirt)), times(n, leaf(t.blade)),
    times(5, all(traced(9, 6), times(6, all(grid(1, 7), bloom(15, t.ray, true), ball(4, 8))))))]

// For each form, how many parts bend on their own and the space for everything.
const forms = {
    vellozia: (n, t) => [n, all(
        times(n, all(tube(22, 8), times(30, leaf(t.leaf)))),
        times(n + Math.ceil(n / 3), all(traced(4, 5), flower(6, t.petal), stamens(18), hair(1))))],
    hercules: puyas(165, 105),
    hamata: puyas(170, 108),
    rigidaMat: (n) => { const shoots = Math.round(3.1 * n); return [1, all(grid(9, 30), times(shoots * 17, hair()))] },
    pesCaprae: (n, t) => {
        // Every seventh leaf along each runner has a flower beside it, and the first one differs.
        let flowers = 0
        for (let i = 0; i < n; i++) for (let k = 0; k < 9; k++) flowers += (k + 2 * i) % 7 === 3
        return [n, all(
            times(n, all(traced(12, 5), times(9, all(hair(), leaf(t.foot))))),
            times(flowers, all(hair(), times(5, leaf(t.bract)), grid(11, 20))))]
    },
    purslane: (n, t) => [n, times(n, all(
        traced(11, 6), times(2, traced(5, 5)), times(34, tube(6, 6)), times(2, all(hair(1), flower(5, t.petal), stamens(16)))))],
    eryngium: (n, t) => [n, times(n, all(
        traced(7, 6), times(6, all(hair(1), leaf(t.leaf))),
        times(4, all(traced(3, 5), times(6, leaf(t.bract)), ball(5, 8), times(64, hair(1))))))],
    hypoestes: (n, t) => [n + 3, times(n + 3, all(traced(6, 5), times(12, all(hair(1), leaf(t.leaf)))))],
    typhonodorum: (n, t) => [n + 2, all(
        tube(12, 14), times(7, leaf(t.bract)), times(n, all(traced(7, 7), leaf(t.leaf))), traced(4, 6), traced(5, 6), leaf(t.petal))],
    limonium: (n, t) => [n + 22, all(
        times(22, leaf(t.leaf)),
        times(n, all(traced(8, 5), times(8, all(traced(3, 1), times(4, all(traced(3, 1), times(8, all(hair(1), speck)))))))))],
    rush: (n) => [n, all(times(n, tube(19, 8)), times(7 * Math.ceil(n / 3), all(hair(1), times(4, ball(3, 4)))))],
    pendula: (n, t) => [n, times(n, all(tube(19, 8), times(10, leaf(t.blade)), times(5, tube(31, 6))))],
    espeletia: espeletia(195),
    pycnophylla: espeletia(343),
}

const names = Object.keys(forms)
const species = ['Vellozia squamata', 'Puya clava-herculis', 'Puya hamata', 'Plantago rigida', 'Beach Morning Glory',
    'Sea Purslane', 'Sea Holly', 'Polka Dot Plant', 'Madagascar Arum', 'Sea Lavender', 'Soft Rush', 'Pendulous Sedge',
    'Frailejón', 'Espeletia pycnophylla']
export const wilds = (nature) => Object.fromEntries(species.map((name) => {
    const s = nature[name], shapes = { ...tables, ...own[s.form] }
    return [name, herb('wilds', s, names.indexOf(s.form), ...forms[s.form](s.count, shapes), { tables: shapes })]
}))
