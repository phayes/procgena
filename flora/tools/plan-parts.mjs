// The parts of ProcThreeTree's plans that are written as code there: markings on leaves and
// petals, flowers with a shape of their own, and flower heads. `plans.mjs` puts these in
// their place. `procgena_flora::plan` explains the format.
//
// Each is filed under its species and where it stands in the plan. `plans.mjs` stops with
// an error when a plan has code that this file has no data for.
const { PI, sqrt } = Math
export const TAU = 2 * PI
export const turn = PI * (3 - sqrt(5))

const wine = '#7d1240', blush = '#ffe3ee', cream = '#d9e3a4', lemon = '#eff0a0', silver = '#b7c8b4'
const rose = '#d0508e', gold = '#ffcc4a', soot = '#1d1220', white = '#ffffff', slate = '#4d5fd2'
const leafy = '#9fb76a'

// Markings ---------------------------------------------------------------------------------

/** Mixes in a colour at the foot, up to `reach`, and fades it out over `soft`. */
const eye = (colour, reach, soft = 0.12) =>
    [{ colour, ramp: [(reach + soft) / soft, -1 / soft, 0, 0] }]
const below = (t, colour, strength) => ({ colour, strength, t: [-1, t] })
const midrib = (x, colour, strength) => ({ colour, strength, x: [-1, x] })
const pencil = (colour, strength, t = 0.92, x) =>
    ({ colour, strength, t: Array.isArray(t) ? t : [-1, t], x, pattern: 'pencil', scale: [2] })
const mottle = (colour, strength, scale = 260) => [{ colour, strength, pattern: 'mottle', scale: [scale] }]
const columns = (every, first, layer) => ({ ...layer, pattern: 'columns', scale: [every, first] })
const picotee = [{ colour: slate, strength: 0.65, pattern: 'rim', scale: [0.62, 0.4, 0.1] }]
const saffron = [{ colour: white, ramp: [1, -2.4, 0, 0], strength: 0.5 }, midrib(0.06, white, 0.2)]
const chevron = [{ colour: cream, strength: 0.45, pattern: 'chevron', scale: [0.52, 0.22, 0.07] }]
const blotch = [{ colour: soot, strength: 0.92, pattern: 'blotch', scale: [0.24, 0.05] }]
const fleshy = (edge) => [{ strength: 1.1, x: [-1, 0.05] },
    ...(edge ? [{ colour: edge, strength: 0.6, x: [0.9, 9] }] : [])]

