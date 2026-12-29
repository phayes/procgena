// Paints every piece of produce with ProcThreeTree, for the test that compares procgena's maps
// with them. Each piece is painted whole, halved, and whole but old and dirty.
//
//     node fruit/tools/produce_map_reference.mjs <folder of a ProcThreeTree checkout> \
//         > specimen/crates/procgena_gpu/src/produce/map_reference.json
import { resolve } from 'node:path'
import { pathToFileURL } from 'node:url'

const [checkout] = process.argv.slice(2)
if (!checkout) throw Error('Give the folder of a ProcThreeTree checkout')
const load = (file) => import(pathToFileURL(resolve(checkout, 'src', file)))
const { rules, generateMaps } = await load('index.js')
const { produceRows, produceSettings } = await load('nature/produce-catalog.js')

// The mean of each of 4 by 4 squares, as bytes in hexadecimal: red, green and blue, normal X and
// Y, and roughness.
const size = 256
const side = size / 4
const measure = (species, settings) => {
    const { albedo, normal, orm } = generateMaps(rules({ species, resolution: size, ...settings }), 'leaf')
    const maps = [[albedo, 0], [albedo, 1], [albedo, 2], [normal, 0], [normal, 1], [orm, 1]]
    let text = ''
    for (let k = 0; k < 16; k++) {
        for (const [map, channel] of maps) {
            let sum = 0
            for (let i = 0; i < side * side; i++) {
                const x = (k % 4) * side + (i % side)
                const y = Math.floor(k / 4) * side + Math.floor(i / side)
                sum += map.image.data[(y * size + x) * 4 + channel]
            }
            text += Math.round(sum / side / side).toString(16).padStart(2, '0')
        }
    }
    return text
}
const rows = produceRows.map(({ name, seed, form }) => {
    const row = {
        whole: measure(name, { seed }),
        worn: measure(name, { seed, ageing: 0.8, dirt: 0.5 }),
    }
    if ('produceCut' in produceSettings(form)) row.half = measure(name, { seed, produceCut: 'half' })
    return `${JSON.stringify(name.toLowerCase().replaceAll(' ', '_'))}: ${JSON.stringify(row)}`
})
console.log(`{\n${rows.join(',\n')}\n}`)
