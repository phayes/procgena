// Plans for marigolds, chamomile, zinnias and other daisies, after
// src/plants/countries/uk-composites.js of ProcThreeTree. Its other plants have plans of their
// own there. `flora_plan_composites.wesl` draws these.
import { all, bead, blade, either, grid, layout, times, tube, when } from './plan-layout.mjs'

const species = ['Calendula', 'Chamomile', 'Common Fleabane', "Helenium 'Sahin's Early Flowerer'",
    "Chrysanthemum 'Spartan Canary'", "Zinnia 'Persian Carpet Mix'"]

// Rings of petals, radius and height of the disc, and half the width of a petal, compared with
// the radius of the flower. Then nodes of a stem, and its side branches.
const forms = {
    calendula: [2, 0.29, 0.13, 0.116, 12, 3], chamomile: [1, 0.39, 0.38, 0.142, 10, 0], fleabane: [2, 0.48, 0.19, 0.042, 13, 3],
    helenium: [1, 0.35, 0.35, 0.188, 16, 3], spartan: [5, 0.18, 0.21, 0.102, 12, 3], zinnia: [2, 0.29, 0.18, 0.236, 9, 2],
}

function composite(s) {
    const [layers, disc, relief, rayWidth, nodes, branches] = forms[s.form]
    const is = (form) => s.form === form
    const chamomile = is('chamomile'), mum = is('spartan'), zinnia = is('zinnia'), helenium = is('helenium')
    const fleabane = is('fleabane'), calendula = is('calendula')
    const numbers = {
        chamomile, mum, zinnia, helenium, fleabane, calendula, layers, disc, relief, rayWidth, nodes, branches, florets: mum ? 26 : 68,
    }
    const blades = {
        bract: { rows: 4, cols: 2, shape: 0.56, fold: 0.46 },
        leaf: chamomile ? { rows: 3, cols: 2, shape: 0.36 } : mum
            ? { rows: 12, cols: 4, flare: 0.57, serration: 0.22, ripple: 0.12, shape: 0.48 } : {
                flare: calendula ? 0.91 : fleabane ? -0.98 : -0.25, shape: calendula ? 0.52 : fleabane ? 0.38 : 0.82,
                ripple: fleabane ? 0.24 : 0.067, serration: helenium ? 0.115 : 0, rows: 12, cols: 4,
            },
        thinRay: { panel: 1, rows: 7, cols: 2, flare: 0.58, shape: 0.17, fold: 0.21, ripple: 0.045 },
        hair: { rows: 3, cols: 1, shape: 0.28, fold: 0 },
    }

    const ray = fleabane ? blade(blades.thinRay) : helenium || zinnia ? grid(7, 8) : grid(6, 4)
    let rays = 0
    for (let k = 0; k < layers; k++) rays += s.count - (mum ? 2 * k : 0)
    // The petals give way to the curled seeds of a marigold.
    const open = all(bead(14, 6), times(numbers.florets, bead(5, 3)), either(times(rays, ray), when(calendula, times(60, tube(5)))))
    const head = all(bead(9, 4), times(10, blade(blades.bract)), either(open, bead(10, 6)))
    const leaf = chamomile ? all(tube(3), times(8, all(tube(3), times(3, blade(blades.leaf)))))
        : mum ? all(tube(4), times(5, blade(blades.leaf))) : blade(blades.leaf)
    const pair = zinnia ? 2 : 1
    return layout('composites', s, {
        crowd: 1.45, drift: 0.125, fading: { amount: 0.49, dry: 0.89, leaf: '#b49150', petal: '#edbf91', core: '#7e5026' }, numbers, blades,
        colours: {
            stalk: '#cdd783', gold: '#ffce27', straw: '#cc9053', ivory: '#ffefb3', wine: '#78132c', amber: '#ffa813', down: '#e6dbc3',
        },
        stem: all(times(nodes, all(tube(), times(pair, leaf))), head,
            times(branches, all(times(2, tube(5)), times(pair + 1, leaf), head))),
    })
}

export const composites = (cover) => Object.fromEntries(species.map((name) => [name, composite(cover[name])]))
