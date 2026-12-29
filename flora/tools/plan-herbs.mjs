// Plans for the meadow, prairie and woodland herbs of src/plants/herb.js of ProcThreeTree, and
// for the tufts it has. `flora_plan_herbs.wesl`, `flora_plan_herb_heads.wesl` and
// `flora_plan_shade_herbs.wesl` draw them. Lengths are in metres.
import { all, bead, blade, layout, nothing, strip, times, tube, when } from './plan-layout.mjs'

// The orders are those of the constants in the shaders.
const habits = ['shoots', 'tuft', 'understory', 'milkweed', 'ginger']
const forms = {
    // What a stem ends in. Those before `ray` take the place of the side branches.
    shoots: ['brush', 'pea', 'lip', 'button', 'spire', 'onion', 'thimble', 'beard', 'senna', 'bells', 'phlox', 'vervain',
        'obedient', 'ray', 'daisy', 'smoke', 'flat', 'globe', 'cyme', 'corymb', 'fuzz', 'frost', 'compound'],
    tuft: ['mound', 'fountain', 'low', 'panicle', 'june'],
    understory: ['seal', 'bell', 'breeches', 'zig', 'blue', 'heart'],
    milkweed: ['milkweed'],
    ginger: ['ginger'],
}
const leaves = ['plain', 'strap', 'pinnate', 'ferny', 'divided', 'leaflets', 'arched']

const plain = {}
const unused = '#000000'
const petal = (shape) => ({ panel: 1, ...shape })
// The petals of small flowers with five or six of them.
const simple = petal({ shape: 0.48, flare: 0.64, rows: 6 })
const twig = tube(4)
const ball = bead()

/** How a plant holds its leaves, and the shape of these. */
function foliage(name, s) {
    const dock = name === 'Prairie Dock'
    const strap = { rows: 14, cols: 4, shape: dock ? 0.43 : 0.79, flare: dock ? -0.94 : -0.62, ripple: 0.13, serration: dock ? 0.09 : 0 }
    if (dock || s.head === 'onion') return { kind: 'strap', leaf: strap, space: all(when(dock, twig), blade(strap)) }
    if (s.head === 'thimble' || s.head === 'senna') {
        const leaf = { rows: 5, cols: 2, shape: 0.4 }
        const pairs = s.head === 'senna' ? 8 : 3
        return { kind: 'pinnate', leaf, pairs, space: all(twig, times(2 * pairs, blade(leaf))) }
    }
    if (s.head === 'smoke') {
        const leaf = { serration: 0.32, rows: 7, cols: 2 }
        return { kind: 'ferny', leaf, pairs: s.divided, space: times(s.divided, all(twig, times(2, blade(leaf)))) }
    }
    if (typeof s.divided === 'number') {
        const leaf = { serration: 0.26, rows: 8, cols: 2 }
        return { kind: 'divided', leaf, pairs: s.divided, space: all(twig, times(2 * s.divided, blade(leaf))) }
    }
    const spare = s.perfoliate ? { flare: -0.8, shape: 0.25 } : name === 'Sky-blue Aster' ? { shape: 0.38, flare: -1.1 } : plain
    const extra = all(when(s.perfoliate, all(blade(spare), bead(10, 2))), when(s.trilobe || name === 'Tall Coreopsis', times(2, blade(spare))))
    if (s.leaflets || s.shape === 'ternate') {
        const pairs = s.leaflets ?? 3
        const leaf = { shape: 0.63, flare: 0.49, serration: pairs === 3 ? 0.24 : 0, rows: 10, cols: 2 }
        return { kind: 'leaflets', leaf, spare, pairs, space: all(twig, extra, times(pairs, all(twig, blade(leaf)))) }
    }
    const arched = s.arch || s.head === 'globe'
    const leaf = arched
        ? { rows: 12, cols: 2, fold: s.jointed ? 0.58 : 0.18, serration: s.arch ? 0 : 0.21 }
        : {
            rows: s.spots ? 20 : s.shape === 'linear' ? 4 : 9, cols: 2,
            shape: s.shape === 'oval' ? 0.31 : s.shape === 'linear' ? 0.29 : 0.87, flare: s.clasp ? -0.65 : 0, ripple: 0.12,
            serration: s.spots ? 0.22 : name === 'Oxeye Sunflower' ? 0.15 : 0,
        }
    const rib = s.shape === 'oval' || s.spots
    // The largest of the leaves on the stem and those at its foot, which the asters have.
    return {
        kind: arched ? 'arched' : 'plain', leaf, spare, rib,
        space: all(extra, bead(5, 2), ball, twig, blade(leaf), when(rib, blade({ cols: 1 })), when(name === 'Sky-blue Aster', blade(spare))),
    }
}

