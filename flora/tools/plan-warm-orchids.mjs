// Plans for orchids of warm countries, after src/nature/{epiphytes,orchid,ecuador-orchids,
// madagascar-flowers}.js of ProcThreeTree. `flora_plan_warm_orchids.wesl` draws them.
import { all, either, grid, herb, nothing, times, when } from './plan-layout.mjs'
import { ball, leaf, net, strap, traced } from './plan-growth.mjs'
import { pulp } from './plan-flesh.mjs'

// The lips of the shader, by number.
const lips = ['trumpet', 'moth', 'skirt', 'tongue', 'beak', 'fringe', 'shell']

/**
 * A flower with three sepals, two petals and a lip. `sepal` and `petal` hold the length, half the
 * width, how full it is (0 for a narrow point, 1 for a broad round petal), and the angle between
 * the top of the flower and the lower sepals or the petals. `spur` is the length of the tube
 * behind the lip, in metres.
 */
const flower = ({ sepal, petal, lip, lipLength = 0.95, lipSpread = 1.25, lipSize = 1, lipWave = 0, ruffle = 0, curl = 0.1, flip = 1, small = 0, size = 1, spur = 0 }) =>
    [...sepal, ...petal, lips.indexOf(lip), lipLength, lipSpread, lipSize, lipWave, ruffle, curl, flip, small, size, spur]
/** The space for it. */
function flowerSpace({ lip, small, spur }) {
    const frilled = {
        trumpet: net(16, 28), skirt: small ? net(6, 8) : net(12, 18), tongue: net(10, 12), beak: net(12, 10), shell: net(8, 8),
        moth: all(times(2, net(5, 4)), net(7, 6), times(2, traced(5, 1))),
        fringe: all(net(9, 20), times(46, traced(2, 1))),
    }
    return all(times(5, small ? net(6, 2) : net(10, 8)), frilled[lip], traced(4, 6), spur ? traced(11, 5) : nothing)
}

const star = (tepal, lipLength, lipSpread, spur, size, flip = 1) => ({
    sepal: [...tepal, 0.3, 2.3], petal: [0.92 * tepal[0], 0.95 * tepal[1], 0.3, 1.24], lip: 'shell', lipLength, lipSpread, curl: 0.05, flip, size, spur,
})
// The flowers of the forms that have such ones.
const flowers = {
    moth: { sepal: [0.92, 0.36, 1, 2.45], petal: [1, 0.62, 1, 1.32], lip: 'moth', curl: 0.06 },
    cooktown: { sepal: [0.98, 0.21, 0.3, 2.55], petal: [0.98, 0.45, 1, 1.32], lip: 'beak', curl: 0.03 },
    oncidium: { sepal: [0.42, 0.11, 0.3, 2.3], petal: [0.44, 0.15, 0.3, 1.2], lip: 'skirt', lipLength: 0.98, lipSpread: 1.15, curl: 0.12, small: 1 },
    cattleya: { sepal: [1, 0.2, 0.4, 2.35], petal: [0.98, 0.5, 1, 1.22], lip: 'trumpet', ruffle: 0.05, curl: 0.04 },
    purpurata: { sepal: [1.36, 0.19, 0.3, 2.35], petal: [1.34, 0.34, 0.6, 1.25], lip: 'trumpet', lipLength: 0.75, ruffle: 0.06, curl: 0.05 },
    coccinea: { sepal: [1.02, 0.2, 0.4, 2.62], petal: [0.94, 0.4, 1, 1.38], lip: 'trumpet', lipLength: 0.8, lipSize: 0.5, curl: 0.05 },
    maxima: { sepal: [1, 0.17, 0.3, 2.35], petal: [0.98, 0.31, 1, 1.22], lip: 'trumpet', lipLength: 1.05, lipSize: 0.78, ruffle: 0.04, curl: 0.05 },
    sobralia: { sepal: [1, 0.2, 0.4, 2.35], petal: [0.96, 0.32, 1, 1.2], lip: 'trumpet', lipLength: 1.15, ruffle: 0.05, curl: 0.1 },
    vexillaria: { sepal: [0.62, 0.17, 0.6, 2.05], petal: [0.62, 0.23, 1, 0.95], lip: 'skirt', lipLength: 1.2, lipSpread: 1.02, curl: 0.05 },
    macrophylla: { sepal: [1.12, 0.3, 0.4, 2.1], petal: [0.66, 0.25, 0.7, 0.72], lip: 'tongue', lipLength: 0.52, lipSpread: 0.5, lipWave: 0.03, curl: 0.12 },
    medusae: { sepal: [0.95, 0.19, 0.4, 2.35], petal: [0.88, 0.075, 0.3, 1.3], lip: 'fringe', curl: 0.08 },
    sesquipedale: star([1, 0.17], 0.82, 0.33, 0.62, 1.05),
    eburneum: star([0.92, 0.105], 0.86, 0.55, 0.12, 1.15, -1),
    leonis: star([1, 0.15], 0.85, 0.5, 0.34, 0.95),
    magdalenae: star([1, 0.24], 1, 0.46, 0.24, 0.9),
    citrata: star([0.8, 0.3], 0.85, 0.42, 0.055, 1),
    articulata: star([1, 0.22], 0.95, 0.28, 0.297, 1),
    fastuosa: star([1, 0.2], 1, 0.27, 0.24, 1.15),
    viguieri: star([1.05, 0.085], 0.85, 0.46, 0.214, 1),
}

