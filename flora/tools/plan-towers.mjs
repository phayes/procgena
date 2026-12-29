// Plans for bistorts, burnets, figworts and other plants with tall flower heads, after
// src/plants/countries/uk-towers.js of ProcThreeTree. `flora_plan_towers.wesl` draws them.
import { all, bead, blade, either, grid, layout, times, tube, when } from './plan-layout.mjs'

const species = ['Bistort', 'Great Burnet', 'Common Figwort', 'Purple Loosestrife', 'Mountain Sorrel', 'Water Figwort',
    "Red Bistort 'Fat Domino'", "Amaranth 'Love Lies Bleeding'", 'Salad Burnet']

function tower(name, s) {
    const burnet = s.form === 'burnet', salad = name === 'Salad Burnet', bistort = s.form === 'bistort', pink = name === 'Bistort'
    const figwort = s.form === 'figwort', water = name === 'Water Figwort', loose = s.form === 'loosestrife'
    const tassels = s.form === 'amaranth', sorrel = s.form === 'sorrel'
    const ruddy = tassels || sorrel || loose || water || burnet
    const basal = sorrel || pink || burnet
    const branches = (abundance) => tassels ? Math.round(s.count * abundance) : salad ? 1 : burnet ? 2 : 0
    const numbers = {
        burnet, salad, bistort, pink, figwort, water, loose, tassels, sorrel, basal, rosette: sorrel ? 7 : 4,
        nodes: sorrel ? 0 : pink ? 3 : burnet ? 4 : loose || tassels ? 14 : 8, leaves: loose ? 3 : figwort ? 2 : 1,
        stalkMix: sorrel || tassels ? 0.62 : 0.29, girth: tassels || water ? 0.0085 : burnet ? 0.0034 : 0.005,
        stemSides: figwort || loose ? 4 : 7, ears: water || (bistort && !pink), petiole: tassels ? 0.47 : figwort ? 0.19 : 0,
        branches: branches(1), branchesSparse: branches(0.5), branchesPeak: branches(1.45),
    }
    const small = { panel: 1, rows: 3, cols: 2 }
    const blades = {
        leaf: burnet ? { shape: salad ? 0.39 : 0.55, serration: 0.19, rows: 12, cols: 3 } : {
            flare: -0.64, shape: water ? 0.46 : 0.7, serration: figwort ? (water ? 0.084 : 0.16) : 0, ripple: loose ? 0.04 : 0.16,
            rows: figwort ? 18 : 10, cols: loose ? 2 : 4,
        },
        midrib: { rows: 10, cols: 2, shape: 0.31, flare: -1.2 },
        ear: { shape: 0.42, serration: water ? 0.12 : 0, rows: 6, cols: 2 },
        petal: loose ? { panel: 1, shape: 0.48, flare: 1.24, ripple: 0.24, rows: 5, cols: 3 } : sorrel ? { ...small, shape: 0.46 }
            : figwort ? { panel: 1, shape: 0.41, fold: -0.41, rows: 5 } : salad ? small : { ...small, shape: 0.47 },
        sepal: { rows: 4, cols: 2, fold: -0.27 }, lip: { panel: 1, rows: 4 },
    }

    const pairs = salad ? 6 : 4
    const leaf = sorrel ? all(tube(5), grid(8, 64)) : burnet ? all(tube(4), times(1 + 2 * pairs, blade(blades.leaf)))
        : all(tube(5), when(numbers.ears, times(2, blade(blades.ear))), blade(blades.leaf), when(!loose, blade(blades.midrib)))
    const floret = salad ? times(4, either(blade(blades.petal), all(tube(3), bead(4, 2))))
        : all(times(bistort ? 5 : 4, blade(blades.petal)), times(2, all(tube(3), bead(4, 2))))
    const head = all(bead(9, 7), times(Math.ceil(s.count * (burnet || bistort ? 1.23 : 0)), all(bead(5, 3), floret)))
    const flower = sorrel ? either(times(2, bead(10, 4)), times(4, all(blade(blades.petal), tube(3), bead(4, 2))))
        : figwort ? all(times(5, blade(blades.sepal)), bead(10, 6), bead(7, 4), times(2, all(blade(blades.petal), tube(3), bead(5, 2))), blade(blades.lip))
            : times(6, all(blade(blades.petal), tube(3), bead(4, 2)))
    const arm = all(tube(5), when(!sorrel, leaf), times(loose ? 1 : sorrel ? 9 : 3, all(tube(5), either(flower, bead(7, 4)))))
    const tiers = all(bead(7, 4), times(s.count * (loose ? 5 : sorrel ? 1 : 2), arm))
    const tassel = times(38, all(tube(), times(5, bead(5, 3))))
    const branch = all(times(2, tube(5)), leaf, tassels ? all(times(3, leaf), times(2, tassel)) : head)
    return layout('towers', s, {
        crowd: 1.45, drift: 0.22, fading: { amount: 0.48, dry: 0.93, leaf: '#b49758', petal: '#d4a270', core: '#865431' },
        numbers, blades,
        colours: { stalk: ruddy ? '#9c394a' : '#c1cf7c', pollen: '#edc770' },
        stem: all(times(12, all(tube(numbers.stemSides), when(water, times(4, tube(3))))), when(basal, times(numbers.rosette, leaf)),
            times(numbers.nodes * numbers.leaves, leaf), burnet || bistort ? head : tassels ? times(3, tassel) : tiers,
            times(numbers.branchesPeak, branch)),
    })
}

export const towers = (cover) => Object.fromEntries(species.map((name) => [name, tower(name, cover[name])]))
