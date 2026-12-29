// Plans for flower spikes and bells, after src/plants/countries/cz-spires.js of ProcThreeTree.
// `flora_plan_spires.wesl` draws them.
import { all, bead, blade, either, grid, layout, nothing, times, tube, when } from './plan-layout.mjs'

// The order is that of the constants in the shader.
const forms = ['patula', 'peach', 'digitalis', 'clary', 'echium', 'nigrum', 'officinale', 'pannonica', 'veris', 'elatior']

// The outlines of bells: the distance from the foot and the radius of each ring, as fractions of
// the size of the flower.
const profiles = {
    patula: [[0, 0.09], [0.24, 0.19], [0.44, 0.33], [0.51, 0.39]],
    peach: [[0, 0.11], [0.22, 0.36], [0.5, 0.49], [0.76, 0.54], [0.81, 0.55]],
    digitalis: [[0, 0.09], [0.21, 0.15], [0.42, 0.295], [0.63, 0.343], [0.81, 0.317], [0.86, 0.32]],
    echium: [[0, 0.09], [0.39, 0.155], [0.69, 0.287], [0.8, 0.302]],
    officinale: [[0, 0.09], [0.38, 0.161], [0.71, 0.237], [0.93, 0.202], [0.96, 0.213]],
    pannonica: [[0, 0.11], [0.26, 0.197], [0.52, 0.236], [0.78, 0.246], [0.82, 0.238]],
}

function spire(s) {
    const is = (...names) => names.includes(s.form)
    const spread = is('patula'), peach = is('peach'), fox = is('digitalis'), sage = is('clary'), viper = is('echium')
    const mullein = is('nigrum'), comfrey = is('officinale'), gentian = is('pannonica')
    const primula = is('veris', 'elatior'), broad = primula || sage || mullein
    const rings = profiles[s.form] ?? []
    const sides = rings.length ? s.count * (viper || comfrey ? 4 : 6) : 0
    const numbers = {
        form: forms.indexOf(s.form), rings: rings.length, bellSides: sides,
        ...Object.fromEntries(Array.from({ length: 6 }, (_, i) =>
            [[`ringAt${i}`, rings[i]?.[0] ?? 0], [`ringWide${i}`, rings[i]?.[1] ?? 0]]).flat()),
        petiole: broad ? (mullein ? 0.34 : 0.2) : 0,
        girth: primula ? 0.011 : spread || peach ? 0.0029 : comfrey || gentian ? 0.0076 : 0.0051,
        basal: primula ? 0 : mullein ? 9 : 5, nodes: primula ? 0 : sage ? 2 : gentian ? 4 : peach ? 13 : 9,
    }
    const blades = {
        leaf: { shape: 0.71, flare: peach ? 0.22 : -0.36, fold: 0.23, ripple: comfrey ? 0.18 : 0.056, serration: fox ? 0.091 : 0, rows: fox ? 14 : 8, cols: 4 },
        bract: { rows: 4, cols: 2 }, wing: { rows: 5, cols: 2 },
        sepal: primula ? { rows: 5, cols: 2, shape: 0.54 } : { rows: 3, cols: 2, flare: -0.68 },
        hoodPetal: { panel: 1, shape: 0.39, fold: -0.87, rows: 6 },
        lipPetal: { panel: 1, notch: 0.14, shape: 0.52, fold: 0.37, rows: 4, cols: 2 },
        petal: { panel: 1, shape: 0.48, flare: 0.87, notch: primula ? 0.134 : 0, fold: 0.29, rows: primula ? 8 : 4, cols: 4, ripple: mullein ? 0.17 : 0.04 },
        mark: { panel: 1, rows: 4, cols: 2 },
    }

    const leaf = all(when(broad, tube(5)), broad ? grid(18, 4) : gentian ? grid(10, 8) : blade(blades.leaf))
    const bell = when(rings.length, all(bead(8, 2), when(!viper, times(5, blade(blades.sepal))), grid(rings.length - 1, sides),
        when(spread || peach, all(tube(5), times(3, tube(4)))),
        when(viper, times(4, all(tube(4), bead(4, 2)))),
        when(gentian, all(tube(4), bead(5, 3), times(18, bead(4, 2)))),
        when(fox, times(9 * 6, tube(3)))))
    const lips = all(times(2, tube(7)), blade(blades.hoodPetal), times(3, blade(blades.lipPetal)))
    const face = all(bead(7, 3), times(5, blade(blades.petal)),
        when(mullein, all(tube(5), times(5, all(tube(5), bead(5, 3))))),
        when(primula, all(times(2, tube(5)), tube(8), times(5, blade(blades.sepal)), bead(6, 3))),
        when(is('veris'), times(5, blade(blades.mark))))
    const open = rings.length ? bell : sage ? lips : face
    const bloom = all(bead(5, 2), when(rings.length && !viper, times(5, blade(blades.sepal))), either(bead(5, 3), open))
    const stalk = tube(sage ? 4 : 5)

    let top
    if (primula) top = times(is('veris') ? 9 : 7, all(times(2, stalk), bloom))
    else if (sage) top = times(7, all(times(2, leaf), times(s.count, all(stalk, bloom))))
    else if (gentian) top = all(times(3, all(times(2, leaf), times(Math.max(4, s.count), all(stalk, bloom)))), bloom)
    else if (comfrey) top = times(4, all(stalk, leaf, times(8, all(times(2, stalk), bloom))))
    else if (viper) top = times(13, all(stalk, leaf, times(5, all(times(2, stalk), bloom))))
    else if (mullein) top = times(47, all(stalk, bloom, bead(5, 3)))
    else top = times(fox ? 13 : spread ? 6 : 5, all(times(2, stalk), blade(blades.bract), bloom, when(spread, all(stalk, bloom))))
    const node = all(times(sage || gentian ? 2 : 1, leaf), when(comfrey, blade(blades.wing)))
    return layout('spires', s, {
        crowd: 1.4, drift: 0.226, fading: { amount: 0.47, dry: 0.95, leaf: '#b59453', petal: '#c89562', core: '#925735' },
        numbers, blades,
        colours: {
            stalkTint: mullein ? '#572439' : '#d4d882', bristle: '#e5d7a2', anther: '#ded4bf', style: '#e3bd8c',
            stigma: '#f1dfaf', calyx: '#fff5b7', orange: '#ff8d19',
        },
        plant: when(primula, times(13, leaf)),
        stem: all(times(8, stalk), when(viper, times(74, tube(3))), times(numbers.basal, leaf), times(numbers.nodes, node), top ?? nothing),
    })
}

const species = ['Spreading Bellflower', 'Peach-Leaved Bellflower', 'Large Yellow Foxglove', 'Meadow Clary', "Viper's Bugloss",
    'Dark Mullein', 'Common Comfrey', 'Pannonian Gentian', 'Cowslip', 'Oxlip']
export const spires = (cover) => Object.fromEntries(species.map((name) => [name, spire(cover[name])]))
