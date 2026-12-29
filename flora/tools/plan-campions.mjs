// Plans for two bellflowers, after src/plants/countries/uk-campions.js of ProcThreeTree. Its
// campions, mallows and stitchwort have plans of their own there. `flora_plan_campions.wesl`
// draws these.
import { all, bead, blade, either, grid, layout, times, tube, when } from './plan-layout.mjs'

const species = ['Nettle-Leaved Bellflower', 'Clustered Bellflower']

function bellflower(s) {
    const nettle = s.form === 'nettle'
    const numbers = { nettle }
    const blades = {
        leaf: { shape: 0.64, flare: -0.59, fold: 0.21, serration: nettle ? 0.16 : 0.073, rows: 16, ripple: 0.073 },
        sepal: { rows: 4, cols: 2 },
    }
    const foliage = all(tube(5), nettle ? either(grid(5, 56), blade(blades.leaf)) : blade(blades.leaf))
    const open = all(grid(7, 40), tube(5), times(3, tube(4)))
    const bloom = all(tube(5), bead(8, 4), times(s.count, blade(blades.sepal)), either(open, bead(10, 5)))
    // Up to seven flowers in the axils of the nettle-leaved one, and three groups on the other.
    return layout('campions', s, {
        crowd: 1.4, drift: 0.19, fading: { amount: 0.48, ripe: 0.92, dry: 0.92, leaf: '#b99b5c', petal: '#ebc59e', core: '#845b31' }, numbers, blades,
        colours: { stem: '#c6c88c' },
        stem: all(times(10, all(tube(5), foliage)), when(!nettle, times(4, foliage)), times(nettle ? 7 : 15, bloom)),
    })
}

export const campions = (cover) => Object.fromEntries(species.map((name) => [name, bellflower(cover[name])]))
