// Plans for woody climbers and pothos, after `vines` in src/nature/bower.js of ProcThreeTree.
// `flora_plan_climbers.wesl` draws them. The leaves of the grapevine are our own.
import { all, grid, herb, nothing, times } from './plan-layout.mjs'
import { ball, corolla, leaf, lobed, net, ownLeaf, petalsOf, pinnate, strap, traced } from './plan-growth.mjs'
import { heart, lamina, palmate } from './plan-flesh.mjs'

// Tables of every form. Those in `own` take the place of these.
const tables = {
    leaf: lamina({ outline: palmate(0.24), rows: 14, cols: 6, droop: 0.12, fold: 0.12, wave: 0.03, quilt: 0.008, veined: true }),
    lobed: lobed({ rows: 4, crease: 0.5, pleat: 0.06, count: 5, spread: 1.75, depth: 0.27, blunt: 1.25, outer: 0.7, heel: 0.17, teeth: 3, finer: 2, tooth: 0.1, small: 0.04, round: 1.15 }),
    leaflet: strap({ rows: 3, cols: 2, fold: 0.3, power: 0.75 }),
    petal: corolla({ width: 0.36, round: 6, square: 0.7, rows: 3, cols: 2 }),
}
const own = {
    pothos: { leaf: lamina({ outline: heart({ lobe: 0.2, width: 0.4, sharp: 0.85, gap: 0.03 }), rows: 11, cols: 6, droop: 0.12, fold: 0.24, wave: 0.03, quilt: 0.008, look: 'marbled' }) },
    climbingRose: { leaflet: strap({ rows: 3, cols: 2, fold: 0.3, power: 0.9 }) },
}

// A vine with 23 leaves. Grapes and wisteria have two clusters on each.
const vine = (one, more = nothing) => (n, t) => [n, times(n, all(traced(38, 6), times(23, one(t)), more))]
const stalked = (leaf) => all(grid(1, 3), leaf)
const cluster = (one) => times(2, all(times(2, grid(1, 4)), one))
// The number of roses at the nodes from the 7th to the last.
let roses = 0
for (let j = 7; j < 25; j++) roses += [3, 2, 0][j % 3]
let leaflets = 0
for (let j = 1; j < 25; j++) leaflets += 2 * (1 + j % 2) + 1

// For each form, how many parts bend on their own and the space for everything.
const forms = {
    ivy: vine((t) => stalked(leaf(t.leaf))),
    wisteria: vine((t) => pinnate(11, leaf(t.leaflet)), cluster(times(52, all(grid(1, 1), times(2, net(2, 2)))))),
    grape: vine((t) => stalked(ownLeaf(t.lobed)), cluster(times(38, all(grid(1, 3), ball(5, 6))))),
    liana: (n, t) => [n, all(
        times(n, all(net(38, 8, 39 * 8), times(14, stalked(times(2, pinnate(9, leaf(t.leaflet))))))),
        times(Math.min(3, n), all(grid(1, 7), net(27, 6))))],
    pothos: vine((t) => stalked(leaf(t.leaf))),
    climbingRose: (n, t) => [n, times(n, all(
        traced(38, 6), times(24, traced(3, 3)), times(leaflets, leaf(t.leaflet)),
        times(roses, all(grid(1, 3), times(petalsOf(6, 2), leaf(t.petal))))))],
}

const names = Object.keys(forms)
const species = ['English Ivy', 'Japanese Wisteria', 'Grapevine', 'Rainforest Liana', 'Golden Pothos', 'Climbing Rose']
export const climbers = (nature) => Object.fromEntries(species.map((name) => {
    const s = nature[name], shapes = { ...tables, ...own[s.form] }
    return [name, herb('climbers', s, names.indexOf(s.form), ...forms[s.form](s.count, shapes), { tables: shapes })]
}))
