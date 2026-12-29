// Turns ProcThreeTree's plans for field plants (src/plants/wild-plans.js) into data, in the
// format that `procgena_flora::plan` documents. Leaves and flower heads keep their fields.
// Each flower becomes three lists of parts: open, closed and gone to seed.
import { flowers, heads, shades, TAU, turn } from './plan-parts.mjs'

const round = (x) => +x.toFixed(5)
// Angles add up over many copies.
const angle = (x) => +x.toFixed(8)
const pick = (from, keys) =>
    Object.fromEntries(keys.filter((key) => from[key] !== undefined).map((key) => [key, from[key]]))
/** Checks that `from` has no other fields, so that none is lost without notice. */
function only(from, keys, where) {
    for (const key of Object.keys(from))
        if (!keys.includes(key)) throw Error(`Unknown field ${key} in ${where}`)
}

const sheetKeys = ['w', 'shape', 'rows', 'cols', 'fold', 'lobes', 'depth', 'sweep', 'teeth', 'panel', 'ripple',
    'edge', 'thick', 'notch', 'fringe', 'outline', 'rings', 'cup', 'nerve', 'palmate', 'width', 'wave', 'shade']
const leafKeys = ['petiole', 'uneven', 'stand', 'scatter', 'arch', 'girth', 'stalkColour', 'len', 'pitch', 'stir',
    'droop', 'roll', 'colour', 'stalk', 'fan', 'leaflet', 'pairs', 'rank', 'ternate', 'start', 'angle', 'even',
    'branch', 'inner']
const headKeys = ['n', 'arms', 'len', 'reach', 'girth', 'rise', 'budRise', 'tilt', 'from', 'whorl', 'even', 'oneSided',
    'buds', 'closed', 'taper', 'shrink', 'nod', 'face', 'crook', 'lean', 'colour', 'stalk', 'stagger', 'depth', 'lift',
    'dome', 'cluster', 'bulge', 'low', 'pack', 'loose', 'sag', 'up', 'hub', 'open', 'flat', 'radiate', 'radiateWidth',
    'stir', 'fall', 'bare', 'bract']
const planKeys = ['girdle', 'stems', 'stature', 'uneven', 'girth', 'fine', 'root', 'splay', 'bow', 'curl', 'wave',
    'creep', 'arch', 'steps', 'sides', 'sterile', 'stemColour']

/** Data for all plans. `outlines` are ProcThreeTree's named leaf outlines. */
export function planData(wildPlans, outlines, leafPictures) {
    const unused = new Set([...Object.keys(shades), ...Object.keys(heads), ...Object.keys(flowers)])
    const convert = (name, plan) => planOf(name, plan, outlines, unused, leafPictures.has(name))
    const plans = Object.fromEntries(Object.entries(wildPlans).map(([name, plan]) => [name, convert(name, plan)]))
    if (unused.size) throw Error('Data for code that no plan has: ' + [...unused].join(', '))
    return plans
}

