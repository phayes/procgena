// Plans for lady's mantle, good King Henry, tree spinach and Chinese artichoke, after
// src/plants/countries/uk-greens.js of ProcThreeTree. Its garlic mustard has a plan of its own
// there. `flora_plan_greens.wesl` draws these.
import { all, bead, blade, layout, times, tube, when } from './plan-layout.mjs'

const species = ["Wild Lady's Mantle", 'Good King Henry', 'Tree Spinach', 'Chinese Artichoke']

function green(s) {
    const mantle = s.form === 'mantle', spinach = s.form === 'goosefoot', mint = s.form === 'stachys'
    const arrow = s.form === 'blitum'
    const nodes = spinach ? 15 : mantle ? 5 : 8
    const numbers = {
        mantle, spinach, mint, arrow, nodes, top: mantle ? 1 : spinach ? 0.86 : mint ? 0.81 : 0.76,
        petiole: mantle ? 0.84 : mint ? 0.19 : 0.46, florets: mint ? 6 : 4,
    }
    const blades = {
        leaf: mantle ? { flare: 1.34, shape: 0.38, fold: 0.41, serration: 0.1, rows: 12 } : {
            flare: mint ? -0.63 : -1.48, shape: mint ? 0.67 : 0.55, ripple: mint ? 0.14 : 0.072,
            serration: arrow ? 0 : mint ? 0.092 : 0.16, rows: mint ? 22 : 14,
        },
        ear: { shape: 0.72 }, bract: { rows: 3, cols: 2 },
        petal: mantle ? { panel: 1, shape: 0.72, flare: -0.5, rows: 3, cols: 2 } : { panel: 1, flare: 1, notch: 0.15, rows: 5 },
        hood: { panel: 1, rows: 4 },
    }

    const foliage = all(tube(5), times(mantle ? 9 : 1, blade(blades.leaf)), when(arrow, times(2, blade(blades.ear))))
    const spray = times(6, all(tube(5), times(10, all(tube(4), bead(5, 2))), times(7 * s.count, blade(blades.petal))))
    const floret = all(bead(6, 3), mint ? all(blade(blades.bract), blade(blades.petal), blade(blades.hood)) : bead(5, 2))
    const spike = all(tube(5), times(s.count, all(when(!mint, tube(4)), times(numbers.florets, floret))))
    // The upper side shoots of tree spinach have flowers too.
    const shoot = all(tube(5), times(8, foliage))
    return layout('greens', s, {
        crowd: 1.5, drift: 0.28,
        fading: { amount: 0.5, ripe: 0.26, dry: 0.94, leaf: '#a67d46', petal: '#d6af74', core: s.core }, numbers, blades,
        colours: { magenta: '#d62980' },
        stem: all(times(6, tube(mint ? 4 : 6)), times(nodes * (mint ? 2 : 1), foliage), mantle ? spray : spike,
            when(spinach, all(times(nodes, shoot), times(nodes - Math.floor(0.57 * nodes), spike)))),
    })
}

export const greens = (cover) => Object.fromEntries(species.map((name) => [name, green(cover[name])]))
