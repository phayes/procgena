// Records the wood that ProcThreeTree draws for some trees and shrubs, for the
// `wood_matches_treegen` test in `procgena_gpu`.
//
//     node flora/tools/wood.mjs <ProcThreeTree checkout> <empty folder> <species>...
//
// Writes one `<species>.f32` file for each species, grown without leaves: little-endian
// 32-bit floats, nine for each vertex. They are its position, its normal and its colour.
import { resolve } from 'node:path'
import { pathToFileURL } from 'node:url'
import { writeFileSync } from 'node:fs'

const [checkout, folder, ...names] = process.argv.slice(2)
const source = pathToFileURL(resolve(checkout) + '/')
const out = pathToFileURL(resolve(folder) + '/')
const { grow } = await import(new URL('src/grow.js', source))
for (const species of names) {
    const { wood } = grow({ species, detail: 'balanced', density: 0 })
    const parts = ['position', 'normal', 'color'].map((name) => wood.attributes[name].array)
    const count = wood.attributes.position.count
    const data = new Float32Array(count * 9)
    for (let i = 0; i < count; i++)
        parts.forEach((array, part) => data.set(array.subarray(3 * i, 3 * i + 3), 9 * i + 3 * part))
    writeFileSync(new URL(encodeURIComponent(species) + '.f32', out), data)
}
