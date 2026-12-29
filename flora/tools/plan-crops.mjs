// Plans for the crops of the field and the vegetable garden, after src/plants/crop-geometry.js of
// ProcThreeTree. `flora_plan_{grains,vegetables,garden_crops,bush_crops}.wesl` draw them, with the
// parts of `flora_plan_crop_parts.wesl`.
import { all, bead, blade, either, grid, layout, nothing, times, tube, when } from './plan-layout.mjs'
import { ownLeaf, toothed } from './plan-growth.mjs'

// Shapes of leaves ------------------------------------------------------------------------------

const leafKinds = ['plain', 'beet', 'cabbage', 'lettuce', 'squash', 'cucumber', 'melon']
/**
 * The table for a broad leaf. It is widest at `a` : `b` of its length, and `half` times as wide as it
 * is told. It has `lobes` teeth or lobes on each side, `cut` deep. A leaf whose veins spread from
 * the stalk has only `lobes` and `cut`.
 */
const cropLeaf = ({ kind = 'plain', a = 0.48, b = 0.48, half = 1, rows, cols, lobes = 0, cut = 0 }) =>
    [leafKinds.indexOf(kind), a, b, half, rows, cols, lobes, cut]
const leaves = {
    soy: cropLeaf({ a: 0.5, b: 0.95, half: 0.76, rows: 10, cols: 6 }),
    bean: cropLeaf({ a: 0.42, b: 0.95, half: 0.84, rows: 10, cols: 6 }),
    pea: cropLeaf({ a: 0.5, b: 0.56, half: 0.68, rows: 8, cols: 4 }),
    peanut: cropLeaf({ a: 0.7, b: 0.45, half: 0.58, rows: 8, cols: 4 }),
    lentil: cropLeaf({ a: 0.5, b: 0.55, half: 0.26, rows: 4, cols: 2 }),
    chickpea: cropLeaf({ a: 0.45, b: 0.6, half: 0.5, rows: 8, cols: 2, lobes: 3.5, cut: 0.3 }),
    potato: cropLeaf({ a: 0.45, b: 0.8, half: 0.74, rows: 9, cols: 4 }),
    tomato: cropLeaf({ a: 0.42, b: 0.8, half: 0.76, rows: 14, cols: 6, lobes: 3, cut: 0.52 }),
    eggplant: cropLeaf({ a: 0.45, b: 0.7, half: 0.9, rows: 16, cols: 6, lobes: 2.6, cut: 0.2 }),
    pepper: cropLeaf({ a: 0.6, b: 1.05, half: 0.95, rows: 11, cols: 6 }),
    sunflower: cropLeaf({ a: 0.36, b: 0.92, half: 0.95, rows: 18, cols: 6, lobes: 6, cut: 0.09 }),
    rape: cropLeaf({ a: 0.85, b: 0.5, rows: 18, cols: 6, lobes: 3.4, cut: 0.42 }),
    beet: cropLeaf({ kind: 'beet', a: 0.45, b: 0.62, half: 0.95, rows: 14, cols: 8 }),
    radish: cropLeaf({ a: 0.8, b: 0.45, half: 0.95, rows: 16, cols: 6, lobes: 2.6, cut: 0.32 }),
    cabbage: cropLeaf({ kind: 'cabbage', a: 0.5, b: 0.3, rows: 18, cols: 12 }),
    lettuce: cropLeaf({ kind: 'lettuce', a: 0.62, b: 0.42, rows: 20, cols: 14 }),
    squash: cropLeaf({ kind: 'squash', rows: 9, cols: 50, lobes: 5, cut: 0.36 }),
    cucumber: cropLeaf({ kind: 'cucumber', rows: 9, cols: 50, lobes: 5, cut: 0.19 }),
    melon: cropLeaf({ kind: 'melon', rows: 6, cols: 70, lobes: 5, cut: 0.62 }),
}
const noLeaf = cropLeaf({ rows: 1, cols: 1 })
const leaf = ([, , , , rows, cols]) => grid(rows, cols)
/** Our own leaflet for the strawberry: it widens from a smooth foot to a blunt end with teeth. */
const strawberryLeaflet = toothed({ half: 0.36, veins: 11, teeth: 1, large: 0.17, small: 0, bare: 0.32, foot: 1, tip: 0.72, crease: 0.8, climb: 0.32, point: 0.8, belly: 0.7, skew: 0.15 })

