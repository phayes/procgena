// Plans for the tussocks, sedges and rushes of New Zealand, after
// src/plants/countries/new-zealand/scrub-models.js of ProcThreeTree. `flora_plan_tussock.wesl`
// draws them. Unlike those of other layouts, the lengths here are in metres.
import { all, grass, grid, nothing, times } from './plan-layout.mjs'

// The order is that of the constants in the shader.
const forms = ['redTussock', 'hardTussock', 'silverTussock', 'pingao', 'oioi', 'pukio', 'toetoe']
const unused = '#000000'

// A clump of leaves that grow from one spot: `n` leaves, how far from the middle they start, and
// the smallest and largest tilt from the vertical, bend and length. `half` is half the width of
// a leaf. `share` is that of the withered ones, and `low` the light at the foot of a leaf. The
// tilt grows from the middle of the clump outwards with the power `spread`, and the bend along
// a leaf with `power`. Leaves narrow from `taper` on.
const usual = { rows: 7, cols: 1, fold: 0, power: 1.7, share: 0, taper: 0.62, twist: 1.4, spread: 1.4, lean: 0, up: 0 }
const clumps = {
    redTussock: { n: 1500, root: 0.16, tilt: [0.02, 0.74], bend: [0.6, 1.7], length: [0.85, 1.4], half: 0.0027, rows: 8, power: 2.1, share: 0.16, low: 0.5, taper: 0.5, lean: 0.16 },
    hardTussock: { n: 950, root: 0.075, tilt: [0, 0.86], bend: [0.02, 0.34], length: [0.3, 0.52], half: 0.0012, rows: 4, power: 1.4, share: 0.2, low: 0.45, taper: 0.55, spread: 0.9 },
    silverTussock: { n: 1500, root: 0.12, tilt: [0.02, 0.66], bend: [0.75, 1.75], length: [0.58, 0.98], half: 0.0018, rows: 8, power: 2.3, share: 0.2, low: 0.55, taper: 0.45, lean: -0.1 },
    pingao: { n: 58, root: 0.045, tilt: [0.05, 1.12], bend: [0.9, 3.3], length: [0.42, 0.84], half: 0.003, rows: 10, cols: 2, fold: 0.7, power: 3, twist: 0.8, share: 0.12, low: 0.55, taper: 0.3, lean: 0.85 },
    pukio: { n: 1250, up: 0.5704, root: 0.17, tilt: [0.03, 1.05], bend: [1.7, 2.6], length: [0.68, 1.15], half: 0.0026, rows: 9, power: 1.15, share: 0.05, low: 0.5, taper: 0.4, twist: 0.9, spread: 0.85 },
    toetoe: { n: 330, root: 0.24, tilt: [0.04, 0.95], bend: [0.9, 2.3], length: [1, 1.85], half: 0.0105, rows: 11, cols: 2, fold: 0.34, power: 2, share: 0.14, low: 0.5, taper: 0.3, twist: 0.7 },
}
// The skirt of old leaves around it.
const skirts = {
    pukio: { n: 620, up: 0.558, root: 0.21, tilt: [0.85, 1.5], bend: [1.45, 1.75], length: [0.42, 0.88], half: 0.0026, power: 0.55, low: 0.55, taper: 0.4, twist: 0.8, spread: 0.7 },
    toetoe: { n: 70, root: 0.26, tilt: [0.9, 1.35], bend: [0.5, 1], length: [0.5, 0.95], half: 0.009, rows: 6, low: 0.55, taper: 0.2, twist: 1.2 },
}
const none = { n: 0, root: 0, tilt: [0, 0], bend: [0, 0], length: [0, 0], half: 0, low: 0 }
const clumpNumbers = (prefix, clump) => Object.fromEntries(Object.entries({ ...usual, ...none, ...clump }).flatMap(([name, value]) => {
    const key = prefix + name[0].toUpperCase() + name.slice(1)
    return Array.isArray(value) ? [[key + 'Least', value[0]], [key + 'Most', value[1]]] : [[key, value]]
}))

// Panicles. `tilts` is how much the tilt of their stems differs: at random, or from the middle
// outwards for a tuft with `among` of them. Side branches are `open` long and fall by `droop`.
const panicles = {
    redTussock: { foot: 0.06, tilt: 0.1, tilts: 0.3, among: 0, bend: 0.55, tall: 1.28, length: 0.28, open: 0.09, tiers: 9, each: 2, grains: 2, grain: 0.012, wide: 0.0016, girth: 0.0014, droop: 0.6 },
    hardTussock: { foot: 0.04, tilt: 0.05, tilts: 0.5, among: 24, bend: 0.2, tall: 0.62, length: 0.15, open: 0.02, tiers: 22, each: 1, grains: 2, grain: 0.0115, wide: 0.0012, girth: 0.0008, droop: -0.3 },
    silverTussock: { foot: 0.06, tilt: 0.04, tilts: 0.34, among: 20, bend: 0.45, tall: 0.86, length: 0.22, open: 0.085, tiers: 8, each: 2, grains: 3, grain: 0.009, wide: 0.0016, girth: 0.0009, droop: 0.5 },
}
const panicleNumbers = (panicle) => Object.fromEntries(Object.keys(panicles.redTussock)
    .map((name) => ['panicle' + name[0].toUpperCase() + name.slice(1), panicle?.[name] ?? 0]))

