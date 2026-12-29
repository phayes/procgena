// Plans for kitchen herbs, after `kitchen` in src/nature/edible.js of ProcThreeTree.
// `flora_plan_kitchen.wesl` draws them.
import { all, either, grid, herb, times } from './plan-layout.mjs'
import { ball, fan, floret, hair, leaf, sheet, speck, traced } from './plan-growth.mjs'

// The leaves of each herb. Dill has none of either kind, and gets those of others.
const leaves = {
    basil: sheet({ narrow: 0.42, widest: 0.46, tip: 0.72, cup: -0.42, fold: 0.24, wave: 0.03, rows: 8, cols: 6, rib: 0.12, look: 'domed' }),
    mint: sheet({ narrow: 0.55, widest: 0.36, tip: 1, cup: 0.06, fold: 0.14, tooth: 0.2, rows: 11, rib: 0.22 }),
    sage: sheet({ narrow: 0.55, widest: 0.5, tip: 0.6, cup: 0.06, fold: 0.14, rows: 8, rib: 0.22, look: 'pebbled' }),
    thyme: sheet({ narrow: 0.4, widest: 0.5, tip: 0.6, cup: -0.3, rows: 3, cols: 2 }),
}
const wedges = {
    parsley: fan({ lobes: 3, span: 0.92, depth: 0.3, teeth: 1, tooth: 0.06, basal: 0.8, round: 0.8, droop: 0.18, pleat: 0.07, rows: 3, seg: 4 }),
    coriander: fan({ lobes: 3, span: 1.15, depth: 0.26, teeth: 1, tooth: 0.1, basal: 0.8, round: 0.45, droop: 0.18, pleat: 0.07, rows: 2, seg: 4 }),
}
const axil = sheet({ narrow: 0.4, widest: 0.45, tip: 0.75, cup: -0.35, rows: 5 })
const tuft = sheet({ narrow: 0.5, tip: 0.7, cup: 0.06, fold: 0.16, rows: 6, cols: 2 })
const papery = sheet({ tile: 2, narrow: 0.35, widest: 0.5, tip: 1, cup: 0.7, rows: 3, cols: 2, light: [0.72, 1.08] })
const upperLip = sheet({ tile: 2, narrow: 0.6, widest: 0.6, tip: 0.55, cup: 0.8, rows: 3, cols: 2 })
const lowerLip = sheet({ tile: 2, narrow: 0.35, widest: 0.75, tip: 0.4, cup: -0.3, rows: 3, cols: 2 })

// The space for an umbel, a feathery leaf, and three times three leaflets.
const umbel = (rays, each) => times(rays, all(hair(2), times(each, speck)))
const plume = all(traced(3, 1), times(16, all(hair(1), times(6, hair(1)))))
const spray = (wedge) => times(3, all(hair(1), times(3, leaf(wedge))))
const stem = traced(12, 4)
const pairs = (n, form) => times(2 * n, all(hair(1), leaf(leaves[form])))
const whorls = (n) => times(n, all(ball(2, 5), times(6, floret(4))))

// The space for one stem of each herb.
const stems = {
    basil: all(stem, pairs(6, 'basil'), times(16, leaf(axil))),
    chives: all(traced(12, 6), ball(3, 7), times(76, leaf(papery))),
    coriander: all(stem, times(2, all(hair(2), spray(wedges.coriander))), either(spray(wedges.coriander),
        all(umbel(8, 10), times(2, all(hair(1), umbel(7, 8))), times(3, plume)))),
    dill: all(stem, umbel(19, 9), times(5, plume)),
    mint: all(stem, pairs(8, 'mint'), whorls(13)),
    parsley: all(stem, hair(2), times(2, spray(wedges.parsley))),
    sage: all(stem, pairs(6, 'sage'), either(times(6, leaf(tuft)),
        times(35, all(hair(1), leaf(upperLip), leaf(lowerLip))))),
    thyme: all(stem, times(22, leaf(leaves.thyme)), whorls(5)),
}

const names = Object.keys(stems)
const species = ['Sweet Basil', 'Chives', 'Coriander', 'Dill', 'Spearmint', 'Flat-leaf Parsley', 'Common Sage',
    'Garden Thyme']
export const kitchen = (nature) => Object.fromEntries(species.map((name) => {
    const s = nature[name], tables = {
        leaf: leaves[s.form] ?? leaves.sage, wedge: wedges[s.form] ?? wedges.parsley,
        axil, tuft, papery, upperLip, lowerLip,
    }
    return [name, herb('kitchen', s, names.indexOf(s.form), s.count, times(s.count, stems[s.form]), { tables })]
}))
