// Plans for plants of ponds, after src/plants/countries/uk-pond.js of ProcThreeTree.
// `flora_plan_ponds.wesl` draws them. Marsh pennywort has a plan without a layout.
import { all, bead, blade, either, grid, layout, times, tube, when } from './plan-layout.mjs'

// The order is that of the constants in the shader.
const forms = ['natans', 'milfoil', 'starwort', 'crispus', 'fringeLily', 'nuphar', 'frogbit']

function pond(s) {
    const { form } = s
    const is = (...names) => names.includes(form)
    const broad = is('natans'), milfoil = is('milfoil'), star = is('starwort'), crisp = is('crispus')
    const fringe = is('fringeLily'), cup = is('nuphar'), frog = is('frogbit')
    const upright = broad || milfoil || star || crisp
    const numbers = {
        form: forms.indexOf(form), extent: star ? 0.68 : upright || frog ? 0.51 : 0.36,
        nodes: star ? 6 : milfoil ? 15 : crisp ? 19 : 12,
    }
    const blades = {
        leaf: crisp ? { shape: 0.24, rows: 38, cols: 6, ripple: 0.81, serration: 0.1 } : { shape: 0.4, rows: 9, cols: 2 },
        pinna: { rows: 3, cols: 1, shape: 0.27 }, pair: { shape: 0.42, cols: 2 },
        rosette: { shape: 0.61, flare: 1.55, rows: 9 }, float: { shape: 0.55, flare: -0.61, fold: 0.14, rows: 14, cols: 8 },
        frill: { rows: 4, cols: 2 }, winterBud: { serration: 0.22 }, root: { cols: 2, shape: 0.29 }, sepal: {},
        petal: { panel: 1, shape: 0.48, flare: 0.81, fold: cup ? 0.47 : 0.24, ripple: cup ? 0.03 : 0.095, rows: fringe ? 48 : 17,
            cols: 8, serration: fringe ? 0.105 : 0 },
    }

    const stem = tube(5), pad = grid(8, 80)
    let plant
    if (upright) {
        const leaf = blade(blades.leaf)
        const feather = all(tube(4), times(26, blade(blades.pinna)))
        const spike = all(times(2, stem), times(4 * s.count, all(bead(8, 5), when(milfoil, blade(blades.frill)), bead(5, 3))))
        const side = when(crisp, all(times(7, all(stem, leaf)), times(7, blade(blades.winterBud))))
        const shoot = times(numbers.nodes, all(stem, milfoil ? times(4, feather) : star ? times(2, blade(blades.pair)) : leaf))
        const top = star ? all(times(2 * s.count, blade(blades.rosette)), times(2, all(tube(4), bead(9, 5))))
            : all(when(broad, times(6, all(stem, tube(), blade(blades.float)))), spike)
        plant = all(shoot, side, top)
    } else {
        const petal = all(when(!cup, blade(blades.sepal)), blade(blades.petal))
        const flower = either(bead(12, 8), all(times(s.count, petal), bead(16, 6), times(cup ? 28 : 9, bead(6, 4)),
            when(cup, all(bead(16, 7), bead(24), times(12, blade(blades.frill))))))
        const leaves = times(frog ? 5 : 1, all(stem, pad))
        plant = all(times(2, stem), bead(8), frog ? times(7, blade(blades.root)) : stem, leaves,
            times(cup || frog ? 1 : 2, all(stem, flower)))
    }
    return layout('ponds', s, {
        crowd: 1.32, drift: 0.13, fading: { amount: 0.51, ripe: 0.25, dry: 0.93, leaf: '#a78945', petal: '#d9b376', core: '#7a492a' },
        numbers, blades,
        colours: { stalkTint: milfoil || crisp ? '#b45947' : '#c3c970', blotch: '#662d41' },
        stem: plant,
    })
}

const species = ['Broad-Leaved Pondweed', 'Spiked Water-Milfoil', 'Water Starwort', 'Curled Pondweed', 'Fringed Water-Lily',
    'Yellow Water-Lily', 'Frogbit']
export const ponds = (cover) => Object.fromEntries(species.map((name) => [name, pond(cover[name])]))
