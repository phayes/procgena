// Plans for fennel, sweet cicely and other tall herbs, after src/plants/countries/uk-umbels.js
// of ProcThreeTree. `flora_plan_umbels.wesl` draws them.
import { all, bead, blade, either, layout, times, tube, when } from './plan-layout.mjs'

const species = ['Wild Marjoram', 'Skirret', 'Garlic Cress', 'Fennel', 'Sweet Cicely']

function umbel(name, s) {
    const fennel = name === 'Fennel', cicely = name === 'Sweet Cicely'
    const marjoram = s.form === 'lip', cress = s.form === 'raceme'
    const rank = marjoram || cress ? 0 : fennel || cicely ? 2 : 1
    const leaf = {
        shape: fennel ? 0.25 : cress ? 0.47 : 0.61, flare: cress ? 0.55 : -0.32,
        serration: cicely ? 0.48 : rank === 1 ? 0.13 : 0, rows: fennel ? 3 : cicely ? 8 : 10, cols: rank ? 2 : 4,
    }
    const blades = {
        leaf, clasping: { ...leaf, flare: cress ? -1.45 : -0.32 },
        petal: { panel: 1, rows: rank ? 3 : 6, cols: 2, shape: 0.45, flare: 1.22 },
        bract: { fold: 0.45, shape: 0.58, rows: 5, cols: 3 },
        ray: { rows: 4, cols: 2 },
    }
    const nodes = marjoram ? 12 : 9

    // A leaf whose stalk is divided this many times.
    const foliage = (divisions) => divisions
        ? all(tube(4), times(1 + 2 * (fennel || divisions === 2 ? 4 : 3), foliage(divisions - 1))) : blade(leaf)
    const floret = all(bead(5, rank ? 2 : 3), times(cress ? 4 : 5, blade(blades.petal)),
        when(marjoram, times(2, all(tube(3), bead(5, 3)))))
    const spike = all(bead(9, 5), times(4, bead(6, 4)), times(s.count, all(bead(6, 3), blade(blades.bract), tube(), floret)))
    const raceme = all(tube(4), times(s.count, all(tube(3), either(bead(9, 3), floret))))
    const ray = all(tube(3), blade(blades.ray), times(7, all(tube(3), either(bead(5, 3), floret))))
    const head = marjoram ? spike : cress ? raceme : times(s.count, ray)
    const twice = marjoram ? 2 : 1
    const leaves = all(times(5, foliage(rank)), times(nodes - 7, foliage(Math.min(1, rank))))
    return layout('umbels', s, {
        crowd: 1.45, drift: 0.21,
        fading: { amount: 0.48, ripe: 0.26, dry: 0.9, leaf: '#b49351', petal: '#e3bc8b', core: '#815632' },
        numbers: { fennel, cicely, marjoram, cress, rank, nodes, stalkMix: marjoram ? 0.7 : 0.31 }, blades,
        colours: { stalk: marjoram ? '#7b3549' : '#bdd681', seed: '#a18b45' },
        stem: all(times(nodes, tube(marjoram ? 4 : 6)), times(twice, leaves), times(3, head),
            times(2, all(times(2, tube(5)), times(twice, foliage(Math.min(1, rank)))))),
    })
}

export const umbels = (cover) => Object.fromEntries(species.map((name) => [name, umbel(name, cover[name])]))
