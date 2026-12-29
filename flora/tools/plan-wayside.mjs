// Plans for wild plants of open ground and for cotton, after src/nature/field.js of
// ProcThreeTree. `flora_plan_wayside.wesl` draws them.
import { all, grid, herb, times } from './plan-layout.mjs'
import { ball, fan, flower, hair, leaf, net, petal, sheet, stamens, traced } from './plan-growth.mjs'

// The leaves, petals and fruit of all of them.
const tables = {
    blade: sheet({ narrow: 0.8, widest: 0.25, tip: 1, fold: 0.35, cup: 0, cols: 2, rows: 6 }),
    bract: sheet({ tip: 1, rows: 3, cols: 2 }),
    scalloped: sheet({ narrow: 0.6, widest: 0.55, tip: 0.5, tooth: 0.17, cup: 0.1, fold: 0.12, rows: 8, cols: 2, rib: 0.22 }),
    widePetal: petal({ tip: 0.5, cup: 0.2, widest: 0.66, narrow: 0.3, rows: 6 }),
    starPetal: petal({ tip: 0.5, cup: 0.22, rows: 4, cols: 2, narrow: 0.4, widest: 0.6, light: [0.62, 1.1] }),
    dockLeaf: sheet({ narrow: 0.72, widest: 0.32, tip: 0.62, back: 0.1, wave: 0.11, waves: 4, cup: 0.1, fold: 0.12, rows: 9, rib: 0.3 }),
    stemLeaf: sheet({ narrow: 0.35, widest: 0.38, tip: 0.8, wave: 0.1, rows: 7 }),
    wing: sheet({ narrow: 0.35, widest: 0.55, tip: 0.45, cup: 0.12, tile: 2, rows: 2, cols: 2 }),
    arrow: sheet({ narrow: 0.95, widest: 0.12, tip: 0.75, back: 0.62, corner: 1.05, cup: 0.1, fold: 0.18, rows: 7 }),
    sepal: sheet({ rows: 2, cols: 2, tip: 0.8 }),
    cloverLeaf: sheet({ narrow: 0.12, widest: 0.64, tip: 0.45, cup: 0.12, fold: 0.1, rows: 6, look: 'chevron' }),
    pea: sheet({ narrow: 0.4, widest: 0.55, tip: 0.6, cup: 0.7, tile: 2, rows: 3, cols: 2 }),
    lion: sheet({ narrow: 0.18, widest: 0.72, tip: 0.8, tooth: 0.62, bite: 1.4, cup: 0.1, fold: 0.16, rows: 15, rib: 0.26 }),
    strap: sheet({ narrow: 0.6, widest: 0.7, tip: 0.35, cup: 0.35, tile: 2, rows: 3, cols: 2, light: [0.82, 1.08] }),
    thorny: sheet({ narrow: 0.55, widest: 0.38, tip: 1.1, tooth: 0.72, bite: 1.2, wave: 0.12, waves: 5, fold: 0.22, cup: 0, rows: 15, rib: 0.3, look: 'spiny' }),
    scale: sheet({ narrow: 1, widest: 0.1, tip: 1.2, rows: 2, cols: 1 }),
    nettleLeaf: sheet({ narrow: 0.75, widest: 0.26, tip: 1.05, back: 0.1, tooth: 0.24, fold: 0.16, cup: 0.05, rows: 9 }),
    willow: sheet({ narrow: 0.3, widest: 0.55, tip: 0.5, cup: 0.2, fold: 0.08, rows: 5 }),
    palm: fan({ lobes: 5, depth: 0.52, teeth: 1, tooth: 0, basal: 0.72, droop: 0.3, span: 2.5, round: 1.3 }),
    husk: sheet({ narrow: 0.5, widest: 0.35, tip: 1, cup: 0.3, rows: 5, cols: 2, tile: 0 }),
}
const t = tables

