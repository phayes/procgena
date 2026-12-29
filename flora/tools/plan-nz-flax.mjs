// Plans for the two flaxes of New Zealand, after src/nature/new-zealand-scrub.js of
// ProcThreeTree. `flora_plan_flax.wesl` draws them.
import { all, bead, either, grid, herb, times } from './plan-layout.mjs'

const species = ['Harakeke', 'Wharariki']
export const flaxes = (nature) => Object.fromEntries(species.map((name, form) => {
    const s = nature[name], large = form === 0
    const leaves = s.count * (large ? 9 : 8), stems = large ? 6 : 4
    const flower = all(grid(3, 6), times(3, all(grid(2, 1), grid(3, 1))))
    const pod = grid(large ? 4 : 7, 6)
    const arm = all(grid(3, 5), grid(3, 1), times(large ? 9 : 7, all(grid(1, 3), either(pod, flower))))
    const stem = all(grid(10, 7), times(large ? 15 : 11, arm), bead(6, 4))
    return [name, herb('flax', s, form, leaves + stems, all(times(leaves, grid(large ? 11 : 10, 6)), times(stems, stem)))]
}))
