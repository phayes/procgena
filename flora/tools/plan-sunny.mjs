// Plans for loosestrifes, celandine, St John's wort and other mostly yellow flowers, after
// src/plants/countries/uk-sunny.js of ProcThreeTree. Its globeflower and square-stalked St
// John's wort have plans of their own there. `flora_plan_sunny.wesl` draws these.
import { all, bead, blade, either, grid, layout, times, tube, when } from './plan-layout.mjs'

const species = ['Opposite-Leaved Golden Saxifrage', 'Marsh Cinquefoil', 'Creeping Jenny', "Perforate St John's Wort",
    'Lesser Celandine', 'Yellow Loosestrife']

function sunny(s) {
    const is = (form) => s.form === form
    const sax = is('saxifrage'), marsh = is('cinquefoil'), runner = is('runner'), wort = is('perforate')
    const heart = is('celandine'), tall = is('loosestrife')
    const nodes = wort || tall ? 16 : runner ? 6 : 8
    const numbers = {
        sax, marsh, runner, wort, heart, tall, nodes, stalkMix: marsh ? 0.58 : 0.25,
        girth: runner ? 0.014 : sax || heart ? 0.009 : marsh ? 0.006 : 0.003, stemSides: sax ? 4 : 6,
        root: runner ? 0 : sax || heart ? 0.24 : 0.1, tilt: sax ? 0.25 : runner || heart || marsh ? 0.56 : 0.84,
        petiole: heart ? 1.2 : sax ? 0.22 : 0.87, fanSteps: heart ? 48 : 32, sepals: sax ? 0 : heart ? 3 : 5,
        petalWidth: marsh ? 0.35 : heart ? 0.19 : wort ? 0.28 : tall ? 0.357 : sax ? 0.438 : 0.456,
        petalRise: marsh ? 0.39 : runner ? 0.56 : sax ? 0.48 : wort ? 0.19 : 0.32, stamens: wort || heart || marsh ? 18 : sax ? 8 : 5,
        whorl: tall ? 3 : 2, firstSpray: tall ? 12 : 11,
    }
    const petal = { panel: 1, rows: wort || tall || sax ? 7 : 11, cols: wort || tall ? 4 : 6, ripple: 0.043 }
    const leaf = marsh ? { serration: 0.24, rows: 16, flare: 0.46 } : {
        rows: wort ? 8 : 10, shape: tall ? 0.8 : runner ? 0.42 : 0.5, flare: runner || tall ? -0.43 : -0.18, ripple: tall ? 0.06 : 0,
    }
    const blades = {
        leaf, smallLeaf: wort ? { ...leaf, cols: 2 } : leaf, sepal: { rows: 4, cols: 2, flare: -0.42 },
        petal: marsh ? { ...petal, flare: -0.6, shape: 0.93 }
            : { ...petal, shape: sax || heart || runner ? 0.47 : 0.69, flare: tall ? 0.34 : 0.68, ripple: wort ? 0 : 0.062 },
        smallPetal: petal,
    }

    const foliage = heart || sax ? all(tube(4), grid(4, numbers.fanSteps)) : marsh ? all(tube(4), times(5, blade(leaf)))
        : all(blade(leaf), when(wort, times(6, bead(4, 2))))
    const small = wort ? blade(blades.smallLeaf) : foliage
    const open = all(times(s.count + (heart ? 1 : 0), all(blade(blades.petal), when(marsh, blade(petal)), when(wort, times(3, bead(4, 2))))),
        bead(8, 4), when(marsh || heart, times(22, bead(5, 3))),
        times(numbers.stamens, all(tube(3), wort || sax ? bead(4, 2) : bead(5, 3))))
    const bloom = all(bead(6, 3), times(numbers.sepals, blade(blades.sepal)), either(open, times(heart || marsh ? 11 : 1, bead(7, 4))))
    const spray = all(tube(5), tube(4), times(wort ? 2 : 1, small), bloom, times(3, all(tube(4), bloom)))
    const leaves = runner ? 2 * nodes : heart ? 4 : marsh ? 6 : (nodes - 1) * numbers.whorl
    // Leafy side shoots in the middle of a stem of St John's wort.
    const shoots = when(wort, times(14, all(tube(4), times(4, small))))
    return layout('sunny', s, {
        crowd: 1.45, drift: 0.14, fading: { amount: 0.49, dry: 0.94, leaf: '#b5924d', petal: '#e4c596', core: '#77432a' },
        numbers, blades,
        colours: { stalk: marsh ? '#9b4442' : '#bfd96f', gland: '#532511', pollen: marsh ? '#d48372' : '#ffce29' },
        stem: all(times(nodes, tube(numbers.stemSides)), times(leaves, foliage), shoots,
            runner || marsh ? times(3, all(tube(5), bloom)) : when(sax, times(5, all(tube(4), foliage, bloom))),
            when(wort || tall, times(3 * numbers.whorl, spray)), when(!runner, bloom)),
    })
}

export const sunnies = (cover) => Object.fromEntries(species.map((name) => [name, sunny(cover[name])]))
