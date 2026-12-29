// Plans for plants that catch insects, after src/nature/{water,dew}.js of ProcThreeTree.
// `flora_plan_traps.wesl` draws them.
import { all, grid, herb, times } from './plan-layout.mjs'
import { ball, hair, leaf, net, sheet, strap, traced } from './plan-growth.mjs'

const tube = (rows, cols) => net(rows, cols, (rows + 1) * cols)

// Tables of every form. Those in `own` take the place of these.
const spoon = (options) => sheet({ tip: 0.5, cup: 0.3, rows: 7, cols: 6, rib: 0, look: 'reddened', ...options })
const tables = {
    blade: strap({ rows: 16, cols: 8, fold: 0.24 }),
    leaf: sheet({ narrow: 0.28, widest: 0.56, tip: 0.85, cup: 0.1, fold: 0.18, rows: 11, cols: 4, rib: 0.3 }),
    lid: sheet({ narrow: 0.5, widest: 0.5, tip: 0.5, cup: -0.18, back: 0.08, rows: 9, cols: 6, tile: 2 }),
}
const own = {
    pitcher: { blade:strap({ rows: 12, cols: 6, power: 0.63, fold: 0.52 }) },
    sundew: { leaf: spoon({ narrow: 0.42, widest: 0.5 }) },
    islandSundew: { leaf: spoon({ narrow: 0.2, widest: 0.62 }) },
}

// A sticky leaf with this many tentacles.
const sticky = (t, tentacles) => all(traced(4, 4), times(7, hair(1)), leaf(t.leaf), times(tentacles, all(hair(1), ball(3, 5))))
// Five more leaves than pitchers.
const tropicalPitchers = (n, t) => [n + 6, all(
    traced(7, 7), times(n + 5, leaf(t.leaf)),
    times(n, all(traced(12, 5), tube(16, 16), tube(4, 14), times(2, net(12, 1)), tube(6, 40), hair(1), leaf(t.lid))))]

// For each form, how many parts bend on their own and the space for everything.
const forms = {
    flytrap: (n, t) => [n, times(n, all(leaf(t.blade), times(2, all(net(6, 20), times(13, grid(1, 3))))))],
    pitcher: (n, t) => [n, times(n, all(tube(38, 40), traced(6, 40), tube(7, 40), leaf(t.blade), net(19, 3), net(26, 24)))],
    sundew: (n, t) => [n, times(n, sticky(t, 40))],
    islandSundew: (n, t) => [n + 1, all(traced(10, 6), times(n, sticky(t, 30)))],
    yellowPitcher: tropicalPitchers,
    redPitcher: tropicalPitchers,
}

const names = Object.keys(forms)
const species = ['Venus Flytrap', 'Trumpet Pitcher Plant', 'Round-leaved Sundew', 'Madagascar Sundew',
    'Madagascar Pitcher Plant', 'Nepenthes masoalensis']
export const traps = (nature) => Object.fromEntries(species.map((name) => {
    const s = nature[name], shapes = { ...tables, ...own[s.form] }
    return [name, herb('traps', s, names.indexOf(s.form), ...forms[s.form](s.count, shapes), { tables: shapes })]
}))
