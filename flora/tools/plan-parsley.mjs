// Plans for the carrot family, after src/plants/countries/uk-parsley.js of ProcThreeTree. Its
// other plants have plans of their own there. `flora_plan_parsley.wesl` draws these.
import { all, bead, blade, either, layout, times, tube, when } from './plan-layout.mjs'

const species = ['Pignut', 'Sanicle', "Thorow-Wax 'Griffithii'", 'Pepper-Saxifrage', 'Rough Chervil']

function parsley(name, s) {
    const pignut = name === 'Pignut', sanicle = name === 'Sanicle', pepper = name === 'Pepper-Saxifrage'
    const chervil = name === 'Rough Chervil', wax = !pignut && !sanicle && !pepper && !chervil
    const numbers = {
        sanicle, chervil, wax, branches: pignut ? 1 : sanicle ? 2 : 3,
        // Leaves are simpler from this node upwards.
        high: pignut || pepper ? 3 : 5, girth: pignut ? 0.0029 : 0.0042, slim: pignut || pepper ? 0.123 : 0.29,
        budWidth: chervil ? 0.41 : 0.73, flowers: sanicle ? 12 : 8, umbellet: wax || sanicle ? 0.18 : 0.23,
    }
    const leaflet = {
        rows: sanicle ? 14 : 8, cols: sanicle ? 4 : 2, shape: sanicle ? 0.49 : 0.71, flare: sanicle ? 0.13 : -0.46, ripple: 0.03,
        serration: pignut ? 0 : chervil ? 0.46 : pepper ? 0.04 : 0.17,
    }
    const blades = {
        leaflet, round: { shape: 0.53, flare: -0.58, fold: 0.32, rows: 12, cols: 6 },
        petal: { panel: 1, shape: 0.48, flare: 1.04, rows: 4, cols: 2 },
        bract: { rows: 9, cols: 4, fold: 0.36, shape: 0.81, ripple: 0.058 },
    }

    const pinnate = (rank) => all(tube(4), times(7, rank > 1 ? pinnate(rank - 1) : blade(leaflet)))
    const foliage = (rank) => wax ? blade(blades.round) : sanicle ? all(tube(4), times(5, blade(leaflet))) : pinnate(rank)
    const floret = either(all(bead(7, 4), when(sanicle, times(8, tube(3)))), all(bead(5, 2), times(5, blade(blades.petal))))
    const umbellet = all(times(wax ? 5 : 0, blade(blades.bract)), times(numbers.flowers, all(tube(3), floret)))
    const head = times(s.count, all(tube(4), umbellet))
    const leaves = sanicle ? times(3, foliage(1)) : all(times(numbers.high, foliage(2)), times(8 - numbers.high, foliage(1)))
    return layout('parsley', s, {
        crowd: 1.4, drift: 0.19, fading: { amount: 0.48, ripe: 0.25, dry: 0.94, leaf: '#ad9050', petal: '#e7cd9e', core: '#885832' },
        numbers, blades,
        colours: { stalk: '#c6da86', purple: '#80394e' },
        stem: all(tube(), times(10, tube(5)), leaves, when(sanicle || chervil, foliage(2)),
            when(chervil, times(9, all(bead(6, 4), times(5, bead(4, 2))))),
            times(numbers.branches, all(times(2, tube(5)), when(!sanicle, foliage(1)), head)), head),
    })
}

export const parsleys = (cover) => Object.fromEntries(species.map((name) => [name, parsley(name, cover[name])]))
