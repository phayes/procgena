// Plans for common vetch, ground ivy, white dead-nettle, great mullein and teasel, after
// src/plants/countries/uk-spires.js of ProcThreeTree. `flora_plan_mulleins.wesl` draws them.
import { all, bead, blade, either, layout, times, tube, when } from './plan-layout.mjs'

const species = ['Common Vetch', 'Ground Ivy', 'White Dead-nettle', 'Great Mullein', 'Teasel']

function mullein(s) {
    const vetch = s.form === 'vetch', ivy = s.form === 'groundIvy', mullein = s.form === 'mullein', teasel = s.form === 'teasel'
    const leaf = vetch ? { rows: 5, cols: 2, shape: 0.51, flare: 0.33 }
        : mullein ? { rows: 14, cols: 6, fold: 0.34, ripple: 0.16, shape: 0.56 }
            : ivy ? { rows: 16, cols: 6, serration: 0.12, shape: 0.41, flare: 0.67, notch: 0.2, ripple: 0.09 }
                : { rows: 18, serration: 0.17, flare: teasel ? -0.26 : -0.77, fold: teasel ? 0.4 : 0.18, ripple: 0.11 }
    const blades = {
        leaf,
        // The upper petal of a flower and those around its lower lip, or a mullein's petal.
        upper: vetch ? { panel: 1, flare: 0.6, fold: 0.31, shape: 0.51, notch: 0.09, ripple: 0.11 }
            : { panel: 1, fold: -0.67, shape: 0.44, ripple: 0.08, flare: 0.53, cols: 6 },
        lower: vetch ? { panel: 1 } : mullein ? { panel: 1, shape: 0.46, rows: 6 } : { panel: 1, shape: 0.45, flare: 0.4, rows: 6 },
        streak: { panel: 1, rows: 3, cols: 2 },
        // Leaves on a mullein's buds; prickles, bracts and bristles of a teasel.
        sepal: { rows: 4, cols: 2 }, prickle: { rows: 2, cols: 2, flare: -1.5 }, bract: { cols: 2, flare: -0.81 },
        bristle: { rows: 3, cols: 1, flare: -1.5 }, bractLeaf: { serration: 0.15 },
    }
    const nodes = mullein ? 24 : teasel ? 9 : 8

    const side = vetch ? all(blade(blades.upper), bead(), times(2, blade(blades.lower)))
        : all(blade(blades.upper), times(3, blade(blades.lower)), bead(6, 4), times(2, ivy ? blade(blades.streak) : all(tube(4), bead(5, 3))))
    const axil = all(tube(), either(bead(), side))
    const opened = all(times(s.count, all(blade(blades.lower), bead(4, 3))), bead(5, 3))
    const tall = all(tube(9), times(160, bead(6, 4)), times(160, either(blade(blades.sepal), opened)))
    const burr = all(bead(13, 10), times(s.count, blade(blades.bract)), times(480, all(blade(blades.bristle), bead(4, 3))))
    const leaves = vetch ? all(tube(4), times(10, blade(leaf)), times(14, tube(3)))
        : mullein ? blade(leaf) : times(2, all(when(!teasel, tube(4)), blade(leaf)))
    const branch = all(times(2, tube()), times(2, blade(blades.bractLeaf)), burr)
    return layout('mulleins', s, {
        crowd: 1.55, drift: 0.1, fading: { amount: 0.49, dry: 0.92, leaf: '#af894d', petal: '#d0a56d', core: s.core },
        numbers: { vetch, ivy, mullein, teasel, nodes, girth: ivy ? 0.011 : mullein ? 0.009 : vetch ? 0.004 : 0.006 }, blades,
        stem: all(times(nodes, all(tube(vetch || mullein || teasel ? 6 : 4), leaves)), mullein ? tall : when(!teasel, times(3 * s.count, axil)),
            when(teasel, all(times(12 * nodes, blade(blades.prickle)), burr, times(4, branch)))),
    })
}

export const mulleins = (cover) => Object.fromEntries(species.map((name) => [name, mullein(cover[name])]))
