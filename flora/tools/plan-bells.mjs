// Plans for crocuses, fritillaries, harebells, comfrey and forget-me-nots, after
// src/plants/countries/uk-bells.js of ProcThreeTree. `flora_plan_bells.wesl` draws them.
import { all, bead, blade, either, layout, times, tube, when } from './plan-layout.mjs'

const species = ['Early Crocus', 'Russian Comfrey (Bocking 14)', 'Wood Forget-Me-Not', "Snake's-Head Fritillary", 'Harebell']

function bells(s) {
    const is = (form) => s.form === form
    const crocus = is('goblet'), fritillary = is('fritillary'), harebell = is('harebell')
    const comfrey = is('comfrey'), forget = is('forget')
    const petal = crocus ? { shape: 0.86, flare: 0.24, fold: 0.48, rows: 12 }
        : fritillary ? { shape: 0.43, fold: -0.31, rows: 16, cols: 8 }
            : forget ? { shape: 0.48, flare: 1.22, rows: 8 } : { shape: 0.72, fold: -0.39, rows: 6 }
    const blades = {
        petal: { panel: 1, ...petal },
        bud: { panel: 1, shape: 0.79, fold: -0.38, rows: 9 },
        sepal: { rows: 4, cols: 2 },
        // The pale foot of a forget-me-not's petal, and the checks of a fritillary.
        eye: { panel: 1, rows: 4, cols: 2 },
        checkBlade: { panel: 1, shape: 0.28, rows: 3, cols: 2, fold: -0.054 },
        leaf: crocus ? { shape: 0.23 } : forget ? { fold: 0.21, shape: 0.75, rows: 8, ripple: 0.048 }
            : { shape: comfrey ? 0.69 : 0.46, flare: -0.36, ripple: comfrey ? 0.16 : 0.035 },
        stripe: { rows: 8, cols: 2 },
        // The round leaves at the foot of a harebell, and a comfrey's leaf below its flowers.
        basal: { shape: 0.45, teeth: 6 },
        bract: { ripple: 0.14 },
    }

    const calyx = all(bead(6, 3), times(s.count, blade(blades.sepal)))
    const bell = all(times(2, tube(15)), tube(), times(s.count, blade(blades.petal)))
    const closed = forget || comfrey ? bead(8, 5) : times(s.count, blade(blades.bud))
    const open = comfrey || harebell ? bell
        : crocus ? all(times(s.count, blade(blades.petal)), times(s.count / 2, all(times(2, tube()), bead())), tube())
            : fritillary ? times(s.count, all(blade(blades.petal), times(49, blade(blades.checkBlade)), tube(4), bead()))
                : all(times(s.count, all(blade(blades.petal), blade(blades.eye))), times(2, bead()))
    const flower = all(either(open, closed), when(!crocus && !fritillary, calyx))
    const nodding = all(times(7, tube(5)), flower)
    const cyme = all(blade(blades.bract), times(comfrey ? 9 : 8, all(tube(5), tube(4), flower)), bead(5, 3))
    const leaves = comfrey ? 10 : forget ? 7 : 6
    return layout('bells', s, {
        crowd: 1.4, drift: 0.19, fading: { amount: 0.53, dry: 0.91, leaf: '#b99b59', petal: '#eac9a9', core: s.core },
        numbers: {
            crocus, fritillary, harebell, comfrey, forget, leaves, dryStature: crocus ? 0.14 : fritillary ? 0.9 : s.stature,
            girth: crocus ? 0.015 : comfrey ? 0.008 : harebell ? 0.0033 : 0.0046,
        },
        blades,
        colours: {
            stalk: '#fff7ea', stripeColour: '#ddedc6', blush: '#eb90b5', foot: '#e8c7fa', pollen: '#ffbe17',
            check: '#ffd4ed', eyeColour: '#fffbe9', eyelet: '#775122', dryStripe: '#cbbb93', nutlet: '#49372b',
        },
        stem: all(times(7, tube()), times(leaves, all(blade(blades.leaf), when(crocus, blade(blades.stripe)))),
            when(harebell, times(2, blade(blades.basal))),
            crocus ? flower : fritillary ? nodding : harebell ? times(3, nodding) : times(2, cyme)),
    })
}

export const bellflowers = (cover) => Object.fromEntries(species.map((name) => [name, bells(cover[name])]))
