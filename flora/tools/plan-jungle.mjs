// Plans for bromeliads, gingers, begonias and other plants of Brazil, after
// src/nature/{brazil,jungle,bower}.js of ProcThreeTree. `flora_plan_jungle.wesl` draws them.
import { all, grid, herb, times } from './plan-layout.mjs'
import { ball, bloom, corolla, hair, leaf, net, strap, traced, trumpet } from './plan-growth.mjs'
import { heart, lamina, lopsided, oval, pulp } from './plan-flesh.mjs'

const tables = {
    // Leaves of rosettes, and of the plants with stems.
    channelled: strap({ rows: 24, cols: 10, fold: 0.391, power: 0.39, flare: -0.25, ripple: 0.034, look: 'channelled' }),
    broad: strap({ rows: 14, cols: 6, fold: 0.35, power: 0.3, flare: 0.05, look: 'flushed' }),
    narrow: strap({ rows: 14, cols: 6, fold: 0.55, power: 0.3, flare: -0.3, look: 'ember' }),
    spined: strap({ rows: 9, cols: 2, fold: 0.6, power: 0.28, flare: -0.9, look: 'redEdge' }),
    pickerel: strap({ rows: 16, cols: 8, power: 0.78, flare: -0.56 }),
    ear: strap({ rows: 12, cols: 6, power: 0.52 }),
    ginger: strap({ rows: 16, cols: 8, power: 0.67 }),
    // Bracts.
    gilt: strap({ rows: 14, cols: 8, fold: 0.652, power: 0.68, look: 'giltTip' }),
    sheath: strap({ rows: 5, cols: 4, fold: 0.6, tile: 3 }),
    scale: strap({ rows: 3, cols: 4, fold: 0.7, tile: 3 }),
    spark: strap({ rows: 4, cols: 1, fold: 0.2, tile: 2 }),
    boat: strap({ rows: 5, cols: 4, fold: 0.95, power: 0.6, flare: -0.5, tile: 3, look: 'gilded' }),
    ribbon: strap({ rows: 5, cols: 3, fold: 0.5 }),
    cone: strap({ rows: 12, cols: 6, fold: 0.52 }),
    sepal: strap({ rows: 4, cols: 2 }),
    // Petals and thick parts.
    small: strap({ rows: 4, cols: 2, tile: 2, fold: 0.33, power: 0.55, flare: 0.37, ripple: 0.055 }),
    begonia: corolla({ width: 0.4, round: 4, rows: 4, cols: 2 }),
    berry: pulp({ rows: 4, cols: 5, keel: 0, neck: 0.6 }),
    mealy: pulp({ rows: 4, cols: 5, keel: 0, neck: 0.7 }),
    // Broad leaves.
    arrow: lamina({ outline: heart({ lobe: 0.72, width: 0.5, sharp: 0.95, gap: 0.1, shoulder: 0.06 }), rows: 18, cols: 6, droop: 0.22, fold: 0.28, wave: 0.03, quilt: 0.01, veined: true }),
    velvet: lamina({ outline: oval(0.34, 0.9, 0.5, 0.035), rows: 15, cols: 8, droop: 0.2, fold: 0.18, quilt: 0.016, veined: true, look: 'quilted' }),
    wing: lamina({ outline: lopsided(), rows: 13, cols: 8, droop: 0.26, fold: 0.2, wave: 0.05, quilt: 0.004, look: 'redRim' }),
}
const space = Object.fromEntries(Object.entries(tables).map(([name, table]) => [name, leaf(table)]))
const tube = (rows, cols) => net(rows, cols, (rows + 1) * cols)

const panicle = (n, foliage, arms, sprays, spray) => [n + 1, all(
    times(n, foliage), traced(14, 7), times(arms, all(traced(4, 5), space.sheath, times(sprays, spray))))]
// For each form the stalks that bend on their own, and the space for all of them.
const forms = {
    carolinae: (n) => [n, times(n, space.channelled)],
    carinata: (n) => [n + 1, all(times(n, space.channelled), grid(1, 7), times(11, space.gilt))],
    imperialis: (n) => panicle(n, space.broad, 26, 9, all(space.scale, times(3, space.spark))),
    blanchetiana: (n) => panicle(n, space.narrow, 13, 14, space.boat),
    laciniosa: (n) => [n + 1, all(
        times(n, all(space.spined, times(16, hair(1)))), traced(8, 8),
        times(56, all(space.mealy, ball(3, 5))), times(7, space.ribbon))],
    variegata: () => [14, all(
        times(13, tube(26, 5)), traced(9, 6), times(30, all(grid(1, 4), space.berry, trumpet(3, 5))))],
    pontederia: (n) => [n, all(
        times(n, all(times(2, grid(1, 7)), space.pickerel, times(2, space.ear))),
        times(49 * Math.ceil(n / 4), all(grid(1, 4), bloom(5, tables.small))))],
    costus: (n) => [n, times(n, all(times(14, grid(1, 7)), times(11, space.ginger), times(20, space.cone)))],
    montrichardia: (n) => [n, times(n, all(tube(16, 8), times(7, all(grid(5, 5), space.arrow))))],
    sinningia: (n) => [n + 9, all(
        times(n + 2, space.velvet), times(7, all(grid(6, 6), tube(9, 20), tube(5, 20), times(5, space.sepal))))],
    maculata: (n) => [n + 1, times(n + 1, all(
        tube(14, 7), times(8, all(grid(1, 7), space.wing, times(20, net(2, 2)))),
        times(2, all(grid(1, 7), times(9, all(grid(1, 3), times(4, space.begonia), ball(4, 6), tube(4, 6)))))))],
    trimera: (n) => [n + 8, times(n + 8, all(grid(1, 4), times(24, net(3, 1)), times(15, ball(3, 5))))],
}

const names = Object.keys(forms)
const species = ['Blushing Bromeliad', 'Lobster Claw Bromeliad', 'Giant Bromeliad', 'Orange Bromeliad',
    'Bromelia laciniosa', 'Neoglaziovia variegata', 'Pickerelweed', 'Spiral Ginger', 'Giant Arrowhead',
    'Florist Gloxinia', 'Polka Dot Begonia', 'Winged Broom']
export const jungle = (nature) => Object.fromEntries(species.map((name) => {
    const s = nature[name]
    return [name, herb('jungle', s, names.indexOf(s.form), ...forms[s.form](s.count), { tables })]
}))
