// Plans for mosses and liverworts, after src/nature/cushions.js of ProcThreeTree.
// `flora_plan_moss.wesl` draws them.
import { all, grid, herb, times } from './plan-layout.mjs'
import { ball, hair, leaf, net, sheet, traced } from './plan-growth.mjs'

const thallus = { narrow: 0.82, cup: 0.14, wave: 0.12, waves: 1.5, tile: 3, rib: 0, rows: 6, cols: 6, light: [0.94, 1.06], look: 'thallus' }
const tables = {
    lobe: sheet({ ...thallus, widest: 0.85, tip: 0.2 }),
    lastLobe: sheet({ ...thallus, widest: 0.5, tip: 0.48 }),
    finger: sheet({ narrow: 0.7, widest: 0.5, tip: 0.5, cup: -0.7, rows: 6, cols: 2 }),
}

// The needles of a dome of this radius, every second one with another beside it.
const needles = (n, r) => { const all = Math.round(n * 105 * r * r); return times(all + (all >> 1), hair(1)) }
const dome = (n, r) => all(net(10, 20, 11 * 20), needles(n, r))

// The space for each form.
const forms = {
    sphagnum: (n) => all(grid(9, 30), times(n * 15 * 17, hair(2))),
    bryum: (n) => all(grid(9, 28), times(Math.round(n * 12.5), ball(4, 6)), times(9, all(traced(8, 4), ball(4, 6)))),
    cushion: (n) => all(dome(n, 1), times(6, dome(n, 0.82))),
    haircap: (n) => all(times(n * 13, times(23, hair(2))), times(Math.ceil((n * 13) / 6), all(hair(1), ball(4, 5)))),
    marchantia: (n) => all(times(n, times(7, leaf(tables.lobe))), times(Math.ceil(n / 2), net(3, 10, 40)),
        times(Math.ceil(n / 3), all(traced(5, 5), times(9, leaf(tables.finger))))),
}

const names = Object.keys(forms)
const species = ['Red Bog Moss', 'Silvergreen Bryum', 'Cushion Moss', 'Haircap Moss', 'Umbrella Liverwort']
export const moss = (nature) => Object.fromEntries(species.map((name) => {
    const s = nature[name]
    return [name, herb('moss', s, names.indexOf(s.form), 1, forms[s.form](s.count), { tables: { ...tables } })]
}))
