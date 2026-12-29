// Read configuration only. No generator, mesh, image or editor is invoked.
// The application embeds the result and has no JavaScript dependency.
import { resolve } from 'node:path'
import { pathToFileURL } from 'node:url'
import { writeFileSync, readFileSync } from 'node:fs'
import { execFileSync } from 'node:child_process'
import { bellflowers } from './plan-bells.mjs'
import { layoutConstants } from './plan-layout.mjs'
import { mints } from './plan-mints.mjs'
import { nettles } from './plan-nettles.mjs'
import { pastures } from './plan-pasture.mjs'
import { meadowGrasses } from './plan-cz-grasses.mjs'
import { wetlands } from './plan-cz-wetlands.mjs'
import { tussocks as hillGrasses } from './plan-nz-tussocks.mjs'
import { swards } from './plan-swards.mjs'
import { prairieHerbs, seasonalHerbs } from './plan-herbs.mjs'
import { paramoGrasses } from './plan-paramo.mjs'
import { spires } from './plan-cz-spires.mjs'
import { bulbs } from './plan-cz-bulbs.mjs'
import { orchids } from './plan-uk-blades.mjs'
import { glades } from './plan-cz-glades.mjs'
import { woodlands } from './plan-cz-woodland.mjs'
import { fields } from './plan-cz-meadows.mjs'
import { margins } from './plan-uk-margins.mjs'
import { ponds } from './plan-uk-pond.mjs'
import { lilies } from './plan-nz-lilies.mjs'
import { alpines } from './plan-nz-alpines.mjs'
import { groundFerns } from './plan-nz-fronds.mjs'
import { flaxes } from './plan-nz-flax.mjs'
import { berries } from './plan-berries.mjs'
import { kitchen } from './plan-kitchen.mjs'
import { wayside } from './plan-wayside.mjs'
import { garden } from './plan-garden.mjs'
import { plantation } from './plan-plantation.mjs'
import { moss } from './plan-moss.mjs'
import { understory } from './plan-understory.mjs'
import { thicket } from './plan-thicket.mjs'
import { succulents } from './plan-succulents.mjs'
import { jungle } from './plan-jungle.mjs'
import { warmOrchids } from './plan-warm-orchids.mjs'
import { epiphytes } from './plan-epiphytes.mjs'
import { tropics } from './plan-tropics.mjs'
import { waters } from './plan-waters.mjs'
import { traps } from './plan-traps.mjs'
import { wilds } from './plan-wilds.mjs'
import { outcrops } from './plan-outcrops.mjs'
import { treeFerns } from './plan-tree-ferns.mjs'
import { climbers } from './plan-climbers.mjs'
import { bamboos } from './plan-bamboos.mjs'
import { grains, vegetables, gardenCrops, bushCrops } from './plan-crops.mjs'
import { strawberries } from './plan-strawberry.mjs'
import { cacti } from './plan-cacti.mjs'
import { parsleys } from './plan-parsley.mjs'
import { mulleins } from './plan-mulleins.mjs'
import { umbels } from './plan-umbels.mjs'
import { whorls } from './plan-whorls.mjs'
import { towers } from './plan-towers.mjs'
import { composites } from './plan-composites.mjs'
import { rosettes } from './plan-rosettes.mjs'
import { legumes } from './plan-legumes.mjs'
import { vines } from './plan-vines.mjs'
import { mustards } from './plan-mustards.mjs'
import { chicories } from './plan-chicories.mjs'
import { greens } from './plan-greens.mjs'
import { beds } from './plan-beds.mjs'
import { hedges } from './plan-hedges.mjs'
import { mists } from './plan-mist.mjs'
import { sunnies } from './plan-sunny.mjs'
import { campions } from './plan-campions.mjs'
import { allotments } from './plan-allotment.mjs'
import { planData } from './plans.mjs'

