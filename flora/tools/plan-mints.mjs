// Plans for the mint family, which ProcThreeTree draws with code of its own in
// src/plants/countries/uk-mints.js. The numbers and the conditions are those of its `draw`
// function. `procgena_flora::plan` explains the format.
const { PI, cos, sin } = Math
const round = (x) => +x.toFixed(6)

const pale = '#fffbf1'
const bead = (at, w, len, colour, sides, rows, more = {}) =>
    ({ kind: 'bead', frame: 'spun', at, w, len, colour, sides, rows, ...more })
const tube = (at, end, radii, colour, sides, more = {}) =>
    ({ kind: 'tube', frame: 'spun', spread: 'own', points: [at, end], radii, colour, sides, rows: 1, ...more })
const ribbon = (at, len, w, rise, arch, colour, shape, more = {}) =>
    ({ kind: 'ribbon', frame: 'spun', spread: 'own', at, len, w, rise, arch, colour, ribbon: shape, ...more })

/** The plan of a plant in the mint family. `s` is its recipe in ProcThreeTree. */
function mint(s) {
    const is = (...forms) => forms.includes(s.form)
    const basil = is('basil'), selfheal = is('selfheal'), hyssop = is('hyssop'), bugle = is('bugle')
    const betony = is('betony'), sage = is('woodSage'), skullcap = is('skullcap'), balm = is('balm')
    const creeping = selfheal || bugle

    // A floret. Its mouth is `p` above the node, and its parts are placed from there.
    const cup = balm || selfheal ? 0.56 : 0.39
    const over = (out, rise, side = 0) => [round(cup + out), round(side), [round(rise), 1, 0, 0]]
    const calyx = { varyTint: 0.82, colour: 'core' }
    const again = { ...calyx, again: true }
    const foot = [tube([0, 0, 0], over(0, 0), [0.127, 0.18], 'core', 5, calyx)]
    if (skullcap) foot.push(bead(over(-0.12, 0.14), 0.127, 0.067, 'core', 7, 4, { spread: 'own', axis: [1, 0, 0], ...again }))
    if (basil || betony || hyssop)
        foot.push(ribbon([0, 0, 0], basil ? 0.93 : 0.72, basil ? 0.048 : 0.16, [0.09, 1, 0, 0], -0.12, 'core',
            { rows: 4, cols: 2, flare: -1.37, fold: 0.43 }, again))
    const closed = [...foot, bead(over(0, 0), 0.151, 0.31, 'core', 6, 3,
        { spread: 'own', axis: [1, 0, 1], ...again, colour: { of: 'core', mix: 'young', amount: [0.44, 0.44], late: true } })]
    // The calyx stays when the flower has fallen.
    const seed = [...foot, bead(over(0, 0), 0.151, 0.12, { of: 'core', gain: 0.63 }, 6, 3, { spread: 'own', axis: [1, 0, 1] })]

    const ahead = 0.44, up = skullcap ? 0.37 : 0.21
    const throat = (more = 1) => {
        const share = round((skullcap || creeping ? 0.9 : 0.38) * more)
        return { of: 'petal', mix: pale, amount: [share, share] }
    }
    const petal = { panel: 1, shape: 0.41, flare: 0.69, rows: 4, cols: 2, tip: 'petal' }
    const mouth = over(ahead, up)
    const open = [
        ...foot,
        tube(over(0, 0), mouth, [0.126, 0.197], 'petal', 6),
        bead(mouth, 0.195, 0.093, { of: 'petal', gain: 0.49 }, 6, 3, { spread: 'own', axis: [1, 0, 0] }),
    ]
    if (!sage)
        open.push(ribbon(over(ahead - 0.11, up + 0.087), bugle ? 0.2 : 0.53, 0.238, -0.034,
            selfheal || skullcap ? 0.235 : 0.168, 'petal', { ...petal, cols: 4, rows: 6, fold: -0.91 }))
    const broad = bugle || skullcap || sage
    open.push(ribbon(over(ahead - 0.056, up - 0.098), broad ? 0.59 : 0.43, broad ? 0.285 : 0.192, -0.24, -0.035, throat(),
        { ...petal, rows: 6, cols: 4, notch: bugle ? 0.16 : 0, ripple: 0.08, tip: skullcap || selfheal ? throat(0.51) : 'petal' }))
    for (const sign of [-1, 1]) {
        // The side lobes point elsewhere, so the mouth is at an angle to them.
        const lobe = sign * 0.83, reach = cup + ahead
        open.push(ribbon([round(reach * cos(lobe)), round(-reach * sin(lobe)), mouth[2]], 0.31, 0.114, -0.126, 0,
            throat(), petal, { angle: round(lobe) }))
        const aside = (out, turned, rise) => over(ahead + out * cos(turned), up + rise, out * sin(turned))
        if (skullcap)
            for (const d of [0.16, 0.26, 0.36]) {
                const [x, y, z] = aside(d, sign * 0.36, -0.098 - 0.38 * d - 0.022)
                open.push(bead([round(x - 0.056), y, z], 0.034, 0.021, 'petal', 6, 3, { spread: 'own' }))
            }
        if (sage || hyssop || bugle)
            for (const length of [0.7, 1]) {
                const filament = sage ? '#744356' : bugle ? 'petal' : throat()
                const end = aside((bugle ? 0.31 : 0.56) * length, sign * (0.69 - 0.49 * length), (sage ? 0.46 : 0.21) * length)
                open.push(tube(mouth, end, [0.02, 0.014], filament, 3))
                open.push(bead(end, 0.036, 0.053, bugle ? throat() : filament, 4, 2, { spread: 'own', axis: [1, 0, 0] }))
            }
    }

    // The dark middle of a tier, and a bract below each half.
    const collar = []
    if (basil || selfheal || hyssop || betony)
        collar.push(bead([0, 0, 0.37], 0.33, 0.56, 'core', 9, 5, { cone: true }))
    if (selfheal || hyssop || sage || betony)
        collar.push(ribbon([0, 0, 0], 0.68, selfheal ? 0.57 : 0.22, 0.71, -0.14, 'core',
            { rows: 6, shape: selfheal ? 0.33 : 0.67, fold: 0.43 }, { n: 2, step: PI }))

    const leaf = (basal) => ({
        len: s.bladeLength, width: s.bladeWidth,
        petiole: basal && betony ? 0.72 : skullcap || bugle || betony ? 0.07 : 0.23,
        stand: basal ? 0.44 : 0.24, arch: basal ? 0.11 : 0.17,
        scale: betony ? 0.58 : bugle ? 0.73 : 1.15,
        taper: balm || skullcap || basil || selfheal ? 0.58 : 0.78,
        gain: basal ? 0.98 : 1, core: bugle ? (basal ? 0.14 : 0.51) : 0,
        blade: {
            shape: bugle || betony ? 0.43 : 0.62,
            flare: bugle && basal ? 1.04 : balm || sage || hyssop ? -0.95 : -0.36,
            serration: selfheal || basil ? 0.045 : hyssop ? 0.2 : 0.126,
            ripple: balm || sage ? 0.19 : 0.072,
            rows: 18, cols: balm || sage ? 6 : 4,
        },
    })
    const others = hyssop ? 0.28 : 0.15
    const stalked = sage || skullcap
    return {
        stems: s.stems, stature: s.stature, girth: bugle ? 0.012 : selfheal ? 0.008 : sage ? 0.005 : 0.0039, crowd: 1.4,
        fading: {
            amount: 0.48, dry: 0.94, leaf: '#bb9451', petal: '#ddb683', core: '#835329',
            dryStem: { of: 'leaf', mix: 'core', amount: [0.36, 0.36] },
        },
        core: s.core, stem: { of: 'leaf', mix: creeping || basil ? 'core' : '#c6cb85', amount: [0.36, 0.36] },
        tiers: {
            n: s.count, size: s.size, height: round(1 - s.size * (balm ? 2.35 : basil ? 1.7 : 0.95)),
            pairs: betony || bugle ? 2 : creeping ? 4 : 7, gap: betony ? 2 : 0,
            foot: creeping ? 0.54 : betony ? 0.21 : 0.1, reach: creeping ? 0.13 : betony ? 0.33 : 0.52,
            dark: hyssop || selfheal, leaf: leaf(false),
            leafy: basil || skullcap || balm || bugle ? s.count : selfheal ? 1 : 0,
            ...(bugle || betony || selfheal ? { rosette: leaf(true) } : {}),
            runners: creeping, shoots: balm ? 'all' : sage ? 'half' : hyssop || skullcap ? 'first' : 'none',
            collar, side: stalked ? 0 : basil ? 8 : 3, facing: sage ? 'together' : 'across',
            closed: stalked ? [0.93, 0.13] : [basil ? 0.15 : 0.9, others],
            lift: stalked ? [0.23, 0.28] : basil ? [0.19, 0.92] : [0.21, 0.37],
        },
        flower: { r: 1, open, closed, seed },
    }
}

/** Plans for the plants whose code this file stands in for. `cover` holds their recipes. */
export const mints = (cover) => Object.fromEntries(['Wild Basil', 'Selfheal', 'Anise Hyssop', 'Bugle', 'Betony',
    'Wood Sage', 'Common Skullcap', 'Lemon Balm'].map((name) => [name, mint(cover[name])]))
