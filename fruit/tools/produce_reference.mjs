// Measures every piece of produce in ProcThreeTree, for the tests that compare procgena's with
// them: triangles and volume in cubic centimetres, whole and after each cut.
//
//     node fruit/tools/produce_reference.mjs <folder of a ProcThreeTree checkout> \
//         > specimen/crates/procgena_gpu/src/produce/reference.json
import { resolve } from 'node:path'
import { pathToFileURL } from 'node:url'

const [checkout] = process.argv.slice(2)
if (!checkout) throw Error('Give the folder of a ProcThreeTree checkout')
const load = (file) => import(pathToFileURL(resolve(checkout, 'src', file)))
const { grow, rules } = await load('index.js')
const { produceCuts, produceRows, produceSettings } = await load('nature/produce-catalog.js')

// The skin and the faces of a cut come first and close each other. Every later grid is closed on
// its own, but some wind inwards, so their volume counts without its sign.
const bodies = { whole: 1, half: 3, across: 2, wedge: 3, slice: 3 }
const measure = (species, seed, produceCut) => {
    const { attributes, index, lodGrids } = grow(rules({ species, seed, produceCut })).foliage
    const p = attributes.position.array
    let i = 0
    const next = (cells) => {
        let volume = 0
        for (const end = i + cells * 6; i < end; i += 3) {
            const [a, b, c] = [0, 1, 2].map((k) => index.array[i + k] * 3)
            volume += p[a] * (p[b + 1] * p[c + 2] - p[b + 2] * p[c + 1])
                + p[a + 1] * (p[b + 2] * p[c] - p[b] * p[c + 2])
                + p[a + 2] * (p[b] * p[c + 1] - p[b + 1] * p[c])
        }
        return volume
    }
    let body = 0, rest = 0
    for (let k = 0; k < lodGrids.length; k += 3) {
        const volume = next(lodGrids[k] * lodGrids[k + 1])
        if (k / 3 < bodies[produceCut]) body += volume
        else rest += Math.abs(volume)
    }
    return [index.count / 3, +(((body + rest) / 6) * 1e6).toPrecision(5)]
}
const rows = produceRows.map(({ name, seed, form }) => {
    const cuts = 'produceCut' in produceSettings(form) ? produceCuts : ['whole']
    return [name.toLowerCase().replaceAll(' ', '_'), Object.fromEntries(cuts.map((c) => [c, measure(name, seed, c)]))]
})
console.log('{\n' + rows.map(([k, v]) => `${JSON.stringify(k)}: ${JSON.stringify(v)}`).join(',\n') + '\n}')
