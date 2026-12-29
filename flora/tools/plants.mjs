// Records the plants that ProcThreeTree draws from a plan, for the `plants_match_treegen` test
// in `procgena_gpu`.
//
//     node flora/tools/plants.mjs <ProcThreeTree checkout> <empty folder> [variants] [settings]
//         [species]...
//
// `variants` is a list such as `natural,faded`, or `all`. Without it only `natural` is
// recorded. A variant can have a day of the year after it, as in `natural@215`, or `@bloom` for
// the day on which each plant has most flowers, or `@year` for that day and others through the
// year. Plants without a calendar are then left out.
// `settings` holds other settings for every plant, as JSON such as `{"seed":7,"spread":0.4}`.
// Without species, every plant that has a plan is recorded.
//
// Writes the settings to `settings.json`, and one `<species>.<variant>.f32` or
// `<species>.<variant>@<day>.f32` file for each plant: little-endian 32-bit floats. The first
// is the number of triangles. Eleven follow for each vertex: its position, its normal, its
// colour and its place in the texture.
import { resolve } from 'node:path'
import { pathToFileURL } from 'node:url'
import { readFileSync, writeFileSync } from 'node:fs'

const [checkout, folder, variants = 'natural', settings = '{}', ...names] = process.argv.slice(2)
const source = pathToFileURL(resolve(checkout) + '/')
const out = pathToFileURL(resolve(folder) + '/')
const data = (name) => JSON.parse(
    readFileSync(new URL(`../crates/procgena_flora/data/${name}.json`, import.meta.url)))
const { profiles } = data('profiles')
const calendar = data('calendar')
const plans = data('plans')
const seasonal = data('seasonal-plans')
const { grow } = await import(new URL('src/grow.js', source))

// The days of `@year`. Plants with a plan of their own for the days of the year change more often.
const fewDays = [20, 95, 125, 155, 185, 215, 245, 275]
const manyDays = [20, 75, 95]
for (let day = 110; day <= 350; day += 15) manyDays.push(day)
const yearOf = (species) => [...new Set([...(seasonal[species] ? manyDays : fewDays), 'bloom'])]

writeFileSync(new URL('settings.json', out), settings)
for (const species of names.length ? names : Object.keys({ ...plans, ...seasonal })) {
    const all = profiles[species].catalogue.variants
    const choices = (variants === 'all' ? all : variants.split(',')).flatMap((choice) => {
        const [variant, day] = choice.split('@')
        return day === 'year' ? yearOf(species).map((day) => `${variant}@${day}`) : [choice]
    })
    for (const choice of choices) {
        let [variant, day] = choice.split('@')
        if (day === 'bloom') day = calendar[species]?.bloom?.[1]
        const dated = choice.includes('@')
        if (!all.includes(variant) || (dated ? !(day && calendar[species]) : !plans[species])) continue

        const input = { ...JSON.parse(settings), species, variant, detail: 'closeup' }
        if (dated) input.phenology = { ...input.phenology, day: +day }
        const label = dated ? `${species}.${variant}@${day}` : `${species}.${variant}`
        const { foliage } = grow(input)
        const parts = ['position', 'normal', 'color', 'uv'].map((name) => foliage.attributes[name])
        const count = parts[0].count
        const values = new Float32Array(1 + count * 11)
        values[0] = (foliage.index?.count ?? count) / 3
        let at = 1
        for (let i = 0; i < count; i++)
            for (const { array, itemSize } of parts)
                for (let k = 0; k < itemSize; k++) values[at++] = array[i * itemSize + k]
        writeFileSync(new URL(encodeURIComponent(label) + '.f32', out), values)
    }
}