const revision = '514ea2f9926d839d377fef7f5620336e8c9c1f63'
const root = resolve(process.argv[2] ?? '../ProcThreeTree')
const base = pathToFileURL(root + '/')
const load = (path) => import(new URL('src/' + path, base))
const { version } = JSON.parse(readFileSync(new URL('package.json', base)))
if (version !== '2.31.0') throw Error('Expected ProcThreeTree 2.31.0')
if (
    process.argv.includes('--check-revision') &&
    execFileSync('git', ['-C', root, 'rev-parse', 'HEAD'], { encoding: 'utf8' }).trim() !== revision
)
    throw Error('Unexpected TreeGen revision')

const { speciesCatalog } = await load('catalog.js')
const { rules, plantLimits, options } = await load('rules.js')
const { integers, barkKeys, bladeDefaults, profileKeys } = await load('designer.js')
const { shrubs, cover, plantKind } = await load('plants/catalog.js')
const { shrubStyles } = await load('plants/shrub-styles.js')
const { cardWidth } = await load('plants/shrub-blooms.js')
const { woodlandCrowns } = await load('plants/woodlands.js')
const { australianCrowns } = await load('plants/australian-trees.js')
const { broadleaves } = await load('plants/broadleaves.js')
const { fronds } = await load('plants/fronds.js')
const { foliageProfile } = await load('foliage.js')
const { nature } = await load('nature/catalog.js')
const { cactusCoat } = await load('nature/cactus-skin.js')
const { meadowProfile } = await load('plants/meadow.js')
const { seedHeads, leafyShoots, tussocks } = await load('plants/seed-heads.js')
const { wildflowerProfile } = await load('plants/wildflowers.js')
const { fieldHeads, basalLeaves } = await load('plants/field-flowers.js')
const { cropCover } = await load('plants/crops.js')
const { resolveSpecies } = await load('plants/names.js')
const { wildPlans } = await load('plants/wild-plans.js')
const { outlines } = await load('plants/wild-organs.js')
const { nativeLeaf } = await load('plants/native-leaves.js')
const { countryDraw } = await load('plants/countries/index.js')
const { flowerOrgans, treeFlower } = await load('tree-flowers.js')
const { flowerSpan } = await load('tree-flower-geometry.js')
const { treeFruit } = await load('plants/tree-fruit.js')
const { timberFor } = await load('cut-wood.js')

// Settings of ProcThreeTree's leaf and branch cards. Flora models leaves instead, so an
// import ignores these.
const ignored = ['branchCards', 'cardLeaves', 'cardFan', 'cardSplits', 'cardThickness', 'cardRelief',
    'cardAlignment', 'cardVariation', 'cardDistribution', 'cardDroop']
// What Flora doesn't draw: settings it ignores, and plants whose form has no drawing code.
const pending = JSON.parse(readFileSync(new URL('pending.json', import.meta.url)))
const undrawn = new Set(pending.species)

// These numeric lookups are private to flowers.js. Parse only the two
// object literals. The generator itself is never called.
const flowers = readFileSync(new URL('src/plants/flowers.js', base), 'utf8')
function numbers(key) {
    const entries = flowers.split('const ' + key + ' = {\n')[1].split('\n}')[0]
    return JSON.parse('{' + entries.replace(/(\w+):/g, '"$1":').replace(/,$/, '') + '}')
}
const petals = numbers('petalProfiles')
const centres = numbers('centres')

// Field plants described as data. Their profile holds no measurements for other generators.
const pictured = Object.keys(wildPlans).filter((species) => nativeLeaf({ species, detail: 'closeup' })?.herb)
const plans = planData(wildPlans, outlines, new Set(pictured))
// Plants that ProcThreeTree draws with code of their own, by the catalogue that has their recipes.
for (const [recipes, families] of [
    [cover, [
        mints, nettles, bellflowers, umbels, parsleys, mulleins, whorls, towers, composites, rosettes, legumes, vines,
        mustards, chicories, greens, beds, hedges, mists, sunnies,
        campions, allotments,
        pastures, meadowGrasses, wetlands, hillGrasses, spires, bulbs, orchids, glades, woodlands, fields, margins, ponds,
        prairieHerbs, paramoGrasses, strawberries,
    ]],
    [cropCover, [grains, vegetables, gardenCrops, bushCrops]],
    [nature, [
        lilies, alpines, groundFerns, flaxes,
        berries, kitchen, wayside, garden, plantation, moss, understory, thicket, succulents,
        jungle, warmOrchids, epiphytes, tropics, waters, traps, wilds, outcrops, treeFerns, climbers, bamboos,
        cacti(cactusCoat),
    ]],
])
    for (const family of families)
        for (const [name, plan] of Object.entries(family(recipes))) {
            if (plans[name]) throw Error('Two plans for ' + name)
            plans[name] = plan
        }