// The shades of leaves, each at the foot and at the tip. `leafy` of them start with the leaf
// colour of the recipe, and `tipped` end with that of the tips. Then the shades of old leaves.
const shades = {
    redTussock: { leafy: 2, tipped: 1, living: [[], [unused, '#d39a55'], ['#b5662f', '#e0b070'], ['#9a5a2c', '#cc8544'], ['#9a7f3f', '#d8b06c']] },
    hardTussock: { leafy: 1, tipped: 1, living: [[], ['#7f7236', '#b5974f'], ['#6c6f35', '#a48f4a'], ['#94733a', '#c9a565']] },
    silverTussock: { leafy: 2, tipped: 1, living: [[], [unused, '#dcdab0'], ['#8a9b5c', '#dfe0bc'], ['#b7ab6c', '#f1e8c6'], ['#6f8a49', '#bcc792']] },
    pingao: { leafy: 2, tipped: 2, living: [[], [], ['#8f8a22', '#dd8d1f'], ['#6f8427', '#c9a02c'], ['#c8741a', '#e9a63c']] },
    oioi: { leafy: 1, tipped: 0, living: [[], ['#87a659'], ['#a3a551'], ['#9cb581']] },
    pukio: { leafy: 2, tipped: 2, living: [[], [], ['#4f7a2c', '#8fa448'], ['#6d8a34', '#b0a852'], ['#5b7d31', '#a88a45']],
        old: [['#a5713f', '#c79c66'], ['#8c6238', '#b98d58'], ['#80713a', '#b5985a']] },
    toetoe: { leafy: 1, tipped: 0, living: [[unused, '#7f9450'], ['#4d7034', '#8a9a55'], ['#668244', '#a39c5c'], ['#577a45', '#93a46a']],
        old: [['#a68a56', '#cdb485'], ['#8f754a', '#bfa273']] },
}
const shadeColours = (prefix, list, most) => Object.fromEntries(Array.from({ length: most }, (_, i) =>
    [[`${prefix}${i}Foot`, list?.[i]?.[0] ?? unused], [`${prefix}${i}Tip`, list?.[i]?.[1] ?? unused]]).flat())

const colours = {
    redTussock: { withered: '#d3b483', stalk: '#b98d50', grain: '#dcc190' },
    hardTussock: { withered: '#a98f61', stalk: '#ad8f50', grain: '#cfb278' },
    silverTussock: { withered: '#e3d8b2', stalk: '#c6bd83', grain: '#eadfbd' },
    pingao: { withered: '#b98a4a', stalk: '#a68a35', grain: '#5a3423', grainTip: '#a87148', chaff: '#d0a873' },
    oioi: { stalk: '#a5673a', grainTip: '#a56a3e', band: '#4b2b1c' },
    pukio: { withered: '#a5713f', stalk: '#8f8a45', grain: '#7c5230', grainTip: '#c39a63', root: '#33241a', fibre: '#6b5038', frayed: '#94754f' },
    toetoe: { withered: '#b79a63', stalk: '#c2ad68', band: '#a59352', dryTip: '#c7a86a', chaff: '#dcbd7c', silk1: '#fbf1d3', silk2: '#ecd79c', silk3: '#f6e7bd' },
}
const colourNames = [...new Set(Object.values(colours).flatMap(Object.keys))]

const seed = grid(2, 3)

function tussock(s) {
    const { form } = s
    const panicle = panicles[form]
    const { living, old, leafy, tipped } = shades[form]
    const leaf = ({ rows, cols }) => grid(rows, cols)
    const [clump, skirt] = [clumps, skirts].map((all) => ({ ...usual, ...none, ...all[form] }))
    const tufts = form === 'pingao' ? 15 : 1
    // A few more than there are, for the trunk and since each number is rounded.
    const stems = form === 'oioi' ? 340 : tufts * clump.n + skirt.n + (form === 'pukio' ? 5 : 0)

    const heads = {
        pingao: () => all(grid(2, 4), times(17 * 10, seed), times(9, grid(6, 1))),
        oioi: () => nothing,
        pukio: () => all(grid(3, 3), times(24, seed)),
        toetoe: () => all(grid(3, 5), grid(3, 4), times(26 * 12, grid(5, 1))),
    }
    const head = heads[form]?.() ?? all(grid(3, 3),
        times(panicle.tiers * panicle.each, all(grid(2, 1), times(panicle.grains, seed))))
    const larger = clump.rows * clump.cols > skirt.rows * skirt.cols ? clump : skirt
    return grass('tussock', { ...s, count: stems, heads: form === 'oioi' ? 3 : s.heads }, {
        drift: 0.24, fading: { amount: 0, dry: 0.8, leaf: '#cbb07a', petal: '#cbb07a', core: '#cbb07a' },
        lush: [1.25, 0.6], seeded: 1.6, rounded: true,
        numbers: {
            form: forms.indexOf(form), leafy, tipped, shades: living.length, shadesOld: old?.length ?? 0,
            ...clumpNumbers('leaf', clumps[form]), ...clumpNumbers('old', skirts[form]), ...panicleNumbers(panicle),
        },
        colours: {
            ...shadeColours('shade', living, 5), ...shadeColours('old', old, 3),
            ...Object.fromEntries(colourNames.map((name) => [name, colours[form][name] ?? unused])),
        },
        plant: all(times(30, leaf(larger)), form === 'pukio' ? all(grid(14, 40), times(190, grid(4, 1))) : nothing),
        stem: form === 'oioi' ? all(grid(21, 3), times(10, seed)) : leaf(larger),
        head,
    })
}

const species = ['Red Tussock', 'Toetoe', 'Hard Tussock', 'Silver Tussock', 'Pīngao', 'Oioi', 'Pūkio']
export const tussocks = (cover) => Object.fromEntries(species.map((name) => [name, tussock(cover[name])]))
