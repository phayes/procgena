// Records the foliage textures that ProcThreeTree paints, for the `maps_match_treegen` test in
// `procgena_gpu`.
//
//     node flora/tools/maps.mjs <ProcThreeTree checkout> <empty folder> <settings> <species>...
//
// `settings` holds other settings for every plant, as JSON such as `{"seed":7}`, or `{}`.
//
// Writes the settings to `settings.json`, and one `<species>.rgba` file for each species. It
// holds three square pictures of the same size after each other, as red, green, blue and alpha
// bytes: the colours, the normals, and the roughness with the height as its alpha.
import { resolve } from 'node:path'
import { pathToFileURL } from 'node:url'
import { writeFileSync } from 'node:fs'

const [checkout, folder, settings, ...names] = process.argv.slice(2)
const source = pathToFileURL(resolve(checkout) + '/')
const out = pathToFileURL(resolve(folder) + '/')
const { generateMaps } = await import(new URL('src/maps.js', source))

writeFileSync(new URL('settings.json', out), settings)
for (const species of names) {
    const maps = generateMaps({ ...JSON.parse(settings), species, detail: 'closeup' }, 'leaf')
    const pictures = [maps.albedo, maps.normal, maps.orm].map((map) => map.image.data)
    writeFileSync(new URL(encodeURIComponent(species) + '.rgba', out), Buffer.concat(pictures))
}