// ProcThreeTree draws every other grass with the code for meadows.
const meadow = speciesCatalog.filter(({ name, kind }) => kind === 'grass' && cover[name] && !plans[name]
    && !undrawn.has(name) && cover[name].form !== 'paramo' && !cover[name].tuft).map(({ name }) => name)
Object.assign(plans, swards(meadow, meadowProfile, seedHeads, leafyShoots, tussocks)(cover))

// The flowers or fruit that a tree carries as whole heads, or undefined if it has none.
// Flora always draws them in full, so leave out what only applies to ProcThreeTree's reduced
// heads and cards.
function bloom(name, settings) {
    const spec = treeFlower(settings)
    if (!spec) return
    const { far, tilt, face, ...rest } = spec
    const full = (key) => Array.isArray(rest[key]) ? rest[key][1] : rest[key]
    for (const key of ['n', 'hairs', 'stamens', 'sides']) if (key in rest) rest[key] = full(key)
    const organ = flowerOrgans[name]
    return {
        ...rest,
        // Some crowns of their own shape open one head at the very end of chosen shoots.
        ...(woodlandCrowns[name]?.draw && { per: 1, along: [1, 1] }),
        // Heads of many small flowers have simple petals.
        fine: !Array.isArray(spec.n) || spec.n[1] <= 36,
        // Scales the head so that its longest side is 1.
        unit: flowerSpan(spec, settings).unit,
        // The settings of a separate flower organ that count as the species' own.
        organ: organ && { density: organ[0], size: organ[1], colour: organ[2] },
        // Whether a recipe with another leaf shape loses the flowers.
        shaped: !organ && (!spec.colour || Boolean(spec.tips)),
    }
}

// How a shrub's flowers and fruit are built and arranged, or undefined if ProcThreeTree doesn't
// say. The defaults are those of its `arrange` and `cardWidth`.
function style(name) {
    if (!shrubStyles[name]) return
    const places = {
        spike: 'axis', tube: 'axis', brush: 'axis', panicle: 'axis', bead: 'beads', puff: 'ball',
        patch: 'head', berry: 'fruit', capsule: 'fruit',
    }
    const complete = (look) => look?.form && {
        ...look,
        place: look.place ?? places[look.form] ?? 'open',
        w: cardWidth(look),
        // ProcThreeTree draws these two smaller than they are listed.
        cm: look.cm / ({ 'Bigleaf Hydrangea': 1.85, 'King Protea': 1.42 }[name] ?? 1),
    }
    const { fruit, ...flower } = shrubStyles[name]
    return { flower: complete(flower), fruit: complete(fruit) }
}

// The same measurements for flowers that Flora arranges itself: how large the flowers or fruit
// are in centimetres and how many the shrub bears.
function heads(name) {
    const { fruit, ...flower } = shrubStyles[name] ?? {}
    const style = shrubs[name].bloom === 'berries' ? fruit ?? flower : flower
    if (!style.form) return
    // ProcThreeTree draws these two smaller than they are listed.
    let cm = style.cm / ({ 'Bigleaf Hydrangea': 1.85, 'King Protea': 1.42 }[name] ?? 1)
    let form = style.form
    if (form === 'berry') {
        // A single berry fills only part of its card. Others share one as a cluster.
        if (style.n > 1) form = 'patch'
        else { form = 'bead'; cm *= 1.56 * (style.w ?? 0.5) }
    }
    return {
        form, cm: +cm.toFixed(3), count: style.count, each: style.n1, w: style.w,
        along: style.along, even: style.even,
    }
}

