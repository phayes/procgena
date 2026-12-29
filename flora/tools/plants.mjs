// Records the plants that ProcThreeTree draws from a plan, for the `plants_match_treegen` test
// in `procgena_gpu`.
//
//     node flora/tools/plants.mjs <ProcThreeTree checkout> <empty folder> [variants] [settings]
//         [species]...
//
// `variants` is a list such as `natural,faded`, or `all`. Without it only `natural` is
// recorded. `settings` holds other settings for every plant, as JSON such as
// `{"seed":7,"spread":0.4}`. Without species, every plant that has a plan is recorded.
//
// Writes the settings to `settings.json`, and one `<species>.<variant>.f32` file for each
// plant: little-endian 32-bit floats. The first is the number of triangles. Eleven follow for
// each vertex: its position, its normal, its colour and its place in the texture.
import { resolve } from 'node:path'
import { pathToFileURL } from 'node:url'
import { readFileSync, writeFileSync } from 'node:fs'

const [checkout, folder, variants = 'natural', settings = '{}', ...names] = process.argv.slice(2)
const source = pathToFileURL(resolve(checkout) + '/')
const out = pathToFileURL(resolve(folder) + '/')
const data = (name) => JSON.parse(
    readFileSync(new URL(`../crates/procgena_flora/data/${name}.json`, import.meta.url)))
const { profiles } = data('profiles')
const { grow } = await import(new URL('src/grow.js', source))

writeFileSync(new URL('settings.json', out), settings)
for (const species of names.length ? names : Object.keys(data('plans'))) {
    const all = profiles[species].catalogue.variants
    for (const variant of variants === 'all' ? all : variants.split(',')) {
        if (!all.includes(variant)) continue
        const { foliage } = grow({ ...JSON.parse(settings), species, variant, detail: 'closeup' })
        const parts = ['position', 'normal', 'color', 'uv'].map((name) => foliage.attributes[name])
        const count = parts[0].count
        const values = new Float32Array(1 + count * 11)
        values[0] = (foliage.index?.count ?? count) / 3
        let at = 1
        for (let i = 0; i < count; i++)
            for (const { array, itemSize } of parts)
                for (let k = 0; k < itemSize; k++) values[at++] = array[i * itemSize + k]
        writeFileSync(new URL(encodeURIComponent(`${species}.${variant}`) + '.f32', out), values)
    }
}