// The other flowers have a leaf for each part, by form.
const spider = { power: 0.818, look: 'spotted' }
const parts = {
    vampira: { cols: 24, fold: 0.53, look: 'giltStripes' },
    besseae: {}, longifolium: {}, nocturnum: {},
    caudata: spider, arcuigera: spider, gongora: { look: 'spotted' },
}
const part = (form, more) => strap({ rows: 16, cols: 10, tile: 2, fold: 0.251, ripple: 0.019, flare: form === 'caudata' || form === 'arcuigera' ? -1.38 : -0.039, ...parts[form], ...more })

// The leaves of each form, and how it grows: the stems, the leaves on all of them, the stalks with
// flowers, the flowers with their small stalks, and what else there is.
const usual = { rows: 16, cols: 8, fold: 0.32, flare: 0.36, power: 0.67 }
const cane = { rows: 16, cols: 8, fold: 0.346, ripple: 0.096, power: 0.714 }
const ribbed = { rows: 14, cols: 8, flare: 0.37, ripple: 0.082, power: 0.549 }
const slim = { rows: 14, cols: 8, flare: -0.28, ripple: 0.029, power: 0.549 }
const long = { rows: 12, cols: 6, fold: 0.5, flare: 0.05, power: 0.3 }
const broad = { ...long, flare: 0.43 }
const spray = (stalks, blooms, blade, bulbs = 0) => (n) => ({
    stems: n, leaves: n, stalks, blooms: stalks * blooms, blade, extra: times(bulbs * n, ball(6, 10)),
})
const canes = (blade) => (n) => ({ stems: n, leaves: 9 * n, stalks: 0, blooms: n, blade, extra: nothing })
const bulbous = (n, leaves, blooms) => ({
    stems: n, leaves: leaves * n, stalks: 3, blooms: 3 * blooms, blade: usual, extra: all(times(n, all(ball(7, 12), times(3, traced(10, 5)))), times(3, ball(6))),
})
const comet = (leaves, stalks, blooms, blade, roots) => () => ({
    stems: 1, leaves, stalks, blooms: stalks * blooms, blade, extra: times(roots, traced(7, 5)),
})
const forms = {
    moth: () => ({ stems: 1, leaves: 7, stalks: 2, blooms: 12, blade: { ...usual, power: 0.48 }, extra: all(times(8, traced(10, 5)), times(2, ball(6))) }),
    cooktown: (n) => ({ stems: n, leaves: 6 * n, stalks: 4, blooms: 16, blade: { ...usual, cols: 6 }, extra: all(times(n, all(traced(32, 8), times(3, traced(10, 5)))), times(4, ball(6))) }),
    oncidium: () => ({
        stems: 5, leaves: 20, stalks: 4, blooms: 160, blade: { ...usual, cols: 6 },
        extra: all(times(5, all(ball(7, 12), times(3, traced(10, 5)))), times(4, all(ball(6), times(11, grid(1, 7))))),
    }),
    cattleya: (n) => bulbous(n, 2, 2),
    purpurata: (n) => bulbous(n, 1, 2),
    coccinea: (n) => bulbous(n, 1, 1),
    vampira: spray(3, 1, slim),
    maxima: spray(3, 3, ribbed, 1),
    besseae: spray(3, 2, slim),
    longifolium: spray(3, 1, slim),
    vexillaria: spray(3, 4, slim),
    macrophylla: spray(3, 1, ribbed, 1),
    sobralia: canes(cane),
    caudata: spray(3, 4, ribbed, 1),
    arcuigera: spray(3, 7, ribbed, 1),
    gongora: spray(2, 11, ribbed, 1),
    nocturnum: canes({ ...cane, rows: 12, cols: 6 }),
    medusae: canes(cane),
    sesquipedale: comet(12, 2, 2, long, 8),
    eburneum: (n) => comet(15, 2, n, long, 8)(),
    leonis: comet(9, 2, 2, long, 6),
    magdalenae: comet(9, 2, 2, long, 8),
    citrata: (n) => comet(7, 3, n, broad, 6)(),
    articulata: (n) => comet(7, 2, n, broad, 6)(),
    fastuosa: comet(7, 2, 3, broad, 6),
    viguieri: (n) => comet(12, 1, n, long, 8)(),
}

