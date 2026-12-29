// Plans for flowers of the woodland floor, after src/plants/countries/cz-woodland.js of
// ProcThreeTree. `flora_plan_woodland.wesl` draws them. The other plants of that file have plans
// without a layout.
import { all, bead, blade, either, grid, layout, times, tube, when } from './plan-layout.mjs'

// The order is that of the constants in the shader.
const forms = ['yellowAnemone', 'earlyViolet', 'paris', 'periwinkle', 'obscura', 'springPea']

function woodland(s) {
    const { form } = s
    const is = (...names) => names.includes(form)
    const anemone = is('yellowAnemone'), violet = is('earlyViolet'), paris = is('paris'), vinca = is('periwinkle')
    const lungwort = is('obscura'), pea = is('springPea')
    const numbers = { form: forms.indexOf(form), root: paris ? 0.325 : 0.17, girth: lungwort || paris ? 0.008 : 0.0058 }
    const blades = {
        leaf: anemone ? { rows: 10, cols: 2, shape: 0.83, flare: 0.78, serration: 0.2, fold: 0.32 }
            : pea ? { shape: 0.88, flare: -0.35, fold: 0.3 }
            : { shape: 0.68, flare: vinca ? 0.04 : -0.78, ripple: vinca ? 0.023 : 0.11, fold: 0.31 },
        stipule: {}, sepal: { flare: -0.55, cols: 2 },
        petal: violet ? { panel: 1, shape: 0.56, flare: 0.43, fold: 0.306 }
            : lungwort ? { panel: 1, shape: 0.52, rows: 5, cols: 3 }
            : { panel: 1, shape: 0.56, flare: 0.57, fold: 0.31, ripple: 0.079 },
        patch: { panel: 1, cols: 2 }, line: { panel: 1, cols: 2, rows: 5 },
        standard: { panel: 1, flare: 1.06, fold: -0.31, shape: 0.47, notch: 0.09 },
        // The two wings of a pea flower fold to opposite sides.
        leftWing: { panel: 1, fold: 0.52, flare: 0.54, rows: 6 }, rightWing: { panel: 1, fold: -0.52, flare: 0.54, rows: 6 },
    }

    const stem = tube(5), ball = bead(7, 4), leaf = blade(blades.leaf)
    const bud = all(ball, bead(8, 5))
    const flower = {
        yellowAnemone: () => all(times(s.count, blade(blades.petal)), ball, times(20, all(tube(3), bead(5, 3)))),
        earlyViolet: () => all(tube(7), times(2, ball), times(5, blade(blades.petal)), times(2, blade(blades.patch)), times(5, blade(blades.line))),
        paris: () => all(bead(12, 7), times(8, all(blade(blades.sepal), tube(4), bead(5, 3), tube(3), tube(4)))),
        periwinkle: () => all(tube(10), times(s.count, grid(10, 8)), bead(10, 4), ball),
        obscura: () => all(tube(6), tube(10), times(5, blade(blades.petal)), bead(6, 3)),
        springPea: () => all(bead(6, 3), blade(blades.standard), ball, times(2, blade(blades.leftWing))),
    }[form]()
    const foliage = violet ? times(3, all(times(2, stem), grid(5, 48)))
        : anemone ? times(3, all(stem, times(9, leaf)))
        : paris ? times(4, grid(12, 12))
        : pea ? times(4, all(stem, blade(blades.stipule), times(6, leaf)))
        : times(5 * (vinca ? 2 : 1), all(when(vinca, stem), leaf))
    // The room of a flower also covers its bud, whose sepals or tube come first.
    const one = either(all(bud, tube(6)), flower)
    const flowers = lungwort ? all(stem, times(12, all(times(2, stem), one))) : pea ? times(s.count, all(stem, one))
        : times(anemone ? 2 : 1, all(stem, one))
    return layout('woodland', s, {
        crowd: 1.4, drift: 0.202, fading: { amount: 0.47, dry: 0.92, leaf: '#ba934e', petal: '#e5ba95', core: '#a4754c' },
        numbers, blades,
        colours: {
            straw: '#ba934e', stalkTint: '#c6d665', cream: '#fffbe7', anther: '#f6cd43', eye: '#443378', berry: '#292442',
            pod: '#463227',
        },
        stem: all(times(10, stem), foliage, flowers),
    })
}

const species = ['Yellow Wood Anemone', 'Early Dog-Violet', 'Herb Paris', 'Lesser Periwinkle', 'Unspotted Lungwort',
    'Spring Pea']
export const woodlands = (cover) => Object.fromEntries(species.map((name) => [name, woodland(cover[name])]))
