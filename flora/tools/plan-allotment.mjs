// Plans for vegetables and flax, after src/plants/countries/uk-allotment.js of ProcThreeTree.
// `flora_plan_allotment.wesl` draws them.
import { all, bead, blade, either, grid, layout, nothing, times, tube, when } from './plan-layout.mjs'

const species = ["Asparagus 'Connover's Colossal'", 'Horseradish', 'Rhubarb', 'Cardoon',
    "Globe Artichoke 'Gros Vert de Laon'", 'Fibre Flax', 'Scorzonera']

function vegetable(s) {
    const is = (form) => s.form === form
    const asparagus = is('asparagus'), flax = is('flax'), rhubarb = is('rhubarb'), radish = is('horseradish')
    const cardoon = is('cardoon'), cynara = cardoon || is('artichoke')
    const nodes = flax ? 33 : rhubarb ? 4 : 8, forks = rhubarb ? 10 : radish ? 8 : cardoon ? 5 : flax ? 4 : 2
    const numbers = {
        asparagus, flax, rhubarb, radish, cardoon, cynara, nodes, forks,
        // Leaves of the rosette.
        basal: asparagus || flax ? 0 : rhubarb ? 10 : cynara ? 13 : 21,
        girth: rhubarb ? 0.016 : cynara ? 0.012 : flax ? 0.0017 : 0.0046, taper: rhubarb ? 0.91 : 0.63,
        foot: flax ? 0.41 : asparagus ? 0.14 : 0.05, sweep: asparagus ? 0.095 : 0.22,
        // Where the side branches start, and how far they reach.
        level: flax ? 0.77 : rhubarb ? 0.56 : radish ? 0.47 : 0.42, reach: flax ? 0.31 : rhubarb ? 0.21 : 0.5,
    }
    const tiny = { rows: 2, cols: 2 }
    const blades = {
        leaf: asparagus ? tiny : cynara ? { shape: 0.62, ripple: 0.23, serration: cardoon ? 0.42 : 0.23, rows: 10 } : {
            shape: radish ? 0.46 : 0.76, flare: radish ? 0.28 : -0.74, fold: 0.28, ripple: radish ? 0.25 : 0.07,
            serration: radish ? 0.065 : 0, rows: radish ? 28 : flax ? 5 : 12, cols: flax ? 2 : 6,
        },
        endLobe: { serration: 0.24, rows: 12 },
        // The scales of a spear of asparagus, or around the head of a thistle, and other bracts.
        scale: asparagus ? { shape: 0.88, rows: 6 }
            : { shape: cardoon ? 0.93 : 0.56, fold: -0.41, flare: cardoon ? -1.18 : -0.32, rows: 8 },
        bract: { rows: 5, cols: 2 },
        petal: asparagus ? { panel: 1, rows: 4, cols: 2, flare: 0.7 } : cynara ? { panel: 1, rows: 4, cols: 2 }
            : rhubarb || radish ? { panel: 1, rows: rhubarb ? 2 : 5, cols: 2, flare: 0.84, shape: 0.48 }
                : flax ? { panel: 1, shape: 0.51, flare: 0.96, rows: 12, cols: 8 }
                    : { panel: 1, shape: 0.12, flare: 0.56, notch: 0.048, rows: 8, cols: 4 },
        silk: { panel: 1, shape: 0.12, flare: 0.56, notch: 0.048, rows: 4, cols: 2 },
    }

    const leaf = blade(blades.leaf), petal = blade(blades.petal)
    const foliage = (basal) => rhubarb ? all(times(2, tube(10)), grid(10, 72))
        : cynara ? all(times(basal ? 9 : 6, tube()), times(basal ? 16 : 10, leaf), blade(blades.endLobe))
            : all(when(radish && basal, tube()), leaf)

    // Asparagus is a spear, or a cloud of fine shoots.
    const twig = all(tube(3), times(15, leaf))
    const shoot = either(all(bead(9, 6), times(21, blade(blades.scale))),
        times(16, all(times(2, tube(5)), times(9, twig), tube(4), either(bead(10, 6), times(s.count, petal)))))

    const floret = all(when(rhubarb, tube(3)), either(bead(6, 3), all(bead(5, 2), times(s.count, petal))))
    const spray = all(tube(5), times(14, all(tube(4), times(rhubarb ? 5 : 1, floret))))
    const globe = all(bead(14, 9), times(48, blade(blades.scale)), bead(14, 6), times(s.count, petal))
    const ray = flax ? all(petal, tube(4), bead(5, 3)) : petal
    const small = all(bead(8, 5), times(flax ? 5 : 13, blade(blades.bract)), either(bead(15, 7), all(bead(12, 5),
        either(times(s.count, ray), when(!flax, times(3 * s.count, blade(blades.silk)))))))
    const head = rhubarb || radish ? spray : cynara ? globe : small
    const branch = all(tube(5), when(!radish && !rhubarb, all(tube(5), foliage(false))))
    return layout('allotment', s, {
        crowd: 1, drift: 0.21,
        fading: { amount: 0.48, ripe: 0.16, dry: 0.96, leaf: '#b18a4a', petal: '#d9b77c', core: '#a37d4a' }, numbers, blades,
        colours: {
            stalk: '#d6db97', straw: '#ecdcac', purple: '#73455c', pink: '#b22f43', vein: '#c2cd80',
            pod: rhubarb ? '#b37d47' : '#c39b59', bud: cardoon ? '#783d5a' : '#81a037', brush: '#c2a06c', pale: '#ceddff',
        },
        // A dense plant has up to 1.3 times as many leaves.
        plant: numbers.basal ? times(Math.round(1.3 * numbers.basal), foliage(true)) : nothing,
        stem: all(times(12, tube(5)), asparagus ? shoot
            : all(times(nodes, foliage(false)), times(forks, branch), times(forks + 1, head))),
    })
}

export const allotments = (cover) => Object.fromEntries(species.map((name) => [name, vegetable(cover[name])]))