/** Markings, under `species:place in the plan`. */
export const shades = {
    'Crown Anemone:flower.petals.0': eye('#fbe3df', 0.13, 0.12),
    'Cretan Sowbread:basal.leaf': [{ colour: silver, strength: 0.5, t: [0.42, 0.86] }],
    'Drumstick Primrose:flower.petals.0': eye('#fff0a0', 0.05, 0.3),
    'Swan River Daisy:flower.petals.0': eye('#f5f0ff', 0.16, 0.16),
    'Japanese Gentian:flower.tube': [columns(2, 1, { strength: 0.8 }), { ramp: [0.72, 0.4, 0, 0] }],
    'Chinese Pink:flower.petals.0': [
        { colour: wine, strength: 0.8, t: [0.26, 0.4], pattern: 'scallop', scale: [0.04, 9] },
        below(0.26, blush, 0.45)],
    'Primrose:flower.petals.0': eye('#f2c02c', 0.2, 0.14),
    'Pink Wood Sorrel:flower.petals.0': eye('#c8568f', 0.1, 0.35),
    'Madagascar Periwinkle:leaves.0.leaf': [midrib(0.1, cream, 0.4)],
    'Madagascar Periwinkle:flower.petals.0': eye('#b81854', 0.1, 0.14),
    'Gentiana sedifolia:flower.tube': [{ colour: lemon, ramp: [0.4, 0.3, 0, 0] }],
    'Gentiana sedifolia:flower.petals.0': eye('#fbf3a2', 0.12, 0.3),
    'Gentiana sedifolia:flower.petals.1': eye('#fbf3a2', 0.2, 0.3),
    'Gentianella hirculus:flower.petals.0':
        [{ colour: '#d8261c', strength: 0.85, t: [0.12, 9], pattern: 'half' }],
    'Common Poppy:flower.petals.0': blotch,
    'Common Poppy:flower.petals.1': blotch,
    'Edelweiss:flower.petals.0': [{ strength: 0.93, pattern: 'waves', scale: [40, 23, 0.07] }],
    'Golden Peruvian Lily:flower.petals.1':
        [{ colour: wine, strength: 0.85, t: [0.22, 0.82], pattern: 'dashes', scale: [31, 9, 5.5] }],
    'Trout Lily:basal.leaf': mottle('#6e4a38', 0.75),
    'Sharp-lobed Hepatica:basal.leaf': mottle('#38452c', 0.45, 700),
    'Virginia Waterleaf:basal.leaf.leaflet': mottle('#a9bd90', 0.4, 330),
    'Spring Beauty:flower.petals.0': [pencil(rose, 0.5, 0.86, [0.1, 9]), below(0.2, lemon, 0.6)],
    'Michigan Lily:flower.petals.0': [below(0.32, gold, 0.5),
        { colour: wine, strength: 0.92, t: [0.1, 0.66], pattern: 'spots', scale: [47, 7, 13, 21] }],
    'Common Milkweed:leaves.0.leaf': [midrib(0.05, cream, 0.25)],
    'Wild Geranium:flower.petals.0': [pencil(rose, 0.35, 0.75), below(0.2, blush, 0.6)],
    'Cylindrical Blazing Star:flower.calyx':
        [{ strength: 0.75 }, columns(2, 1, { strength: 0.97 / 0.75 })],
    'Prairie Phlox:flower.petals.0': eye('#a83c8e', 0.12, 0.2),
    'Musk Mallow:flower.petals.0': [pencil('#c9508f', 0.4)],
    'Common Mallow:flower.petals.0': [pencil('#6d1159', 0.6)],
    'Meadow Cranesbill:flower.petals.0': [pencil('#e6dcff', 0.4)],
    'Globeflower:flower.petals.0': [{ strength: 1.5 }],
    'Globeflower:flower.petals.1': [{ strength: 1.5 }],
    'Marsh Mallow:flower.petals.0': eye('#d98fb4', 0.04, 0.3),
    'White Campion:flower.calyx': [columns(2, 1, { strength: 0.62 })],
    'Bladder Campion:flower.calyx': [columns(2, 1, { strength: 0.84 }),
        { colour: blush, ramp: [0, 0.3, 0, 0], t: [0.4, 9] }],
    'Fringe Cups:flower.petals.0': [{ colour: blush, ramp: [0, 0.4, 0, 0] }],
    'Daisy:flower.petals.0': [{ colour: rose, strength: 0.22, t: [0.86, 9] }],
    "Astrantia 'Buckland':flower.petals.0": [{ colour: white, strength: 0.35 },
        { colour: leafy, strength: 0.35, t: [0.7, 9] },
        { colour: leafy, strength: 0.35, t: [-1, 0.7], x: [-1, 0.05] }],
    "Larkspur 'Frosted Sky':flower.petals.0": picotee,
    "Larkspur 'Frosted Sky':flower.petals.1": picotee,
    "Sedum 'Herbstfreude' (Autumn Joy):leaves.0.leaf": fleshy(),
    "Sedum 'Matrona':leaves.0.leaf": fleshy('#9a5a6c'),
    'Wood Sorrel:flower.petals.0': [below(0.16, gold, 0.6), pencil('#8c74b8', 0.42, [0.16, 0.88])],
    'European Wild Ginger:basal.leaf': [{ strength: 1.25 },
        { colour: cream, strength: 0.34, pattern: 'fan', scale: [3.2, 0.2, 1.15, 0.04] }],
    'Meadow Saffron:flower.tube': [{ colour: white, ramp: [0.75, -0.35, 0, 0] }],
    'Meadow Saffron:flower.petals.0': saffron,
    'Meadow Saffron:flower.petals.1': saffron,
    'Red Clover:basal.leaf.leaflet': chevron,
    'Red Clover:leaves.0.leaf.leaflet': chevron,
    'Red Clover:leaves.1.leaf.leaflet': chevron,
    'Herb Robert:flower.petals.0': [{ colour: blush, strength: 0.5, t: [-1, 0.8], x: [0.45, 0.55] }],
    'Meadow Saxifrage:flower.petals.0': [below(0.3, lemon, 0.5)],
    'California Poppy:flower.petals.0': eye('#ff6d00', 0.18, 0.3),
    'California Poppy:flower.petals.1': eye('#ff6d00', 0.18, 0.3),
}