// Space for the other parts ---------------------------------------------------------------------

const stem = (rows = 5) => grid(rows, 6)
const pod = grid(12, 8)
/** The table for a pod: how flat it is, its seeds, and how far it bends, how long its beak and how blunt it is. */
const podShape = ({ flat = 0, seeds = 0, bend = 0, beak = 0, full = 0 }) => [flat, seeds, bend, beak, full]
const fruits = { melon: grid(26, 48), pumpkin: grid(26, 72), strawberry: all(grid(18, 32), times(84, bead(3, 2))), pepper: grid(18, 32), head: grid(18, 32) }
const fruit = (style) => fruits[style] ?? grid(18, 24)
const petalOfFive = { panel: 1, rows: 4, cols: 2, shape: 0.49 }
const blossom = all(times(5, blade(petalOfFive)), bead())
const unused = { rows: 2, cols: 2 }

/** The plan of a crop with these numbers, blades and tables. `one` is the space for each stem. */
const crop = (kind, s, one, plant, more) => layout(kind, s, {
    stems: s.count, thin: 0.53, drift: 0, stretched: true, young: 0.69,
    fading: { amount: 0, ripe: 0.26, dry: 0.83, petalShare: 0, leaf: '#cba052', petal: '#d5af77', core: '#cba052' },
    ...more, plant, stem: one,
})
/** The plans of all crops with one of these forms. `one` makes the plan of a single crop. */
const plans = (kind, forms, one) => (crops) => Object.fromEntries(Object.entries(crops)
    .filter(([, s]) => forms.includes(s.form)).map(([name, s]) => [name, one(kind, s, forms.indexOf(s.form))]))

// Cereals ---------------------------------------------------------------------------------------

const wide = { blades: 8, reach: 0.937, breadth: 0.026, slope: 0.238, girth: 0.0033, straw: 0, hanging: 0 }
const narrow = { blades: 6, reach: 0.576, breadth: 0.009, slope: 0.27, girth: 0.0033, straw: 0.42, hanging: 0 }
const cereals = {
    wheat: narrow, barley: { ...narrow, hanging: 1 }, oats: narrow, rye: { ...narrow, hanging: 1 },
    millet: wide, sorghum: { ...wide, girth: 0.007 },
    rice: { ...narrow, blades: 9, reach: 0.422, breadth: 0.011, straw: 0, hanging: 1 },
    maize: { ...wide, blades: 14, breadth: 0.032, girth: 0.011 },
}
/**
 * An ear or a loose head of grain: its length, how far its tip reaches out and up, how far it bows,
 * its girth and the number of grains or side branches. Then the length of the awns, or how far a
 * branch reaches out, how far it rises, how much it bows, its number of grains, how far they stand
 * off, and half their length and width.
 */
const upright = { reach: 0.16, rise: 0.94, bend: 0.003, girth: 0.003, n: 21 }
const heads = {
    wheat: { ...upright, length: 0.126, awn: 0.016 },
    barley: { ...upright, length: 0.139, reach: 0.87, rise: -0.42, bend: 0.062, awn: 0.106 },
    rye: { ...upright, length: 0.139, reach: 0.87, rise: 0.42, bend: 0.028, awn: 0.051 },
    millet: { ...upright, length: 0.193, girth: 0.009, n: 96 },
    oats: { ...upright, length: 0.158, n: 9, awn: 0.133, lift: 0.019, bow: 0.032, seeds: 3, tilt: 0.37, size: 0.016, width: 0.0057 },
    rice: { ...upright, length: 0.196, reach: 0.87, rise: -0.27, bend: 0.093, n: 11, awn: 0.072, lift: -0.069, bow: 0.021, seeds: 8, tilt: 0.68, size: 0.009, width: 0.0039 },
}
const headTable = ({ length, reach, rise, bend, girth, n, awn = 0, lift = 0, bow = 0, seeds = 0, tilt = 0, size = 0, width = 0 }) =>
    [length, reach, rise, bend, girth, n, awn, lift, bow, seeds, tilt, size, width]

