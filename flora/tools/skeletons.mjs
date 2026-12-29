// Records the branches that ProcThreeTree grows for each tree and shrub, for the
// `skeletons_match_treegen` test in `procgena_gpu`.
//
//     node flora/tools/skeletons.mjs <ProcThreeTree checkout> <empty folder>
//
// Writes one `<species>.f32` file for each species: little-endian 32-bit floats, eight for
// each branch. They are its level (0 is the trunk), its base, the direction of its first
// segment and its length along the bark.
import { registerHooks } from 'node:module'
import { resolve } from 'node:path'
import { pathToFileURL } from 'node:url'
import { writeFileSync } from 'node:fs'

const source = pathToFileURL(resolve(process.argv[2] ?? '../ProcThreeTree') + '/')
const out = pathToFileURL(resolve(process.argv[3]) + '/')

// `grow` keeps its branches private, so record each one where it is stored.
const stored = 'paths.set(axisPoints, id)'
registerHooks({
    load(url, context, next) {
        const loaded = next(url, context)
        if (!url.endsWith('/src/grow.js')) return loaded
        const text = loaded.source.toString()
        if (text.split(stored).length !== 2) throw Error('Expected one ' + stored + ' in grow.js')
        return { ...loaded, source: text.replace(stored, stored + '\n    globalThis.recordLimb(axisPoints, level)') }
    },
})

let limbs = []
globalThis.recordLimb = (points, level) => {
    const span = points[0].distanceTo(points[1]) || 1
    let length = 0
    for (let i = 1; i < points.length; i++) length += points[i].distanceTo(points[i - 1])
    limbs.push(level, ...points[0], ...points[1].clone().sub(points[0]).divideScalar(span), length)
}

const { speciesCatalog } = await import(new URL('src/catalog.js', source))
const { rules } = await import(new URL('src/rules.js', source))
const { grow } = await import(new URL('src/grow.js', source))
for (const { name } of speciesCatalog) {
    const settings = rules({ species: name })
    if (settings.asset || settings.planes) continue
    limbs = []
    // Leaf cards would replace the smallest branches.
    grow({ species: name, detail: 'balanced', ...('branchCards' in settings && { branchCards: 'off' }) })
    writeFileSync(new URL(encodeURIComponent(name) + '.f32', out), Float32Array.from(limbs))
}