// Flowers ----------------------------------------------------------------------------------

/** An amount that grows with the square root of the copy's number: `a + b sqrt(u)`. */
const root = (a, b) => [a, 0, b, 0]
/** An amount that grows evenly with the copy's number: `a + b u`. */
const line = (a, b) => [a, b, 0, 0]

const petal = (shape, w, sheet = {}) => ({ shape, w, panel: 1, rows: 4, cols: 2, ...sheet })
const strip = (at, len, sheet, pitch, droop, more = {}) =>
    ({ kind: 'strip', at, len, sheet, pitch, droop, colour: 'petal', ...more })
const ball = (at, w, len, colour, sides, rows, more = {}) =>
    ({ kind: 'ball', at, w, len, colour, sides, rows, ...more })
const tube = (points, radii, colour, sides, rows = 1, more = {}) =>
    ({ kind: 'tube', points, radii, colour, sides, rows, ...more })
const lathe = (profile, sides, more = {}) => ({ kind: 'lathe', profile, sides, colour: 'petal', ...more })
/** One copy to the left and one to the right of a flower that looks sideways. */
const sides = { frame: 'face', n: 2, angle: PI / 2, step: PI }
const top = { frame: 'face' }
const bottom = { frame: 'face', angle: PI }

const columbine = [
    tube([[0, 0, 0], [0.105, 0, -0.6875], [0.1, 0, -1.25]], [0.15, 0.035], 'petal', 6, 4,
        { n: 5, step: TAU / 5, at: [0.2, 0, 0.15] }),
    ball([0.3, 0, -1.1], 0.055, 0.055, 'petal', 5, 3, { n: 5, step: TAU / 5 }),
    strip([0.2, 0, 0.15], 0.36, petal('obovate', 0.19), 1.2, 0.3, { n: 5, step: TAU / 5, colour: '#ffd95e' }),
    strip([0.16, 0, 0], 0.72, petal('oval', 0.2, { rows: 5 }), 0.75, 0.4,
        { n: 5, angle: TAU / 10, step: TAU / 5, varyLen: 0.1 }),
    // Three rings of stamens, each a little longer than the last.
    ...[5, 5, 4].flatMap((n, ring) => {
        const places = { frame: 'around', n, angle: 2.4 * ring, step: 7.2 }
        const tip = [0.13, 0, 0.75 + 0.15 * ring]
        return [tube([[0, 0, 0], tip], [0.012, 0.01], '#ffd95e', 3, 1, places),
            ball(tip, 0.035, 0.05, '#ffd95e', 4, 2, places)]
    }),
]

function lipped(length, narrow, mouth) {
    const tips = [0.28, line(-0.05, 0.2), 0.55]
    return [
        lathe([[0.4, narrow], [length * 0.75, narrow * 1.15], [length, mouth]], 7),
        strip([mouth * 0.5, 0, length], 0.42, petal('oval', 0.2, { cols: 4, fold: -0.3 }), 1.35, 0.5, top),
        strip([mouth * 0.4, 0, length], 0.6, petal('heart', 0.36, { cols: 6, notch: 0.2 }), 0.75, 0.9, bottom),
        strip([mouth * 0.7, 0, length], 0.28, petal('oval', 0.13, { rows: 3 }), 0.7, 0.6, sides),
        tube([[0, 0, 0], tips], [0.02, 0.015], 'petal', 3, 1, { ...top, n: 2, at: [0, 0, length] }),
        ball([tips[0], tips[1], length + tips[2]], 0.04, 0.05, '#e8b04a', 4, 2, { ...top, n: 2 }),
    ]
}

