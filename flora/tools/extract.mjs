// Run with Node against a local TreeGen checkout with its pinned dependencies installed.
// The generated profiles are embedded by Rust. The application never calls Node.
import { resolve } from 'node:path'
import { pathToFileURL } from 'node:url'
import { writeFileSync, readFileSync } from 'node:fs'
import { execFileSync } from 'node:child_process'

const revision = '255c8568de9326f328588ce5be78ea827061c4a4'
const root = resolve(process.argv[2] ?? '../ProcThreeTree')
const base = pathToFileURL(root + '/')
const load = (path) => import(new URL(path, base))
const { version } = JSON.parse(readFileSync(new URL('package.json', base)))
if (version !== '2.17.2') throw Error('Expected ProcThreeTree 2.17.2')
if (
    process.argv.includes('--check-revision') &&
    execFileSync('git', ['-C', root, 'rev-parse', 'HEAD'], { encoding: 'utf8' }).trim() !== revision
)
    throw Error('Unexpected TreeGen revision')
const { rules, plantLimits, limits } = await load('src/rules.js')
const { integers, barkKeys, bladeDefaults } = await load('src/designer.js')
const profiles = {}
const targets = ['English Oak', 'Douglas Fir', 'Salal', 'Western Sword Fern']
const keys = new Set()
for (const name of targets) {
    const settings = rules({ species: name })
    const bounds = Object.fromEntries(
        Object.keys(settings)
            .filter((key) => Object.hasOwn(limits, key))
            .map((key) => [key, plantLimits(name, key)]),
    )
    const key = 'tg_' + name.toLowerCase().replace(/[^a-z0-9]+/g, '_')
    if (keys.has(key)) throw Error('Duplicate recipe key ' + key)
    keys.add(key)
    profiles[name] = { key, settings, bounds }
}
const result = {
    revision,
    version,
    integers: [...integers],
    barkKeys,
    bladeKeys: Object.keys(bladeDefaults),
    profiles,
}
const out = new URL('../crates/procgena_flora/data/profiles.json', import.meta.url)
writeFileSync(out, JSON.stringify(result, null, 2) + '\n')
