// Writes the calendar: when each plant comes into leaf, flowers, sets seed, turns and dies back.
// Usage: node flora/tools/calendar.mjs <ProcThreeTree checkout>
//
// ProcThreeTree keeps the dates in three calendars and lists the plants that need special care
// by number. Here every plant has one record with a name for each of those lists.
import { readFileSync, writeFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { pathToFileURL } from 'node:url'

const base = pathToFileURL(resolve(process.argv[2] ?? '../ProcThreeTree') + '/')
const load = (path) => import(new URL('src/' + path, base))
const { farmCalendar } = await load('plants/countries/uk.js')
const { czechCalendar } = await load('plants/countries/czechia.js')
const { resolveSpecies } = await load('plants/names.js')
const michigan = JSON.parse(readFileSync(new URL('docs/phenology/michigan-phenology.json', base)))
const { profiles, version } = JSON.parse(
    readFileSync(new URL('../crates/procgena_flora/data/profiles.json', import.meta.url)))
if (JSON.parse(readFileSync(new URL('package.json', base))).version !== version)
    throw Error('Regenerate the profiles from the same ProcThreeTree release')

// What a plant of open ground looks like as it grows and dies back.
const habits = {
    tussock: [188, 307, 1501],
    aquatic: [1476, 1532, 1534, 1535],
    spike: [1466, 1497, 1454, 1477, 1479],
    emergent: [1531, 1533, 1470],
    milkweed: [1444, 1446, 1498],
    legume: [1451, 1505],
    capsule: [1472, 1499],
    plume: [1008],
    spray: [1447, 1463, 1464, 1503, 1468, 1469],
    spring: [1450, 1504],
    composite: [1465, 1006, 1474, 1475, 1491, 1493, 1496, 1500],
}
// The colour of ripe fruit, for the trees and shrubs that show it at the ends of their twigs.
const fruit = {
    1458: '#27142e', 954: '#c82315', 1459: '#23152b', 1460: '#ef2414', 1461: '#a31620',
    1522: '#6b442b', 1524: '#d62916', 1525: '#242036', 1526: '#966439', 1527: '#ece2ca',
    1528: '#50152f', 1529: '#fffaf0', 1530: '#815539', 653: '#95603a', 1462: '#221728', 654: '#212e60',
}
// Values that only a few plants have.
const only = {
    // Days on which flowers start to open, are fully open, start to close and are closed.
    opens: { 1448: [189, 198, 226, 234] },
    // The day on which leaves start to brown before autumn, and the colour they take.
    browns: { 1499: [184, '#90643e'], 1006: [250, '#90643e'], 1491: [276, '#432e21'] },
    // The last day of the previous year's fruit.
    lastFruit: { 1461: 151, 1524: 95 },
    // Days between which the leaves of a plant that flowers on bare wood come out.
    lateLeaves: { 1527: [104, 138], 954: [106, 141], 1526: [106, 141] },
    // Days that dying leaves take to fade.
    fade: { 1508: 46, 1512: 24 },
}
// Lists of plants that share something.
const lists = {
    // Fresh leaves rise above the old ones in spring.
    flush: [1452, 1502, 1467, 1492],
    // Dry heads stay all winter, until new shoots come up.
    winterHeads: [299, 1467, 1471, 1473, 1492],
    // The last flowers close when most of the plant is in seed.
    closesForSeed: [299, 1448, 1471],
    // Grasses that start to grow only when it is warm.
    warmSeason: [188, 1007, 1455, 1480],
    // Mature leaves of these shrubs share one green.
    greenLeaves: [954, 1460, 1522, 1526, 1527],
}
const woodland = (id) => id === 1478 || (id >= 1481 && id <= 1487) || (id >= 1506 && id <= 1520)
const fern = (id) => id === 1488 || id === 1489
const winters = {
    'standing': 'standing', 'standing-tan': 'standing', 'standing-dark-seedheads': 'standing',
    'collapses': 'collapses', 'evergreen': 'evergreen', 'semi-evergreen': 'semiEvergreen',
    'woody-bare': 'woody', 'woody-persistent-fruit': 'woody', 'woody-deciduous': 'woody',
    'woody-evergreen': 'woodyEvergreen',
}

function record(id, row, planted) {
    const h = row.height_progression
    const winter = winters[row.winter_habit]
    if (!winter) throw Error('Unknown winter habit of ' + row.name)
    const known = {
        // The dates.
        emerge: row.emerge, leafy: row.leafout_full,
        bud: row.bud_start, bloom: row.bloom_start && [row.bloom_start, row.bloom_peak, row.bloom_end],
        seed: row.seed_start && [row.seed_start, row.seed_persist_until],
        turn: [row.fall_colour_start, row.fall_colour_peak], senesce: row.senesce,
        winter,
        // The share of its full height after 14 and 30 days, and when it flowers.
        rise: [h.emerge_plus_14, h.emerge_plus_30, h.bloom_start ?? 1],
        flower: row.flower_colour_hex, autumn: row.fall_colour_hex, dry: row.winter_colour_hex,
        // What kind of plant it is.
        planted: planted && row.type.toLowerCase(),
        habit: Object.keys(habits).find((habit) => habits[habit].includes(id)),
        grass: row.guild === 'grasses/sedges', woodland: woodland(id), fern: fern(id),
        fruit: planted ? row.fruitColour : fruit[id],
        berries: row.fruit && [row.fruit.berries, row.fruit.nodes],
    }
    for (const [key, values] of Object.entries(only)) known[key] = values[id]
    for (const [key, ids] of Object.entries(lists)) known[key] = ids.includes(id)
    return Object.fromEntries(Object.entries(known).filter(([, value]) => value != null && value !== false))
}

const plants = {}
for (const [calendar, planted] of [[michigan, false], [farmCalendar, true], [czechCalendar, true]])
    for (const [id, row] of Object.entries(calendar)) {
        const name = resolveSpecies(row.name)
        if (!profiles[name]) throw Error('A calendar for a missing plant: ' + name)
        if (plants[name]) throw Error('Two calendars for ' + name)
        plants[name] = record(Number(id), row, planted)
    }

// One plant per line keeps changes easy to read.
const lines = Object.entries(plants).map(([name, row]) => JSON.stringify(name) + ': ' + JSON.stringify(row))
writeFileSync(new URL('../crates/procgena_flora/data/calendar.json', import.meta.url),
    '{\n' + lines.join(',\n') + '\n}\n')