const pea = (size) => [
    strip([0, 0, 0.16], 0.78, petal('oval', size * 0.8, { rows: 3, fold: -0.3 }), 1.05, 0.9,
        { ...top, colour: { of: 'petal', mix: '#f3e6ff', amount: [0.35, 0.65] } }),
    strip([0.05, 0, 0], 0.92, petal('oval', 0.24), 0.28, 0.55, { ...sides, dir: [0, 0, 1], axis: [1, 0, 0] }),
]

const edelweiss = [
    { kind: 'group', n: 1, at: [0, 0, 0.12] },
    { kind: 'group', n: 6, angle: 1.047, step: 1.047, at: [0.215, 0, 0.07] },
].map((group) => ({ ...group, colour: 'petal', parts: [
    ball([0, 0, 0], 0.115, 0.11, '#e9e6c8', 9, 4),
    ball([root(0, 0.07 * sqrt(9 / 8)), 0, 0.1], 0.024, 0.03, '#d9b93e', 4, 2,
        { frame: 'around', n: 9, step: 2.4, accent: [3, '#8d7a35'] }),
] }))

const turtle = [
    lathe([[0.1, 0.14], [0.5, 0.34], [1, 0.42], [1.4, 0.4]], 9),
    strip([0.38, 0, 1.05], 0.95, petal('oval', 0.44, { rows: 6, cols: 6, fold: -0.5 }), 1.75, -0.85, top),
    strip([0.34, 0, 1.2], 0.72, petal('oval', 0.4, { rows: 6, cols: 6, fold: -0.35, notch: 0.12 }), 1.5, 0.9, bottom),
    ball([0, 0, 1.4], 0.3, 0.06, '#8d8a4c', 8, 3),
]

const lobe = (n, angle, step, len, pitch) => strip([0.38, 0, 1.5], len, petal('round', 0.23), pitch, 0.7,
    { frame: 'face', n, angle, step })
const trumpet = (vein) => [
    lathe([[0, 0.13], [0.45, 0.17], [0.9, 0.36], [1.5, 0.42]], 9,
        { shade: [columns(3, 0, { colour: vein, strength: 0.5, t: [0.4, 9] })] }),
    lobe(2, 0.55, -1.1, 0.34, 1.1),
    lobe(3, 2.2, PI - 2.2, 0.42, 0.75),
]

const dark = { of: 'petal', gain: 0.42 }
const iris = [
    lathe([[-0.3, 0.05], [-0.1, 0.09], [0.05, 0.06]], 6, { colour: '#6d8a58' }),
    strip([], 1.12, petal('wedge', 0.33, { rows: 11, cols: 8, fold: 0.1, ripple: 0.05, shade: [
        below(0.2, dark, 0.4),
        columns(2, 1, { colour: '#f1eaff', strength: 0.32, t: [-1, 0.62], x: [0.05, 9] }),
        columns(2, 1, { colour: dark, strength: 0.35, t: [0.62, 9], x: [0.05, 9] }),
        { colour: '#ffd23c', strength: 1.7, pattern: 'oval', scale: [0.36, 0.17, 0.5] },
    ] }), 0.75, 1.75, { n: 3, step: TAU / 3 }),
    strip([], 0.86, petal('obovate', 0.17, { rows: 6, cols: 4, fold: 0.25 }), 1.3, 0.3,
        { n: 3, angle: TAU / 6, step: TAU / 3 }),
    strip([0, 0, 0.03], 0.58, petal('strap', 0.12, { rows: 6, cols: 4, fold: -0.4 }), 0.9, 0.75,
        { n: 3, step: TAU / 3, colour: { of: 'petal', mix: '#f1eaff', amount: [0.35, 0.35] } }),
]

const waterLily = [
    strip([root(0.05, 0.15), 0, 0], line(0.2, 0.12), petal('strap', 0.018, { rows: 3, cols: 1 }), line(1.3, -0.5), -0.5,
        { frame: 'around', n: 44, step: 2.4, colour: '#ffc81c' }),
    ball([0, 0, 0.05], 0.09, 0.06, '#f0b814', 9, 4),
]

