// Plans for the low herbs of the New Zealand mountains, after src/nature/new-zealand-alpine.js of
// ProcThreeTree. `flora_plan_alpines.wesl` draws them.
import { all, bead, grid, herb, times } from './plan-layout.mjs'

const hair = grid(1, 1), stamen = grid(2, 1)
const daisy = (rays, rows, florets) => all(bead(9, 4), times(rays, grid(rows, 2)), bead(10, 5), times(florets, grid(1, 5)))
const second = (n) => Math.round(0.62 * n)
const cup = all(grid(1, 4), grid(2, 6), times(5, grid(3, 2)), times(5, grid(6, 4)), grid(1, 5), times(10, hair))
const foxglove = all(grid(4, 4), times(5, grid(3, 2)), grid(2, 8), times(5, grid(5, 4)), bead(6, 2), times(4, stamen))

// For each form the parts that bend on their own, and the space for all of it, with `n` leaves,
// lobes or buds. The order is that of the constants in the shader.
const forms = {
    alpineSemicordata: [(n) => n + second(n) + 5, (n) => all(times(n + second(n), all(grid(9, 8), grid(9, 2))),
        times(5, all(grid(8, 7), times(8, grid(4, 2)), daisy(44, 3, 60))))],
    alpineEximia: [() => 1, (n) => all(times(n, grid(8, 8)),
        times(16 * Math.ceil(n / 11) + 3 * Math.ceil(n / 7), all(bead(5, 2), times(6, hair))))],
    alpineGrandiceps: [() => 16, (n) => all(grid(4, 22), times(11 * n, grid(3, 2)),
        times(15, all(grid(4, 5), times(9, grid(3, 2)), times(10, grid(6, 8)), bead(9, 4),
            times(12, all(bead(7, 4), times(9, hair))))))],
    alpineCorymbifera: [(n) => n + 1, (n) => all(times(n, grid(8, 4)), grid(8, 8), times(10, grid(6, 4)), times(54, cup))],
    alpineSpeciosum: [(n) => n + 6, (n) => all(times(n, grid(13, 60)),
        times(6, all(grid(8, 7), times(4, grid(6, 4)), times(11, all(grid(1, 5), grid(4, 2), daisy(26, 2, 22))))))],
    alpineMacrophylla: [(n) => n + 4, (n) => all(times(n, all(grid(4, 5), grid(18, 8))),
        times(4, all(grid(9, 6), times(9, grid(18, 8)), times(13, foxglove))))],
    alpineAlbomarginata: [() => 21, (n) => all(times(6 * n, grid(6, 4)),
        times(15, all(grid(9, 4), times(3, grid(4, 2)), bead(7, 4), times(5, grid(2, 2)), grid(7, 30), grid(1, 4), times(3, hair))))],
    alpineTaylorii: [(n) => n + 1, (n) => all(times(6, grid(6, 18)),
        times(n, all(bead(10, 6), times(32, grid(7, 4)), times(17, bead(7, 7)))))],
}

const names = Object.keys(forms)
const species = ['Silver Mountain Daisy', 'Giant Vegetable Sheep', 'South Island Edelweiss', 'Snow Gentian',
    'Campbell Island Daisy', 'Mountain Foxglove', 'New Zealand Harebell', 'Woodrose']
export const alpines = (nature) => Object.fromEntries(species.map((name) => {
    const s = nature[name], [limbs, space] = forms[s.form]
    return [name, herb('alpines', s, names.indexOf(s.form), limbs(s.count), space(s.count))]
}))
