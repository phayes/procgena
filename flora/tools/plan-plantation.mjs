// Plans for plants of plantations, after `plantations` in src/nature/garden.js and `sugarcane` in
// src/nature/wilds.js of ProcThreeTree. `flora_plan_plantation.wesl` draws them.
import { all, grid, herb, times } from './plan-layout.mjs'
import { ball, bloom, leaf, net, sheet, strap, traced } from './plan-growth.mjs'

const leaves = {
    tea: strap({ rows: 20, cols: 10, ripple: 0.073, power: 0.64 }),
    coffee: strap({ rows: 20, cols: 10, ripple: 0.139, power: 0.78 }),
    cocoa: strap({ rows: 20, cols: 10, ripple: 0.073, power: 0.78 }),
    tobacco: strap({ rows: 16, cols: 8, ripple: 0.16 }),
}
const petal = strap({ tile: 2, rows: 4, cols: 2, fold: 0.33, power: 0.55, flare: 0.37, ripple: 0.055 })
const blade = sheet({ narrow: 0.75, widest: 0.3, tip: 1.1, fold: 0.32, cup: 0, rows: 10, rib: 0.5 })

// The space for a branch with this many leaves.
const branch = (n) => all(traced(9, 7), times(n, leaf(leaves.tea)))
// For each form the stalks that bend on their own, and the space for all of them.
const forms = {
    tea: (n) => [n + 1, all(grid(1, 12), times(n, branch(16)))],
    coffee: (n) => [n + 1, all(grid(1, 12), times(n, all(branch(18), times(42, ball(6, 9)))))],
    cocoa: (n) => [n + 1, all(grid(1, 12), times(n, all(branch(9), grid(1, 7), ball(11, 24))))],
    tobacco: (n) => [n + 1, all(grid(1, 12), times(n, leaf(leaves.tobacco)), times(9, all(grid(1, 7), bloom(5, petal))))],
    cane: (n) => [n, times(n, all(net(44, 8, 45 * 8), times(15, leaf(blade))))],
}

const names = Object.keys(forms)
const species = ['Tea Bush', 'Arabica Coffee', 'Cocoa Tree', 'Tobacco', 'Sugarcane']
export const plantation = (nature) => Object.fromEntries(species.map((name) => {
    const s = nature[name]
    return [name, herb('plantation', s, names.indexOf(s.form), ...forms[s.form](s.count),
        { tables: { leaf: leaves[s.form] ?? leaves.tea, petal, blade } })]
}))
