// Plans for the herbs of New Zealand with long leaves and tall flowers, after
// src/nature/new-zealand-alpine.js of ProcThreeTree. `flora_plan_lilies.wesl` draws them.
import { all, bead, grid, herb, times } from './plan-layout.mjs'

const hair = grid(1, 1), stamen = grid(2, 1)

// For each form the leaves and stalks that bend on their own besides `count`, and the space for
// `n` leaves with everything else. The order is that of the constants in the shader.
const collar = grid(9, 4)
const buttercup = all(times(5, grid(3, 2)), times(2 * 11, grid(8, 4)), bead(8, 5), times(46, stamen))
const rayedStar = all(times(6, grid(5, 2)), times(12, hair))
const iris = all(times(3, grid(5, 4)), times(3, grid(3, 2)), times(3, stamen))
const spear = grid(4, 2)
const forms = {
    alpineLyallii: [5, (n) => all(times(n, all(grid(6, 6), grid(7, 48))),
        times(5, all(grid(8, 7), times(6, collar), times(7, all(grid(5, 5), buttercup)))))],
    alpineHortensia: [6, (n) => all(times(n, all(grid(6, 7), grid(14, 44))),
        times(6, all(grid(7, 7), times(3, grid(6, 4)), times(58, all(hair, grid(3, 20), bead(4, 2))))))],
    alpineCirratum: [4, (n) => all(times(n, grid(12, 4)),
        times(4, all(grid(11, 6), times(14, all(grid(4, 4), grid(3, 2))), times(14 * 11, all(grid(2, 1), rayedStar)))))],
    alpineIxioides: [7, (n) => all(times(n, grid(8, 2)),
        times(7, all(grid(8, 5), times(6, grid(3, 2)), times(18, all(grid(1, 3), iris)))))],
    alpineRossii: [10, (n) => all(times(n, grid(12, 6)),
        times(10, all(grid(5, 8), grid(7, 9), times(170, all(grid(1, 12), times(3, hair))))))],
    alpineFragrans: [4, (n) => all(times(2 * n, grid(15, 6)),
        times(4, all(grid(7, 7), times(9, all(grid(1, 5), times(17, bead(6, 4)))))))],
    alpineAurea: [3, (n) => all(times(5 * n, spear),
        times(3, all(grid(10, 8), times(46, all(times(3, spear), times(3, hair), times(9, bead(5, 3)))))))],
}

const names = Object.keys(forms)
const species = ['Mount Cook Lily', 'Chatham Island Forget-me-not', 'Rengarenga', 'New Zealand Iris', 'Ross Lily',
    'Kakaha', 'Golden Speargrass']
export const lilies = (nature) => Object.fromEntries(species.map((name) => {
    const s = nature[name], [more, space] = forms[s.form]
    return [name, herb('lilies', s, names.indexOf(s.form), s.count + more, space(s.count))]
}))
