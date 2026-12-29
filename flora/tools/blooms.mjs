// Records where ProcThreeTree puts the flowers and fruit that `treeFlower` describes, for
// the `blooms_match_treegen` test in `procgena_gpu`.
//
//     node flora/tools/blooms.mjs <ProcThreeTree checkout> <empty folder>
//
// Writes one `<species>.f32` file for each species that has them: little-endian 32-bit
// floats, eight for each head. They are its foot, the direction that it grows in, its
// length and its brightness.
import { registerHooks } from 'node:module'
import { resolve } from 'node:path'
import { pathToFileURL } from 'node:url'
import { writeFileSync } from 'node:fs'

const source = pathToFileURL(resolve(process.argv[2] ?? '../ProcThreeTree') + '/')
const out = pathToFileURL(resolve(process.argv[3]) + '/')

const placed = 'if (blossoms && blossom) color.setScalar(tint * (0.94 + 0.12 * roll))'
const changes = [
    // `grow` keeps its flowers private, so record each one where it is placed.
    [placed, placed + '\n    if (blossoms && blossom) globalThis.recordHead(base, dir, size, color)'],
    // Place solid heads, which only closer detail has. That would also give the trunk more
    // segments than Flora's, and so move the limbs a little.
    ['for (let k = 0; k < (detail ? 1 : 2); k++)\n        blade(start, dir, k ?', 'for (let k = 0; k < 1; k++)\n        blade(start, dir, k ?'],
    ['cluster, detail ? 1.5 * (blossoms.light ?? 1) : 1.5, half', 'cluster, 1.5 * (blossoms.light ?? 1), half'],
]
const caneChanges = [["for (let c = p.detail === 'closeup' ? 1 : 0; c < 2; c++)", 'for (let c = 1; c < 2; c++)']]
registerHooks({
    load(url, context, next) {
        const loaded = next(url, context)
        const edits = url.endsWith('/src/grow.js') ? changes
            : url.endsWith('/src/plants/woody-shoots.js') ? caneChanges : []
        if (!edits.length) return loaded
        let text = loaded.source.toString()
        for (const [from, to] of edits) {
            if (text.split(from).length !== 2) throw Error('Expected one ' + from + ' in ' + url)
            text = text.replace(from, to)
        }
        return { ...loaded, source: text }
    },
})

let heads = []
globalThis.recordHead = (base, dir, size, colour) => heads.push(...base, ...dir, size, colour.r)

const { speciesCatalog } = await import(new URL('src/catalog.js', source))
const { rules } = await import(new URL('src/rules.js', source))
const { treeFlower } = await import(new URL('src/tree-flowers.js', source))
const { grow } = await import(new URL('src/grow.js', source))
for (const { name } of speciesCatalog) {
    const settings = rules({ species: name })
    if (!treeFlower(settings)) continue
    heads = []
    // Leaf cards would replace the smallest branches, and the flowers on them.
    grow({ species: name, detail: 'balanced', ...('branchCards' in settings && { branchCards: 'off' }) })
    writeFileSync(new URL(encodeURIComponent(name) + '.f32', out), Float32Array.from(heads))
}
