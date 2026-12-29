// Records the wood that ProcThreeTree draws for some trees and shrubs, for the
// `wood_matches_treegen` test in `procgena_gpu`.
//
//     node flora/tools/wood.mjs <ProcThreeTree checkout> <empty folder> [settings] <species>...
//
// The settings are a JSON object such as '{"cutHeight": 2}' that applies to every plant.
//
// Writes one `<species>.f32` file for each species, grown without leaves: little-endian
// 32-bit floats, nine for each vertex. They are its position, its normal and its colour. The
// settings go into `settings.json`.
import { resolve } from 'node:path'
import { pathToFileURL } from 'node:url'
import { writeFileSync } from 'node:fs'

const [checkout, folder, ...names] = process.argv.slice(2)
const source = pathToFileURL(resolve(checkout) + '/')
const out = pathToFileURL(resolve(folder) + '/')
const settings = names[0]?.startsWith('{') ? JSON.parse(names.shift()) : {}
writeFileSync(new URL('settings.json', out), JSON.stringify(settings))
const { grow } = await import(new URL('src/grow.js', source))
for (const species of names) {
    const { wood } = grow({ species, detail: 'balanced', density: 0, ...settings })
    const parts = ['position', 'normal', 'color'].map((name) => wood.attributes[name].array)
    // Some vertices belong to no triangle.
    const used = [...new Set(wood.index.array)]
    const data = new Float32Array(used.length * 9)
    used.forEach((v, i) =>
        parts.forEach((array, part) => data.set(array.subarray(3 * v, 3 * v + 3), 9 * i + 3 * part)))
    writeFileSync(new URL(encodeURIComponent(species) + '.f32', out), data)
}
