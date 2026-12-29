// Records a few plants and textures that ProcThreeTree makes, as test data for `procgena_gpu`.
//
//     node flora/tools/reference.mjs <ProcThreeTree checkout> [--check-revision]
//
// Run it on the same checkout as extract.mjs. It writes `reference.json` in the data folder of
// `procgena_flora`:
//
// - `shapes`: each plant's number of triangles, the averages of its corners, and some of the
//   corners themselves, for the wood and the foliage.
// - `maps`: some pixels of each plant's bark and foliage textures.
// - `woodland`: a project saved by an old release, and how many triangles its tree has.
import { execFileSync } from 'node:child_process'
import { readFileSync, writeFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { pathToFileURL } from 'node:url'

const root = resolve(process.argv[2] ?? '../ProcThreeTree')
const source = pathToFileURL(root + '/')
const out = new URL('../crates/procgena_flora/data/', import.meta.url)

// Only record the release that the profiles come from.
const { revision, version } = JSON.parse(readFileSync(new URL('profiles.json', out)))
if (JSON.parse(readFileSync(new URL('package.json', source))).version !== version)
    throw Error('Regenerate the profiles from the same ProcThreeTree release')
if (
    process.argv.includes('--check-revision') &&
    execFileSync('git', ['-C', root, 'rev-parse', 'HEAD'], { encoding: 'utf8' }).trim() !== revision
)
    throw Error('Generator revision differs from the extracted profiles')

const { generateMaps } = await import(new URL('src/maps.js', source))
const { grow } = await import(new URL('src/grow.js', source))
const { createMeshLOD } = await import(new URL('src/lod.js', source))
const { createTree } = await import(new URL('src/tree.js', source))
const { presetHeight, rules } = await import(new URL('src/rules.js', source))

// Shapes ------------------------------------------------------------------------------------

const oak = { species: 'English Oak', detail: 'balanced' }
const fir = { species: 'Douglas Fir', detail: 'balanced' }
const pine = { species: 'Scots Pine', detail: 'balanced' }
const yew = { species: 'English Yew', detail: 'balanced' }
const hazel = { species: 'Common Hazel', detail: 'balanced' }
const salal = { species: 'Salal', detail: 'balanced' }
const fern = { species: 'Western Sword Fern' }
const shapes = [
    ['oak', { ...oak, seed: 334 }],
    ['oak game', oak, 'game'],
    ['oak mobile', oak, 'mobile'],
    ['other seed', { ...oak, seed: 335 }],
    ['leafless', { ...oak, density: 0 }],
    ['ring rounding', { ...oak, density: 0, ringRes: 1.166666666 }],
    ['curve and cap rounding', { ...oak, density: 0, curveRes: 1.166666666, tipRadius: 0.02700000001 }],
    // 24 rows of the trunk become 32.5 and round up to 33. 72 rows become a little less than
    // 97.5 and round down to 97.
    ['shared rounding boundary', { ...oak, density: 0, curveRes: 1.3541666666666666 }],
    ['taller', { ...oak, height: 13 }],
    ['taller game', { ...oak, height: 13 }, 'game'],
    ['donor', { ...oak, leafSource: 'Douglas Fir' }],
    ['donor mobile', { ...oak, leafSource: 'Douglas Fir' }, 'mobile'],
    ['roots and tips', { ...oak, seed: 0, surfaceRoots: 0.9, tipRadius: 0.1, ringRes: 0.72, curveRes: 0.8 }],
    ['autumn', { ...oak, autumn: 0.7 }],
    ['pine', pine],
    // Needle sprays move to twigs with fewer segments at this level. At the next one the last
    // shoots are gone, and each spray sits on their parent.
    ['pine game', pine, 'game'],
    ['pine mobile', pine, 'mobile'],
    // Our needles at the very tip of a fir stand in other places than those of ProcThreeTree.
    ['leafless fir', { ...fir, density: 0 }],
    ['leafless fir game', { ...fir, density: 0 }, 'game'],
    ['leafless fir mobile', { ...fir, density: 0 }, 'mobile'],
    ['hazel', hazel],
    ['hazel game', hazel, 'game'],
    ['hazel mobile', hazel, 'mobile'],
    // The leaves and flowers of salal are our own.
    ['leafless salal', { ...salal, density: 0 }],
    ['leafless salal game', { ...salal, density: 0 }, 'game'],
    // Three kinds of peeling bark, which thins out with distance.
    ['yew', yew],
    ['yew game', yew, 'game'],
    ['yew mobile', yew, 'mobile'],
    ['birch game', { species: 'Paper Birch', detail: 'balanced' }, 'game'],
    ['hickory game', { species: 'Shagbark Hickory', detail: 'balanced' }, 'game'],
    ['fern', { ...fern, detail: 'closeup' }],
    ['fern game', { ...fern, detail: 'balanced' }, 'game'],
    ['fern mobile', { ...fern, detail: 'balanced' }, 'mobile'],
]
const factors = { game: 0.12, mobile: 0.028 }

// Leaf cards would replace the smallest branches.
const withoutCards = (input) =>
    ({ ...input, ...('branchCards' in rules(input) && { branchCards: 'off' }) })

// How many corners to keep of each surface, spread evenly over its triangles.
const kept = 64
const round = (value) => Number(value.toPrecision(7))
function record(geometry) {
    const parts = ['position', 'normal', 'uv', 'color'].map((name) => geometry.attributes[name])
    const { array: index, count } = geometry.index
    const corner = (at) => parts.flatMap(({ array, itemSize }) =>
        [...array.subarray(index[at] * itemSize, (index[at] + 1) * itemSize)])
    const mean = Array(11).fill(0)
    for (let at = 0; at < count; at++) corner(at).forEach((value, i) => (mean[i] += value / count))
    const corners = Array.from({ length: Math.min(kept, count) }, (_, i) =>
        corner(Math.floor(((i + 0.5) * count) / Math.min(kept, count))).map(round))
    return { triangles: count / 3, mean: mean.map(round), corners }
}
function shape([name, input, level = 'full']) {
    const cardless = withoutCards(input)
    let wood, foliage
    if (level === 'full') ({ wood, foliage } = grow(cardless))
    else {
        const { children } = createMeshLOD(createTree({ ...cardless, resolution: 128 }), factors[level])
        ;[wood, foliage] = children.map((child) => child.geometry)
    }
    return { name, input, level, wood: record(wood), foliage: record(foliage) }
}

// Textures ----------------------------------------------------------------------------------

const textures = [
    oak,
    fir,
    hazel,
    { ...fern, detail: 'balanced' },
    { ...fern, detail: 'closeup' },
    { ...hazel, leafSource: 'English Oak' },
    { ...oak, leafSource: 'Common Hazel' },
    { ...hazel, organ: 'none' },
]
const probes = [0, 2003, 3201, 4016, 4983, 7203, 8100, 13542, 16110]
const coverage = (pixels) => pixels.reduce((count, v, i) => count + Number(i % 4 === 3 && v >= 110), 0)
function maps(recipe) {
    const input = { ...recipe, resolution: 128 }
    const settings = rules(withoutCards(input))
    // Other leaves or flowers don't change the bark, and a fern has none.
    const slots = settings.planes || input.leafSource || input.organ ? ['leaf'] : ['bark', 'leaf']
    const recorded = slots.map((slot) => {
        const painted = generateMaps(settings, slot)
        const pixels = ['albedo', 'normal', 'orm'].map((name) => painted[name].image.data)
        return [slot, {
            visible: coverage(pixels[0]),
            levels: painted.albedo.mipmaps.slice(1).map((level) => coverage(level.data)),
            probes: probes.map((i) => [i, ...pixels.flatMap((data) => [...data.slice(4 * i, 4 * i + 4)])]),
        }]
    })
    return { input, maps: Object.fromEntries(recorded) }
}

// An old project ----------------------------------------------------------------------------

// ProcThreeTree's editor opens a project without a height mode, whose height isn't the usual one
// for its species, as `legacy`.
function woodland() {
    const recipe = JSON.parse(readFileSync(new URL('docs/files/woodland-oak.json', source)))
    if (recipe.heightMode !== undefined || recipe.height === presetHeight(recipe.species))
        throw Error('The saved project no longer needs the legacy height mode')
    const heightMode = 'legacy'
    const { wood, foliage } = grow({ ...recipe, heightMode })
    return { recipe, heightMode, triangles: (wood.index.count + foliage.index.count) / 3 }
}

// One line for each corner keeps the file short and its changes readable.
const recorded = { revision, shapes: shapes.map(shape), maps: textures.map(maps), woodland: woodland() }
const text = JSON.stringify(recorded, null, 1).replace(/\[[^[\]{}]*\]/g, (list) => list.replace(/\s+/g, ''))
writeFileSync(new URL('reference.json', out), text + '\n')
