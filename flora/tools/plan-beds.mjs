// Plans for orpine, centaury, willowherbs and love-in-a-mist, after
// src/plants/countries/uk-beds.js of ProcThreeTree. Its two garden stonecrops have plans of
// their own there. `flora_plan_beds.wesl` draws these.
import { all, bead, blade, either, layout, times, tube, when } from './plan-layout.mjs'

const species = ['Orpine', 'Common Centaury', 'Evening Primrose', "Gaura 'Whirling Butterflies'", 'Great Willowherb',
    "Love-in-a-Mist 'Mulberry Rose'"]

function bed(s) {
    const is = (form) => s.form === form
    const orpine = is('orpine'), centaury = is('centaury'), nigella = is('nigella')
    const primrose = is('primrose'), gaura = is('gaura'), willow = is('willowherb')
    const cyme = orpine || centaury, paired = centaury || willow
    const nodes = { orpine: 16, primrose: 29, willowherb: 24, gaura: 19, nigella: 13, centaury: 9 }[s.form]
    const numbers = {
        orpine, centaury, nigella, primrose, gaura, willow, cyme, paired, nodes,
        girth: orpine ? 0.0078 : centaury ? 0.005 : gaura ? 0.0022 : 0.0037, stemMix: gaura ? 0.53 : 0.27,
        branches: orpine || gaura ? 0 : willow || primrose ? 4 : 2, joints: willow || primrose ? 8 : 4,
        forks: centaury ? 3 : 6, spacing: gaura ? 0.017 : willow ? 0.012 : 0.0063,
    }
    const blades = {
        leaf: {
            shape: cyme ? 0.47 : 0.78, flare: orpine ? 0.45 : centaury ? 0.26 : -0.45, serration: willow ? 0.18 : orpine ? 0.1 : 0,
            ripple: primrose ? 0.13 : 0.033, fold: orpine ? 0.23 : 0.31, rows: orpine || willow ? 12 : 8,
        },
        midrib: { rows: 8, cols: 2 }, thread: { rows: 3, cols: 2, shape: 0.36 }, sepal: { rows: 4, cols: 2 },
        bract: { rows: 6, cols: 2, serration: orpine ? 0.12 : 0 },
        petal: cyme ? {
            panel: 1, flare: centaury ? 1 : -0.15, shape: centaury ? 0.51 : 0.87, rows: centaury ? 6 : 3, cols: centaury ? 4 : 2,
        } : nigella ? { panel: 1, shape: 0.56, flare: 0.66, notch: 0.13, ripple: 0.16, cols: 6 } : {
            panel: 1, shape: gaura ? 0.72 : 0.44, flare: 1, notch: primrose ? 0.064 : 0, ripple: 0.073, rows: willow ? 6 : 8,
            cols: willow ? 4 : 6,
        },
    }

    // Leaves, and those cut into threads.
    const feather = (bract) => all(tube(3), times(6, all(tube(3), when(!bract, times(2, all(blade(blades.thread), tube(3)))))))
    const foliage = nigella ? feather(false) : all(blade(blades.leaf), when(primrose, blade(blades.midrib)))
    const leaves = times(paired ? 2 : 1, foliage)

    // Flower heads.
    const stalk = tube(centaury ? 4 : 6)
    const star = all(bead(5, 2), times(5, all(blade(blades.petal), tube(3), when(centaury, bead(5, 3)))))
    const fork = all(stalk, blade(blades.bract), times(s.count, all(tube(3), tube(4), either(star, bead(5, 3)))))
    const mist = all(times(8, feather(true)), either(bead(9, 5), all(bead(16, 8), times(s.count, tube(4)),
        times(15, all(blade(blades.petal), tube(3), bead(5, 3))))))
    const cup = all(tube(5), times(4, all(times(willow ? 2 : 1, blade(blades.petal)), blade(blades.sepal), tube(4))),
        times(8, all(tube(3), bead(5, 3))))
    // At most the lowest six or seven flowers are open.
    const open = gaura ? 6 : 7
    const raceme = all(times(s.count, all(stalk, tube(5))), times(open, all(bead(6, 3), cup)), times(s.count, bead(7, 5)),
        when(!gaura, times(Math.ceil(s.count / 2), foliage)))
    const head = cyme ? times(numbers.forks, fork) : nigella ? mist : raceme
    return layout('beds', s, {
        crowd: 1.4, drift: 0.18, fading: { amount: 0.45, dry: 0.94, leaf: '#b49451', petal: '#e3bc93', core: s.core }, numbers, blades,
        colours: {
            stem: gaura ? '#842d48' : '#c6d87e', husk: '#79442b', blush: '#ffe2ed', filament: primrose ? '#fff493' : '#fffaf4',
        },
        stem: all(times(nodes, stalk), times(centaury || primrose ? 10 : 0, foliage), times(gaura ? 13 : nodes, leaves), head,
            times(numbers.branches, all(times(2, stalk), times(numbers.joints, leaves), head))),
    })
}

export const beds = (cover) => Object.fromEntries(species.map((name) => [name, bed(cover[name])]))
