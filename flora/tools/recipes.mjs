// Brings the recipe files in assets/recipes/flora in step with the species catalogue in
// profiles.json. Run flora/tools/extract.mjs first.
//
//     node flora/tools/recipes.mjs
//
// Writes a file for every species that has none, and updates the tags and aliases of the
// files that name a species. Everything else in an existing file stays as it is.
import { readdirSync, readFileSync, writeFileSync } from 'node:fs'

const folder = new URL('../../assets/recipes/flora/', import.meta.url)
const { profiles } = JSON.parse(
    readFileSync(new URL('../crates/procgena_flora/data/profiles.json', import.meta.url)))

// Text that YAML could read as something else needs quotes.
const quote = (value) =>
    /^\p{L}[^:#]*$/u.test(value) && !/^(true|false|null|yes|no|on|off)$/i.test(value)
        ? value : "'" + value.replaceAll("'", "''") + "'"
const list = (name, values) =>
    name + ':\n' + values.map((value) => '- ' + quote(value) + '\n').join('')
const labels = ({ tags, botanicalName, alias }) =>
    list('tags', tags) + list('aliases', alias ? [botanicalName, alias] : [botanicalName])

const written = new Set()
for (const name of readdirSync(folder)) {
    const file = new URL(name, folder)
    const before = readFileSync(file, 'utf8')
    const species = before.match(/^ +species: (.*)$/m)?.[1].replace(/^'(.*)'$/, '$1').replaceAll("''", "'")
    // Variations of another recipe name no species, and have tags of their own.
    if (!species) continue
    if (!profiles[species]) throw Error(name + ' has an unknown species ' + species)
    written.add(species)
    const after = before.replace(/^tags:\n(?:- .*\n)*aliases:\n(?:- .*\n)*/m,
        () => labels(profiles[species].catalogue))
    if (after === before) continue
    writeFileSync(file, after)
    console.log('Updated', name)
}

const groups = {
    Broadleaf: 'Broadleaf trees', Conifer: 'Conifers', Flowering: 'Flowering trees', Palm: 'Palms',
    Crop: 'Crops', Fern: 'Ferns', Flower: 'Flowers', Grass: 'Grasses', Shrub: 'Shrubs',
}
for (const [species, { key, plantKind, settings, catalogue }] of Object.entries(profiles)) {
    if (written.has(species)) continue
    const group = catalogue.type === 'Fern' && plantKind === 'tree'
        ? 'Tree ferns' : groups[catalogue.type] ?? catalogue.type
    writeFileSync(new URL(key + '.flora.yml', folder),
        `name: ${quote(species)}\ngroup: ${group}\n${labels(catalogue)}flora:\n`
        + `  default_seed: ${settings.seed}\n  recipe:\n    species: ${quote(species)}\n`)
    console.log('New', key)
}
