// Plans for the grasses of src/plants/meadow.js of ProcThreeTree: a tuft of leaves, or leafy
// shoots, and heads of seed. `flora_plan_sward.wesl` and `flora_plan_seeds.wesl` draw them.
import { all, bead, blade, either, grass, nothing, strip, times, tube, when } from './plan-layout.mjs'

// The order is that of the constants in the shader. Forms that aren't here only differ in their
// numbers, and count as the first.
const forms = ['plain', 'silk', 'forked', 'brush', 'spike', 'bluestem', 'matRush']
const heads = ['simple', 'branched', 'cylinder', 'burr']
const outlines = ['cone', 'spindle', 'even']
const spikelets = ['flat', 'scales', 'pressed', 'solid']
const unused = '#000000'

/** The kind of head, and the space for it, without the stem. */
function simpleHead(form) {
    const plume = form === 'brush'
    if (form === 'matRush') return times(7, all(tube(4), times(8, tube(5))))
    if (form === 'bluestem') return times(6, all(tube(4), times(9, tube(3))))
    if (plume || form === 'spike') return times(plume ? 112 : 39, times(plume ? 2 : 1, tube(3)))
    if (form === 'forked') return times(6, all(tube(3), times(5, all(tube(4), times(2, tube(3))))))
    return times(form === 'silk' ? 14 : 9, all(tube(3), times(5, tube(3))))
}
function spikelet(o) {
    const body = o.scales ? times(2 * o.scales, strip(3))
        : o.solid ? times(o.grains > 3 ? 1 : 2, tube(3)) : strip(3)
    return all(body, times(o.hairs ?? 0, strip(2)), times(o.awns ?? 0, strip(3)))
}
function seedSpace(o) {
    if (o.burr) return all(tube(4), bead(5, 3), times(o.burr, strip(3)))
    if (o.cylinder) return all(times(7, tube(7)), times(o.rows, all(strip(3), times(o.bristles, strip(2)))))
    return all(times(6, tube(3)), times(o.nodes * (o.whorl ?? 1),
        all(strip(4), times(o.grains, all(strip(3), spikelet(o))))))
}

/** Numbers for the head of seed `o`, which is empty for the grasses with a simple one. */
function headNumbers(o, s) {
    const [lowest, highest] = o.tall ?? [0.77, 1]
    const pair = (name) => o[name] ?? [0, 0]
    const body = o.scales ? 'scales' : o.solid ? (o.grains > 3 ? 'pressed' : 'solid') : 'flat'
    return {
        headLength: o.length ?? s.panicle, lowest, highest, lean: o.lean ?? 1, sweep: o.sweep ?? 0, nod: o.nod ?? 0,
        first: o.first ?? 0, last: o.last ?? 1, nodes: o.nodes ?? 0, whorl: o.whorl ?? 1,
        reach: o.reach ?? 0, taper: o.taper ?? 0.5, open: o.open ?? 0, close: o.close ?? o.open ?? 0,
        sag: o.sag ?? 0, oneSided: o.oneSided ?? 0, outline: outlines.indexOf(o.shape ?? 'cone'),
        alternate: o.alternate ?? 0, bends: o.bends ?? 3,
        grains: o.grains ?? 0, from: o.from ?? 0.3, twig: o.twig ?? 0, ranks: o.ranks ?? 0, comb: o.comb ?? 0,
        hang: o.hang ?? 0, loose: o.loose ?? 0.2,
        body: spikelets.indexOf(body), spikeLength: pair('spikelet')[0], spikeWidth: pair('spikelet')[1],
        scales: o.scales ?? 0, heart: o.heart ?? 0,
        awns: o.awns ?? 0, awnLength: pair('awn')[0], awnWidth: pair('awn')[1], knee: o.knee ?? 0,
        flare: o.flare ?? 0.1, stream: o.stream ?? 0, awnTinted: o.awnColour ? 1 : 0,
        hairs: o.hairs ?? 0, hairLength: pair('hair')[0], hairWidth: pair('hair')[1],
        burr: o.burr ?? 0, cylinder: o.cylinder ?? 0, rows: o.rows ?? 0, scale: o.scale ?? 0, stout: o.stout ?? 0,
        bristles: o.bristles ?? 0, bristleLength: pair('bristle')[0], bristleWidth: pair('bristle')[1], coreLight: o.core ?? 0,
        pale: o.pale ?? 0, dark: o.dark ?? 0, glow: o.glow ?? 0, green: o.green ?? 0,
        line: o.line ?? 0.0005, stemLeaves: o.leaves ?? 0,
    }
}

