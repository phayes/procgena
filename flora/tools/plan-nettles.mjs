// Plans for the dead-nettles and their kin, after src/plants/countries/uk-nettles.js of
// ProcThreeTree. `flora_plan_nettles.wesl` draws them.
import { all, bead, blade, either, grid, layout, times, tube, when } from './plan-layout.mjs'

const species = ['Hedge Woundwort', 'Marsh Woundwort', 'Motherwort', 'Gipsywort', 'Yellow Archangel (Native Form)',
    'Black Horehound', 'Spotted Dead-Nettle']

function nettle(name, s) {
    const hedge = name === 'Hedge Woundwort', marsh = name === 'Marsh Woundwort'
    const mother = name === 'Motherwort', gipsy = name === 'Gipsywort', black = name === 'Black Horehound'
    const spotted = name === 'Spotted Dead-Nettle', archangel = name === 'Yellow Archangel (Native Form)'
    const spike = hedge || marsh, creeping = spotted || archangel, clustered = mother || black || gipsy
    const narrow = marsh || gipsy
    const numbers = {
        creeping, clustered, spike, spotted, narrow, palmate: mother, notched: spotted || black, streaked: archangel,
        spots: gipsy ? 1 : 0, petiole: narrow ? 0.06 : mother ? 0.65 : black ? 0.27 : 0.41,
        leafRows: gipsy ? 16 : marsh ? 26 : 20, teeth: gipsy ? 0.64 : marsh || black ? 0.11 : 0.18,
        teethLess: gipsy ? 0.36 : 0, wrinkle: black ? 0.17 : 0.07,
        calyxCore: black || spike || spotted ? 0.57 : 0.14, tooth: mother ? 0.34 : 0.17,
        hood: creeping ? 0.48 : gipsy ? 0.13 : 0.26, stamens: gipsy ? 1 : 2,
        reach: black || gipsy ? 0.83 : mother ? 0.59 : 0.36,
        pairs: creeping ? 7 : marsh ? 8 : hedge ? 6 : 11, tiers: creeping ? 3 : marsh ? 8 : mother ? 7 : 6,
        // Pairs of side shoots start at the third node: on every stem, or on some.
        shoots: clustered ? 1 : hedge ? 0.36 : 0, shootsTwice: black,
    }
    const blades = {
        lobe: { rows: 12, cols: 4, shape: 0.68, flare: -0.18, serration: 0.3 },
        hoodPetal: { panel: 1, rows: clustered ? 6 : 8, cols: clustered ? 4 : 6, shape: 0.37, fold: -0.86, flare: 0.49, ripple: 0.05 },
        sidePetal: { panel: 1, rows: 3, cols: 2, shape: 0.43 },
        bract: { rows: 4, cols: 2 },
    }

    const leaf = all(tube(4), mother ? times(5, blade(blades.lobe)) : grid(numbers.leafRows, 6))
    const stamen = all(tube(3), bead(clustered ? 3 : 4, 2))
    const lip = all(blade(blades.hoodPetal), times(2, all(blade(blades.sidePetal), times(numbers.stamens, stamen))),
        clustered ? grid(5, 4) : grid(8, 8))
    const floret = all(tube(4), grid(2, 10), either(bead(5, 3), all(tube(6), lip)))
    const shoot = (pairs, tiers) => {
        const nodes = spike ? pairs + tiers : pairs
        const leaves = all(times(2 * (spike ? pairs : nodes), leaf), times(spike ? 2 * tiers : 0, blade(blades.bract)))
        return all(times(nodes, tube(4)), leaves, times(tiers * s.count, floret))
    }
    return layout('nettles', s, {
        crowd: 1.4, drift: 0.22, fading: { amount: 0.42, dry: 0.94, leaf: '#b39254', petal: '#e4c5af', core: '#b39254' },
        numbers, blades,
        colours: {
            straw: '#b39254', pale: '#fff5ee', silver: '#ccd7bf', stalk: mother || hedge ? '#83394b' : '#a4b85b',
            pollen: spotted ? '#ffa92b' : '#f7d480',
        },
        stem: all(shoot(numbers.pairs, numbers.tiers), times(black ? 2 : clustered || hedge ? 1 : 0, shoot(5, 3)),
            when(creeping, all(times(2, tube(4)), times(2, leaf)))),
    })
}

export const nettles = (cover) => Object.fromEntries(species.map((name) => [name, nettle(name, cover[name])]))
