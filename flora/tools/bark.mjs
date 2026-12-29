// Records the bark that ProcThreeTree paints, for the `bark_matches_treegen` test in
// `procgena_gpu`.
//
//     node flora/tools/bark.mjs <ProcThreeTree checkout> <empty folder> [<species>...]
//
// Without species it records every tree and shrub, every kind of bark on an oak, and some
// plants that borrow the bark of another or stand dead, burnt, mossy or under snow.
//
// Writes `cases.json`, a list of `[label, settings]`, where the settings are those of a Flora
// recipe. The pixels of case `n` are in `n.rgba`: the colour, normal and
// occlusion-roughness-metallic-height maps, one after another, four bytes for each pixel.
import { resolve } from 'node:path'
import { pathToFileURL } from 'node:url'
import { writeFileSync } from 'node:fs'

const [checkout, folder, ...names] = process.argv.slice(2)
const source = pathToFileURL(resolve(checkout) + '/')
const out = pathToFileURL(resolve(folder) + '/')
const load = (path) => import(new URL('src/' + path, source))
const { speciesCatalog } = await load('catalog.js')
const { rules, options } = await load('rules.js')
const { generateMaps } = await load('maps.js')

const inputs = (names.length ? names : speciesCatalog.map(({ name }) => name))
    .map((species) => ({ species }))
if (!names.length) {
    for (const barkType of options.barkType) inputs.push({ species: 'English Oak', barkType })
    for (const barkSource of ['Dahurian Birch', 'Quaking Aspen', 'Date Palm', 'Scribbly Gum', 'Kauri', 'Knob Thorn'])
        inputs.push({ species: 'English Oak', barkSource })
    for (const species of ['English Oak', 'Silver Birch', 'Date Palm'])
        for (const habit of ['dead', 'charred', 'moss', 'snow']) inputs.push({ species, habit })
    inputs.push({ species: 'Knob Thorn', barkType: 'plate' }, { species: 'Kauri', barkType: 'scaly' })
}

const keys = ['species', 'seed', 'habit', 'barkSource', 'barkType', 'bark', 'grooveScale', 'grooveDepth',
    'grainLean', 'scars', 'weathering', 'roughness', 'ridges', 'lichen', 'resolution']
const cases = []
for (const input of inputs) {
    const settings = rules({ ...input, resolution: 128 })
    // Small plants, scenery and ferns without a trunk have no bark.
    if (settings.asset || settings.planes) continue
    const { albedo, normal, orm } = generateMaps(settings, 'bark')
    writeFileSync(new URL(cases.length + '.rgba', out),
        Buffer.concat([albedo, normal, orm].map((map) => Buffer.from(map.image.data))))
    cases.push([
        Object.values(input).join(', '),
        Object.fromEntries(keys.map((key) => [key, settings[key]])),
    ])
}
writeFileSync(new URL('cases.json', out), JSON.stringify(cases, null, 1) + '\n')
