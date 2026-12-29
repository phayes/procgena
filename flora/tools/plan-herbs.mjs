// Plans for the meadow, prairie and woodland herbs of src/plants/herb.js of ProcThreeTree, and
// for the tufts it has. `flora_plan_herbs.wesl`, `flora_plan_herb_heads.wesl` and
// `flora_plan_shade_herbs.wesl` draw them. Lengths are in metres.
//
// Species with a calendar have a second plan for the days of the year, `seasonalHerbs`. It has
// the measurements that ProcThreeTree uses then, and room for old stems, rosettes and fruit.
import { all, bead, blade, compass, either, grid, layout, nothing, strip, times, tube, when } from './plan-layout.mjs'

// The orders are those of the constants in the shaders.
const habits = ['shoots', 'tuft', 'understory', 'milkweed', 'ginger', 'grove', 'marsh']
const forms = {
    // What a stem ends in. Those before `ray` take the place of the side branches.
    shoots: ['brush', 'pea', 'lip', 'button', 'spire', 'onion', 'thimble', 'beard', 'senna', 'bells', 'phlox', 'vervain',
        'obedient', 'trumpet', 'club', 'plume', 'buttons', 'axillary', 'ray', 'daisy', 'smoke', 'flat', 'globe', 'cyme',
        'corymb', 'fuzz', 'frost', 'compound', 'bergamot'],
    tuft: ['mound', 'fountain', 'low', 'panicle', 'june'],
    understory: ['seal', 'bell', 'breeches', 'zig', 'blue', 'heart', 'plume', 'trout', 'hepatic', 'beauty', 'foam', 'gold',
        'big', 'ladder', 'water'],
    milkweed: ['milkweed'],
    ginger: ['ginger'],
    grove: ['mayapple', 'jack', 'bloodroot', 'anemone', 'strawberry'],
    marsh: ['pad', 'iris', 'arrow', 'turtle', 'lily'],
}
const leaves = ['plain', 'strap', 'pinnate', 'ferny', 'divided', 'leaflets', 'arched', 'lobed', 'compass', 'cup']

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
    if (name === 'Cup Plant') {
        // The bases of two leaves form a cup around the stem.
        const leaf = { shape: 0.51, flare: -0.34, serration: 0.16, rows: 14, cols: 4 }
        return { kind: 'cup', leaf, spare: { fold: 0.63, shape: 0.42 }, space: all(tube(10), blade(leaf)) }
    }
    if (name === 'Compass Plant') return { kind: 'compass', leaf: plain, space: compass }
    if (s.shape === 'lobed') {
        const leaf = { shape: 0.37, flare: 0.49, serration: 0.41, rows: 10, cols: 2 }
        return { kind: 'lobed', leaf, pairs: s.leaflets, space: all(twig, times(s.leaflets, blade(leaf))) }
    }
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
    // Only plants with a day of the year have the rest.
    heads.trumpet = () => {
        const lip = petal({ notch: 0.22, rows: 4 })
        return [lip, times(12, all(twig, times(2, all(tube(10), times(2, blade(lip))))))]
    }
    heads.club = () => [plain, times(240, all(twig, bead(5, 3)))]
    heads.plume = heads.club
    heads.buttons = () => [plain, times(4, all(twig, ball))]
    heads.axillary = () => [plain, nothing]
    heads.bergamot = () => [plain, all(ball, times(44, all(tube(5), blade(plain))))]
    return heads[s.head]()
}

/** The space for a head on days when its flowers are closed or over, or when it has more parts. */
function seasonalHead(s, florets) {
    const pods = either(all(bead(12, 9), times(48, bead(5, 3))), times(2, times(18, blade(plain))))
    return either(
        times(17, all(twig, either(blade(plain), ball))),
        when(['axillary', 'cyme', 'milkweed'].includes(s.head), pods),
        when(s.head === 'smoke', times(56, blade(plain))),
        when(s.head === 'onion', all(times(8, twig), times(34, all(twig, tube(7), ball, times(6, blade(simple)))))),
        when(s.head === 'spire', times(3, all(twig, times(80, all(bead(4, 2), twig))))),
        when(s.head === 'cyme', times(florets, all(times(2, twig), bead(5, 2),
            times(5, all(bead(5, 3), tube(3), blade(petal({ rows: 3, cols: 1 })), bead(4, 2)))))),
        times(florets, all(times(2, twig), bead(5, 3))),
    )
}

