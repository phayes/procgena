// Plans for water lilies, reeds, floating plants and seaweed, after src/nature/{pond,water,
// sheets}.js of ProcThreeTree. `flora_plan_waters.wesl` draws them.
import { all, grid, herb, times } from './plan-layout.mjs'
import { ball, floret, hair, leaf, net, petal, sheet, stamens, traced } from './plan-growth.mjs'

const tube = (rows, cols) => net(rows, cols, (rows + 1) * cols)

const lilyPetal = (options = {}) => petal({ tip: 0.8, look: 'paleFoot', ...options })
// Tables of every form. Those in `own` take the place of these.
const tables = {
    leaf: sheet({ narrow: 0.92, widest: 0.16, tip: 1.15, back: 0.95, corner: 0.95, cup: 0.1, fold: 0.12, rows: 11, cols: 8 }),
    petal: lilyPetal(),
    sepal: sheet({ tip: 1, rows: 4, cols: 2, tile: 0 }),
    bud: sheet({ cup: 0.75, tip: 0.9, tile: 2, rows: 6 }),
    eye: sheet({ tip: 0.6, tile: 2, rows: 5, cols: 2, cup: 0.16, narrow: 0.36, widest: 0.62, light: [0.92, 1.05], look: 'eyed' }),
}
const own = {
    lotus: { petal: lilyPetal({ cup: 0.42, narrow: 0.4 }) },
    nouchali: { petal: lilyPetal({ tip: 1.05 }) },
    hyacinth: {
        leaf: sheet({ narrow: 0.5, widest: 0.5, tip: 0.5, cup: 0.34, back: 0.12, rows: 9, cols: 6, light: [0.9, 1.1] }),
        petal: sheet({ tip: 0.6, tile: 2, rows: 5, cols: 2, cup: 0.16, narrow: 0.36, widest: 0.62, light: [0.92, 1.05], look: 'darkMiddle' }),
    },
    cattail: { leaf: sheet({ narrow: 0.75, widest: 0.35, tip: 0.95, fold: 0.3, cup: 0, cols: 2, rows: 7 }) },
    victoria: { petal: petal({ tip: 0.75 }) },
    sagittaria: { petal: petal({ tip: 0.5, cup: 0.12, widest: 0.66, rows: 7, look: 'blotched' }) },
    hydrocleys: { petal: petal({ tip: 0.5, cup: 0.22, widest: 0.66, cols: 6, look: 'goldenFoot' }) },
    thalia: {
        leaf: sheet({ narrow: 0.5, widest: 0.32, tip: 0.95, cup: 0.14, fold: 0.1, rows: 10, cols: 6 }),
        petal: sheet({ tip: 1, tile: 2, rows: 3, cols: 2, cup: 0.6 }),
    },
}

const pad = net(16, 72)
const blossom = (t, petals, sepals, threads) => all(ball(3, 6), times(petals, leaf(t.petal)), times(sepals, leaf(t.sepal)), stamens(threads))
const reed = (rows, cols) => traced(rows, cols)
// For each form the leaves and stalks that bend on their own, and the space for all of them.
const forms = {
    lily: (n, t) => [n + 1, all(times(n, pad), blossom(t, 24, 4, 46))],
    lotus: (n, t) => [n + 2, all(
        times(n, all(reed(6, 6), tube(16, 72))), reed(6, 7), blossom(t, 16, 0, 58), traced(6, 12), times(9, ball(2, 4)),
        grid(1, 7), times(6, leaf(t.bud)))],
    nouchali: (n, t) => [n + 1, all(times(n, pad), traced(5, 7), blossom(t, 23, 4, 46))],
    whiteLotus: (n, t) => [n + 1, all(times(n, pad), blossom(t, 24, 4, 46))],
    // Each cluster has two to four fronds by chance, and fewer than three on average.
    duckweed: (n) => [n, times(3.25 * n, tube(2, 12))],
    hyacinth: (n, t) => [n + 2, all(
        times(n, all(tube(12, 9), leaf(t.leaf))), times(2, reed(7, 7)), times(21, all(leaf(t.eye), times(5, leaf(t.petal)))))],
    hornwort: (n) => [n, times(n, all(reed(14, 5), times(32 * 9 * 3, hair(1))))],
    cattail: (n, t) => [n, times(n, all(reed(9, 6), tube(10, 16), reed(4, 6), times(5, leaf(t.leaf))))],
    bulrush: (n) => [n, times(n, all(reed(7, 6), times(7, ball(3, 5)), times(4, hair())))],
    victoria: (n, t) => [n + 1, all(times(n, tube(24, 72)), grid(1, 7), blossom(t, 42, 4, 40))],
    sagittaria: (n, t) => [n + 3, all(
        times(n, all(reed(7, 6), leaf(t.leaf))), times(3, all(reed(7, 6), times(9, all(grid(1, 4), blossom(t, 3, 0, 14))))))],
    hydrocleys: (n, t) => {
        const heads = Math.ceil(2 * n / 5)
        return [2 * n + heads, all(times(2 * n, all(reed(4, 4), tube(10, 44))), times(heads, all(reed(4, 5), blossom(t, 3, 3, 26))))]
    },
    thalia: (n, t) => [n + 3, all(
        times(n, all(reed(6, 6), leaf(t.leaf))),
        times(3, all(reed(8, 5), times(9, all(traced(6, 1), times(14, leaf(t.petal)), times(4, floret(4)))))))],
    waterLettuce: (n) => [n, times(n, net(28, 36))],
    eelgrass: (n) => [n, times(n, net(24, 4))],
    lettuce: (n) => { const sheets = Math.round(1.7 * n); return [sheets, times(sheets, net(16, 38))] },
    wrack: (n) => [n, times(n, all(times(15, net(10, 8)), times(12, ball(5, 7))))],
    kelp: (n) => [n, all(ball(4, 9), times(26, reed(3, 4)), times(n, all(reed(19, 5), times(20, all(ball(5, 6), net(11, 4))))))],
}

const names = Object.keys(forms)
const species = ['White Water Lily', 'Nymphaea amazonum', 'Sacred Lotus', 'Blue Star Water Lily', 'White Egyptian Lotus',
    'Common Duckweed', 'Water Hyacinth', 'Hornwort', 'Broadleaf Cattail', 'Common Bulrush', 'Amazon Water Lily',
    'Giant Duck Potato', 'Water Poppy', 'Alligator Flag', 'Water Lettuce', 'Eelgrass', 'Sea Lettuce', 'Bladderwrack',
    'Giant Kelp']
export const waters = (nature) => Object.fromEntries(species.map((name) => {
    const s = nature[name], shapes = { ...tables, ...own[s.form] }
    return [name, herb('waters', s, names.indexOf(s.form), ...forms[s.form](s.count, shapes), { tables: shapes })]
}))