const sickle = pulp({ rows: 9, cols: 8, outline: 'sickle', keel: 0, neck: 0.95 })
const tail = strap({ rows: 12, cols: 6 })
const barb = strap({ rows: 4, cols: 2 })
const names = Object.keys(forms)
const species = ['White Moth Orchid', 'Cooktown Orchid', 'Dancing Lady Orchid', 'Corsage Orchid', 'Cattleya purpurata',
    'Scarlet Cattleya', 'Dracula vampira', 'Cattleya maxima', 'Phragmipedium besseae', 'Phragmipedium longifolium',
    'Miltoniopsis vexillaria', 'Lycaste macrophylla', 'Sobralia rosea', 'Brassia caudata', 'Brassia arcuigera',
    'Gongora quinquenervis', 'Epidendrum nocturnum', 'Epidendrum medusae', 'Darwin’s Orchid', 'Angraecum eburneum',
    'Lion’s Ear Orchid', 'Angraecum magdalenae', 'Aerangis citrata', 'Aerangis articulata', 'Aerangis fastuosa',
    'Angraecum viguieri']
export const warmOrchids = (nature) => Object.fromEntries(species.map((name) => {
    const s = nature[name], form = s.form, plant = forms[form](s.count)
    const shape = flowers[form] ?? { ...flowers.moth, lip: 'moth' }
    const loud = ['caudata', 'arcuigera', 'gongora'].includes(form)
    const tables = {
        leaf: strap(plant.blade), sickle, tail, barb, flower: flower(shape),
        tepal: part(form),
        petal: part(form, form === 'longifolium' ? { look: 'deepening' } : {}),
        lip: part(form, { flare: 0.574, look: loud ? 'spottedAll' : 'plain' }),
    }
    // The other flowers have up to six leaves, tails or barbs, a pouch with its opening, and a column.
    const slipper = ['besseae', 'longifolium'].includes(form), tailed = form === 'vampira'
    const one = flowers[form] ? flowerSpace(shape) : all(
        times(slipper ? 1 : 3, leaf(tables.tepal)), times(tailed ? 0 : 2, leaf(tables.petal)), when(!slipper, leaf(tables.lip)),
        when(tailed, times(3, leaf(tail))), when(form === 'nocturnum', times(2, leaf(barb))),
        when(slipper || tailed, all(net(9, 11), ball())), grid(1, 7), ball(4, 6))
    const space = all(
        plant.extra, times(plant.stems, traced(1, 7)), times(plant.leaves, either(leaf(tables.leaf), leaf(sickle))),
        times(plant.stalks, all(traced(14, 6), grid(1, 7))), times(plant.blooms, all(times(2, grid(1, 7)), one)))
    return [name, herb('warm_orchids', s, names.indexOf(form), plant.stems + plant.stalks, space, { tables })]
}))