export const grains = plans('grains', Object.keys(cereals), (kind, s, form) => {
    const o = cereals[s.form], head = heads[s.form], maize = s.form === 'maize'
    const blades = {
        strap: { shape: 0.57, fold: 0.53, flare: -0.56, ripple: 0.21, rows: 12, cols: o.reach === 0.937 ? 4 : 2 },
        husk: { fold: 0.75, rows: 9, shape: 0.5 },
    }
    const ear = maize ? times(11, all(stem(), times(13, bead(4, 3))))
        : s.form === 'sorghum' ? all(stem(), times(23, all(tube(3), times(12, bead(4, 3)), times(9, tube(3)))))
            : head.seeds ? all(stem(9), times(head.n, all(stem(3), times(head.seeds, bead(5, 3)))))
                : all(stem(9), times(head.n, all(bead(6, 4), when(head.awn, times(2, tube(3))))))
    const cob = when(maize, all(fruit('cucumber'), times(8, blade(blades.husk)), times(30, stem(4))))
    return crop(kind, s, all(stem(12), times(o.blades, blade(blades.strap)), ear, cob), nothing, {
        numbers: { form, ...o }, blades, tables: { head: headTable(head ?? { ...upright, length: 0 }) },
    })
})

// Vegetables that grow from a crown -------------------------------------------------------------

const rosettes = ['cabbage', 'lettuce', 'onion', 'leek', 'carrot', 'beet', 'radish']
export const vegetables = plans('vegetables', rosettes, (kind, s, form) => {
    const blades = {
        strap: s.form === 'carrot' ? { fold: 0.24, ripple: 0.08, rows: 2, cols: 1, shape: 0.4 }
            : { shape: 0.286, fold: 0.63, rows: 16, ripple: 0.068 },
    }
    const tables = { leaf: leaves[s.form] ?? noLeaf }
    const frond = all(tube(4), times(42, blade(blades.strap)))
    const [crown, one] = {
        cabbage: [all(tube(12), fruit('head')), either(leaf(tables.leaf), grid(16, 12))],
        lettuce: [tube(10), leaf(tables.leaf)],
        onion: [all(fruit(), tube(12)), all(tube(), stem(13))],
        leek: [tube(12), all(tube(), blade(blades.strap))],
        carrot: [fruit(), all(stem(8), times(16, frond))],
        beet: [fruit(), all(times(2, stem()), leaf(tables.leaf))],
        radish: [fruit(), all(stem(), times(5, leaf(tables.leaf)))],
    }[s.form]
    return crop(kind, s, one, crown, { numbers: { form }, blades, tables })
})

// Sunflower, rapeseed, strawberry and gourds ----------------------------------------------------

const gardenForms = ['sunflower', 'canola', 'strawberry', 'courgette', 'cucumber', 'pumpkin', 'watermelon']
export const gardenCrops = plans('garden_crops', gardenForms, (kind, s, form) => {
    const sunflower = s.form === 'sunflower', rape = s.form === 'canola', bush = s.form === 'courgette', melon = s.form === 'watermelon'
    const blades = {
        petal: sunflower ? { panel: 1, fold: 0.42, shape: 0.62, rows: 9 }
            : rape ? { panel: 1, rows: 4, cols: 2, shape: 0.42, flare: 0.6 } : petalOfFive,
        bract: sunflower ? { rows: 6, cols: 2, shape: 0.6, fold: 0.3 } : { rows: 4, cols: 2 },
    }
    const tables = {
        leaf: leaves[{ canola: 'rape', courgette: 'squash', pumpkin: 'squash', watermelon: 'melon' }[s.form] ?? s.form] ?? noLeaf,
        upperLeaf: rape ? leaves.pepper : noLeaf,
        leaflet: s.form === 'strawberry' ? strawberryLeaflet : strawberryLeaflet.map(() => 0),
        pod: podShape(rape ? { flat: 0.9, seeds: 6, bend: 0.06, beak: 0.2, full: 0.25 } : {}),
    }
    const blade5 = blade(blades.petal), one = leaf(tables.leaf)
    // Vines have a leaf at every node, and a tendril at every second one.
    const nodes = bush ? 1 : melon ? 7 : 5
    const gourd = bush ? all(stem(), fruit('squash'), blossom) : s.form === 'cucumber' ? all(stem(), fruit('cucumber'))
        : melon ? all(stem(), fruit('melon')) : all(times(2, stem()), fruit('pumpkin'))
    const vine = all(stem(10), times(nodes, all(stem(), one)), when(!bush, all(times(nodes >> 1, grid(18, 4)), blossom)), gourd)
    const space = {
        sunflower: all(tube(9), times(14, all(tube(), one)), bead(18, 6), times(26, blade(blades.bract)), times(46, blade5), bead(22, 8), times(330, bead(4, 3))),
        canola: all(stem(6), times(2, leaf(tables.upperLeaf)), stem(4), times(16, all(tube(4), pod)),
            times(11, all(tube(3), times(4, blade5), bead(4, 3))), times(9, bead(5, 3))),
        strawberry: all(stem(), times(3, all(tube(), ownLeaf(strawberryLeaflet))), stem(), times(3, all(stem(), either(blossom, all(fruit('strawberry'), times(8, blade(blades.bract))))))),
    }[s.form] ?? vine
    // The main stem of rapeseed has leaves instead of the two on each side shoot.
    const plant = rape ? all(stem(6), times(12, all(tube(5), either(one, leaf(tables.upperLeaf))))) : s.form === 'strawberry' ? tube(10) : nothing
    return crop(kind, s, space, plant, { numbers: { form }, blades, tables })
})