const star = { frame: 'around', n: 13, step: 2.4, at: [0, 0, 1.42], lift: 0.55, varyLift: 0.3 }
const florets = [
    tube([[root(0, 0.3), 0, 0], [root(0.05, 0.51), 0, 0]], [0.05, 0.08], 'petal', 4, 1, star),
    { ...star, kind: 'group', again: true, at: [root(0.05, 0.51), 0, 1.42], axis: [root(0, 0.66), 0, 1], colour: 'petal', parts: [
        strip([], 0.3, petal('lance', 0.05, { rows: 2, cols: 1 }), 0.5, 0.9, { frame: 'around', n: 5, step: 1.257 }),
    ] },
    // The forked styles start at the mouth of each floret and point the way that it does.
    { ...star, kind: 'group', again: true, at: [root(0.05, 0.51), 0, 1.42], axis: [root(0, 0.66), 0, 1], colour: 'petal', parts: [
        tube([[0, 0, 0], [0.12, 0, 0.6]], [0.022, 0.012], { of: 'petal', gain: 1.3 }, 3, 1, { frame: 'outer' }),
    ] },
]

const violet = (spur) => {
    const pale = { colour: '#f2ecff', ramp: [1, -1 / 0.42, 0, 0], strength: 0.75, t: [-1, 0.42] }
    const ink = columns(2, 1, { colour: '#2c1650', strength: 0.75, t: [0.12, 0.62] })
    const leaf = (len, w, cols, shade) => petal('obovate', w, { rows: 8, cols, fold: 0.06, shade })
    return [
        strip([0.05, 0, 0], 0.98, leaf(0.98, 0.27, 4), 0.25, 0.5, { frame: 'face', n: 2, angle: 0.42, step: -0.84 }),
        strip([0.05, 0, 0], 0.92, leaf(0.92, 0.27, 4, [pale]), 0.42, 0.35, { frame: 'face', n: 2, angle: 1.75, step: -3.5 }),
        strip([0.05, 0, 0], 1.08, leaf(1.08, 0.36, 8, [pale, ink]), 0.42, 0.35, bottom),
        tube([[0, 0, 0.02], [0, 0, -0.34], [0.14, 0, -0.66]], [0.12, 0.1], spur ?? 'petal', 6, 4, top),
        ball([0, 0, 0.06], 0.07, 0.07, '#f5a52c', 5, 3),
        strip([0, 0, -0.1], 0.36, petal('lance', 0.09, { panel: 0, rows: 3, cols: 1 }), 0.3, 0.2,
            { frame: 'around', n: 5, step: 1.257, colour: 'leaf' }),
    ]
}

const bell = (pale, spot) => [
    lathe([[0, 0.16], [0.25, 0.27], [0.7, 0.33], [1.35, 0.44], [1.75, 0.52]], 12,
        { shade: [{ colour: pale, ramp: [1, -2, 0, 1], strength: 0.35 }] }),
    ...[0, 1.5, -1.5, 2.45, -2.45].map((angle) =>
        strip([0.47, 0, 1.75], 0.22, petal('round', 0.32, { cols: 4 }), 1.05, 0.75, { frame: 'face', angle })),
    strip([0.47, 0, 1.75], 0.42, petal('round', 0.32, { cols: 4 }), 1.05, 0.75,
        { ...bottom, colour: { of: 'petal', mix: pale, amount: [0.5, 0.5] } }),
    // Spots on the lower lip and in the throat.
    ...Array.from({ length: 9 }, (_, k) =>
        ball([-0.37 + 0.012 * (k % 3), ((k * 5) % 7 - 3) * 0.07, 1.75 + (-0.12 - 0.13 * k) * 0.8], 0.035, 0.02, spot, 5, 2,
            { ...top, axis: [1, 0, 0] })),
]