/** The shapes of the petals of a head, and the space for one of them. */
function flowerHead(name, s, florets) {
    const small = (n, shape) => all(times(n, blade(shape)), ball)
    const heads = {
        ray: () => {
            const shape = petal({ rows: 3, cols: 1, flare: 0.8 })
            return [shape, all(bead(10, 4), times(name === 'Smooth Aster' ? 27 : 54, blade(shape)))]
        },
        daisy: () => {
            const shape = petal({ flare: 0.75, notch: name === 'Lanceleaf Coreopsis' ? 0.29 : 0.15 })
            return [shape, all(bead(12, 5), times(s.rays, blade(shape)))]
        },
        smoke: () => [plain, times(3, all(times(8, twig), bead(8, 5), ball, times(5, blade(plain))))],
        flat: () => {
            const shape = petal({ flare: 1, notch: 0.09 })
            return [shape, small(s.petals ?? 5, shape)]
        },
        globe: () => [plain, all(ball, times(64, bead(4, 2)))],
        cyme: () => {
            const shape = petal({ rows: 3, cols: 1 })
            return [shape, times(florets, all(times(2, twig), times(2, bead(5, 2)), times(5, all(blade(shape), bead(4, 2)))))]
        },
        corymb: () => {
            const shape = petal({ rows: 2, cols: 1 })
            return [shape, times(florets, all(times(2, twig), bead(5, 2), times(7, blade(shape))))]
        },
        fuzz: () => {
            const shape = petal({ rows: 2, cols: 1 })
            return [shape, all(bead(9, 4), times(florets, all(times(2, twig), bead(5, 2), times(5, blade(shape)))))]
        },
        compound: () => [plain, times(florets, all(times(2, twig), times(15, all(twig, bead(5, 2)))))],
        brush: () => [plain, times(76, all(tube(5), times(44, tube(3)), bead(5, 3)))],
        button: () => [plain, times(10, all(ball, times(96, tube(3))))],
        pea: () => [petal(), times(24, all(tube(5), bead(5, 3), ball, times(3, blade(petal()))))],
        lip: () => [petal(), times(20, all(tube(5), bead(5, 3), ball, times(6, blade(petal()))))],
        spire: () => [plain, times(6, all(twig, times(80, bead(4, 2))))],
        onion: () => [simple, all(times(8, twig), times(24, all(twig, tube(7), small(6, simple))))],
        thimble: () => [plain, all(ball, times(38, blade(plain)))],
        beard: () => [simple, times(17, all(twig, tube(8), small(5, simple)))],
        bells: () => [simple, times(8, all(times(2, twig), tube(8), ball, small(5, simple)))],
        phlox: () => {
            const shape = { ...simple, notch: 0.21 }
            return [shape, times(8, all(twig, tube(8), small(5, shape)))]
        },
        vervain: () => [simple, times(10, all(times(2, twig), times(48, bead(5, 3)), times(17, all(tube(6), small(5, simple)))))],
        obedient: () => [petal(), all(times(2, twig), times(48, bead(5, 3)), times(30, all(tube(6), times(2, blade(petal())))))],
    }
    heads.frost = heads.fuzz
    heads.senna = heads.beard
    return heads[s.head]()
}

const spiked = forms.shoots.slice(0, forms.shoots.indexOf('ray'))

