// Plans for borage, speedwell, honeywort and other mostly blue flowers, after
// src/plants/countries/uk-mist.js of ProcThreeTree. Its violets and fringe cups have plans of
// their own there. `flora_plan_mist.wesl` draws these.
import { all, bead, blade, either, grid, layout, times, tube, when } from './plan-layout.mjs'

const species = ['Borage', 'Germander Speedwell', 'Chinese Forget-Me-Not', "Honeywort 'Purpurascens'",
    'Barrenwort \'Fröhnleiten\'', 'Siberian Bugloss']

function misty(s) {
    const is = (form) => s.form === form
    const borage = is('borage'), speedwell = is('speedwell'), honey = is('honey'), barren = is('barren'), bugloss = is('bugloss')
    const hearts = barren || bugloss
    const numbers = {
        borage, speedwell, honey, barren, bugloss, hearts, leafShape: speedwell ? 0.59 : honey ? 0.38 : 0.75,
        leafFlare: speedwell ? -1 : honey ? -0.38 : -0.24, leafRipple: borage ? 0.135 : 0.041,
        girth: borage || honey ? 0.008 : 0.0049, flowers: honey ? 6 : borage || barren ? 7 : speedwell ? 8 : 10,
        throatMix: borage ? 0.12 : speedwell ? 0.09 : 0.022, petalRise: barren ? 0.31 : borage ? -0.16 : 0.115,
        tooth: barren ? 0.083 : 0.017,
    }
    const blades = {
        leaf: {
            shape: numbers.leafShape, flare: numbers.leafFlare, rows: 16, cols: 6, serration: speedwell ? 0.174 : 0,
            ripple: numbers.leafRipple,
        },
        midrib: { rows: 16, cols: 2 }, sepal: { rows: 5, cols: 2 }, bract: { shape: 0.49, fold: 0.38, flare: -0.48 },
        petal: honey ? { panel: 1, rows: 5 }
            : { panel: 1, shape: borage ? 1.16 : barren ? 0.64 : 0.45, flare: borage ? -0.45 : 0.91, ripple: 0.048 },
        eye: { panel: 1, rows: 4, cols: 2 }, line: { panel: 1, rows: 5, cols: 2 },
    }

    const arch = times(6, all(tube(5), when(borage, times(4, tube(3)))))
    const heart = grid(6, 70)
    const foliage = barren ? all(arch, times(3, all(tube(5), heart))) : bugloss ? all(arch, heart)
        : all(blade(blades.leaf), blade(blades.midrib), when(honey, times(11, bead(5, 2))))

    const petal = blade(blades.petal)
    const open = honey ? all(times(2, tube(12)), bead(), times(5, petal)) : all(times(s.count, all(petal,
        when(borage || speedwell, blade(blades.eye)), borage ? tube(5) : barren ? all(tube(5), bead(5, 3), tube())
            : speedwell ? all(blade(blades.line), tube(4), bead(6, 3)) : bead(5, 3))), bead(6, 3))
    const bloom = all(bead(6, 3), times(5, blade(blades.sepal)), either(open, bead(7, 4)))
    // A curled spray, or a straight one for speedwell and barrenwort.
    const spray = times(numbers.flowers, all(tube(5), when(honey, blade(blades.bract)), borage || barren ? arch : tube(5), bloom))
    const leaves = barren ? 2 : bugloss ? 4 : speedwell ? 18 : 9
    return layout('mist', s, {
        crowd: 1.4, drift: 0.21, fading: { amount: 0.49, dry: 0.91, leaf: '#afa058', petal: '#eac6a3', core: '#925b35' }, numbers, blades,
        colours: {
            stalk: barren ? '#a54738' : '#bccb80', cream: '#fffbed', guide: '#333aaf', anther: '#684785', dark: '#333252', nutlet: '#72532e',
        },
        stem: all(times(10, tube(5)), times(leaves, foliage), speedwell ? times(2, spray)
            : all(times(3, spray), times(2, all(arch, when(!barren, foliage))))),
    })
}

export const mists = (cover) => Object.fromEntries(species.map((name) => [name, misty(cover[name])]))