const burr = [
    ball([0, 0, 0.75], 0.72, 0.72, 'leaf', 9, 6, { panel: 3 }),
    strip([[0, 0, 0.66, 0], 0, [0.75, 0.66, 0, 0]], 0.42, petal('linear', 0.03, { panel: 0, rows: 2, cols: 1 }), 0, 0.8,
        { frame: 'around', n: 44, step: 2.4, spread: { ball: { offset: 0.5, span: 1.75, flat: 1 } },
            dir: [[0, 0, 1, 0], 0, [0, 1, 0, 0]], upright: true,
            colour: { of: 'leaf', mix: '#d9c08a', amount: [0.45, 0.45] } }),
    strip([root(0, 0.24), 0, 1.35], 0.62, petal('strap', 0.05, { rows: 2, cols: 1 }), root(1.4, -0.45), 0.3,
        { frame: 'around', n: 16, step: 2.4, varyLen: 0.3 }),
]

const astrantia = [0, 1].map((second) => {
    const places = { frame: 'around', n: 26, step: 2.4, spread: { disc: { offset: 0.4, flat: 0 } } }
    const rise = line(0.62, -0.26)
    return second
        ? ball([root(0.05, 0.5), 0, line(0.75, -0.26)], 0.026, 0.03, '#d88aa0', 4, 2, { ...places, chance: 0.7 })
        : [tube([[0, 0, 0], [root(0, 0.5), 0, rise]], [0.012, 0.014], '#e4d6cf', 3, 1, places),
            ball([root(0, 0.5), 0, rise], 0.062, 0.06, 'petal', 5, 3, { ...places, accent: [4, '#a34e6b'] })]
}).flat()

const spur = [tube([[0, 0, 0], [0, 0, -0.6, 0.08], [0, 0, -1.1, 0.24]], [0.09, 0.03], slate, 5, 4)]

const corydalis = [
    tube([[-0.1, 0, -1.02], [0.08, 0, -1.08], [0.24, 0, -0.8], [0.12, 0, -0.1], [0.02, 0, 0.52]], [0.08, 0.17],
        { of: 'petal', mix: white, amount: [0.04, 0.04] }, 5, 6,
        { ...top, end: { of: 'petal', mix: white, amount: [0.3, 0.3] } }),
    ...[[top, 0.08, 0.52, 0.27, 1.15, 1.6, 0.12], [bottom, 0.04, 0.58, 0.32, 1.1, 1.3, 0.16]].map(
        ([place, out, len, w, pitch, droop, notch]) => strip([out, 0, 0.46], len, petal('ray', w, { rows: 5, cols: 4, fold: -0.16, notch,
            shade: [{ colour: { of: 'petal', mix: white, amount: [0.5, 0.5] }, ramp: [1, -2, 0, 0], strength: 0.8 }] }),
        pitch, droop, place)),
    tube([[0.02, 0, 0.48], [0.01, 0, 0.74]], [0.09, 0.05], { of: 'petal', mix: white, amount: [0.5, 0.5] }, 4, 1, top),
]

const skin = '#a27a5c'
const ginger = [
    lathe([[-0.1, 0.12], [0.12, 0.42], [0.5, 0.5], [0.85, 0.42]], 9, { colour: skin }),
    lathe([[0.85, 0.42], [0.6, 0.02]], 9, { colour: '#35161a' }),
    strip([0.33, 0, 0.83], 0.85, petal('tepal', 0.4, { rows: 5, cols: 4, shade: [{ colour: skin, ramp: [0, 0, 0, 1], strength: 0.7 }] }),
        0.75, 0.9, { n: 3, step: TAU / 3, colour: '#8d4a50' }),
]

const jitter = { of: 'petal', mix: blush, amount: [0.05, 0.37] }
const clover = [
    lathe([[0, 0.1], [0.62, 0.12]], 4, { colour: jitter, shade: [{ colour: white, strength: 0.35 }] }),
    strip([0, 0, 0.62], 0.72, petal('lance', 0.12, { rows: 3, fold: 0.6 }), 0.12, -0.3,
        { frame: 'slanted', angle: PI / 2, again: true, dir: [0, 0, 1], axis: [1, 0, 0], colour: jitter }),
]

