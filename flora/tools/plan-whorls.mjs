// Plans for bedstraws and valerians, after src/plants/countries/uk-whorls.js of ProcThreeTree.
// Its other plants have plans of their own there. `flora_plan_whorls.wesl` draws these.
import { all, bead, blade, either, layout, times, tube, when } from './plan-layout.mjs'

const species = {
    lady: "Lady's Bedstraw", tall: 'Common Valerian', dwarf: 'Marsh Valerian', woodruff: 'Sweet Woodruff', cross: 'Crosswort',
}

function whorl(kind, s) {
    const is = (...kinds) => kinds.includes(kind)
    const lady = is('lady'), dwarf = is('dwarf'), cross = is('cross'), woodruff = is('woodruff'), valerian = is('tall', 'dwarf')
    const nodes = dwarf ? 5 : woodruff ? 6 : cross ? 11 : valerian ? 9 : 14
    // Where on the stem the side branches start.
    const branching = lady ? 0.63 : 0.73
    const numbers = {
        lady, dwarf, woodruff, crosswort: cross, valerian, nodes, branching, ring: lady ? 10 : woodruff ? 8 : 4, pairs: dwarf ? 2 : 6,
        girth: valerian || woodruff ? 0.0039 : 0.0026, stamens: valerian ? 3 : woodruff || cross ? 4 : 0,
        crowding: lady ? 0.026 : 0.065,
        // Size of the clusters on side branches, their forks, and the flowers on each.
        clusterSize: valerian ? 0.022 : 0.021, clusterForks: valerian ? 5 : 3, clusterFlowers: lady ? 8 : 6,
        // The same for the one at the tip.
        topSize: woodruff ? 0.056 : dwarf ? 0.046 : valerian ? 0.032 : 0.025,
        topForks: valerian ? 10 : cross ? 0 : 5, topFlowers: valerian ? 10 : woodruff ? 3 : 7,
    }
    // Wide leaves have more columns.
    const leaf = (shape, flare, serration = 0) =>
        ({ shape, flare, serration, fold: lady ? -0.55 : 0.24, ripple: 0.09, rows: serration ? 12 : lady ? 5 : 8, cols: 2 })
    const ringLeaf = leaf(lady ? 0.3 : cross ? 0.56 : 0.81, cross ? -0.63 : 0.46)
    const pairLeaf = leaf(0.68, -0.18, dwarf ? 0 : 0.16)
    const endLeaf = leaf(0.64, -0.44, dwarf ? 0 : 0.17)
    const wide = (shape) => ({ ...shape, cols: 4 })
    const blades = {
        ringLeaf, ringLeafWide: wide(ringLeaf), pairLeaf, pairLeafWide: wide(pairLeaf), endLeaf, endLeafWide: wide(endLeaf),
        basalLeaf: wide(leaf(0.52, 1.35)), awn: { rows: 3, cols: 1 },
        petal: { panel: 1, rows: cross || woodruff ? 7 : lady ? 3 : 4, cols: 2, shape: valerian ? 0.44 : 0.76, flare: 0.48 },
    }

    const open = all(when(valerian || woodruff, tube(5)), bead(5, 2), times(s.count, blade(blades.petal)),
        times(numbers.stamens, all(tube(3), bead(3, 2))))
    const seed = valerian ? all(bead(5, 3), times(5, blade(blades.awn))) : times(2, bead(5, 3))
    const cluster = (forks, flowers) => times(forks, all(tube(4), times(flowers, all(tube(3), either(open, seed, bead(6, 3))))))
    const stalk = tube(valerian ? 6 : 4)
    const ring = times(numbers.ring, blade(blades[s.bladeWidth * 1.14 > 0.0079 ? 'ringLeafWide' : 'ringLeaf']))
    // The lowest and highest place that a node can have on its stem.
    const place = (j) => [-0.225, 0.225].map((shift) => {
        const u = j === nodes ? 1 : (j + shift) / nodes
        return u - numbers.crowding * Math.sin(2 * Math.PI * u)
    })
    const every = Array.from({ length: nodes }, (_, j) => place(j + 1))
    // A divided leaf at the place `t`. Those further up are smaller, and have fewer wide leaflets.
    const divided = (t) => {
        const width = s.bladeWidth * (1.11 - 0.95 * t * t)
        const sized = (w, name) => blade(blades[w > 0.0079 ? name + 'Wide' : name])
        const pairs = Array.from({ length: numbers.pairs }, (_, j) =>
            times(2, sized(width * (0.7 + 0.45 * (0.24 + (0.66 * j) / numbers.pairs)) * (dwarf ? 0.4 : 1), 'pairLeaf')))
        return all(tube(4), ...pairs, sized(width, 'endLeaf'))
    }
    const leaves = valerian ? all(...every.filter(([low]) => low < 0.85).map(([low]) => times(2, divided(low))))
        : times(cross ? nodes : nodes - 1, ring)
    const branches = woodruff || cross ? 0 : 2 * every.slice(0, -1).filter(([, high]) => high >= branching).length
    const branch = all(times(2, stalk), when(lady, all(ring, stalk, cluster(2, 3))),
        cluster(numbers.clusterForks, numbers.clusterFlowers))
    return layout('whorls', s, {
        crowd: 1.4, drift: 0.2, fading: { amount: 0.52, ripe: 0.91, dry: 0.91, leaf: '#b58a4b', petal: '#e2bd94', core: '#855634' },
        numbers, blades,
        colours: { stalk: dwarf ? '#ac4544' : '#c3ce70' },
        stem: all(times(nodes, stalk), leaves, when(dwarf, times(5, blade(blades.basalLeaf))),
            times(branches, branch), when(cross, times(16, all(tube(4), cluster(2, 4)))),
            cluster(numbers.topForks, numbers.topFlowers)),
    })
}

export const whorls = (cover) =>
    Object.fromEntries(Object.entries(species).map(([kind, name]) => [name, whorl(kind, cover[name])]))
