// Records how ProcThreeTree changes the recipe of every plant with a calendar, on every tenth
// day of the year, for tests/seasons.rs.
// Usage: node flora/tools/seasons.mjs <ProcThreeTree checkout>
import { readFileSync, writeFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { pathToFileURL } from 'node:url'

const base = pathToFileURL(resolve(process.argv[2] ?? '../ProcThreeTree') + '/')
const { seasonalRecipe } = await import(new URL('src/phenology.js', base))
const { rules } = await import(new URL('src/rules.js', base))
const data = new URL('../crates/procgena_flora/data/', import.meta.url)
const calendar = JSON.parse(readFileSync(new URL('calendar.json', data)))

const days = Array.from({ length: 37 }, (_, i) => 1 + 10 * i)
const round = (value) => typeof value === 'number' ? +value.toPrecision(6) : value

// Settings and seasons by the names that Flora has for them.
function state(species, seed, phenology) {
    const p = seasonalRecipe(rules({ species, seed, phenology }))
    const s = p.season
    const values = {
        height: p.height, spread: p.spread, density: p.density, leafSize: p.leafSize, unfurl: p.unfurl,
        leaf: p.leaf, tips: p.tips, autumn: p.autumn, autumnColour: p.autumnColour,
        habit: p.habit, barkType: p.barkType, organ: p.organ,
        leaves: s.leafFrac, flowers: s.flowerOpen, seed: s.seedFrac,
        resting: s.resting, rosette: !!s.rosette, runnersOnly: !!s.runnersOnly, spentStems: !!s.spentSedge,
        stubble: s.stubble || 0, thatch: s.thatch || 0, lodging: s.lodging || 0, flush: s.flush || 0,
        panicleStep: s.panicleStep, clusters: !!s.woodyId, fruit: s.fruit, variant: p.farmStage,
        stage: s.stage,
    }
    return Object.fromEntries(Object.entries(values).map(([key, value]) => [key, round(value ?? null)]))
}

// Each day holds only what differs from the recorded day before it.
function year(species, seed, options) {
    let last = {}
    const rows = {}
    for (const day of days) {
        const now = state(species, seed, { day, ...options(day) })
        const changed = Object.entries(now).filter(([key, value]) => last[key] !== value)
        if (changed.length) rows[day] = Object.fromEntries(changed)
        last = now
    }
    return rows
}

const lines = []
for (const [species, { winter, planted, habit, warmSeason }] of Object.entries(calendar)) {
    const line = (seed, cutback, ahead) => {
        const options = (day) => ({
            ...(cutback && { cutback }), ...(ahead && { siteDay: Math.min(365, day + ahead) }) })
        lines.push(JSON.stringify({ species, seed, cutback, ahead, days: year(species, seed, options) }))
    }
    line(5)
    // Only plants of open ground differ from seed to seed.
    if (habit || warmSeason) { line(77001); line(999983) }
    if (winter === 'standing' && !planted) { line(5, 79); line(5, 79, 6) }
}
writeFileSync(new URL('../tests/seasons.json', data),'[\n' + lines.join(',\n') + '\n]\n')
