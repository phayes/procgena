// Records the wood that ProcThreeTree paints on cut stems, for the `cut_ends_match_treegen`
// test in `procgena_gpu`.
//
//     node flora/tools/cuts.mjs <ProcThreeTree checkout> <empty folder> <species>...
//
// Writes one `<species>.<habit>.rgba` file for each species and habit: the colour map, the
// normal map and the map of occlusion, roughness and height, all of the same size.
import { resolve } from 'node:path'
import { pathToFileURL } from 'node:url'
import { writeFileSync } from 'node:fs'

const [checkout, folder, ...names] = process.argv.slice(2)
const source = pathToFileURL(resolve(checkout) + '/')
const out = pathToFileURL(resolve(folder) + '/')
const { generateMaps } = await import(new URL('src/maps.js', source))
for (const species of names)
    for (const habit of ['natural', 'charred', 'moss', 'snow']) {
        const maps = generateMaps({ species, habit, cutHeight: 1, cutWeathering: 0.4 }, 'cut')
        const pixels = ['albedo', 'normal', 'orm'].map((key) => maps[key].image?.data ?? maps[key])
        writeFileSync(new URL(encodeURIComponent(species) + '.' + habit + '.rgba', out), Buffer.concat(pixels.map((p) => Buffer.from(p.buffer, p.byteOffset, p.byteLength))))
    }
