// Plans for rockets, honesty and other plants of the mustard family, and for weld, after
// src/plants/countries/uk-mustards.js of ProcThreeTree. `flora_plan_mustards.wesl` draws them.
import { all, bead, blade, compass, either, layout, times, tube, when } from './plan-layout.mjs'

const species = {
    rocket: 'Sweet Rocket', turkish: 'Turkish Rocket', weld: 'Weld', woad: 'Woad', cuckoo: 'Cuckooflower',
    stock: 'Night-Scented Stock', dragon: "Dragon Cress 'Green Dragon'", honesty: "Honesty 'Chedglow'",
}

function mustard(kind, s) {
    const is = (...kinds) => kinds.includes(kind)
    const turkish = is('turkish'), weld = is('weld'), woad = is('woad'), cuckoo = is('cuckoo')
    const stock = is('stock'), dragon = is('dragon'), honesty = is('honesty'), small = is('turkish', 'woad', 'dragon')
    const nodes = weld ? 24 : cuckoo ? 7 : 12
    const numbers = {
        turkish, weld, woad, cuckoo, stock, dragon, honesty, small, nodes,
        basal: cuckoo ? 3 : woad || turkish || weld ? 2 : 0, leafy: (is('woad', 'dragon', 'cuckoo') ? 0.61 : 0.9) * nodes,
        branches: weld || cuckoo ? 0 : woad || dragon ? 5 : turkish || honesty ? 3 : stock ? 2 : 1, branchStart: stock ? 0.22 : 0.46,
        // How much of a flower head has set seed, and where its buds start.
        fruiting: dragon ? 0.69 : weld ? 0.34 : honesty ? 0.06 : 0, budding: weld || small ? 0.89 : 0.78,
        pedicel: weld ? 0.006 : dragon ? 0.016 : woad ? 0.019 : turkish ? 0.022 : stock ? 0.046 : 0.038,
        throatMix: small ? 0.12 : stock ? 0.76 : 0.38,
    }
    const leaf = {
        flare: honesty ? -1.64 : -0.25, serration: weld || woad || stock ? 0 : honesty ? 0.15 : 0.12,
        shape: honesty ? 0.39 : weld ? 0.43 : 0.78, rows: 18, fold: 0.26, ripple: weld ? 0.35 : 0.12,
    }
    const blades = {
        leaf, stalkedLeaf: { ...leaf, flare: 0.9 },
        // The two lobes at the foot of a leaf, and the small leaflets of a divided one.
        ear: honesty ? { shape: 0.48, serration: 0.14, rows: 10, fold: 0.21 } : { rows: 4, cols: 2 },
        leaflet: turkish ? { serration: 0.19, rows: 8 } : { flare: 0.72, shape: 0.46, rows: 5, cols: 3 },
        // The hanging pod of woad.
        keyBlade: { flare: 1.18, fold: 0.35, shape: 0.51, rows: 6 },
        endLobe: { flare: -1.3, serration: 0.13, rows: 16, ripple: 0.15 },
        petal: weld ? { panel: 1, rows: 3, cols: 2 } : {
            panel: 1, flare: stock ? 0.68 : 1.08, shape: stock ? 0.75 : 0.51, ripple: stock ? 0.32 : 0.094,
            rows: small ? 4 : 7, cols: small ? 2 : 4,
        },
    }

    const whole = all(when(honesty || woad, all(tube(4), times(2, blade(blades.ear)))), blade(leaf))
    const foliage = cuckoo ? all(tube(4), times(9, blade(blades.leaflet)))
        : stock || dragon ? either(compass, whole)
            : turkish ? either(all(tube(4), times(6, blade(blades.leaflet)), blade(blades.endLobe)), whole) : whole
    const flower = weld ? all(bead(7, 4), times(5, blade(blades.petal)))
        : all(tube(5), bead(6, 3), times(4, blade(blades.petal)), when(!small, times(6, all(tube(3), bead(4, 3)))))
    const pod = honesty ? all(bead(16, 4), times(3, bead(6, 3))) : bead(8, 4)
    // The number of flowers varies by up to an eighth.
    const raceme = (scale) => all(tube(5), times(Math.round(s.count * scale * 1.12),
        all(tube(4), when(weld, tube(5)), either(flower, pod, all(bead(6, 3), bead(5, 3))))))
    const forked = woad || dragon || turkish
    return layout('mustards', s, {
        crowd: 1.4, drift: 0.21, fading: { amount: 0.44, ripe: 0.24, dry: 0.94, leaf: '#c09d64', petal: '#c09d64', core: s.core },
        numbers, blades,
        colours: {
            stalk: honesty ? '#8d3f61' : '#cadd78', straw: '#c09d64', shade: '#425533', silique: '#87a25c', pale: '#fffadc',
            drySilique: '#f3ecd7', key: '#432d43',
        },
        stem: all(times(nodes, tube()), times(numbers.basal + Math.ceil(numbers.leafy), foliage), raceme(1),
            times(numbers.branches, all(times(2, tube(5)), foliage, raceme(0.81), when(forked, all(tube(4), raceme(0.69)))))),
    })
}

export const mustards = (cover) =>
    Object.fromEntries(Object.entries(species).map(([kind, name]) => [name, mustard(kind, cover[name])]))
