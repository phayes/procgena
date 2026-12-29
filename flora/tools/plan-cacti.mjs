// Plans for cacti, after `cactus` in src/nature/arid.js of ProcThreeTree. `flora_plan_cacti.wesl`
// draws them, and `flora_cactus_skin.wesl` paints their skin.
import { all, grid, herb, times } from './plan-layout.mjs'
import { ball, bloom, corolla, hair, leaf, net, petalsOf, strap, traced, trumpet } from './plan-growth.mjs'

const closedNet = (rows, cols) => net(rows, cols, (rows + 1) * cols)
const petals = {
    saguaro: corolla({ width: 0.36, round: 4, rows: 4 }),
    mandacaru: corolla({ width: 0.22, round: 2.4 }),
    fishhook: corolla({ width: 0.24, round: 2.4 }),
    globose: corolla({ width: 0.2, round: 2.2, curl: 0.3 }),
}
const petal = { tile: 2, fold: 0.33, power: 0.55, flare: 0.37, ripple: 0.055 }
const ray = strap({ rows: 9, cols: 6, ...petal }), smallRay = strap({ rows: 4, cols: 2, ...petal })

const rgb = (hex) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255)
/**
 * The skin of a cactus, from the table in src/nature/cactus-skin.js: the number of ribs, the
 * distance between areoles in stem radii, how many of them one repeat of the texture has along
 * the stem, the height of the corky foot, how chalky the body is, whether it is a flat pad, the
 * radius of an areole, how strongly the crests are coloured, the spines at each areole with
 * their length and width, and the size of scars. The colours of the crests and the spines follow,
 * as sRGB, or -1 where the crests have the colour of the body and the spines that of the tips.
 */
function coatTable(c) {
    const [crest, spine] = [c.crest, c.spine].map((hex) => (hex ? rgb(hex) : [-1, -1, -1]))
    return [c.ribs, c.gap, c.period, c.foot, c.pale ?? 0, +Boolean(c.pad), c.areole, c.pad ? 0 : c.tint, c.stars, c.reach, c.width, c.scab, ...crest, ...spine]
}

// The space for a stem with this many rings and areoles with spines on each rib, each of which
// needs `cluster`.
const stem = (ribs, rows, tiers, cluster) => all(traced(rows, 4 * ribs), times(ribs * tiers, cluster))
const spines = (n) => times(n, hair(1))
// Pads that carry `depth` generations of others, each with `cover` on it and `head` on the last.
const pads = (depth, cover, head) => all(grid(20, 28), cover, depth ? times(2, pads(depth - 1, cover, head)) : head)
const knobs = times(70, ball(3, 4)), tufts = times(13 * 18 * 5, hair(1))
const flower = (petals, layers, shape) => times(petalsOf(petals, layers), leaf(shape))
// Every second arm has a branch, and every third one a flower or fruit.
const second = (n) => Math.ceil(n / 2), third = (n) => Math.ceil(n / 3)
const fruits = times(2, ball(6, 9))

// For each form the stalks that bend on their own, and the space for all of them.
const forms = {
    saguaro: (n, r) => [n + 1, all(stem(r, 36, 26, spines(7)), times(n, stem(r, 26, 26, spines(7))),
        times(9, all(grid(1, 6), ball(4, 6))), times(3, flower(9, 1, petals.saguaro)))],
    pipe: (n, r) => [n, times(n, stem(r, 30, 20, spines(5)))],
    cereus: (n, r) => [1 + n + second(n), all(times(n + 1, all(stem(r, 23, 20, spines(6)), fruits)),
        times(second(n), stem(r, 17, 20, spines(6))))],
    wool: (n, r) => [n, times(n, stem(r, 30, 23, times(7, traced(3, 1))))],
    torch: (n, r) => [n, times(n, all(stem(r, 30, 26, spines(7)), times(4, trumpet(5, 6))))],
    mandacaru: (n, r) => [1 + n + second(n), all(times(n + 1, stem(r, 23, 24, spines(8))),
        times(second(n), stem(r, 17, 24, spines(8))),
        times(third(n), all(trumpet(6, 10), flower(12, 2, petals.mandacaru))))],
    pachycladus: (n, r) => [1 + n + second(n), all(times(n + 1, stem(r, 30, 24, spines(9))),
        times(second(n), stem(r, 21, 24, spines(9))), times(third(n), ball(7, 11)))],
    thouarsii: (n, r) => [1 + n + second(n), all(times(n + 1, stem(r, 30, 20, spines(6))),
        times(second(n), all(stem(r, 21, 20, spines(6)), ball(7, 11))))],
    nesioticus: (n, r) => [n, times(n, stem(r, 21, 24, spines(8)))],
    barrel: (_, r) => [1, all(stem(r, 33, 16, spines(12)), spines(90))],
    fishhook: (_, r) => [1, all(stem(r, 36, 13, all(spines(10), traced(4, 1))), spines(90),
        times(7, flower(11, 2, petals.fishhook)))],
    globose: (_, r) => [1, all(stem(r, 36, 11, spines(9)),
        times(3, all(closedNet(8, 8), spines(26 + 12), flower(12, 2, petals.globose))))],
    melocactus: (_, r) => [1, all(stem(r, 36, 11, spines(9)), closedNet(10, 20), spines(420), times(9, trumpet(4, 6)))],
    finger: (n, r) => [n, times(n, stem(r, 44, 15, spines(12)))],
    pear: () => [3, times(3, pads(2, knobs, ball(7, 11)))],
    ears: () => [1, pads(2, tufts, times(0, hair(1)))],
    beavertail: () => [3, times(3, pads(1, knobs, all(bloom(18, ray, true))))],
    galapageia: (n) => [n + 1, all(closedNet(17, 23), times(n, all(grid(1, 7), pads(2, knobs, bloom(9, smallRay)))))],
}

const names = Object.keys(forms)
const species = ['Saguaro', 'Organ Pipe Cactus', 'Peruvian Apple Cactus', 'Old Man Cactus', 'Silver Torch', 'Mandacaru',
    'Blue Column Cactus', 'Galápagos Candelabra Cactus', 'Lava Cactus', 'Golden Barrel Cactus', 'Fishhook Barrel',
    'Easter Lily Cactus', 'Melocactus zehntneri', 'Mammillaria Cushion', 'Prickly Pear', 'Bunny Ears Cactus',
    'Beavertail Cactus', 'Tacinga inamoena', 'Galápagos Prickly Pear']
/** `cactusCoat` is the function of that name in cactus-skin.js. */
export const cacti = (cactusCoat) => (nature) => Object.fromEntries(species.map((name) => {
    const s = nature[name], skin = cactusCoat(s)
    return [name, herb('cacti', s, names.indexOf(s.form), ...forms[s.form](s.count, skin.ribs), {
        cactus: true, tables: { coat: coatTable(skin), petal: petals[s.form] ?? petals.saguaro, ray, smallRay },
    })]
}))
