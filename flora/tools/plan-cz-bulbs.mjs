// Plans for flowers with bulbs and rhizomes, after src/plants/countries/cz-bulbs.js of
// ProcThreeTree. `flora_plan_bulbs.wesl` draws them. Meadow saffron has a plan without a layout.
import { all, bead, blade, either, grid, layout, times, tube } from './plan-layout.mjs'

// The order is that of the constants in the shader. For each: the radius of a stem, the number
// of basal leaves and how far they reach.
const forms = {
    lily: [0.004, 0, 0], vernum: [0.011, 5, 0.39], gagea: [0.006, 0, 0], convallaria: [0.006, 0, 0],
    mayLily: [0.006, 0, 0], seal: [0.006, 0, 0], iris: [0.004, 10, 0.258], drumstick: [0.0032, 4, 0.195],
    anthericum: [0.0028, 11, 0.264],
}
// The radius of a bell at eight rings.
const bells = {
    seal: [0.07, 0.17, 0.19, 0.147, 0.14, 0.15, 0.17, 0.23],
    convallaria: [0.07, 0.32, 0.44, 0.48, 0.45, 0.38, 0.32, 0.46],
}

function bulb(s) {
    const { form } = s
    const is = (...names) => names.includes(form)
    const seal = is('seal'), sword = is('iris'), may = is('mayLily'), yellow = is('gagea')
    const [girth, fan, fanReach] = forms[form]
    const steps = seal ? 18 : 9
    const numbers = {
        form: Object.keys(forms).indexOf(form), girth, fan, fanReach, steps, segments: sword ? 7 : steps,
        ...Object.fromEntries(Array.from({ length: 8 }, (_, i) => [`ring${i}`, bells[form]?.[i] ?? 0])),
    }
    const blades = {
        fanLeaf: { rows: 10, cols: 4, shape: sword ? 0.39 : 0.238, flare: -0.33, fold: 0.39 },
        leaf: is('lily') ? { flare: 0.24 } : yellow ? { fold: 0.84, shape: 0.24, rows: 12 }
            : is('convallaria') ? { shape: 0.94, fold: 0.31, rows: 12, cols: 8 } : { fold: 0.28, shape: 0.76, flare: -0.31 },
        bract: {}, smallBract: { rows: 5, cols: 2 },
        petal: { panel: 1, rows: 5, cols: 2, fold: 0.42, shape: 0.57, flare: yellow ? 0.26 : 0 },
        standard: { panel: 1, flare: 0.71, ripple: 0.107, rows: 10 },
        style: { panel: 1, flare: 0.8, notch: 0.14, rows: 7 },
    }

    const leaf = blade(blades.leaf), bract = blade(blades.bract)
    const twig = tube(5), hook = times(5, twig), stamen = all(tube(4), bead(5, 3)), bud = bead(8, 5)
    const star = either(bud, all(times(s.count, all(blade(blades.petal), stamen)), tube(5)))
    const bell = either(bud, all(grid(7, 18), bead(6, 3)))
    const shoot = {
        lily: () => all(times(7 + 6 + 5 + 4, leaf), times(7, all(blade(blades.smallBract), hook,
            either(bud, all(times(s.count, all(grid(12, 6), stamen)), tube(6)))))),
        vernum: () => all(bract, hook, bead(10, 5), either(bud, times(s.count, all(grid(12, 8), stamen)))),
        gagea: () => all(leaf, times(2, bract), times(5, all(twig, star))),
        convallaria: () => all(times(2, all(tube(6), leaf)), times(s.count, all(hook, bell))),
        mayLily: () => all(times(2, all(twig, grid(12, 10))), times(15, all(twig, star))),
        seal: () => all(times(s.count, leaf), times(7, all(twig, times(4, all(twig, bell))))),
        iris: () => all(times(3, bract), times(3, all(times(2, twig), times(2, bract),
            either(bud, times(s.count, all(blade(blades.standard), blade(blades.style), grid(11, 14))))))),
        drumstick: () => all(times(2, bract), bead(12, 7), times(s.count, all(bead(5, 3), tube(3), bead(3, 2)))),
        anthericum: () => times(5 + 4 + 3 + 2 + 4, all(times(2, twig), star)),
    }[form]()
    return layout('bulbs', s, {
        crowd: 1.4, drift: 0.158, fading: { amount: 0.47, dry: 0.9, leaf: '#bd9d62', petal: '#d3ab86', core: '#bd9d62' },
        numbers, blades,
        colours: { straw: '#bd9d62', stalkTint: '#c2cf76', ivory: '#fff5d8', anther: '#edb41f', berry: may ? '#cf4325' : seal ? '#252749' : '#d43a19' },
        stem: all(times(numbers.segments, tube(6)), times(fan, blade(blades.fanLeaf)), shoot),
    })
}

const species = ['Martagon Lily', 'Spring Snowflake', 'Yellow Star-of-Bethlehem', 'Lily of the Valley', 'May Lily',
    "Many-Flowered Solomon's Seal", 'Siberian Iris', 'Drumstick Allium', "Branched St Bernard's Lily"]
export const bulbs = (cover) => Object.fromEntries(species.map((name) => [name, bulb(cover[name])]))
