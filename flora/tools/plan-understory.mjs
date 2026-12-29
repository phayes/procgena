// Plans for broad-leaved plants of the rainforest floor, after src/nature/jungle.js of
// ProcThreeTree. `flora_plan_understory.wesl` draws them.
import { all, grid, herb, times } from './plan-layout.mjs'
import { hair, leaf, net, strap, traced, trumpet } from './plan-growth.mjs'
import { heart, lamina, oval, pulp } from './plan-flesh.mjs'

const paddle = { rows: 9, wave: 0.05, quilt: 0.004, veined: true }
const hanging = { outline: oval(0.195, 0.86, 0.5), cols: 6, droop: 0.42, fold: 0.22, ...paddle }
const hearted = { outline: heart({ lobe: 0.36, width: 0.42, sharp: 0.72, gap: 0.02 }), rows: 24, cols: 10, droop: 0.16, fold: 0.18, wave: 0.06, quilt: 0.013, veined: true }
const leaves = {
    chartacea: lamina(hanging),
    hirsuta: lamina({ outline: oval(0.13, 0.86, 0.5), cols: 4, droop: 0.5, fold: 0.4, ...paddle }),
    rostrata: lamina(hanging),
    stricta: lamina({ ...paddle, outline: oval(0.2, 0.86, 0.5), rows: 11, cols: 6, droop: 0.5, fold: 0.4 }),
    seguine: lamina({ outline: oval(0.25, 0.86, 0.6), rows: 24, cols: 10, droop: 0.34, fold: 0.22, wave: 0.05, quilt: 0.006, look: 'flecked' }),
    verrucosum: lamina({ outline: heart({ lobe: 0.34, width: 0.46, sharp: 0.62, gap: 0.01 }), rows: 24, cols: 10, droop: 0.14, fold: 0.16, wave: 0.12, waves: 3, quilt: 0.012, look: 'velvet' }),
    mamei: lamina({ ...hearted, look: 'silvered' }),
    pastazanum: lamina({ ...hearted, look: 'paleRibs' }),
    albivenis: lamina({ outline: oval(0.32, 0.88, 0.52), rows: 15, cols: 8, tile: 3, droop: 0.25, fold: 0.14, quilt: 0, bunched: 0.74, sweep: 0.16, look: 'netted' }),
}
const bracts = {
    hanging: pulp({ rows: 5, cols: 6, keel: 0, neck: 0.5, outline: 'claw', look: 'bract' }),
    upright: pulp({ rows: 7, cols: 8, keel: 0, neck: 0.5, outline: 'claw', look: 'bract' }),
}
const ribbed = strap({ rows: 9, cols: 6, fold: 0.3, power: 0.6, look: 'midrib' })

// The space for `canes` stalks with this many leaves, less one on each of those with a spike.
const heliconia = (form, canes, foliage, bracts, bract, heads = 3) => [canes, all(
    times(canes, traced(7, 6)), times(canes * foliage - heads, all(grid(3, 5), leaf(leaves[form]))),
    times(heads,all(net(14 + bracts, 6, (15 + bracts) * 6), times(bracts, leaf(bract)), times(Math.ceil(bracts / 2), hair(1)))))]

// For each form the stalks that bend on their own, and the space for all of them.
const forms = {
    chartacea: () => heliconia('chartacea', 8, 3, 9, bracts.hanging),
    hirsuta: (n) => heliconia('hirsuta', Math.max(9, n), 4, 6, bracts.upright),
    rostrata: () => heliconia('rostrata', 8, 3, 14, bracts.hanging),
    seguine: (n) => [n + 1, all(net(18, 10, 190), times(n, all(grid(5, 6), leaf(leaves.seguine))))],
    verrucosum: (n) => [n + 1, all(traced(10, 7), times(n, all(grid(5, 5), times(26, hair(1)), leaf(leaves.verrucosum))))],
    mamei: (n) => [n, times(n, all(grid(7, 6), leaf(leaves.mamei)))],
    pastazanum: (n) => [n, times(n, all(grid(7, 6), leaf(leaves.pastazanum)))],
    albivenis: () => [16, times(16, all(traced(5, 5), times(6, leaf(leaves.albivenis))))],
    scaber: (n) => [n, times(n, all(traced(14, 7), times(15, leaf(ribbed)), net(20, 16, 21 * 16), times(2, trumpet(4, 6))))],
    stricta: (n) => heliconia('stricta', Math.max(9, n), 4, 7, bracts.upright, 4),
}

const names = Object.keys(forms)
const species = ['Heliconia chartacea', 'Heliconia hirsuta', 'Hanging Lobster Claw', 'Dieffenbachia seguine',
    'Philodendron verrucosum', 'Philodendron mamei', 'Philodendron pastazanum', 'Nerve Plant', 'Scarlet Spiral Flag',
    'Dwarf Jamaican Heliconia']
export const understory = (nature) => Object.fromEntries(species.map((name) => {
    const s = nature[name], tables = {
        leaf: leaves[s.form] ?? leaves.mamei, bract: ['hirsuta', 'stricta'].includes(s.form) ? bracts.upright : bracts.hanging, ribbed,
    }
    return [name, herb('understory', s, names.indexOf(s.form), ...forms[s.form](s.count), { tables })]
}))