const clock = all(ball(4, 8), times(9, leaf(t.bract)), times(110, all(hair(1), times(7, hair(1)))))
const dome = all(grid(1, 9), times(8, leaf(t.bract)), times(84, leaf(t.strap)))
const thistleHead = (n) => all(ball(5, 9), times(46, leaf(t.scale)), times(n, hair(2)))
const whorls = (n) => times(7 * n, leaf(t.wing))
const willowLeaves = (n) => times(n, all(hair(1), leaf(t.willow)))
const boll = times(5, all(leaf(t.husk), ball(8, 12)))

// For each form the leaves and stalks that bend on their own, and the space for everything.
const forms = {
    cottonGrass: (n) => [n, times(n, all(traced(6, 5), times(6, leaf(t.blade)), times(2, leaf(t.bract)),
        times(3, all(hair(2), ball(3, 5), ball(4, 6), times(46, traced(3, 1))))))],
    avens: (n) => [n + 1, all(times(12, traced(4, 4)), times(156, leaf(t.scalloped)),
        times(n, all(traced(5, 5), flower(8, t.widePetal), stamens(40), ball(3, 6))))],
    crowberry: (n) => [n + 1, all(times(n, all(traced(9, 5), times(7, traced(4, 1)), times(72 + 7 * 44, hair(1)))),
        times(34 + 12, ball(6, 8)))],
    saxifrage: () => [1, all(grid(9, 36), times(380 * 6, hair(2)),
        times(78, all(hair(1), flower(5, t.starPetal), stamens(6))))],
    dock: (n) => [n + 15, all(times(15, all(hair(2), leaf(t.dockLeaf))),
        times(n, all(traced(9, 5), whorls(13), times(2, all(leaf(t.stemLeaf), traced(5, 4), whorls(6))))))],
    bindweed: (n) => [n, times(n, all(traced(18, 5), times(13, all(hair(1), leaf(t.arrow))),
        times(3, all(hair(2), times(5, leaf(t.sepal)), grid(11, 20), stamens(5)))))],
    clover: (n) => [4 * n + Math.round(0.6 * n), all(times(4 * n, all(hair(2), times(3, leaf(t.cloverLeaf)))),
        times(Math.round(0.6 * n), all(traced(4, 4), ball(3, 7), times(42, leaf(t.pea)))))],
    dandelion: (n) => {
        const clocks = Math.floor((n + 1) / 3)
        return [n + 17, all(times(17, leaf(t.lion)), times(n, traced(6, 6)), times(clocks, clock), times(n - clocks, dome))]
    },
    thistle: (n) => [n + 7, all(times(7, leaf(t.thorny)), times(n, all(traced(8, 6), times(4, net(16, 1)),
        times(6, leaf(t.thorny)), thistleHead(110), grid(1, 7), thistleHead(22))))],
    nettle: (n) => [n + 1, times(n + 1, all(traced(9, 4), times(18, all(hair(1), leaf(t.nettleLeaf))),
        times(12, net(9, 3, 30))))],
    arctic: (n) => [n, times(n, all(traced(9, 6), willowLeaves(9), times(2, all(traced(5, 5), willowLeaves(6))),
        all(hair(1), ball(6, 7), times(40, hair(1)))))],
    cotton: (n) => [n + 1, all(traced(8, 8), times(n, all(traced(6, 5), times(5, all(hair(2), leaf(t.palm))), boll)),
        times(Math.ceil(n / 3), all(grid(1, 7), boll)))],
}

const names = Object.keys(forms)
const species = ['Cotton Grass', 'Mountain Avens', 'Black Crowberry', 'Purple Saxifrage', 'Broad-leaved Dock',
    'Field Bindweed', 'White Clover', 'Dandelion', 'Spear Thistle', 'Stinging Nettle', 'Arctic Willow',
    'Upland Cotton']
export const wayside = (nature) => Object.fromEntries(species.map((name) => {
    const s = nature[name]
    return [name, herb('wayside', s, names.indexOf(s.form), ...forms[s.form](s.count), { tables: { ...tables } })]
}))
