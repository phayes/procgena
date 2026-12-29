// Plans for two tree ferns and a fern with whole leaves, after src/nature/ecuador-ferns.js of
// ProcThreeTree. `flora_plan_tree_ferns.wesl` draws them.
import { all, grid, herb, times } from './plan-layout.mjs'
import { hair, leaf, net, strap, traced } from './plan-growth.mjs'

const blade = strap({ rows: 32, cols: 6, tile: 3, power: 0.548, ripple: 0.1, flare: 0.482, look: 'scallopedRim' })

// The stalk of a frond, and the ribs of its 19 pairs of pinnae with their pinnules.
let pinnules = 0
for (let j = 0; j < 19; j++) for (const side of [-1, 1]) {
    const u = (j + 0.48 + 0.236 * side) / 19
    pinnules += 2 * Math.max(4, Math.round(13 * (1 - 0.55 * u ** 3)))
}
const frond = all(traced(17, 5), times(38, hair()), times(pinnules, hair(1)))
const treeFern = (n) => [n + 1, all(traced(18, 12), times(122, net(4, 5, 25)), times(3, all(grid(1, 7), traced(18, 10))), times(n, frond))]

// For each form, how many parts bend on their own and the space for everything.
const forms = { caracasana: treeFern, arborea: treeFern, serratum: (n) => [n, times(n, leaf(blade))] }

const names = Object.keys(forms)
const species = ['Cyathea caracasana', 'Cyathea arborea', 'Asplenium serratum']
export const treeFerns = (nature) => Object.fromEntries(species.map((name) => {
    const s = nature[name]
    return [name, herb('tree_ferns', s, names.indexOf(s.form), ...forms[s.form](s.count), { tables: { blade } })]
}))
