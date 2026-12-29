// Plans for kalanchoes, slender aloes and other fleshy plants of rocks and shores, after src/nature/
// {outcrops,madagascar-flowers,ecuador-ground}.js of ProcThreeTree. `flora_plan_outcrops.wesl`
// draws them.
import { all, grid, herb, nothing, times, when } from './plan-layout.mjs'
import { ball, bloom, corolla, leaf, net, strap, traced, trumpet } from './plan-growth.mjs'
import { eared, egg, lamina, pulp } from './plan-flesh.mjs'

const tube = (rows, cols) => net(rows, cols, (rows + 1) * cols)

// Tables of every form. Those in `own` take the place of these.
const tables = {
    leaf: lamina({ outline: eared(), rows: 34, cols: 12, tile: 3, droop: 0.1, fold: 0.42, wave: 0.1, waves: 3, quilt: 0, look: 'felt' }),
    pulp: pulp({ rows: 10, cols: 8, outline: 'spatula', keel: 0.35, bend: 0.1, neck: 0.24, look: 'spottedRim' }),
    petal: corolla({ width: 0.44, round: 2.6, rows: 3, cols: 2 }),
    blade: strap({ rows: 22, cols: 8, power: 0.646, flare: -1.05, fold: 0.47, look: 'knotted' }),
    anther: strap({ rows: 2, cols: 1 }),
    ray: strap({ rows: 4, cols: 2, tile: 2, fold: 0.33, power: 0.55, flare: 0.37, ripple: 0.055 }),
}
const own = {
    orgyalis: { pulp: pulp({ rows: 8, cols: 8, outline: 'wedge', keel: 0.55, bend: -0.12, neck: 0.13, look: 'paleBack' }) },
    blossfeldiana: { pulp: pulp({ rows: 10, cols: 8, outline: 'scallop', keel: 0.2, bend: -0.25, neck: 0.16, look: 'lightRim' }) },
    synsepala: { pulp: pulp({ rows: 18, cols: 12, outline: 'crenate', keel: 0.4, bend: 0, neck: 0.3, look: 'rimmed' }) },
    leuconeura: {
        leaf: lamina({
            outline: egg({ width: 0.2, waist: 1.05, blunt: 0.62, ahead: 0.03 }), rows: 18, cols: 8, droop: 0.32, fold: 0.3,
            wave: 0.05, quilt: 0.006, look: 'jewelled',
        }),
    },
}

const leafy = (stems, pairs, heads = nothing) => (n, t) => [stems, all(times(stems, all(tube(10, 7), times(2 * pairs, leaf(t.pulp)))), heads)]
const headOfFlowers = all(grid(1, 7), times(15, grid(1, 3)), times(3, ball(3, 5)), times(27 * 4, grid(3, 2)))
const slenderAloe = (white) => (n, t) => [n + 1, all(
    times(2, grid(1, 7)), times(n, leaf(t.blade)), traced(7, 5),
    times(22, all(grid(1, 3), trumpet(5, 9))), when(white, times(14 * 3, leaf(t.anther))))]

// For each form, how many parts bend on their own and the space for everything.
const forms = {
    beharensis: (n, t) => [5, all(tube(12, 10), times(4, all(tube(14, 8), times(14, all(grid(4, 5), leaf(t.leaf))))))],
    tomentosa: leafy(6, 8),
    orgyalis: leafy(5, 7),
    blossfeldiana: leafy(7, 5, times(6, headOfFlowers)),
    synsepala: (n, t) => [9, all(
        grid(1, 7), times(9, leaf(t.pulp)), times(4, all(traced(12, 5), grid(1, 7), times(5, leaf(t.pulp)))))],
    bellatula: slenderAloe(false),
    albiflora: slenderAloe(true),
    leuconeura: (n, t) => [18, all(tube(22, 15), times(255, grid(1, 1)), times(17, all(grid(3, 5), leaf(t.leaf))))],
    edmonstonei: (n, t) => [n, all(
        times(9 * n, all(grid(1, 7), times(2, ball(4, 5)))), times(Math.ceil(n / 7), bloom(5, t.ray)))],
}

const names = Object.keys(forms)
const species = ['Felt Bush', 'Panda Plant', 'Copper Spoons', 'Flaming Katy', 'Walking Kalanchoe', 'Aloe bellatula',
    'White Flowered Aloe', 'Madagascar Jewel', 'Sesuvium edmonstonei']
export const outcrops = (nature) => Object.fromEntries(species.map((name) => {
    const s = nature[name], shapes = { ...tables, ...own[s.form] }
    return [name, herb('outcrops', s, names.indexOf(s.form), ...forms[s.form](s.count, shapes), { tables: shapes })]
}))
