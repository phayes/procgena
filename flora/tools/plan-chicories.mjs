// Plans for campions, chicory and poached egg plant, after src/plants/countries/uk-meadow.js
// of ProcThreeTree. Its mallow has a plan of its own there. `flora_plan_chicories.wesl`
// draws these.
import { all, bead, blade, compass, either, layout, times, tube, when } from './plan-layout.mjs'

const species = ['Ragged-Robin', 'Poached Egg Plant', 'Chicory', 'Red Campion']

function openFlower(s) {
    const ragged = s.form === 'ragged', foam = s.form === 'meadowfoam', chicory = s.form === 'chicory'
    const silene = ragged || s.form === 'campion'
    const numbers = {
        ragged, foam, chicory, silene, girth: foam ? 0.009 : silene ? 0.0037 : 0.0047, neck: silene ? 0.76 : chicory ? 0.52 : 0.25,
        sepals: chicory ? 8 : 5, stamens: chicory ? s.count : 10, stamenReach: foam ? 0.32 : chicory ? 0.23 : 0.15,
        leafNodes: foam || silene ? 6 : 9, firstBranch: foam ? 10 : chicory ? 4 : 7,
    }
    const petal = { panel: 1, ripple: 0.05 }
    const blades = {
        leaf: foam ? { serration: 0.12, rows: 8, cols: 2 } : { flare: chicory ? -0.57 : 0.36, ripple: 0.06 },
        sepal: { rows: 5, cols: 2, fold: 0.32, flare: -0.38 },
        // The foot of a petal, and what is at its end: lobes, teeth, or a yellow blotch.
        petal: silene ? petal : chicory ? { panel: 1, shape: 0, flare: 1.02, fold: 0, cols: 5 }
            : { panel: 1, flare: 0.84, shape: 0.38, notch: 0.083, cols: 8, rows: 12, fold: 0.088 },
        lobe: silene ? { ...petal, flare: 0.57, shape: ragged ? 0.63 : 0.44 }
            : chicory ? { panel: 1, cols: 1, rows: 2, flare: -1.92, shape: 0, fold: 0 }
                : { panel: 2, flare: 1.97, shape: 0, fold: 0.131, cols: 8, notch: -0.198 },
    }

    const lobes = ragged ? 4 : silene ? 2 : chicory ? 5 : 1
    const open = all(times(s.count, all(blade(blades.petal), times(lobes, blade(blades.lobe)))), bead(),
        times(numbers.stamens, all(tube(4), bead(4, 3))))
    const bloom = all(bead(8, 4), times(numbers.sepals, blade(blades.sepal)), either(open, bead(8, 5)))
    const foliage = foam ? all(tube(4), times(7, blade(blades.leaf))) : blade(blades.leaf)
    return layout('chicories', s, {
        crowd: 1.5, drift: 0.095, fading: { amount: 0.53, dry: 0.93, leaf: '#b59455', petal: '#e7bc91', core: s.core }, numbers, blades,
        colours: { ruddy: '#88394d', filament: chicory ? '#e1dfff' : s.core, pollen: foam ? '#cb881a' : s.core, seedCoat: '#906c41' },
        stem: all(times(10, tube()), times(chicory || ragged ? 5 : 0, chicory ? compass : foliage),
            times(numbers.leafNodes * (silene ? 2 : 1), foliage), bloom,
            times(10 - numbers.firstBranch, all(tube(5), times(chicory ? 2 : 1, bloom)))),
    })
}

export const chicories = (cover) => Object.fromEntries(species.map((name) => [name, openFlower(cover[name])]))