function planOf(name, plan, outlines, unused, leafPicture) {
    // Data that stands in for code, by its place in the plan.
    const take = (table, key) => {
        if (!table[key]) throw Error('No data for the code of ' + key)
        unused.delete(key)
        return table[key]
    }

    function sheet(from, place) {
        const out = pick(from, sheetKeys)
        if (typeof out.outline === 'string') out.outline = outlines[out.outline]
        if (out.outline) out.outline = out.outline.map((point) => point.map(round))
        if (out.shade) out.shade = take(shades, `${name}:${place}`)
        return out
    }
    function leaf(from, place) {
        only(from, [...leafKeys, ...sheetKeys], `${name}:${place}`)
        const out = { ...pick(from, leafKeys), ...sheet(from, place) }
        if (from.leaflet) out.leaflet = leaf(from.leaflet, place + '.leaflet')
        return out
    }

    // A ring of petals or sepals. Closed ones stand upright and are narrower.
    function ring(spec, place, open, rise, defaults = {}) {
        only(spec, [...sheetKeys, 'n', 'len', 'e0', 'e1', 'from', 'shift', 'stir', 'ragged', 'colour', 'roll', 'r', 'half'],
            `${name}:${place}`)
        const e0 = spec.e0 ?? 0.35, e1 = spec.e1 ?? 0.1
        const { edge, ...flat } = sheet({ panel: 1, shape: 'obovate', rows: 6, cols: 4, fold: 0.1, ...defaults, ...spec }, place)
        return {
            kind: 'strip', n: spec.n, angle: angle((((spec.shift ?? 0) + (spec.half ? 0.5 : 0)) * TAU) / spec.n),
            step: angle(TAU / spec.n), at: [spec.from ?? 0.05, 0, rise],
            len: spec.len ?? 1, varyLen: spec.ragged ?? 0.1, sheet: { ...flat, w: round(spec.w * (open ? 1 : 0.7)) },
            pitch: open ? e0 : 1.5, ...(open ? { stir: spec.stir ?? 0.12 } : {}), droop: open ? round(e0 - e1) : -0.25,
            ...(spec.roll ? { roll: spec.roll } : {}),
            colour: spec.colour ? { of: spec.colour, fades: true } : 'petal', varyTint: 0.22,
        }
    }
    const lathe = (rows, colour, sides, rise, more = {}) =>
        ({ kind: 'lathe', at: [0, 0, rise], profile: rows, colour, sides, ...more })
    const ball = (rise, w, len, colour, sides, rows) =>
        ({ kind: 'ball', at: [0, 0, rise], w, len: round(len), colour, sides, rows })

    function flower(f) {
        only(f, ['r', 'draw', 'calyx', 'tube', 'tubeColour', 'tubeShade', 'sides', 'petals', 'button', 'disc', 'discRows',
            'pile', 'stamens', 'pistil', 'bud', 'fruit'], name + ':flower')
        const calyx = (open) => {
            const c = f.calyx, parts = []
            let rise = 0
            if (!c) return [parts, rise]
            if (c.rows) {
                const shade = c.shade ? take(shades, name + ':flower.calyx') : undefined
                parts.push(lathe(c.rows, c.colour ?? 'stem', c.sides ?? 7, 0, { panel: c.panel ?? 0, shade }))
                rise = c.rows.at(-1)[0]
                // ProcThreeTree can't draw the teeth of a calyx with a cup. They only use up
                // random numbers.
                if (c.n) parts.push({ kind: 'skip', n: c.n * (open ? 3 : 2), colour: 'stem' })
            } else {
                const { colour, ...spec } = c
                const part = ring({ half: true, ...spec }, 'flower.calyx', open, rise, { shape: 'tepal', rows: 3, cols: 2, panel: 0 })
                parts.push({ ...part, colour: { of: colour ?? 'stem', fades: true } })
            }
            return [parts, rise]
        }

        // Open: the calyx, a tube, rings of petals, then the middle of the flower.
        const [open, cup] = calyx(true)
        let rise = cup
        if (f.draw) open.unshift(...take(flowers, name))
        if (f.tube) {
            const shade = f.tubeShade ? take(shades, name + ':flower.tube') : undefined
            open.push(lathe(f.tube, f.tubeColour ?? 'petal', f.sides ?? 8, rise, { shade }))
            rise += f.tube.at(-1)[0]
        }
        for (const [k, spec] of (f.petals ?? []).entries()) open.push(ring(spec, 'flower.petals.' + k, true, rise))
        if (f.button) open.push(ball(round(rise + f.button[1] * 0.5), f.button[0], f.button[1], f.button[2], 5, 2))
        if (f.disc) {
            const [w, h, colour, n = 26] = f.disc
            const rows = f.discRows ?? [[0, w], [h * 0.55, w * 0.93], [h * 0.9, w * 0.62], [h, w * 0.02]]
            open.push(lathe(rows.map((row) => row.map(round)), colour, 12, round(rise + 0.02),
                { panel: 3, shade: [{ ramp: [0.72, 0.4, 0, 0] }] }))
            // Florets in a spiral over the dome.
            const flat = 0.8 * 0.95 ** 2
            if (n) open.push({
                kind: 'ball', n, frame: 'around', step: angle(turn), spread: { disc: { offset: 0.5, flat: round(flat) } },
                at: [[0, 0, round(0.95 * w), 0], 0, [round(rise + 0.02), 0, 0, h]], w: round((0.95 * w) / Math.sqrt(n)),
                len: round(w * (f.pile ?? 0.13)), colour, sides: 4, rows: 2, varyTint: [0.85, 1.3],
            })
        }
        if (f.stamens) {
            const { n, len, spread = 0.35, colour = '#e9e7b0', anther = '#f1c232', fat = 0.035, thin = 0.012, long = 1.5, ring } = f.stamens
            only(f.stamens, ['n', 'len', 'spread', 'colour', 'anther', 'fat', 'thin', 'long', 'ring'], name + ':flower.stamens')
            const wide = (x) => ring ? round(x) : [0, 0, round(x), 0]
            const places = {
                n, frame: 'around', step: angle(turn), spread: { disc: { offset: 0.6, flat: 0 } }, at: [0, 0, rise],
                lift: ring ? round(0.75 * len) : [len, 0, round(-0.25 * len), 0], varyLift: 0.2,
            }
            open.push({ ...places, kind: 'tube', points: [[wide(0.05), 0, 0], [wide(spread), 0, 0]],
                radii: [thin, round(0.7 * thin)], colour, sides: 3, rows: 1 })
            open.push({ ...places, kind: 'ball', again: true, at: [wide(spread), 0, rise], w: fat, len: round(fat * long),
                colour: anther, sides: 4, rows: 2 })
        }
        if (f.pistil) open.push(ball(round(rise + f.pistil[1] * 0.5), f.pistil[0], f.pistil[1] * 0.6, f.pistil[2], 7, 4))

        // Closed: the calyx around a pointed bud.
        const [closed, foot] = calyx(false)
        const [w, h, colour = 'bud'] = f.bud ?? [0.22, 0.42]
        closed.push(lathe([[0, w * 0.5], [h, w], [1.3 * h, w * 0.8], [2 * h, 0.02]].map((row) => row.map(round)), colour, 7, foot,
            { shade: [{ colour: 'stem', ramp: [0.7, -1.6, 0, 0] }] }))

        // Gone to seed: the calyx, with a fruit if nothing hides it.
        const [seed] = calyx(true)
        if (!f.calyx?.rows) seed.push(ball(0.12, f.fruit?.[0] ?? 0.22, f.fruit?.[1] ?? 0.24, f.fruit?.[2] ?? 'stem', 7, 4))
        return { r: f.r, open, closed, seed }
    }

    function head(h, place) {
        const { type, zoom, draw, bracts, rays, ...rest } = h
        if (draw) {
            only(rest, [], `${name}:${place}`)
            return take(heads, `${name}:${place}`)
        }
        only(rest, headKeys, `${name}:${place}`)
        const out = { type, ...rest }
        if (rays === false) out.stalkless = true
        else if (rays) out.arms = rays
        if (h.bract) out.bract = leaf(h.bract, place + '.bract')
        if (bracts) {
            const shape = type === 'double' ? { shape: 'linear', rows: 3, cols: 1 } : { shape: 'lance', rows: 4, cols: 2 }
            const part = ring(bracts, place + '.bracts', true, 0, { panel: 0, ...shape })
            if (!bracts.colour) part.colour = { of: 'leaf', fades: true }
            out.bracts = { r: bracts.r, open: [part] }
        }
        return out
    }

    // The plan itself.
    const { basal, leaves, branches, head: top, armHead, flower: bloom, ...habit } = plan
    only(habit, planKeys, name)
    const out = { ...habit }
    if (leafPicture) out.leafPicture = true
    if (basal) out.basal = [basal].flat().map((set, k) =>
        ({ ...set, leaf: leaf(set.leaf, Array.isArray(basal) ? `basal.${k}.leaf` : 'basal.leaf') }))
    if (leaves?.length) out.leaves = leaves.map((rank, k) => ({ ...rank, leaf: leaf(rank.leaf, `leaves.${k}.leaf`) }))
    if (branches) out.branches = branches
    if (top) out.head = head(top, 'head')
    if (armHead) out.armHead = head(armHead, 'armHead')
    if (bloom) out.flower = flower(bloom)
    return out
}