function shoots(name, s) {
    const { habit } = s
    const leafy = foliage(name, s)
    const [flower, head] = flowerHead(name, s, s.florets ?? 0)
    const [, crown] = s.satellite ? flowerHead(name, s, 48) : [0, nothing]
    const each = s.arrangement === 'opposite' ? 2 : s.whorl ?? 1
    const basalOnly = s.arrangement === 'basal'
    const branches = spiked.includes(s.head) ? 0 : s.branches ?? 0
    const foot = s.basal && (!s.spike || habit) ? s.basal : 0
    const cluster = s.head === 'ray' ? s.cluster ?? 3 : 0
    const top = all(head, when(s.jointed, all(times(5, twig), head, times(4, ball))),
        when(s.satellite, times(3, all(twig, crown))), times(cluster, all(twig, head)))
    const side = { nodes: basalOnly ? 0 : habit?.sideNodes ?? 8, scale: habit?.sideScale ?? 0.82 }
    return {
        numbers: {
            root: habit?.root ?? 0.13, splay: habit?.splay ?? (s.spots ? 0.34 : 0.22), uneven: habit?.variation ?? 0.16,
            low: habit?.low ?? 0.09, high: habit?.high ?? 0.95, taper: habit?.taper ?? 0.18,
            nodes: s.nodes, each, basalOnly, sideNodes: side.nodes, sideScale: side.scale,
            foot, footScale: s.basalScale ?? 1.7,
            girth: s.girth ?? 0.003, tinted: Boolean(s.stemColor || s.spots), sideGirth: name === 'Gray-headed Coneflower' ? 0.79 : 0.52, spotted: s.spots,
            leafKind: leaves.indexOf(leafy.kind), pairs: leafy.pairs, clasp: s.clasp, perfoliate: s.perfoliate,
            trilobe: s.trilobe, forked: name === 'Tall Coreopsis', arch: s.arch, jointed: s.jointed, ribbed: leafy.rib,
            stalkedFoot: name === 'Sky-blue Aster', tallLeaf: name === 'Prairie Dock',
            branches, bushy: s.branching === 'bushy', reach: s.reach,
            radius: s.radius ?? 0, spike: s.spike, rays: s.rays, drop: s.drop, coned: name === 'Gray-headed Coneflower',
            rayCount: name === 'Smooth Aster' ? 27 : 54, rayWidth: s.rayWidth ?? (name === 'Smooth Aster' ? 0.126 : s.cluster ? 0.075 : 0.038),
            disc: name === 'New England Aster' ? 0.45 : name === 'Smooth Aster' ? 0.41 : 0.32, raised: name === 'New England Aster',
            cluster, clustered: s.cluster !== undefined, petals: s.petals ?? 5,
            florets: s.florets, satellite: s.satellite, floretRadius: s.floretRadius,
            dome: s.spots ? 0.44 : name === 'Butterfly Milkweed' ? 0.14 : s.head === 'cyme' ? 0.51 : habit ? 0.39 : 0.16,
        },
        blades: { leaf: leafy.leaf, spare: s.head === 'lip' ? { serration: 0.12 } : leafy.spare ?? plain, flower },
        colours: { stalk: s.stemColor ?? (s.spots ? '#806051' : unused) },
        stem: all(twig, when(s.spots, times(90, bead(4, 2))), times(s.nodes * (basalOnly ? 1 : each) + foot, leafy.space),
            when(s.head === 'phlox', all(twig, times(5 * each, leafy.space))), top,
            times(branches, all(twig, times(side.nodes * each, leafy.space), top))),
    }
}

