// Plans for climbers, after src/plants/countries/uk-vines.js of ProcThreeTree.
// `flora_plan_vines.wesl` draws them.
import { all, bead, blade, either, grid, layout, times, tube, when } from './plan-layout.mjs'

const species = ['Tufted Vetch', 'Wild Honeysuckle', "Hardy Kiwi 'Issai'", 'Caucasian Spinach', "Hop 'Fuggle'",
    "Old Man's Beard", 'White Bryony', "Sweet Pea 'Cathy'", 'Narrow-Leaved Everlasting-Pea']

function vine(s) {
    const is = (form) => s.form === form
    const vetch = is('vetch'), sweet = is('sweetPea'), pea = sweet || is('everlasting'), legume = pea || vetch
    const honey = is('woodbine'), kiwi = is('kiwi'), hop = is('hop'), spinach = is('hablitzia')
    const clematis = is('clematis'), bryony = is('bryony')
    const opposite = hop || honey || clematis, woody = honey || kiwi || clematis, broad = hop || spinach || bryony
    const nodes = legume ? 18 : woody ? 26 : 23, every = woody ? 4 : 3
    const numbers = {
        vetch, pea, legume, honey, kiwi, hop, spinach, clematis, bryony, opposite, woody, broad, nodes, every,
        lobed: hop || bryony, leafSteps: hop || bryony ? 40 : 28, coils: bryony ? 18 : 12,
        stalkMix: kiwi ? 0.82 : 0.26, girth: woody ? 0.0038 : hop ? 0.0023 : 0.0015,
        petiole: legume || clematis ? 1 : honey ? 0.12 : 0.44, pairs: vetch ? 8 : pea ? 1 : clematis ? 2 : 0,
        // Length of the stalk of a group of flowers.
        peduncle: vetch ? 0.041 : pea ? 0.051 : spinach ? 0.071 : 0,
        turns: hop ? 29 : honey ? 22 : kiwi ? 16 : 11, sweep: hop ? 0.56 : 1.7, arch: pea ? 0.38 : hop ? 0.065 : 0.16,
    }
    const pea_petal = { panel: 1, rows: vetch ? 5 : 9, cols: vetch ? 3 : 6, shape: 0.48, flare: 0.83 }
    const blades = {
        leaflet: { rows: vetch ? 4 : 8, cols: pea ? 4 : 2, serration: clematis ? 0.14 : 0, shape: sweet ? 0.46 : 0.74 },
        leaf: {
            shape: honey ? 0.51 : 0.67, flare: honey ? 0.14 : -0.59, serration: kiwi ? 0.085 : clematis ? 0.12 : 0,
            rows: kiwi ? 16 : 8, cols: clematis ? 2 : 4,
        },
        stemWing: { shape: 0.2, rows: 3, cols: 2 },
        standard: { ...pea_petal, notch: 0.13, ripple: sweet ? 0.16 : 0.06, fold: 0.32 },
        sidePetal: { ...pea_petal, fold: -0.49, ripple: sweet ? 0.1 : 0.03 },
        keel: { ...pea_petal, fold: 0.8 },
        petal: honey ? { panel: 1, rows: 7, cols: 3, flare: -0.16 } : spinach ? { panel: 1, rows: 2, cols: 2 }
            : clematis ? { panel: 1, shape: 0.5, flare: 0.3, rows: 4, cols: 2 }
                : bryony ? { panel: 1, shape: 0.85, flare: -0.58, rows: 4, cols: 2, ripple: 0.065 }
                    : { panel: 1, shape: 0.46, flare: 0.52, rows: 6, cols: 4, ripple: 0.065 },
        stamen: { panel: 1, shape: 0.7, rows: 2, cols: 1 }, plume: { panel: 1, shape: 0.6, rows: 6, cols: 1 },
        bract: { shape: 0.54, flare: 0.58, fold: -0.39, rows: 5, cols: 3 },
        pod: { shape: 0.48, fold: 0.46, rows: 7, cols: 4, ripple: 0.06 },
    }

    const tendril = times(numbers.coils, tube(3))
    const foliage = all(tube(4), when(broad, grid(3, numbers.leafSteps)), when(bryony, tendril),
        times(2 * numbers.pairs, blade(blades.leaflet)), when(legume, times(2, tendril)), when(woody, blade(blades.leaf)))
    const petal = blade(blades.petal)
    const flower = legume ? all(tube(5), blade(blades.standard), times(2, blade(blades.sidePetal)), blade(blades.keel))
        : honey ? all(tube(7), either(bead(8, 5), times(5, all(petal, tube(3), bead(4, 2)))))
            : hop ? all(bead(7, 5), times(17, all(blade(blades.bract), tube(3))))
                : clematis ? all(times(4, petal), times(22, blade(blades.stamen)), bead(5, 3))
                    : all(times(5, petal), bead(), when(kiwi, times(16, all(tube(3), bead(4, 2)))))
    const fruit = legume ? blade(blades.pod) : clematis ? all(bead(5, 3), times(26, blade(blades.plume))) : bead(9, 6)
    // Every third flower of a spray of Caucasian spinach has petals, from the second on.
    const spray = all(tube(3), times(11, all(tube(3), bead(5, 3))), times(4 * 5, petal))
    // A group of clematis has at most six seed heads.
    const fruits = clematis ? 6 : s.count
    const cluster = all(when(numbers.peduncle, tube(4)), spinach ? times(s.count, spray)
        : all(times(s.count, tube(4)), either(times(s.count, either(flower, bead(6, 3))), times(fruits, fruit))))

    // The nodes that can be high enough for leaves, for side shoots, and for sprays between those.
    const above = (low) => Array.from({ length: nodes }, (_, j) => j + 1).filter((j) => j === nodes || (j + 0.21) / nodes >= low)
    const leafy = above(woody ? 0.16 : 0).length
    const shoots = above(0.3).filter((j) => j !== nodes && j % every === 0).length
    const sprays = bryony || clematis ? above(0.3).filter((j) => j !== nodes && j % every && j % 2).length : 0
    const sides = opposite ? 2 : 1
    return layout('vines', s, {
        crowd: 1.4, drift: 0.22, fading: { amount: 0.37, ripe: 0.18, dry: 0.87, leaf: '#ac854b', petal: '#efd4a0', core: '#976333' },
        numbers, blades,
        colours: {
            stalk: kiwi ? '#bc4244' : '#c3db83', wood: '#755036', silk: '#f3eddb', pollen: '#d7a341', berry: '#de3221',
            oldBerry: '#842e21',
        },
        stem: all(times(nodes, tube()), when(pea, times(2 * nodes, blade(blades.stemWing))), times(leafy * sides, foliage),
            times(shoots, all(times(2, tube(5)), times(sides * (woody ? 2 : 1), foliage), cluster)),
            times(sprays, all(tube(5), cluster)), cluster),
    })
}

export const vines = (cover) => Object.fromEntries(species.map((name) => [name, vine(cover[name])]))
