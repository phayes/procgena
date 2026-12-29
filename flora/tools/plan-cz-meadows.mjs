// Plans for flowers of meadows and dry grassland, after src/plants/countries/cz-meadows.js of
// ProcThreeTree. `flora_plan_fields.wesl` draws them. The other plants of that file have plans
// without a layout.
import { all, bead, blade, grid, layout, times, tube, when } from './plan-layout.mjs'

// The order is that of the constants in the shader.
const forms = ['jacea', 'ochroleuca', 'palustre', 'campestre', 'lanceolata', 'saxifraga']

// How many pieces a stem has, the first one that branches, the steps between branches, and the
// thickness.
const habits = {
    jacea: [12, 6, 2, 0.0035], ochroleuca: [8, 3, 2, 0.0028], palustre: [17, 13, 2, 0.0033],
    campestre: [9, 2, 2, 0.009], lanceolata: [8, 8, 1, 0.0033], saxifraga: [9, 4, 2, 0.0033],
}

function field(s) {
    const { form } = s
    const is = (...names) => names.includes(form)
    const scabious = is('ochroleuca'), thistle = is('palustre'), eryngo = is('campestre'), burnet = is('saxifraga')
    const plantain = is('lanceolata'), clustered = eryngo || thistle
    const [nodes, first, step, girth] = habits[form]
    const numbers = { form: forms.indexOf(form), nodes, first, step, girth, tint: eryngo ? 0.62 : 0.22, ruddy: thistle ? 0.46 : 0 }
    const divided = (broad) => ({ rows: broad ? 12 : 5, cols: 2, shape: 0.64, serration: broad ? 0.24 : 0.09, flare: 0.37 })
    const blades = {
        leaf: { rows: thistle ? 26 : 12, cols: eryngo ? 2 : 4, shape: clustered ? 0.94 : 0.72, ripple: 0.18,
            serration: clustered ? 0.75 : 0.038, flare: -0.21, fold: clustered ? 0.39 : 0.21 },
        lobe: { rows: 12, cols: 2, serration: 0.79, shape: 1 },
        broadLeaflet: divided(true), leaflet: divided(false),
        wing: { rows: 10, cols: 2, serration: 0.76, fold: 0.81 },
        scale: { rows: thistle ? 3 : 4, cols: 2, shape: thistle ? 0.87 : 0.38, fold: 0.46 },
        fine: { rows: 3, cols: 1, panel: 1 }, husk: { rows: 3, cols: 1 }, short: { rows: 2, cols: 1, panel: 1, flare: 0.9 },
        bract: { rows: 8, cols: 2, flare: -1.35, fold: 0.59, serration: 0.23 },
    }

    const stalk = tube(5), fine = blade(blades.fine)
    const tuft = (threads) => all(bead(10, 5), times(21, blade(blades.scale)), bead(8, 4), times(threads, all(fine, tube(3))))
    const head = {
        jacea: () => all(tuft(39), times(s.count, all(tube(4), times(3, fine)))),
        palustre: () => tuft(s.count),
        ochroleuca: () => all(bead(7, 3), bead(8, 4), times(42, all(bead(5, 2), fine)), times(s.count, grid(3, 8))),
        lanceolata: () => all(bead(12, 8), times(56, blade(blades.husk)), times(s.count, all(tube(3), bead(5, 3)))),
        campestre: () => all(times(s.count, blade(blades.bract)), bead(9, 6), times(39, all(fine, bead(4, 2)))),
        saxifraga: () => times(s.count, all(tube(3), times(7, all(tube(3), bead(4, 2), times(5, blade(blades.short)))))),
    }[form]()

    const leaflets = (shape) => all(tube(4), times(7, blade(shape)))
    const leaf = burnet ? leaflets(blades.broadLeaflet) : scabious ? all(leaflets(blades.leaflet), blade(blades.leaf))
        : all(blade(blades.leaf), when(eryngo, times(2, blade(blades.lobe))))
    const heads = thistle ? 5 : eryngo ? 3 : 1
    const cluster = all(times(heads, all(stalk, head)), when(eryngo, times(2, leaf)))

    // The same choice of nodes as in the shader.
    let leaves = burnet || clustered || scabious ? 4 : 0, branches = 0
    for (let j = 1; j < nodes && !plantain; j++) {
        if (j / nodes < (burnet || scabious ? 0.69 : 0.95)) leaves += scabious ? 2 : 1
        if (j < first || j > nodes - 2 || (j - first) % step) continue
        branches++
        if (!thistle && !scabious) leaves++
    }
    return layout('fields', s, {
        crowd: 1.4, drift: 0.14, fading: { amount: 0.5, dry: 0.92, leaf: '#b89a59', petal: '#cdad7c', core: '#906538' },
        numbers, blades,
        colours: { stemTint: eryngo ? '#e3e2b8' : '#c7d281', red: '#8e3a38', pollen: '#fff2cf', oldPollen: '#d9bd90' },
        stem: all(when(plantain, times(3, grid(10, 12))), times(leaves, leaf), times(nodes, tube(6)),
            when(thistle, times(4 * nodes, blade(blades.wing))), times(branches, all(times(2, stalk), cluster)), cluster),
    })
}

const species = ['Brown Knapweed', 'Yellow Scabious', 'Marsh Thistle', 'Field Eryngo', 'Ribwort Plantain',
    'Burnet-Saxifrage']
export const fields = (cover) => Object.fromEntries(species.map((name) => [name, field(cover[name])]))
