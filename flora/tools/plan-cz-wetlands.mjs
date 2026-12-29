// Plans for the sedges, rushes and grasses of wet places, after
// src/plants/countries/cz-wetlands.js of ProcThreeTree. `flora_plan_wetland.wesl` draws them.
import { all, bead, blade, grass, strip, times, tube, when } from './plan-layout.mjs'

// The order is that of the constants in the shader.
const forms = ['digits', 'spike', 'brush', 'silk', 'forked', 'fine', 'matRush', 'fan', 'cloud', 'drooping']

function wetland(s) {
    const is = (...names) => names.includes(s.form)
    const bohemian = is('digits'), slender = is('spike'), tussock = is('brush'), cotton = is('silk')
    const club = is('forked'), wood = is('fine'), rush = is('matRush'), reed = is('fan'), bent = is('cloud')
    const marsh = is('drooping')
    const leaf = {
        rows: bent ? 7 : 11, cols: reed || club ? 4 : 2, fold: club ? 0.76 : bent || cotton ? 0.57 : 0.29,
        shape: reed || marsh || club ? 0.21 : 0.39, flare: marsh ? -0.13 : -0.61, ripple: 0.079,
    }
    const numbers = {
        form: forms.indexOf(s.form), stalkMix: rush ? 0.09 : 0.28,
        // The tuft: how far its leaves start from the middle, how far they reach, and how much
        // lower the outer ones are.
        root: reed || bent ? 0.439 : 0.18, shrink: reed || bent ? 0.57 : 1, sink: rush || slender ? 0.43 : 0.96,
        // Flower stems: where they start and end, their thickness and their leaves.
        stemRoot: reed || bent ? 0.38 : slender ? 0.269 : 0.139, stemReach: bohemian ? 0.39 : reed ? 0.118 : 0.254,
        girth: bent || marsh ? 0.0016 : reed || club ? 0.0041 : 0.003, sides: bohemian || slender || tussock || club ? 3 : 5,
        nodes: reed ? 6 : club ? 4 : wood || marsh || bent ? 3 : 0,
        nodeReach: bent ? 0.23 : reed ? 0.54 : 0.469, nodeRise: club ? 0.216 : 0.133,
        // Leaves right below the flowers.
        bracts: bohemian || club ? 3 : wood ? 1 : 0, bractReach: wood ? 0.077 : club ? 0.24 : 0.301,
        bractRise: wood ? 0.177 : club ? 0.083 : 0.201,
        // Panicles.
        tiers: reed ? 9 : 6, branches: marsh ? 4 : 3, spikelets: reed ? 7 : 4,
        width: reed ? 0.157 : bent ? 0.316 : 0.393,
    }

    const ribbon = all(blade(leaf), when(wood, times(8, tube(3))))
    const rushStem = all(tube(5), times(5, tube(6)))
    const spike = (scales) => all(tube(5), times(scales + Math.ceil(scales / 4), tube(3)))
    const tops = {
        digits: () => all(bead(7, 4), times(94, tube(3))),
        matRush: () => all(rushStem, tube(6), bead(7, 4), times(60, tube(3))),
        silk: () => all(times(2, tube(6)), bead(8, 5), times(270 + 7, strip(3))),
        spike: () => all(tube(4), times(6, spike(39)), times(3, ribbon)),
        brush: () => all(tube(4), times(14 + 5, spike(12))),
        forked: () => times(10, all(tube(3), times(6, all(tube(3), times(4 * 2, tube(4)))))),
        fine: () => times(6, all(tube(3), times(3, all(tube(3), times(4, all(tube(4), times(6, tube(3)))))))),
    }
    const spikelet = marsh ? times(4, tube(3)) : reed ? tube(4) : all(tube(3), tube(4))
    const top = tops[s.form]?.() ?? all(tube(4), times(numbers.tiers * numbers.branches,
        all(times(2, tube(3)), times(numbers.spikelets, spikelet))))

    // Every twelfth leaf of velvet bent comes with a runner.
    const runner = all(tube(4), times(4, ribbon))
    return grass('wetland', s, {
        drift: 0.32, fading: { amount: 0.48, dry: 0.93, leaf: '#be9759', petal: '#dcbc8a', core: '#be9759' },
        lush: [1.29, 0.37], seeded: 1.52,
        numbers, blades: { leaf },
        colours: {
            straw: '#be9759', paleStalk: '#c6bb74', husk: rush ? '#75664a' : tussock ? '#66563f' : '#794629',
            pale: '#ffe1a0', chestnut: '#85704a',
        },
        plant: when(bent, runner),
        stem: rush ? rushStem : all(ribbon, when(tussock, all(tube(3), strip(3))), when(bent, times(1 / 12, runner))),
        head: all(when(!rush, times(5, tube(numbers.sides))), times(numbers.nodes + numbers.bracts, ribbon), top),
    })
}

const species = ['Bohemian Sedge', 'Slender Tufted-Sedge', 'Greater Tussock-Sedge', "Hare's-Tail Cottongrass",
    'Wood Club-Rush', 'White Wood-Rush', 'Compact Rush', 'Reed Canary-Grass', 'Velvet Bent', 'Marsh Meadow-Grass']
export const wetlands = (cover) => Object.fromEntries(species.map((name) => [name, wetland(cover[name])]))
