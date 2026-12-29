// Plans for garden flowers and Australian shrubs, after src/nature/{bower,garden}.js of
// ProcThreeTree. `flora_plan_garden.wesl` draws them. The leaflets of the rose are our own.
import { all, grid, herb, times } from './plan-layout.mjs'
import {
    ball, corolla, flower, hair, leaf, net, ownLeaf, petal, petalsOf, pinnate, sheet, strap, toothed, traced, trumpet,
} from './plan-growth.mjs'

// The leaflets of each plant that has any.
const leaflets = {
    rose: toothed({ half: 0.37, veins: 7, teeth: 2, large: 0.03, small: 0.11, bare: 0.05, foot: 0.5, tip: 0.62, crease: 0.35, climb: 0.24, point: 0.9, belly: 0, skew: 0.05 }),
    peony: strap({ rows: 5, cols: 2, fold: 0.3 }),
    dahlia: strap({ rows: 7, cols: 2, fold: 0.3, power: 0.7 }),
    tulip: strap({ rows: 9, cols: 6, fold: 0.7, power: 0.5, flare: -0.5, ripple: 0.05 }),
    lavender: strap({ rows: 3, cols: 1, fold: 0 }),
    desertPea: strap({ rows: 2, cols: 2, fold: 0.3, power: 0.5 }),
    emu: strap({ rows: 3, cols: 2, fold: 0.3 }),
}
// The petals of the double flowers.
const doubles = {
    rose: corolla({ width: 0.58, round: 8, curl: 0.1, ruffle: 0.02, bowl: 0.9, waist: 0.55, rows: 5, cols: 4 }),
    peony: corolla({ width: 0.46, round: 8, curl: 0.06, ruffle: 0.06, bowl: 1, waist: 0.55, rows: 4, cols: 4 }),
    dahlia: corolla({ width: 0.185, round: 3, curl: 0.12, waist: 0.55, rows: 4, cols: 2 }),
}
const calyx = corolla({ width: 0.24, round: 2, rows: 3, cols: 2 })
const narrow = sheet({ narrow: 0.5, widest: 0.45, tip: 1, cup: 0.08, fold: 0.16, rows: 12, rib: 0.26 })
const ruffled = petal({ tip: 0.3, cup: 0.2, wave: 0.3, waves: 1.5, cols: 2, light: [0.62, 1.08] })
const sepal = sheet({ tile: 0, tip: 1, rows: 4, cols: 2 })
const standard = strap({ tile: 3, rows: 7, cols: 4, fold: 0.5, power: 0.7, flare: -0.6, look: 'even' })
const keel = strap({ tile: 3, rows: 7, cols: 4, fold: 1, power: 0.6, flare: -0.9, look: 'deep' })
const wing = strap({ tile: 3, rows: 4, cols: 2, fold: 0.5 })
const lip = strap({ tile: 2, rows: 3, cols: 2 })

const double = (form, petals, layers, foliage) => all(traced(8, 6), foliage, ball(5, 8), times(5, leaf(calyx)),
    times(petalsOf(petals, layers), leaf(doubles[form])))
const emuFlower = all(grid(1, 3), trumpet(4, 6), times(2, leaf(lip)), net(4, 2), times(3, hair(1)))

// For each form the stalks that bend on their own, and the space for all of them.
const forms = {
    rose: (n) => [n, times(n, double('rose', 6, 6, all(times(9, hair(1)), times(8, pinnate(5, ownLeaf(leaflets.rose))))))],
    peony: (n) => [n + 1, times(n + 1, double('peony', 8, 6, times(7, all(grid(1, 4), times(7, leaf(leaflets.peony))))))],
    dahlia: (n) => [n, times(n, double('dahlia', 15, 7, times(8, pinnate(3, leaf(leaflets.dahlia)))))],
    marigold: (n) => [n, times(n, all(traced(8, 5), times(9, all(hair(2), times(7, leaf(narrow)))),
        flower(60, ruffled, times(5, leaf(sepal)))))],
    tulip: (n) => [n, times(n, all(traced(6, 7), times(3, leaf(leaflets.tulip)), times(6, net(8, 6))))],
    lavender: (n) => [n + 11, times(n + 10, all(times(9, leaf(leaflets.lavender)), grid(1, 3), times(30, ball(3, 4))))],
    grasstree: () => [1, all(net(26, 20, 27 * 20), times(640, traced(4, 1)), traced(4, 7), net(60, 10, 61 * 10))],
    saltbush: (n) => [n, times(n, all(traced(6, 4), times(10, all(hair(1), times(7, net(3, 1)))), times(10, ball(2, 4))))],
    desertPea: (n) => [2 * n, times(n, all(traced(8, 5), times(8, pinnate(11, leaf(leaflets.desertPea))), grid(6, 5),
        times(6, all(grid(1, 4), leaf(standard), leaf(keel), times(2, leaf(wing)), ball(6, 9)))))],
    emu: (n) => [n + 1, times(n + 1, all(traced(7, 5), times(11, all(hair(1), times(7, leaf(leaflets.emu)))), times(6, emuFlower)))],
}

const names = Object.keys(forms)
const species = ['Garden Rose', 'Chinese Peony', 'Garden Dahlia', 'African Marigold', 'Garden Tulip', 'English Lavender',
    'Grass Tree', 'Old Man Saltbush', 'Sturt’s Desert Pea', 'Emu Bush']
export const garden = (nature) => Object.fromEntries(species.map((name) => {
    const s = nature[name], leaflet = leaflets[s.form] ?? leaflets.emu
    // Every plan of a kind has the same tables, so a short one is filled up.
    const tables = {
        leaflet: [...leaflet, ...Array(leaflets.rose.length - leaflet.length).fill(0)],
        double: doubles[s.form] ?? doubles.rose, calyx, narrow, ruffled, sepal, standard, keel, wing, lip,
    }
    return [name, herb('garden', s, names.indexOf(s.form), ...forms[s.form](s.count), { tables })]
}))