const spiked = forms.shoots.slice(0, forms.shoots.indexOf('ray'))

function shoots(name, s, seasonal) {
    const { habit } = s
    const leafy = foliage(name, s)
    const headed = (n) => {
        const [shape, open] = flowerHead(name, s, n)
        return [shape, seasonal ? either(open, seasonalHead(s, n)) : open]
    }
    const [flower, head] = headed(s.florets ?? 0)
    const [, crown] = s.satellite ? headed(48) : [0, nothing]
    const each = s.arrangement === 'opposite' ? 2 : s.whorl ?? 1
    const basalOnly = s.arrangement === 'basal'
    const branches = spiked.includes(s.head) ? 0 : s.branches ?? 0
    const foot = s.basal && (!s.spike || habit) ? s.basal : 0
    const cluster = s.head === 'ray' ? s.cluster ?? 3 : 0
    const top = all(head, when(s.jointed, all(times(5, twig), head, times(4, ball))),
        when(s.satellite, times(3, all(twig, crown))), times(cluster, all(twig, head)))
    const side = { nodes: basalOnly ? 0 : habit?.sideNodes ?? 8, scale: habit?.sideScale ?? 0.82 }
    // The rosette of a young stem, the pods in the leaf axils, and the buds at the tips.
    const rosette = times(18, leafy.space)
    const axils = when(s.head === 'axillary', times(9, all(twig, head)))
    const more = when(seasonal, all(rosette, axils, when(s.shape === 'lobed', times(2, leafy.space)),
        when(name === 'Cup Plant', times(2 * s.nodes, blade(plain))), times(1 + branches, ball)))
    const taper = { club: 0.75, axillary: 0 }[s.head] ?? habit?.taper ?? 0.18
    return {
        numbers: {
            root: habit?.root ?? 0.13, splay: habit?.splay ?? (s.spots ? 0.34 : 0.22), uneven: habit?.variation ?? 0.16,
            low: habit?.low ?? 0.09, high: habit?.high ?? 0.95, taper,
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
        stem: all(more, twig, when(s.spots, times(90, bead(4, 2))), times(s.nodes * (basalOnly ? 1 : each) + foot, leafy.space),
            when(s.head === 'phlox', all(twig, times(5 * each, leafy.space))), top,
            times(branches, all(twig, times(side.nodes * each, leafy.space), top))),
    }
}

/** Woodland plants with one or two leaves on each shoot, or a few in a ring. */
function grove(name, s) {
    const lobed = { serration: 0.12, shape: 0.48, ripple: 0.09, rows: 14 }
    const type = s.head
    const leaf = { jack: plain, strawberry: { serration: 0.32, flare: 0.72, rows: 16 } }[type] ?? lobed
    const lobes = (n) => all(twig, times(n, blade(leaf)))
    const stem = {
        mayapple: all(times(3, twig), times(2, lobes(8)), ball),
        jack: all(times(3, twig), times(2, lobes(3)), times(52, ball)),
        bloodroot: all(times(2, twig), times(2, grid(8, 56)), ball),
        anemone: all(twig, times(3, lobes(5)), lobes(6), ball),
        strawberry: all(times(3, twig), times(2, lobes(3)), times(5, blade(simple)), ball),
    }[type]
    const carpet = { strawberry: 1.39, anemone: 0.79 }[type]
    return { numbers: { root: carpet ?? 0.13, splay: 0.22, uneven: 0.16 }, blades: { leaf, flower: simple }, stem }
}

/** Plants of ponds and wet ground. Each is a single plant, whatever its number of stems. */
function marsh(name, s) {
    const type = s.wetland
    const leaf = {
        pad: { shape: 0.08, flare: 1.95, rows: 5, cols: 2 }, iris: { shape: 0.29, flare: -0.45 }, arrow: { shape: 0.54, flare: -1.65 },
    }[type] ?? plain
    const spare = type === 'arrow' ? { flare: -1.2 } : plain
    const heads = (n) => times(n, all(twig, ball))
    const plant = {
        pad: all(times(9 * 32, blade(leaf)), ball),
        iris: all(times(12, blade(leaf)), times(2, all(twig, either(times(9, blade(plain)), times(3, bead(8, 8)))))),
        arrow: all(times(6, all(twig, times(3, blade(leaf)))), times(2, all(twig, heads(12)))),
        turtle: times(3, all(twig, times(20, blade(leaf)), heads(10))),
        lily: all(twig, times(60, blade(leaf)), heads(5)),
    }[type]
    return {
        numbers: { southern: name === 'Southern Blue Flag' },
        blades: { leaf, spare, flower: type === 'iris' ? { flare: 0.91 } : plain }, plant, stem: nothing,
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
// The same on a day of the year. A fountain has the number of its heads from the day, and
// this is the most.
const seasonalTufts = {
    ...tufts,
    fountain: () => ({ ...tufts.fountain(), nth: 18 }),
    low: () => ({ ...tufts.low(), head: all(twig, ball), nth: 22 }),
    panicle: () => ({ ...tufts.panicle(), nth: 8 }),
    june: () => ({ ...tufts.june(), leaf: { rows: 12, cols: 2 }, nth: 10 }),
}
function tuft(name, s, seasonal) {
    const { leaf, spare = plain, foot = nothing, head, nth } = (seasonal ? seasonalTufts : tufts)[s.tuft](s)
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

/** The same plants on a day of the year, and others that have a plan of another kind without one. */
function seasonalUnderstory(name, s) {
    const type = s.understory
    const undated = ['seal', 'bell', 'breeches', 'zig', 'blue', 'heart'].includes(type) && understory(name, s)
    const broad = { rows: 12, cols: 6, flare: -0.38, shape: 0.65 }
    const heart = { rows: 22, cols: 4, serration: 0.12, flare: -1.25, shape: 0.58 }
    const rib = { rows: 16, cols: 2 }
    const blades = undated ? undated.blades : {
        leaf: { plume: { rows: 16, cols: 8, flare: -0.57, shape: 0.54 }, big: heart, ladder: plain }[type] ?? broad,
        spare: { big: { serration: 0.1, shape: 0.42 }, gold: { shape: 0.46, rows: 8, cols: 4 } }[type] ?? plain,
        flower: simple, rib,
    }
    const leaf = blade(blades.leaf)
    const spots = (n) => times(n, bead(5, 2))
    const lamina = {
        big: all(twig, times(2, blade(blades.spare)), leaf), gold: all(times(2, blade(blades.spare)), leaf),
        trout: all(leaf, spots(17)), hepatic: times(3, all(leaf, spots(5))), foam: times(5, leaf), water: times(5, all(leaf, spots(5))),
        plume: all(leaf, times(3, blade(rib))),
    }[type] ?? leaf
    const divided = all(twig, times(12, leaf))
    const berries = (n) => times(n, all(twig, ball))
    // Leaves at the foot of the plant, and those of shoots without flowers beside it.
    const foot = {
        trout: all(times(5, lamina), times(2, all(twig, lamina))), foam: all(times(2, all(twig, lamina)), times(6, all(twig, lamina))),
        big: times(8, all(twig, lamina)), hepatic: times(6, all(twig, lamina)), gold: times(6, all(twig, lamina)),
        ladder: times(6, all(twig, divided)),
    }[type] ?? nothing
    const nodes = type === 'plume' ? 17 : s.nodes
    const node = {
        plume: lamina, big: lamina, water: lamina, ladder: divided, hepatic: times(9, twig), foam: berries(3),
    }[type] ?? nothing
    const top = {
        plume: times(9, all(twig, times(3, all(twig, berries(8), bead(5, 3))))), beauty: all(times(2, lamina), berries(4)),
        gold: berries(15), big: berries(15), ladder: berries(5), water: berries(17),
    }[type] ?? all(twig, ball)
    const numbers = undated?.numbers ?? {
        nodes, reach: type === 'plume' ? 0.62 : 0.81, arched: type === 'plume', basalOnly: s.arrangement === 'basal',
    }
    return {
        ...undated, numbers, blades,
        plant: undated ? undated.plant : foot, stem: undated ? undated.stem : all(times(nodes, all(twig, node)), top),
    }
}

function milkweed(name, s, seasonal) {
    const leaf = { rows: 6, cols: 2 }
    const flowers = times(s.florets, all(twig, bead(5, 3)))
    const head = seasonal ? either(flowers, seasonalHead(s, s.florets)) : flowers
    return {
        numbers: { nodes: s.nodes, each: s.whorl, girth: s.girth, radius: s.radius, florets: s.florets },
        blades: { leaf },
        stem: all(twig, times(s.nodes * s.whorl, blade(leaf)), times(3, all(twig, head))),
    }
}

function ginger() {
    const leaf = { pieces: 1, vertices: 6 * 8 * 64 }
    return {
        numbers: { root: 0.79, splay: 0.22, uneven: 0.16 },
        stem: all(times(2, twig), times(2, all(times(10, tube(6)), leaf)), ball, times(3, blade(plain))),
    }
}

const kinds = { shoots, tuft, understory, milkweed, ginger, grove, marsh }

// What the shader has to know about a day of the year. `src/flora/plans.rs` in `procgena_gpu`
// fills these in; they are 0 in the plans.
const season = ['day', 'opened', 'seeded', 'resting', 'rosetted', 'runners', 'budding', 'fades', 'evergreen', 'collapses',
    'woodland', 'openGround', 'capsules', 'spentStems', 'stubble', 'thatch', 'lodging', 'panicleStep', 'start']
// What sets a species apart on some of its days.
const habitsOfDays = ['capped', 'wand', 'hooded', 'slim', 'southern', 'ringed', 'reddens', 'bulb', 'earlyFoot', 'sag', 'sagMore', 'podded',
    'pictured']
// What every plan has, whatever its habit.
const usual = {
    numbers: Object.fromEntries(['root', 'splay', 'uneven', 'low', 'high', 'taper', 'nodes', 'each', 'basalOnly', 'sideNodes',
        'sideScale', 'foot', 'footScale', 'girth', 'sideGirth', 'spotted', 'leafKind', 'pairs', 'clasp', 'perfoliate', 'trilobe',
        'forked', 'arch', 'arched', 'jointed', 'ribbed', 'stalkedFoot', 'tallLeaf', 'branches', 'bushy', 'reach', 'radius', 'spike', 'rays',
        'drop', 'coned', 'rayCount', 'rayWidth', 'disc', 'raised', 'cluster', 'clustered', 'petals', 'florets', 'satellite',
        'floretRadius', 'dome', 'nth', 'tinted', ...season, ...habitsOfDays].map((name) => [name, 0])),
    // The last ones are what is left of last year's plant, and leaves and pods of single species.
    blades: {
        leaf: plain, spare: plain, flower: plain, rib: { cols: 1 },
        basic: plain, stub: { rows: 5, cols: 1 }, scale: { rows: 4, cols: 2 }, husk: { fold: 0.8 }, basal: plain,
    },
    colours: { stalk: unused, dry: unused, straw: '#88643c', blossom: '#a56b79', berry: '#73447d', pale: '#faf2fa', young: '#ed86aa',
        spot: '#622447', peduncle: '#754557', involucre: '#abbba1', green: '#d8e4b2', rust: '#b34737', yellow: '#ffc12e' },
}

function herb(name, s, seasonal) {
    const habit = s.understory ? 'understory' : s.wetland ? 'marsh' : s.tuft ? 'tuft'
        : ['milkweed', 'ginger'].includes(s.head) ? s.head : forms.grove.includes(s.head) ? 'grove' : 'shoots'
    const grow = seasonal && habit === 'understory' ? seasonalUnderstory : kinds[habit]
    const { numbers, blades, colours, plant = nothing, stem } = grow(name, s, seasonal)
    const form = s.understory ?? s.wetland ?? s.tuft ?? s.head
    const known = Object.fromEntries(Object.entries(numbers).map(([key, value]) => [key, value ?? 0]))
    return layout('herbs', {}, {
        stems: s.wetland ? 1 : s.stems ?? s.count, core: s.core ?? s.tips, metres: true, thin: 0.55, crowd: 1.3, drift: 0.18,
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

// Plants on a day of the year -------------------------------------------------------------

// Plants that look like this only on a day of the year. They have another plan without one.
const others = [
    'Common Milkweed', 'Wild Geranium', 'Showy Goldenrod', 'Canada Goldenrod', 'Foxglove Beardtongue', 'Compass Plant',
    'Bloodroot', 'Mayapple', 'Jack-in-the-pulpit', 'Canada Anemone', 'Cup Plant', 'Cylindrical Blazing Star', 'Prairie Phlox',
    "False Solomon's Seal", 'Trout Lily', 'Sharp-lobed Hepatica', 'Spring Beauty', 'Foamflower', 'Golden Ragwort',
    'Big-leaved Aster', "Jacob's Ladder", 'Virginia Waterleaf', 'White Turtlehead', 'Southern Blue Flag', 'Michigan Lily',
    'Broad-leaved Arrowhead', 'Fragrant White Water Lily', 'Wild Bergamot', 'Blue Flag Iris', 'Virginia Wild Strawberry',
]
const wands = ['Marsh Blazing Star', 'Rough Blazing Star', 'Cylindrical Blazing Star']
const pictured = ['Common Milkweed', 'Wild Geranium']

/** The recipe `s` with the measurements that ProcThreeTree has for a day of the year. */
function measured(name, s) {
    const habit = (more) => ({ ...s.habit, ...more })
    const changes = {
        'Cup Plant': () => ({ stems: 2, nodes: 7, radius: 0.064, habit: habit({ taper: 0.08, splay: 0.39 }) }),
        'Common Milkweed': () => ({ width: 0.18, length: 0.27, nodes: 9, radius: 0.078 }),
        'Tall Coreopsis': () => ({ width: 0.022, radius: 0.032, nodes: 15 }),
        'Prairie Dock': () => ({ stems: 2, branches: 3, radius: 0.041, girth: 0.006, reach: 0.34 }),
        'Spotted Joe Pye Weed': () => ({ stems: 5, radius: s.radius * 1.58 }),
        'Virginia Mountain Mint': () => ({ stems: 10, girth: 0.0026, width: 0.011, radius: 0.019, branches: 5 }),
        'Butterfly Milkweed': () => ({
            stems: 6, branches: 2, reach: 0.137, nodes: 27, radius: 0.029, florets: 20, width: 0.019, length: 0.104,
            habit: habit({ variation: 0.23, root: 0.16, splay: 0.68 }),
        }),
        "Culver's Root": () => ({ stems: 3, radius: 0.008, length: 0.14, width: 0.031, spike: 0.24 }),
        'Nodding Wild Onion': () => ({ length: s.length * 0.72 }),
        'Gray-headed Coneflower': () => ({ length: 0.185, width: 0.115, divided: 3 }),
        'Wild Bergamot': () => ({
            arrangement: 'opposite', nodes: 10, length: 0.115, width: 0.036, shape: 'lance', head: 'bergamot', radius: 0.036, girth: 0.003,
        }),
        'Blue Flag Iris': () => ({ wetland: 'iris' }),
    }
    if (wands.includes(name))
        return { ...s, stems: Math.min(3, s.stems), radius: 0.009, floretRadius: s.floretRadius * 0.64, nodes: 44, length: 0.164, width: 0.006, shape: 'linear' }
    return { ...s, ...changes[name]?.() }
}

/** What sets the species apart, as numbers for the shader. */
function traits(name, s) {
    const [sag, sagMore] = name === 'Butterfly Milkweed' ? [0.012, 0.045] : s.perfoliate ? [0.012, 0.025]
        : name === 'Compass Plant' ? [0.32, 0.05] : [0.04, 0.19]
    return {
        capped: name === 'Virginia Mountain Mint', wand: wands.includes(name), hooded: name === 'Butterfly Milkweed',
        slim: name === "Culver's Root", ringed: name === 'Lanceleaf Coreopsis', reddens: name === 'Foxglove Beardtongue',
        // Plants that die back to a bulb or rhizome below the ground, and leave no litter. In
        // winter, ProcThreeTree doesn't draw even the bulb of the onion.
        bulb: ["Dutchman's Breeches", 'Spring Beauty', 'Trout Lily', 'Nodding Wild Onion'].includes(name),
        earlyFoot: name === 'Rattlesnake Master' ? 2.55 : 0, sag, sagMore,
        // Their leaves show the picture of a leaf in the plant's texture.
        pictured: pictured.includes(name),
        podded: { 'Butterfly Milkweed': 1, 'Swamp Milkweed': 1, 'Whorled Milkweed': 1, 'Common Milkweed': 2 }[name] ?? 0,
    }
}

const composites = ['Lanceleaf Coreopsis', 'Smooth Aster', 'Compass Plant', 'Sweet Black-eyed Susan', 'Cup Plant', 'Oxeye Sunflower',
    'Tall Coreopsis', 'Sky-blue Aster']
const sprays = ['Stiff Goldenrod', 'Showy Goldenrod', 'Canada Goldenrod', 'Missouri Ironweed', 'Boneset', 'Ohio Goldenrod']

/**
 * The colours of petals and of the middle of flowers that differ from the usual ones, see
 * `DayColours` in `procgena_flora::plan`. The usual ones are those of the recipe for open
 * flowers, that of the leaves for buds, and that of dead stems for seed.
 */
function dayColours(name, s) {
    const composite = composites.includes(name)
    const plume = { panicle: '#cf913e', fountain: '#dbbc83' }[s.tuft]
    const own = {
        'Spotted Joe Pye Weed': '#c27da8', 'Foxglove Beardtongue': '#ffffff', 'Common Milkweed': '#ff80b3', 'Prairie Dock': '#ffce16',
        'Butterfly Milkweed': [s.core, 0.34], 'Nodding Wild Onion': ['#fff4ea', 0.68],
        'Rattlesnake Master': '#f5f1dc',
    }[name]
    const seed = name === 'Prairie Dock' ? '#45372b' : s.head === 'brush' ? '#d8be94' : plume
    return {
        bud: { petal: plume ?? (name === 'Prairie Dock' ? '#ffce16' : undefined) },
        open: {
            petal: own ?? plume,
            core: name === 'Prairie Dock' ? s.tips : undefined,
        },
        unripe: name === 'Gray-headed Coneflower' ? '#979c7c' : undefined,
        // Pods of irises keep the colour of the recipe.
        seed: {
            petal: s.wetland === 'iris' ? [unused, 0] : sprays.includes(name) ? '#d6be98' : composite && s.head === 'ray' ? '#eadcbe' : seed,
            core: composite ? '#563d29' : undefined,
        },
        winter: { petal: s.wetland === 'iris' ? [unused, 0] : seed, core: composite ? '#563d29' : undefined },
        lodged: s.tuft && '#ddcba8',
    }
}

function dated(name, s) {
    const recipe = measured(name, s)
    const plan = herb(name, recipe, true)
    const { numbers, blades, space } = plan.layout
    for (const [key, value] of Object.entries(traits(name, recipe))) numbers[key] = +value
    if (name === 'Prairie Dock') blades.basal = { rows: 24, cols: 8, shape: 0.58, flare: -1.28, ripple: 0.073, serration: 0.06 }
    if (name === 'Lanceleaf Coreopsis') blades.basal = { shape: 0.58 }

    // Old stems with the scales of new buds, and the leaves of some plants around their foot.
    const old = all(s.tuft ? times(176, blade(blades.stub)) : times(14, twig), times(17, blade(blades.scale)))
    const crown = all(old, times(18, blade(plain)), when(name === 'Prairie Dock', times(11, all(tube(5), blade(blades.basal)))))
    space.pieces[0] += crown.pieces
    space.vertices[0] += crown.vertices
    return { ...plan, leafPicture: pictured.includes(name) || undefined, day: dayColours(name, recipe) }
}

/** Plans for the days of the year, by species. */
export const seasonalHerbs = (cover) =>
    Object.fromEntries([...species, ...others].map((name) => [name, dated(name, cover[name])]))
