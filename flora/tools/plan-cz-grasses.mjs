// Plans for the meadow grasses, after src/plants/countries/cz-grasses.js of ProcThreeTree.
// `flora_plan_meadow.wesl` draws them.
import { all, bead, blade, grass, nothing, times, tube, when } from './plan-layout.mjs'

// The order is that of the constants in the shader. ProcThreeTree has one form for the two
// grasses with a flat spike.
const forms = ['cloud', 'brush', 'pendant', 'featherAwn', 'tor', 'rye', 'comb', 'fine', 'fan', 'silk']

// Panicles: tiers, branches in each tier, how far a branch reaches out and up as fractions of
// the length, spikelets on each branch, and the length of a spikelet in metres.
const panicles = {
    cloud: [5, 3, 0.316, 0.32, 3, 0.0045],
    fine: [6, 1, 0.133, 0.24, 2, 0.0075],
    fan: [6, 3, 0.295, 0.252, 4, 0.0058],
    silk: [8, 3, 0.14, 0.365, 4, 0.006],
}

function meadow(name, s) {
    const form = s.form === 'spike' ? (name === 'Tor-Grass' ? 'tor' : 'rye') : s.form
    const is = (...names) => names.includes(form)
    const rolled = is('comb', 'fine', 'featherAwn')
    const leaf = {
        rows: rolled ? 6 : 9, cols: 2, fold: rolled ? 0.99 : is('rye') ? 0.72 : 0.29,
        shape: is('cloud', 'rye') ? 0.23 : rolled ? 0.29 : 0.43, flare: is('cloud') ? -0.18 : -0.65,
        ripple: rolled ? 0.022 : 0.095,
    }
    const leaves = is('comb') ? 0 : rolled ? 1 : is('silk') ? 5 : 3
    const [tiers, branches, width, lift, grains, grain] = panicles[form] ?? [0, 0, 0, 0, 0, 0]
    const numbers = {
        form: forms.indexOf(form),
        root: is('cloud', 'pendant', 'tor') ? 0.294 : is('rye') ? 0.24 : 0.135,
        splay: is('featherAwn') ? 0.19 : rolled || is('rye') ? 0.51 : 0.36,
        girth: is('comb') ? 0.0034 : is('cloud', 'fine') ? 0.00161 : 0.00236,
        // Leaves on the stems.
        leaves, leafReach: rolled ? 0.25 : is('pendant') ? 0.38 : 0.54,
        leafRise: is('silk') ? 0.26 : 0.171, leafArch: is('pendant', 'tor') ? 0.52 : 1,
        tiers, branches, width, lift, grains, grain,
    }

    // The most that a flower head needs. A spikelet is a stalk and overlapping scales.
    const spikelet = (n, point, anthers) =>
        all(tube(3), times(n, all(tube(4), when(point, tube(3)))), times(anthers, tube(3)))
    const tops = {
        brush: () => all(times(2, tube(7)), times(82, all(tube(4), tube(3), tube(3))), times(21, tube(3))),
        pendant: () => times(10, all(tube(4), tube(3), bead(6, 4), times(2, bead(5, 3)))),
        featherAwn: () => all(tube(4), times(5, all(tube(4), times(14 * 3, tube(3))))),
        tor: () => times(9, all(tube(4), spikelet(10, true, 3))),
        rye: () => times(17, all(tube(4), spikelet(6, false, 2))),
        comb: () => times(16, all(tube(4), tube(4), tube(3))),
    }
    const floret = is('fine') ? spikelet(4, true, 0) : times(is('cloud') ? 2 : 4, tube(3))
    const top = tops[form]?.()
        ?? all(tube(4), times(tiers * branches, all(tube(3), times(grains, all(tube(3), floret)))))
    return grass('meadow', s, {
        drift: 0.31, fading: { amount: 0.47, dry: 0.94, leaf: '#c39e60', petal: '#dec08c', core: '#c39e60' },
        lush: [1.27, 0.4], seeded: 1.5,
        numbers, blades: { leaf },
        colours: { straw: '#c39e60', paleStalk: '#c3c976', ivory: '#fff0c4', redFoot: '#904444' },
        plant: nothing,
        stem: blade(leaf),
        head: all(times(2, tube(5)), times(leaves, all(tube(5), blade(leaf))), top),
    })
}

const species = ['Wood Meadow-Grass', 'Timothy', 'Mountain Melick', 'European Feather Grass', 'Tor-Grass', 'Mat-Grass',
    'Valais Fescue', 'Perennial Ryegrass', 'Yellow Oat-Grass', 'Forest Reedgrass']
export const meadowGrasses = (cover) => Object.fromEntries(species.map((name) => [name, meadow(name, cover[name])]))