/** Numbers for the leafy shoots `o`, which are missing on most grasses. */
function shootNumbers(o) {
    const [leafLength, leafWidth, leafDroop] = o.leaf ?? [0, 0, 0]
    const [shortest, longest] = o.tall ?? [0, 0]
    return {
        shoots: o.shoots ?? 0, runner: o.runner ?? 0, ropes: o.ropes ?? 0.9 * (o.stem ?? 0), group: o.tuft ?? 0,
        shortest, longest, tilt: o.tilt ?? 0, shootRoot: o.root ?? 0.3, shootGirth: o.stem ?? 0,
        shootLeaves: o.leaves ?? 0, leafFrom: o.from ?? 0, fanned: o.fan ?? 0, leafLength, leafWidth, leafDroop,
        leafAngle: o.angle ?? 0, withered: o.old ?? 0.3, light: o.light ?? 1,
    }
}

function sward(s, o, shoots, tussock) {
    const { form } = s
    const stiff = form === 'fine' || form === 'spike'
    const carpet = form === 'carpet'
    const size = s.size * (tussock.size ?? 1)
    const usual = { fold: 0.34, shape: 0.42, flare: -0.65, cols: 2 }
    const leaf = {
        ...usual, rows: stiff || carpet || (o && size * s.height < 0.0075) ? 8 : 12, ripple: stiff ? 0.035 : 0.112,
        fold: form === 'spike' ? 0.87 : 0.34,
    }
    const stemLeaf = { ...usual, rows: 7 }
    const has = shoots ?? { leaf: [0, 0, 0] }
    const shootLeaf = {
        rows: has.leaf[0] > 0.3 ? 9 : 7, cols: has.margin ? 4 : 2, fold: 0.3, shape: has.shape ?? 0.42, flare: -0.7,
        ripple: has.wave ?? 0.06, ...(has.margin && { margin: { of: has.margin, gain: 1.25 } }),
    }
    const kind = !o ? 'simple' : o.burr ? 'burr' : o.cylinder ? 'cylinder' : 'branched'
    const share = shoots ? (shoots.tufted ?? 0) : 1

    return grass('sward', {
        ...s, count: s.count * (tussock.count ?? 1) * (carpet ? 1.65 : 1) * share, heads: s.heads * (o?.heads ?? 1),
    }, {
        drift: 0.3, stretched: true, fading: { amount: 0, dry: 0.84, petalShare: 0.62 / 0.84, leaf: '#bea061', petal: '#bea061', core: '#bea061' },
        lush: [1.28, 0.34], seeded: 1.65,
        shoots: { count: has.shoots ?? 0, lush: 1.2, ...all(times(5, tube(5)), times(has.leaves ?? 0, blade(shootLeaf))) },
        numbers: {
            form: Math.max(0, forms.indexOf(form)), stiff, carpet, head: heads.indexOf(kind),
            size, rise: s.rise * (tussock.rise ?? 1), arch: s.arch * (tussock.arch ?? 1), root: tussock.root ?? 1,
            low: tussock.low ?? 5, upright: tussock.upright ?? (stiff ? 0.69 : 0.96),
            push: tussock.push ?? (o ? 0 : form === 'silk' ? 0.156 : form === 'spike' ? 0.05 : 0),
            tinted: s.habit === 'flameBlade', stemLeafWidth: 0.62 * s.size,
            ...headNumbers(o ?? {}, s), ...shootNumbers(shoots ?? {}),
        },
        blades: { leaf, stemLeaf, shootLeaf },
        colours: { straw: '#bea061', cream: '#fff8e8', bloom: '#ffefd8', awn: o?.awnColour ?? unused },
        plant: all(when(carpet, times(90, tube(4))), when(has.runner, times(63, tube(4)))),
        stem: blade(leaf),
        head: o ? all(times(3, tube(3)), times(o.leaves ?? 0, blade(stemLeaf)), seedSpace(o))
            : all(times(2, tube(5)), simpleHead(form)),
    })
}

/**
 * Plans for the grasses called `names`. `profile` turns a recipe into its measurements, and
 * `heads`, `shoots` and `tussocks` are the tables of src/plants/seed-heads.js.
 */
export const swards = (names, profile, heads, shoots, tussocks) => (cover) => Object.fromEntries(names.map((name) =>
    [name, sward(profile(cover[name]), heads[name], shoots[name], tussocks[name] ?? {})]))