/** Leaves of tufts, and the space for a leaf and for a head on every `nth` one. */
const tufts = {
    mound: (s) => {
        const leaf = { rows: 14, cols: 2, flare: -0.6 }
        const old = { rows: 6, cols: 2 }
        return { leaf, spare: old, foot: all(blade(old), twig), head: all(twig, times(3, bead(6, 4))), nth: 29 }
    },
    fountain: () => ({
        leaf: { rows: 11, cols: 1, shape: 0.36, flare: -1.2 }, head: all(times(9, twig), times(14, all(twig, bead(4, 2)))), nth: 47,
    }),
    low: () => ({ leaf: { rows: 10, cols: 1, flare: -1, shape: 0.31 }, head: nothing, nth: 1 }),
    panicle: () => ({
        leaf: { shape: 0.32, flare: -1, cols: 2, rows: 11 }, nth: 9,
        head: all(twig, times(3, blade(plain)), times(44, all(strip(2), times(6, strip(3))))),
    }),
    june: () => ({ leaf: { rows: 13, cols: 2, flare: -0.7 }, head: all(twig, times(130, strip(3))), nth: 9 }),
}
function tuft(name, s) {
    const { leaf, spare = plain, foot = nothing, head, nth } = tufts[s.tuft](s)
    const share = { pieces: Math.ceil(head.pieces / nth), vertices: Math.ceil(head.vertices / nth) }
    return {
        numbers: {
            root: s.habit?.root ?? (s.tuft === 'low' ? 0.5 : 0.22), splay: s.habit?.splay ?? 0.22, uneven: s.habit?.variation ?? 0.16, nth,
        },
        blades: { leaf, spare }, plant: head, stem: all(foot, blade(leaf), share),
    }
}

function understory(name, s) {
    const type = s.understory
    const heart = type === 'heart'
    const leaf = heart ? { rows: 22, cols: 4, serration: 0.12, flare: -1.25, shape: 0.58 }
        : type === 'breeches' ? { rows: 4, cols: 2 } : { rows: 12, cols: 6, flare: -0.38, shape: 0.65 }
    const spare = heart ? { serration: 0.1, shape: 0.42 } : plain
    const hanging = petal({ rows: 7, cols: 3 })
    const lamina = heart ? all(twig, times(2, blade(spare)), blade(leaf)) : blade(leaf)
    const pendant = all(tube(7), times(6, blade(hanging)))
    const sprig = (n, petals) => times(n, all(twig, ball, times(petals, blade(simple))))
    const fern = all(twig, times(12, all(twig, times(6, blade(leaf)))))
    const node = {
        seal: times(2, all(twig, pendant)), bell: nothing, breeches: all(twig, times(2, tube(7)), ball),
        zig: sprig(10, 6), blue: sprig(10, 6), heart: all(twig, times(4, all(twig, lamina, sprig(5, 13)))),
    }[type]
    // Only the nodes above this one flower.
    const first = { seal: 0.32, bell: 1, breeches: 0.37, zig: 0.26, blue: 0.26, heart: 0.54 }[type]
    const flowering = s.nodes - Math.floor(first * s.nodes)
    return {
        numbers: {
            nodes: s.nodes, reach: 0.81, tinted: type === 'blue', arched: ['seal', 'bell', 'blue', 'breeches'].includes(type),
            basalOnly: s.arrangement === 'basal',
        },
        blades: { leaf, spare, flower: type === 'seal' || type === 'bell' ? hanging : simple },
        colours: { stalk: type === 'blue' ? '#604a6c' : unused },
        plant: heart ? times(8, lamina) : when(type === 'breeches', times(6, all(twig, fern))),
        stem: all(times(s.nodes, all(twig, lamina)), times(flowering, node), when(type === 'bell', pendant)),
    }
}

function milkweed(name, s) {
    const leaf = { rows: 6, cols: 2 }
    return {
        numbers: { nodes: s.nodes, each: s.whorl, girth: s.girth, radius: s.radius, florets: s.florets },
        blades: { leaf },
        stem: all(twig, times(s.nodes * s.whorl, blade(leaf)), times(3, all(twig, times(s.florets, all(twig, bead(5, 3)))))),
    }
}

function ginger() {
    const leaf = { pieces: 1, vertices: 6 * 8 * 64 }
    return {
        numbers: { root: 0.79, splay: 0.22, uneven: 0.16 },
        stem: all(times(2, twig), times(2, all(times(10, tube(6)), leaf)), ball, times(3, blade(plain))),
    }
}

