// Reference probes for the Rust and GPU tests. Run against the checkout
// used for extract.mjs. Probes are stored as data, never rendered at runtime.
import { readFileSync, writeFileSync } from 'node:fs'
import { execFileSync } from 'node:child_process'
import { pathToFileURL } from 'node:url'
import { resolve } from 'node:path'
const root = resolve(process.argv[2] ?? '../ProcThreeTree')
const source = pathToFileURL(root + '/')
const out = new URL('../crates/procgena_flora/data/', import.meta.url)
const { profiles, revision, version } = JSON.parse(readFileSync(new URL('profiles.json', out)))
if (JSON.parse(readFileSync(new URL('package.json', source))).version !== version)
    throw Error('Regenerate the profiles from the same TreeGen release')
if (
    process.argv.includes('--check-revision') &&
    execFileSync('git', ['-C', root, 'rev-parse', 'HEAD'], { encoding: 'utf8' }).trim() !== revision
)
    throw Error('Generator revision differs from the extracted profiles')
const { generateMaps } = await import(new URL('src/maps.js', source))
const { grow } = await import(new URL('src/grow.js', source))
const { readProject } = await import(new URL('editor/projects.js', source))
const { rules } = await import(new URL('src/rules.js', source))
const rows = []
const cases = Object.keys(profiles).map((species) => ({ species, detail: 'balanced' }))
cases.push(
    { species: 'Western Sword Fern', detail: 'closeup' },
    { species: 'Salal', leafSource: 'English Oak' },
    { species: 'English Oak', leafSource: 'Salal' },
    { species: 'Salal', organ: 'none' },
)
for (const recipe of cases) {
    const input = { ...recipe, resolution: 128 }
    const p = rules(input)
    const { wood, foliage, leaves } = grow(p)
    const row = {
        input,
        seed: p.seed,
        wood: wood.index.count / 3,
        foliage: foliage.index.count / 3,
        leaves,
        maps: {},
    }
    for (const slot of wood.index.count && !input.leafSource && !input.organ
        ? ['bark', 'leaf']
        : ['leaf']) {
        const tex = generateMaps(p, slot)
        const probes = [0, 2003, 3201, 4016, 4983, 7203, 8100, 13542, 16110]
        const pixels = tex.albedo.image.data
        const coverage = (a) =>
            a.reduce((count, v, i) => count + Number(i % 4 === 3 && v >= 110), 0)
        row.maps[slot] = {
            visible: coverage(pixels),
            levels: tex.albedo.mipmaps.slice(1).map((m) => coverage(m.data)),
            probes: probes.map((i) => [
                i,
                ...['albedo', 'normal', 'orm'].flatMap((k) => [
                    ...tex[k].image.data.slice(4 * i, 4 * i + 4),
                ]),
            ]),
        }
    }
    rows.push(row)
}
const saved = JSON.parse(readFileSync(new URL('docs/files/woodland-oak.json', source)))
const legacy = readProject(saved)
const { wood, foliage } = grow(legacy)
const woodland = {
    recipe: saved,
    heightMode: legacy.heightMode,
    triangles: (wood.index.count + foliage.index.count) / 3,
}
writeFileSync(
    new URL('reference.json', out),
    JSON.stringify({ revision, rows, woodland }, null, 2) + '\n',
)
