// Plans for bamboos, after src/nature/{canopy,paramo}.js of ProcThreeTree. The numbers of their
// branches and leaves are in src/nature/catalog.js. `flora_plan_bamboos.wesl` draws them.
import { all, grid, herb, times } from './plan-layout.mjs'
import { leaf, strap, traced } from './plan-growth.mjs'

const tables = {
    blade: strap({ rows: 5, cols: 2, fold: 0.24 }),
    husk: strap({ rows: 3, cols: 2, fold: 0.6 }),
}
const thicket = { blade: strap({ rows: 7, cols: 4, fold: 0.34, power: 0.8 }), husk: tables.husk }

// Thickness of the culms in metres.
const girths = { giant: 0.24, moso: 0.135, black: 0.047, golden: 0.036, timber: 0.105, striped: 0.078, belly: 0.055, fountain: 0.014 }
// The most joints that a culm can have. How many it has depends on the height that is asked for.
const joints = 76

function bamboo(s) {
    const branches = Math.min(36, Math.round(9 + s.height * 1.25)), tall = s.height > 12
    const forks = tall ? 8 : 4, blades = tall ? 12 : 9
    const leafLength = s.form === 'giant' ? 0.39 : s.form === 'fountain' ? 0.092 : tall ? 0.193 : 0.158
    const spray = all(grid(2, 3), times(blades, leaf(tables.blade)))
    return {
        numbers: { girth: girths[s.form], branches, forks, blades, leafLength },
        space: times(s.count, all(
            traced(5 * joints, 12), times(joints - 1, grid(1, 12)),
            times(branches, all(grid(1, 4), times(forks + 1, spray))), spray)),
        tables,
    }
}
// Páramo Bamboo, a thicket of fine canes. Every fifth one has a dark panicle.
const chusquea = (s) => ({
    numbers: { girth: 0, branches: 0, forks: 0, blades: 0, leafLength: 0 },
    space: all(
        times(s.count, all(traced(20, 8), times(9, all(grid(1, 5), grid(1, 4), times(8, leaf(thicket.blade)))))),
        times(Math.ceil((s.count - 2) / 5), all(grid(1, 7), times(23, leaf(tables.husk))))),
    tables: thicket,
})

const forms = ['moso', 'black', 'golden', 'giant', 'timber', 'belly', 'striped', 'fountain', 'chusquea']
const species = ['Moso Bamboo', 'Black Bamboo', 'Golden Bamboo', 'Giant Bamboo', 'Japanese Timber Bamboo',
    'Buddha Belly Bamboo', 'Striped Bamboo', 'Fountain Bamboo', 'Páramo Bamboo']
export const bamboos = (nature) => Object.fromEntries(species.map((name) => {
    const s = nature[name], form = forms.indexOf(s.form)
    const { numbers, space, tables } = s.form === 'chusquea' ? chusquea(s) : bamboo(s)
    return [name, herb('bamboos', s, form, s.count, space, { numbers: { form, count: s.count, width: s.width, ...numbers }, tables })]
}))