// Nightshades and pulses ------------------------------------------------------------------------

const bushForms = ['tomato', 'eggplant', 'pepper', 'potato', 'peanut', 'soy', 'bean', 'pea', 'lentil', 'chickpea']
/** The number of nodes on a branch, and of leaflet pairs on a leaf, and how large those are. */
const foliage = {
    tomato: [7, 3, 0.098], eggplant: [7, 0, 0.186], pepper: [7, 0, 0.114], potato: [6, 3, 0.088], peanut: [6, 2, 0.079, 0],
    soy: [8, 1, 0.135], bean: [6, 1, 0.136], pea: [7, 2, 0.098, 0], lentil: [9, 6, 0.041, 0], chickpea: [9, 6, 0.036],
}
/** The number of pods in a group, their length, their radius and their shape. */
const podsOf = {
    bean: [3, 0.235, 0.0125, { flat: 0.72, seeds: 7, bend: 0.07, beak: 0.07, full: 0.24 }],
    soy: [3, 0.07, 0.0088, { flat: 0.6, seeds: 3, bend: 0.09, beak: 0.1, full: 0.42 }],
    pea: [2, 0.105, 0.0118, { flat: 0.62, seeds: 7, bend: 0.03, beak: 0.06, full: 0.24 }],
    lentil: [2, 0.036, 0.0115, { flat: 0.34, seeds: 1.5, bend: 0.02, beak: 0.12, full: 0.6 }],
    chickpea: [1, 0.062, 0.0175, { flat: 0.86, seeds: 1, bend: 0.05, beak: 0.16, full: 0.66 }],
}
export const bushCrops = plans('bush_crops', bushForms, (kind, s, form) => {
    const [nodes, pairs, size, terminal = 1] = foliage[s.form]
    const [pods, podLength, podGirth, shape] = podsOf[s.form] ?? [0, 0, 0, {}]
    const nightshade = s.form === 'tomato' || s.form === 'potato'
    const blades = {
        petal: petalOfFive, calyx: { rows: 5, cols: 2 }, wing: { panel: 1, rows: 4, cols: 2, fold: 0.5 },
        banner: { panel: 1, rows: 5, shape: 0.42, fold: -0.2 },
    }
    const tables = { leaf: leaves[s.form], leaflet: nightshade ? leaves.potato : noLeaf, pod: podShape(shape) }

    const one = leaf(tables.leaf)
    const compound = all(stem(), times(2 * pairs + 1, one), when(nightshade, times(2 * (pairs - 1), leaf(tables.leaflet))))
    const flower = all(blade(blades.banner), times(2, blade(blades.wing)), bead(5, 3))
    const truss = all(stem(), times(s.form === 'tomato' ? 4 : 1, all(stem(), fruit(s.form), times(6, blade(blades.calyx)))))
    const bloom = s.form === 'peanut' ? times(3, all(times(2, tube()), flower))
        : s.form === 'potato' ? times(2, all(tube(), times(4, all(tube(), blossom, bead(5, 3)))))
            : pods ? times(s.form === 'soy' ? 6 : 4, all(times(pods, all(stem(3), pod, bead(5, 3))), stem(3), flower))
                : all(times(2, truss), blossom)
    return crop(kind, s, all(stem(), stem(11), times(nodes, all(pairs ? compound : all(tube(), one), when(s.form === 'pea', all(one, grid(19, 4))))), bloom), nothing, {
        numbers: { form, nodes, pairs, leafletSize: size, terminal, pods, podLength, podGirth }, blades, tables,
    })
})
