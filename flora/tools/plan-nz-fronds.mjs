// Plans for the ground ferns of New Zealand, after src/nature/new-zealand-ferns.js of
// ProcThreeTree. `flora_plan_fronds.wesl` draws them.
import { all, bead, grid, herb, times } from './plan-layout.mjs'

const { ceil, max, min, round, sin, PI } = Math

const rib = grid(12, 5), scale = grid(1, 1)
const koru = (scales) => all(grid(44, 6), times(scales, scale))
// The most segments that the divisions of a frond can have, for ranks of `pairs` pairs.
const ranked = (pairs, stagger, most) => all(...[...Array(2 * pairs)].map((_, i) =>
    most(((i >> 1) + 0.5 + (i % 2 ? stagger : -stagger)) / pairs)))
const feather = (reach) => all(grid(5, 4), times(2 * max(6, round(reach / 0.066)) + 1, grid(5, 2)))
const tiers = (n) => n + ceil(0.45 * n)

// For each form the parts that bend on their own, and the space for all of it, with `n` fronds.
// The order is that of the constants in the shader.
const forms = {
    nzCrown: [(n) => n + 12, (n) => all(grid(10, 12), times(40, grid(1, 2)), times(n, all(rib, times(88, grid(4, 2)))),
        times(8, all(koru(14), times(52, grid(2, 2)))), times(3, all(rib, times(60, all(grid(2, 2), grid(3, 2))))))],
    nzKiokio: [(n) => n + 1 + ceil(n / 7), (n) => all(times(26, grid(2, 2)), times(n, all(grid(14, 5), times(34, grid(8, 2)))),
        times(ceil(n / 7), all(rib, times(48, grid(5, 2)))))],
    nzHen: [(n) => n, (n) => times(n, all(rib,
        ranked(15, 0.22, (u) => all(grid(3, 1), times(2 * max(3, round(8 * (1 - 0.7 * u ** 1.4))) + 1, grid(3, 2)))),
        times(7, all(bead(4, 2), times(3, all(scale, times(3, grid(2, 2))))))))],
    nzShining: [(n) => n + 2, (n) => all(times(n, all(rib, times(21, grid(9, 4)))), koru(20), koru(16))],
    nzPlume: [(n) => n + 3, (n) => all(grid(8, 12), koru(26), koru(26), times(n, all(rib, ranked(25, 0.22, (u) => {
        const reach = 0.168 * sin(PI * min(1, 0.03 + 0.97 * u) ** 0.86) ** 0.85 * 1.14 + 0.008
        return all(grid(3, 1), times(4 * max(3, round(14 * reach / 0.168)), scale))
    }))))],
    nzKidney: [(n) => n, (n) => times(n, all(grid(4, 3), grid(3, 4), grid(5, 24), times(25, scale)))],
    nzKing: [(n) => n + 2, (n) => all(bead(14, 8), times(12, bead(6, 4)), koru(40),
        times(n, all(grid(18, 8), ranked(8, 0.12, (u) => feather(0.72 * (1 - 0.6 * u ** 1.7) * 1.04)), feather(0.4))))],
    nzButton: [(n) => n, (n) => times(n, all(rib, times(16, scale), times(2 * 23, grid(6, 4))))],
    nzUmbrella: [tiers, (n) => times(tiers(n), all(grid(5, 5), bead(5, 3),
        times(4, all(grid(2, 4), times(3, all(grid(6, 4), times(2 * 33, grid(2, 1))))))))],
}

const names = Object.keys(forms)
const species = ['Crown Fern', 'Kiokio', 'Hen and Chickens Fern', 'Shining Spleenwort', 'Prince of Wales Feathers',
    'Kidney Fern', 'King Fern', 'Button Fern', 'Umbrella Fern']
export const groundFerns =(nature) => Object.fromEntries(species.map((name) => {
    const s = nature[name], [limbs, space] = forms[s.form]
    return [name, herb('fronds', s, names.indexOf(s.form), limbs(s.count), space(s.count))]
}))