/** The parts of an open flower that its species draws in a shape of its own. */
export const flowers = {
    'Wild Columbine': columbine,
    'Scarlet Sage': lipped(1.15, 0.12, 0.2),
    'Large-leaved Lupine': pea(0.45),
    Edelweiss: edelweiss,
    'White Turtlehead': turtle,
    'Southern Blue Flag': iris,
    'Fragrant White Water Lily': waterLily,
    'Foxglove Beardtongue': trumpet('#e6d3ea'),
    'Cylindrical Blazing Star': florets,
    'Sweet Violet': violet(),
    'Common Dog-Violet': violet('#e9e2f2'),
    Foxglove: bell('#fbe9f5', '#5a1246'),
    'Lesser Burdock': burr,
    "Astrantia 'Buckland'": astrantia,
    "Larkspur 'Frosted Sky'": spur,
    'European Wild Ginger': ginger,
    Hollowroot: corydalis,
    'Red Clover': clover,
}

// Heads ------------------------------------------------------------------------------------

const always = (r, parts) => ({ r, open: parts, closed: parts, seed: parts })

// Silky hairs around a cylinder of tiny florets, in metres.
const hareTail = (inBud) => [
    ball([0, 0, 0.0098], 0.0036, 0.0098, inBud ? 'leaf' : { of: 'petal', mix: white, amount: [0.2, 0.2] }, 6, 4),
    strip([[0, 0, 0.00306, 0], 0, [0.0098, 0.00931, 0, 0]], 0.0056,
        petal('linear', 0.00065, { rows: 2, cols: 1 }), [0.4, 0, 0, 0.75], -0.45,
        { w: 0.00065, n: 56, step: 2.4, spread: { ball: { offset: 0.5, span: 2, flat: 0.9 } },
            varyLen: [0.75, 1.25], varyTint: [0.82, 1.12],
            colour: { of: 'petal', mix: white, amount: [0.68, 0.68] } }),
]
const dots = ['#e3a3ae', '#f1cdd2', '#e3a3ae', 'leaf', '#e3a3ae']
const runner = { frame: 'level', lift: 1, varyLift: [0.026, 0.038] }
const pennywort = [
    tube([[0, 0, 0], [0.003, 0, 0], [0.01, 0, 0]], [0.0005, 0.0004], 'stem', 3, 3, runner),
    { ...runner, kind: 'group', again: true, at: [0.01, 0, 0], colour: 'petal', parts: dots.map((colour, k) =>
        ball(k ? [0.0026, 0, 0.0006] : [0, 0, 0.0024], 0.0019, 0.0016, colour, 5, 3,
            { frame: 'around', angle: -PI / 2 - 2.4 * k })) },
]
// A hanging bud on a hooked stalk. The stalk is as thick on small side branches.
const poppyBud = [
    tube([[0, 0, 0], [0.018, 0, 0.03], [0.036, 0, 0.0105]], [0.0012 / 0.85, 0.0011 / 0.85], 'stem', 5, 7, { frame: 'level' }),
    ball([0.036, 0, 0.0015], 0.0065, 0.0115, 'leaf', 8, 6, { frame: 'level', axis: [0, 0, 1] }),
]
const club = [
    tube([[0, 0, 0], [0, 0, 0.049], [0, 0, 0.0882]], [0.0032, 0.0046], '#c9cf86', 8, 5),
    ball([0, 0, 0.0882], 0.0047, 0.006, '#c9cf86', 8, 4),
]

/** Flower heads, under `species:head` or `species:armHead`. */
export const heads = {
    'Japanese Gentian:head': { type: 'crown' },
    'Common Poppy:armHead': { type: 'cap', flower: always(1, poppyBud) },
    'Jack-in-the-pulpit:head': { type: 'pulpit', flower: always(1, club) },
    "False Solomon's Seal:head": { type: 'plume' },
    'Common Milkweed:head': { type: 'axils', n: 72, reach: 0.056, low: -0.55, pack: 0.95, loose: 0.1, sag: 0.3, girth: 0.0008 },
    'Marsh Pennywort:head': { type: 'runner', stations: [0.3, 0.62, 0.9], flower: always(1, pennywort) },
    'Meadowsweet:head': { type: 'froth' },
    'Meadow Saffron:head': { type: 'cap', buds: 0.17045 },
    "Hare's-Foot Clover:head": { type: 'cap', flower: { r: 1, open: hareTail(false), closed: hareTail(true), seed: hareTail(false) } },
}