const kinds = { shoots, tuft, understory, milkweed, ginger }
// What every plan has, whatever its habit.
const usual = {
    numbers: Object.fromEntries(['root', 'splay', 'uneven', 'low', 'high', 'taper', 'nodes', 'each', 'basalOnly', 'sideNodes',
        'sideScale', 'foot', 'footScale', 'girth', 'sideGirth', 'spotted', 'leafKind', 'pairs', 'clasp', 'perfoliate', 'trilobe',
        'forked', 'arch', 'arched', 'jointed', 'ribbed', 'stalkedFoot', 'tallLeaf', 'branches', 'bushy', 'reach', 'radius', 'spike', 'rays',
        'drop', 'coned', 'rayCount', 'rayWidth', 'disc', 'raised', 'cluster', 'clustered', 'petals', 'florets', 'satellite',
        'floretRadius', 'dome', 'nth', 'tinted'].map((name) => [name, 0])),
    blades: { leaf: plain, spare: plain, flower: plain, rib: { cols: 1 } },
    colours: { stalk: unused, straw: '#88643c', blossom: '#a56b79', berry: '#73447d', pale: '#faf2fa', young: '#ed86aa',
        spot: '#622447', peduncle: '#754557', involucre: '#abbba1', green: '#d8e4b2', rust: '#b34737', yellow: '#ffc12e' },
}

function herb(name, s) {
    const habit = s.understory ? 'understory' : s.tuft ? 'tuft' : ['milkweed', 'ginger'].includes(s.head) ? s.head : 'shoots'
    const { numbers, blades, colours, plant = nothing, stem } = kinds[habit](name, s)
    const form = s.understory ?? s.tuft ?? s.head
    const known = Object.fromEntries(Object.entries(numbers).map(([key, value]) => [key, value ?? 0]))
    return layout('herbs', {}, {
        stems: s.stems ?? s.count, core: s.core ?? s.tips, metres: true, thin: 0.55, crowd: 1.3, drift: 0.18,
        fading: { amount: 0.75, dry: 0.75, petalShare: 0.8, leaf: '#b99452', petal: '#dec194', core: s.core ?? s.tips },
        numbers: {
            ...usual.numbers, habit: habits.indexOf(habit), form: forms[habit].indexOf(form),
            leafLength: s.length ?? 0, leafSpan: s.width ?? 0, ...known,
        },
        blades: { ...usual.blades, ...blades }, colours: { ...usual.colours, ...colours }, plant, stem,
    })
}

const species = [
    'New England Aster', 'Lanceleaf Coreopsis', 'Prairie Smoke', 'Butterfly Milkweed', 'Swamp Milkweed', 'Stiff Goldenrod',
    'Marsh Blazing Star', 'Spotted Joe Pye Weed', 'Golden Alexanders', 'Wild Lupine', 'Virginia Mountain Mint',
    'Great Blue Lobelia', 'Prairie Dropseed', 'Pennsylvania Sedge', 'Smooth Aster', 'Rough Blazing Star',
    'Gray-headed Coneflower', 'Missouri Ironweed', 'Boneset', 'Ohio Spiderwort', "Culver's Root", 'Rattlesnake Master',
    'Sweet Black-eyed Susan', 'Blue Vervain', 'Wild Blue Phlox', 'Obedient Plant', 'Indian Grass', 'Virginia Bluebells',
    'Wild Ginger', 'Prairie Dock', 'Oxeye Sunflower', 'Purple Prairie Clover', 'Nodding Wild Onion', 'Tall Coreopsis',
    'Whorled Milkweed', 'Hairy Beardtongue', 'Sky-blue Aster', 'Tussock Sedge', 'June Grass', 'Ohio Goldenrod', 'Maryland Senna',
    "Solomon's Seal", 'Large-flowered Bellwort', "Dutchman's Breeches", 'Zigzag Goldenrod', 'Blue-stemmed Goldenrod',
    'Heart-leaved Aster',
]
export const prairieHerbs = (cover) => Object.fromEntries(species.map((name) => [name, herb(name, cover[name])]))
