// What the plan files of single layouts share, with `grass` for tufted grasses. A layout is a way
// to build a plant that has a shader of its own, `flora_plan_<kind>.wesl` in `procgena_gpu`.
// `Layout` in `procgena_flora::plan` explains the format.

/** The space for one surface of `rows` by `cols` squares. */
export const grid = (rows, cols) => ({ pieces: 1, vertices: 6 * rows * cols })
export const tube = (sides = 6) => grid(1, sides)
export const bead = (sides = 7, rows = 4) => grid(rows, sides)
/** The space for a blade of this shape. */
export const blade = ({ rows = 8, cols = 4 }) => grid(rows, cols)
/** The space for a leaf of `flora_plan_compass.wesl`. */
export const compass = grid(20, 4)
export const nothing ={ pieces: 0, vertices: 0 }

/** All of these together. */
export const all = (...parts) => parts.reduce((a, b) =>
    ({ pieces: a.pieces + b.pieces, vertices: a.vertices + b.vertices }), nothing)
/** This many times the same. */
export const times = (n, { pieces, vertices }) => ({ pieces: n * pieces, vertices: n * vertices })
/** Room for whichever of these a plant has. */
export const either = (...parts) => ({
    pieces: Math.max(...parts.map((part) => part.pieces)), vertices: Math.max(...parts.map((part) => part.vertices)),
})
/** `part` if the plant has it. */
export const when = (has, part) => (has ? part : nothing)

const round = (x) => +x.toFixed(9)

/**
 * A plan with a layout.
 *
 * `s` is the plant's recipe in ProcThreeTree. `numbers`, `blades`, `colours` and `tables` are
 * for the shader; it also gets the lengths of the recipe. `plant` is the space that every plant
 * needs, and `stem` what each stem adds. `fading`, `crowd` and `core` are those of the plan, and
 * `tuft` that of the layout.
 */
export function layout(kind, s, { numbers = {}, blades = {}, colours = {}, tables = {}, drift = 0, plant = nothing, stem, tuft, measured, cactus, stretched, young, metres, ...plan }) {
    const lengths = ['bladeLength', 'bladeWidth', 'stature', 'count', 'size'].filter((name) => name in s)
    const values = { ...Object.fromEntries(lengths.map((name) => [name, s[name]])), ...numbers }
    for (const [name, value] of Object.entries(values)) {
        if (!Number.isFinite(+value)) throw Error(`${name} of ${kind} is ${value}`)
        values[name] = round(+value)
    }
    for (const [name, table] of Object.entries(tables)) {
        if (!table.every(Number.isFinite)) throw Error(`${name} of ${kind} is ${table}`)
        tables[name] = table.map(round)
    }
    const pair = (field) => [plant[field], stem[field]].map(Math.ceil)
    return {
        stems: s.stems, core: s.core, ...plan,
        layout: { kind, numbers: values, blades, colours, ...(Object.keys(tables).length ? { tables } : {}), drift, tuft, measured, cactus, stretched, young, metres, space: { pieces: pair('pieces'), vertices: pair('vertices') } },
    }
}

/**
 * The plan of a herb that is drawn at any size and then scaled, see `Layout::measured` in
 * `procgena_flora::plan`. `s` is the recipe of the plant in src/nature/catalog.js of
 * ProcThreeTree, and `form` the number that the shader has for it. `limbs` is how many leaves
 * and stalks bend on their own, and `plant` the space for everything. `more` can hold `tables`
 * and `colours`.
 */
export function herb(kind, s, form, limbs, plant, more = {}) {
    return layout(kind, { stems: limbs }, {
        measured: true, numbers: { form, count: s.count, width: s.width }, plant, stem: nothing, ...more,
    })
}

/** The space for a flat ribbon through this many points. */
export const strip = (points) => grid(points - 1, 1)

/**
 * The plan of a tufted grass. `head` is the space for a flower stem with its leaves, and
 * `stem` that for a leaf. `lush` holds how many more leaves and flower stems the lush variant
 * has, and `seeded` how many more flower stems the one in seed has. `rounded` is for numbers that
 * are rounded to the nearest instead of up. `shoots` is for grasses with leafy stems: their
 * number, how many times as many the lush variant has, and the space for each. The shader also
 * gets `tall`, the height of the species in metres.
 */
export function grass(kind, s, { numbers, head, lush, seeded, rounded, shoots, ...more }) {
    return layout(kind, s, {
        ...more,
        stems: s.count,
        numbers: { rise: s.rise, arch: s.arch, panicle: s.panicle, tall: s.height, ...numbers },
        tuft: { heads: s.heads, lush, seeded, rounded, shoots, short: 0.58, pieces: Math.ceil(head.pieces), vertices: Math.ceil(head.vertices) },
    })
}

// Words of the plant's own record, which come before those of the layout.
const header = 42

/**
 * WESL constants for the place of every number, blade, colour and table of the layouts in
 * `plans`: the text of one file for each kind.
 */
export function layoutConstants(plans) {
    const kinds = {}
    for (const [species, { layout }] of Object.entries(plans)) {
        if (!layout) continue
        const names = ['numbers', 'blades', 'colours'].map((group) => Object.keys(layout[group]).sort())
        const tables = Object.entries(layout.tables ?? {}).map(([name, table]) => [name, table.length])
        names.push(tables.sort(([a], [b]) => (a < b ? -1 : 1)))
        const every = [...names.slice(0, 3).flat(), ...tables.map(([name]) => name)]
        const twice = every.find((name, i) => every.indexOf(name) !== i)
        if (twice) throw Error(`${layout.kind} has two values called ${twice}`)
        const known = (kinds[layout.kind] ??= names)
        if (JSON.stringify(known) !== JSON.stringify(names)) throw Error(species + ' has other values than its kind')
    }
    return Object.fromEntries(Object.entries(kinds).map(([kind, [numbers, blades, colours, tables]]) => {
        let at = header
        const last = tables.length ? 'colours and the tables' : 'colours'
        let text = `// Generated by flora/tools/extract.mjs. Where the plan of a plant holds the numbers, the\n`
            + `// blades and the ${last} of the layout \`${kind}\`. flora/tools/plan-${kind}.mjs has their values.\n`
        const line = (name, words) => {
            text += `const ${name.replace(/([A-Z])/g, '_$1').toUpperCase()}=${at}u;\n`
            at += words
        }
        for (const name of numbers) line(name, 1)
        for (const name of blades) line(name, 1)
        for (const name of colours) line(name, 3)
        for (const [name, length] of tables) line(name, length)
        return [kind, text]
    }))
}
