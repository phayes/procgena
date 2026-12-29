// Plans for air plants, bromeliads and mistletoe cactus, after src/nature/{epiphytes,
// ecuador-epiphytes}.js of ProcThreeTree. `flora_plan_epiphytes.wesl` draws them.
import { all, grid, herb, times } from './plan-layout.mjs'
import { ball, bloom, corolla, hair, leaf, net, strap, traced, trumpet } from './plan-growth.mjs'
import { pulp } from './plan-flesh.mjs'

const rosette = (more = {}) => strap({ rows: 13, cols: 6, fold: 0.464, power: 0.433, flare: -0.364, ...more })
const bract = { rows: 4, cols: 6, tile: 3, fold: 0.42, power: 0.42, flare: -0.4 }
const cone = {
    sheath: strap({ rows: 16, cols: 8, power: 0.648, fold: 0.663 }),
    bract: strap({ rows: 6, cols: 6, fold: 0.768, power: 0.567 }),
    claw: strap({ rows: 12, cols: 6, fold: 0.93 }),
}
// Leaves of every form, with those that only some of them have.
const tables = {
    leaf: rosette(), inner: rosette(), sheath: strap({ rows: 5, cols: 4, fold: 0.7 }),
    bract: strap({ ...bract, look: 'ringed' }), top: strap(bract), claw: strap({ rows: 12, cols: 6, fold: 0.92 }),
    small: strap({ rows: 4, cols: 2, tile: 2, fold: 0.33, power: 0.55, flare: 0.37, ripple: 0.055 }),
    petal: corolla({ width: 0.62, round: 5, waist: 0.75, rows: 6, cols: 4 }),
    paddle: pulp({ rows: 6, cols: 8, outline: 'paddle', keel: 0, neck: 0.75, look: 'paleRim' }),
    thorn: pulp({ rows: 9, cols: 6, outline: 'thorn', keel: 0.5, neck: 1, bend: 0.24, look: 'powdered' }),
    capsule: pulp({ rows: 4, cols: 5, keel: 0, neck: 0.7 }),
}
const own = {
    quill: { leaf: strap({ rows: 12, cols: 6, fold: 0.72, flare: -1.23, power: 0.46 }) },
    sanguinea: { leaf: rosette({ look: 'redFoot' }) },
    chantinii: { ...cone, leaf: rosette({ rows: 30, look: 'banded' }) },
    conifera: cone,
}

const space = (table) => leaf(table)
const coneSpace = (n, blades, t) => all(
    times(n, space(t.leaf)), traced(6, 10), times(7, space(t.sheath)), times(blades, space(t.bract)))
// For each form the leaves and stalks that bend on their own, and the space for all of them.
const forms = {
    xeric: (n) => [n, times(n, net(30, 8))],
    spanish: (n) => [n + 6, times(n + 6, all(traced(9, 3), times(88, traced(5, 1))))],
    blush: (n) => [n + 14, all(
        times(n + 14, space(tables.thorn)), times(4, all(trumpet(5, 7), times(5, all(grid(1, 3), ball(3, 5))))))],
    quill: (n, t) => [n + 1, all(
        times(n, space(t.leaf)), grid(1, 7), times(21, space(t.paddle)), times(3, all(trumpet(3, 6), times(3, space(t.petal)))))],
    recurvata: (n) => [3 * n + 9, all(
        times(3 * n, traced(6, 1)), times(9, all(grid(1, 4), times(2, space(tables.capsule)))))],
    tectorum: (n) => [n, times(n, all(net(7, 2), times(46, hair(1))))],
    monostachia: (n, t) => [n + 1, all(
        times(n, space(t.leaf)), traced(14, 8), times(9, space(t.sheath)), times(78, space(t.bract)), times(6, trumpet(3, 6)))],
    complanata: (n, t) => [n + 10, all(
        times(n, space(t.leaf)), times(10, all(traced(10, 10), times(6, space(t.claw)), times(2, bloom(3, t.small)))))],
    chantinii: (n, t) => [n + 1, all(coneSpace(n, 28, t), times(10, space(t.claw)))],
    conifera: (n, t) => [n + 1, coneSpace(n, 63, t)],
    sanguinea: (n, t) => [n + 11, all(times(n, space(t.leaf)), times(11, trumpet(4, 6)))],
    // Threads fork by chance: each start has about 20, and all of them together far fewer than
    // 28 for each.
    baccifera: (n) => {
        const starts = Math.ceil(n * 0.68)
        return [starts, times(starts, all(traced(7, 3), times(27, traced(4, 3)), times(18, ball(4, 6))))]
    },
}

const names = Object.keys(forms)
const species = ['Silver Air Plant', 'Spanish Moss', 'Blushing Air Plant', 'Pink Quill', 'Ball Moss', 'Tillandsia tectorum',
    'Guzmania monostachia', 'Tillandsia complanata', 'Aechmea chantinii', 'Guzmania conifera', 'Guzmania sanguinea',
    'Mistletoe Cactus']
export const epiphytes = (nature) => Object.fromEntries(species.map((name) => {
    const s = nature[name], shapes = { ...tables, ...own[s.form] }
    return [name, herb('epiphytes', s, names.indexOf(s.form), ...forms[s.form](s.count, shapes), { tables: shapes })]
}))
