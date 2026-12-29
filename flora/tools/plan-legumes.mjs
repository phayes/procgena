// Plans for vetchling, trefoils, toadflax and their like, after
// src/plants/countries/uk-legumes.js of ProcThreeTree. Its medick has a plan of its own there.
// `flora_plan_legumes.wesl` draws these.
import { all, bead, blade, either, layout, times, tube, when } from './plan-layout.mjs'

const species = ['Meadow Vetchling', 'Yellow Rattle', "Greater Bird's-Foot Trefoil", "Bird's-Foot Trefoil",
    "Snapdragon 'Potomac Lavender'", 'Common Toadflax']

function legume(s) {
    const is = (form) => s.form === form
    const vetch = is('vetchling'), greater = is('greaterTrefoil'), low = is('trefoil')
    const rattle = is('rattle'), flax = is('toadflax'), snap = is('snapdragon'), pea = vetch || greater || low
    const nodes = pea ? 10 : flax ? 39 : snap ? 29 : 8
    const numbers = {
        vetch, greater, low, rattle, flax, snap, pea, nodes, crown: pea ? 1 : rattle ? 0.69 : snap ? 0.68 : 0.73,
        girth: low ? 0.005 : snap ? 0.0027 : 0.0036, stemMix: rattle ? 0.58 : 0.23,
    }
    const leaflet = { shape: vetch ? 0.78 : 0.47, flare: vetch ? -0.27 : 0.64, rows: 9, fold: 0.24, ripple: 0.05 }
    const petal = pea ? { panel: 1, rows: 9, cols: 4, shape: 0.36, flare: 0.72 }
        : { panel: 1, rows: 9, cols: 6, shape: 0.37, ripple: 0.088, flare: 0.64 }
    const blades = {
        leaf: pea ? leaflet : {
            rows: rattle ? 18 : 8, cols: flax ? 2 : 4, serration: rattle ? 0.22 : 0, flare: rattle ? -0.93 : 0,
            shape: flax ? 0.43 : 0.67,
        },
        stipule: { ...leaflet, flare: vetch ? -1.34 : 0.28 },
        // The calyx, and its teeth.
        calyx: { shape: 0.55, flare: -1.1, serration: rattle ? 0.29 : 0, rows: rattle ? 12 : 5, fold: 0.49 },
        tooth: rattle ? { rows: 6, cols: 2, flare: -1.1 } : { rows: 4, cols: 2, flare: -1 },
        standard: pea ? { ...petal, cols: 8, fold: 0.42, ripple: 0.06, notch: 0.062 } : { ...petal, fold: rattle ? -0.69 : -0.53 },
        wing: pea ? petal : { ...petal, fold: 0.27 },
    }

    const leaf = blade(blades.leaf)
    const compound = all(tube(4), times(2, all(blade(blades.stipule), leaf)), vetch ? times(16, tube(3)) : all(tube(4), leaf))
    const flower = all(tube(5), either(bead(7, 6), all(when(!vetch, times(5, blade(blades.tooth))),
        either(bead(6, 4), all(blade(blades.standard), times(2, blade(blades.wing)), bead(7, 5))))))
    const cluster = all(times(3, tube(5)), times(s.count, flower))
    const lip = all(tube(5), blade(blades.calyx), bead(10, 7), when(rattle, times(4, blade(blades.tooth))),
        either(bead(7, 5), all(tube(8), when(flax, times(2, tube())), times(3, blade(blades.wing)),
            rattle ? all(blade(blades.standard), times(2, bead(5, 3)))
                : all(bead(12, 8), times(2, all(blade(blades.standard), bead(9, 6)))))))
    // Snapdragons have two leaves at each of the lower nodes, and rattle at all of them.
    const pairs = rattle ? nodes : snap ? Math.ceil(0.54 * nodes) - 1 : 0
    return layout('legumes', s, {
        crowd: 1.4, drift: 0.18, fading: { amount: 0.39, ripe: 0.26, dry: 0.92, leaf: '#ba995d', petal: '#edc5a0', core: s.core },
        numbers, blades,
        colours: {
            stem: rattle ? '#893f4a' : '#c6cf74', pod: vetch ? '#433424' : '#79542e', husk: '#e1d38a', blush: '#ffbfda',
            seed: '#b39159',
        },
        stem: all(times(nodes, tube(rattle ? 4 : 6)), pea ? all(times(nodes + 2, compound), times(2, tube(5)), times(3, cluster))
            : all(times(nodes + pairs, leaf), times(s.count, all(tube(5), times(rattle ? 2 : 1, lip))))),
    })
}

export const legumes = (cover) => Object.fromEntries(species.map((name) => [name, legume(cover[name])]))
