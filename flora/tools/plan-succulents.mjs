// Plans for succulents, after `succulent` in src/nature/arid.js of ProcThreeTree.
// `flora_plan_succulents.wesl` draws them.
import { all, grid, herb, times, when } from './plan-layout.mjs'
import { ball, corolla, hair, leaf, net, petalsOf, traced, trumpet } from './plan-growth.mjs'
import { pulp } from './plan-flesh.mjs'

const closedNet = (rows, cols) => net(rows, cols, (rows + 1) * cols)
const pad = pulp({ rows: 10, cols: 10, keel: 0.1, bend: 0.12, look: 'blush' })
const spoon = pulp({ rows: 9, cols: 10, neck: 0.2, keel: 0.25, bend: 0.12, outline: 'spoon', look: 'lightTip' })
const petal = corolla({ width: 0.09, round: 3, rows: 4, cols: 2 })

// Leaves of this many rows and columns in a rosette, with 20 spines each if they are `toothed`.
const rosette = (n, rows, cols, toothed = false) => times(n, all(grid(rows, cols), when(toothed, times(20, hair(1)))))
// A branch of the jade plant and all that grows from it.
const branch = (depth) => all(depth > 1 ? closedNet(8, 10) : closedNet(4, 6),
    depth ? times(depth === 3 ? 4 : 3, branch(depth - 1)) : times(10, leaf(pad)))

// For each form the stalks that bend on their own, and the space for all of them.
const forms = {
    agave: (n) => [1, rosette(n, 24, 18, true)],
    victoriaAgave: (n) => [1, rosette(n, 24, 32)],
    blueAgave: (n) => [1, rosette(n, 24, 18, true)],
    aloe: (n) => [2, all(rosette(n, 20, 12, true), grid(1, 7), times(44, trumpet(3, 5)))],
    zebra: (n) => [1, rosette(n, 24, 12)],
    echeveria: (n) => [1, rosette(n, 24, 16)],
    chicks: (n) => [6, times(6, rosette(n, 24, 18))],
    aeonium: (n) => [7, all(closedNet(10, 10), times(6, all(closedNet(10, 8), times(Math.round(1.2 * n), leaf(spoon)))))],
    jade: () => [1, branch(3)],
    pearls: (n) => [n + 2, times(n + 2, all(traced(12, 3), times(17, ball(8, 11))))],
    lithops: (n) => [n, all(times(2 * n, grid(20, 40)), times(2, all(grid(1, 7), times(petalsOf(26, 2), leaf(petal)), ball(4, 6))))],
}

const names = Object.keys(forms)
const species = ['Century Plant', 'Queen Victoria Agave', 'Blue Agave', 'Aloe Vera', 'Zebra Haworthia', 'Mexican Snowball',
    'Hens and Chicks', 'Black Rose Aeonium', 'Jade Plant', 'String of Pearls', 'Living Stones']
export const succulents = (nature) => Object.fromEntries(species.map((name) => {
    const s = nature[name]
    return [name, herb('succulents', s, names.indexOf(s.form), ...forms[s.form](s.count), { tables: { pad, spoon, petal } })]
}))