// Include only real botanical records. Missing recipes must fail here since
// rules() silently falls back to English Oak for an unknown species.
const profiles = {}
const keys = new Set()
const bounds = {}
for (const { id, createdAt, updatedAt, ...catalogue } of speciesCatalog) {
    const { name, kind } = catalogue
    const settings = rules({ species: name })
    for (const field of [...ignored, ...pending.settings]) delete settings[field]
    if (settings.species !== name) throw Error('Missing recipe for ' + name)
    // Flora shows small plants in close-up detail by default, which gives crops a larger texture.
    if (settings.planes) settings.resolution = rules({ species: name, detail: 'closeup' }).resolution
    // A recipe file's key may have at most 32 characters.
    const shortened = {
        'Rocky Mountain Bristlecone Pine': 'Rocky Mtn Bristlecone Pine',
        'Opposite-Leaved Golden Saxifrage': 'Golden Saxifrage',
        "Globe Artichoke 'Gros Vert de Laon'": 'Globe Artichoke Gros Vert',
        "Helenium 'Sahin's Early Flowerer'": 'Helenium Early Flowerer',
    }
    const key = 'tg_' + (shortened[name] ?? name).normalize('NFD').toLowerCase()
        .replace(/[\p{M}'’]/gu, '').replace(/[^a-z0-9]+/g, '_').replace(/^_|_$/g, '')
    if (key.length > 32) throw Error('Recipe key longer than 32 characters: ' + key)
    if (keys.has(key)) throw Error('Duplicate recipe key ' + key)
    keys.add(key)
    if (undrawn.delete(name)) continue
    const woody = !settings.planes && !settings.asset
    if (settings.planes && !cover[name]) throw Error('Missing cover profile for ' + name)
    if (settings.asset && !nature[name]) throw Error('Missing nature profile for ' + name)
    if (kind === 'shrub' && !shrubs[name]) throw Error('Missing shrub profile for ' + name)
    // Store each set of shared limits once. Unavailable per-species fields
    // are still determined by the keys of the resolved settings object.
    const family = settings.asset ?? plantKind[name] ?? 'tree'
    bounds[family] ??= {}
    for (const field of Object.keys(settings)) {
        const range = plantLimits(name, field)
        if (range) bounds[family][field] = range
    }
    let plant
    if (settings.asset) {
        const { form, width, count, collection } = nature[name]
        plant = { nature: { form, width, count, collection } }
    } else if (woody) {
        plant = {
            shrub: shrubs[name] && { ...shrubs[name], heads: heads(name), style: style(name) },
            crown: woodlandCrowns[name],
            broadleaf: broadleaves[name]?.crown,
            scaffold: australianCrowns[name],
            frond: fronds[name],
            foliage: foliageProfile(settings),
            bloom: bloom(name, settings),
            // Clusters of fruit that hang from the shoots or grow on old wood.
            fruit: treeFruit(settings) ?? undefined,
            // The kind of wood that shows where a stem is cut.
            timber: timberFor(name),
        }
    } else {
        const s = cover[name]
        plant = { cover: s }
        if (kind === 'flower' && !plans[name]) {
            plant.wild = wildflowerProfile(name)
            const rays = s.form === 'spire' ? 3 : s.form === 'umbel' ? 5 : s.count
            plant.petal = petals[s.form] ?? [2.3 / rays, s.form === 'cone' ? -0.43 : -0.04, 0.095]
            plant.disc = name === 'Black-eyed Susan' ? 0.335 : centres[s.form] ?? 0.245
            plant.clustered = Boolean(fieldHeads[s.form])
                || ['bells', 'torch', 'trout', 'bract', 'raceme', 'spire', 'umbel', 'lily'].includes(s.form)
            plant.basal = basalLeaves(s.form)
        }
    }
    profiles[name] = {
        key, plantKind: kind, settings, catalogue,
        ...plant,
    }
}
if (keys.size !== 2058 || speciesCatalog.filter((p) => p.isTree).length !== 958)
    throw Error('Unexpected botanical catalogue for TreeGen ' + version)
if (undrawn.size) throw Error('Unknown pending species ' + [...undrawn].join(', '))

// Preserve the exact spelling rules used by the v1 file reader. Collective
// search terms such as Japanese Oak do not identify a unique species.
const aliases = {}
for (const { name, alias } of speciesCatalog) {
    if (alias && profiles[name]) aliases[alias] = name
}
for (const alias of ['Coigue', 'Ninebark', 'Spicebush', 'Lance-leaved Coreopsis',
    ...speciesCatalog.map(({name}) => name + ' (Michigan)')]) {
    const name = resolveSpecies(alias)
    if (name !== alias && profiles[name]) aliases[alias] = name
}
for (const [alias, name] of Object.entries(aliases)) {
    if (!profiles[name] || resolveSpecies(alias) !== name) throw Error('Unknown alias ' + alias)
}

// Intern form names for selection in the compute shaders. Keep the original
// strings on the material and catalogue records for inspectors and export.
const formNames = [...new Set(Object.values(profiles).flatMap(({ nature, cover }) =>
    [nature?.form, cover?.form].filter((form) => typeof form === 'string')))].sort()
const constants = ['// Generated by flora/tools/extract.mjs with profiles.json.']
for (const [index, label] of formNames.entries())
    constants.push('const ' + label.replace(/([A-Z])/g, '_$1').toUpperCase() + ' = ' + (index + 1) + 'u;')
writeFileSync(new URL('../../specimen/crates/procgena_gpu/shaders/flora_plants_forms.wesl', import.meta.url),
    constants.join('\n') + '\n')
for (const plant of Object.values(profiles)) {
    if (plant.nature || plant.cover) {
        plant.form = formNames.indexOf((plant.nature ?? plant.cover).form) + 1
    }
}
// Offer only the settings and donor plants that Flora has.
const used = new Set(Object.values(profiles).flatMap(({ settings }) => Object.keys(settings)))
for (const key of Object.keys(options)) if (!used.has(key)) delete options[key]
for (const key of ['barkSource', 'leafSource'])
    options[key] = options[key].filter((name) => name === 'native' || profiles[name])
const header = {
    revision, version, ignored,
    integers: [...integers].filter((key) => used.has(key)), barkKeys,
    bladeKeys: Object.keys(bladeDefaults),
    nullable: Object.keys(profileKeys),
    bounds, options, aliases,
}
const out = new URL('../crates/procgena_flora/data/profiles.json', import.meta.url)
// One species per line keeps the generated file compact and diffs local.
const rows = Object.entries(profiles).map(([name, value]) =>
    '  ' + JSON.stringify(name) + ': ' + JSON.stringify(value))
writeFileSync(out, JSON.stringify(header, null, 2).slice(0, -2)
    + ',\n"profiles": {\n' + rows.join(',\n') + '\n}\n}\n')

// Plans for a day of the year share the shader constants of the others.
const seasonal = seasonalHerbs(cover)
const dated = Object.fromEntries(Object.entries(seasonal).map(([name, plan]) => [name + ' on a day', plan]))
for (const [kind, text] of Object.entries(layoutConstants({ ...plans, ...dated })))
    writeFileSync(new URL(`../../specimen/crates/procgena_gpu/shaders/flora_plan_values/${kind}.wesl`, import.meta.url), text)
for (const [file, set] of [['plans', plans], ['seasonal-plans', seasonal]]) {
    for (const name of Object.keys(set)) if (!profiles[name]) throw Error('A plan for a missing plant: ' + name)
    writeFileSync(new URL(`../crates/procgena_flora/data/${file}.json`, import.meta.url),
        '{\n' + Object.entries(set).map(([name, plan]) => JSON.stringify(name) + ': ' + JSON.stringify(plan)).join(',\n') + '\n}\n')
}
