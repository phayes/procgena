// The plan for agrimony, after src/plants/countries/uk-hedges.js of ProcThreeTree. The other
// plants there are shrubs. `flora_plan_hedges.wesl` draws it.
import { all, bead, blade, either, layout, times, tube } from './plan-layout.mjs'

function agrimony(s) {
    const blades = {
        leaflet: { serration: 0.24, rows: 12, cols: 2, ripple: 0.14 }, hook: { rows: 2, cols: 2 },
        petal: { panel: 1, shape: 0.54, flare: 0.63, rows: 5, cols: 2 }, stamen: { panel: 1, rows: 2, cols: 2, flare: 1 },
    }
    const burr = all(bead(16, 3), times(8, blade(blades.hook)))
    const open = all(times(s.count, all(blade(blades.petal), blade(blades.stamen))), bead(7, 3))
    return layout('hedges', s, {
        crowd: 1, drift: 0.095, fading: { amount: 0.53, dry: 1, leaf: '#a98a50', petal: '#e3bc75', core: s.core }, blades,
        colours: { burr: '#8d8543', dryBurr: '#946633' },
        stem: all(times(12, tube(5)), times(8, all(tube(4), times(11, blade(blades.leaflet)))),
            times(29, all(tube(4), either(burr, open, bead(8, 3))))),
    })
}

export const hedges = (cover) => ({ Agrimony: agrimony(cover.Agrimony) })
