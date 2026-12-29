// Plans for plants of the spiny thickets of Madagascar, after src/nature/thicket.js of
// ProcThreeTree. `flora_plan_thicket.wesl` draws them.
import { all, grid, herb, times } from './plan-layout.mjs'
import { corolla, hair, leaf, net, strap, traced, trumpet } from './plan-growth.mjs'
import { pulp } from './plan-flesh.mjs'

const tuft = pulp({ rows: 4, cols: 6, bend: -0.2 })
const petals = {
    cobble: corolla({ width: 0.44, round: 6, rows: 5, cols: 4 }),
    pachypodium: corolla({ width: 0.42, round: 4.5, waist: 0.8, curl: 0.25, rows: 5, cols: 3 }),
}
const crown = (column) => strap({ rows: 12, cols: 6, power: 0.594, flare: column ? 0 : 0.59, look: 'stripe' })

const closedNet = (rows, cols) => net(rows, cols, (rows + 1) * cols)
const spines = (n) => times(2 * n, grid(1, 4))

// A rod and all that grows from it. On the last ones at most 12 of the spines fit, and 6 leaves.
function rod(depth) {
    const own = depth > 2 ? closedNet(7, 9) : depth ? closedNet(5, 6) : closedNet(8, 6)
    return all(own, times(depth ? (depth < 3 ? 12 : 0) : 18, hair(1)), times(depth ? (depth > 1 ? 3 : 2) : 0, depth ? rod(depth - 1) : grid(0, 0)))
}

// The space for a tree with arms that carry `leaves` leaves, and a spine at every `spiny`th.
const spinyTree = (arms, rows, cols, leaves, spiny) => [arms + 1, all(traced(9, 12),
    times(arms, all(closedNet(rows, cols), times(leaves, grid(2, 1)), times(Math.ceil(leaves / spiny), hair(1)))))]

// The space for a pachypodium. `foot` is that of its trunk, `leaves` how many each branch has,
// and `flowers` how many are on each of the `heads` flower stalks.
const pachypodium = (count, foot, prickles, leaves, heads, flowers) => [count + 1, all(foot,
    times(count, all(traced(14, 8), spines(prickles), times(leaves, leaf(crown(false))))),
    times(heads, all(grid(1, 7), times(flowers, all(trumpet(4, 6), times(5, leaf(petals.pachypodium)))))))]
const bole = (prickles) => all(closedNet(22, 17), spines(prickles))
const flask = closedNet(18, 22)
// Every third branch of most of them has no flowers.
const flowering = (n) => n - Math.floor((n + 1) / 3)

// For each form the stalks that bend on their own, and the space for all of them.
const forms = {
    dumosa: () => [1, rod(4)],
    ascendens: (n) => spinyTree(2 * n, 11, 6, 300, 3),
    didierea: (n) => spinyTree(n, 16, 7, 660, 4),
    brevicaule: () => [1, all(closedNet(9, 22), times(40, all(grid(11, 16), times(3, leaf(tuft)))),
        times(7, all(grid(1, 6), times(5, leaf(petals.cobble)))))],
    lamerei: (n) => pachypodium(n, bole(123), 37, 26, flowering(n), 3),
    geayi: (n) => pachypodium(n, bole(123), 37, 48, 0, 0),
    rutenbergianum: (n) => pachypodium(n, bole(123), 37, 26, flowering(n), 3),
    rosulatum: (n) => pachypodium(n, flask, 19, 11, flowering(n), 4),
    densiflorum: (n) => pachypodium(n, flask, 19, 7, flowering(n), 4),
    horombense: (n) => pachypodium(n, flask, 19, 11, flowering(n), 4),
    baronii: (n) => pachypodium(n, bole(57), 19, 11, n, 4),
}

const names = Object.keys(forms)
const species = ['Alluaudia dumosa', 'Alluaudia ascendens', 'Madagascar Octopus Tree', 'Pachypodium brevicaule',
    'Madagascar Palm', 'Pachypodium geayi', 'Pachypodium rutenbergianum', 'Elephant’s Foot Plant',
    'Pachypodium densiflorum', 'Pachypodium horombense', 'Pachypodium baronii']
export const thicket = (nature) => Object.fromEntries(species.map((name) => {
    const s = nature[name], tables = {
        leaf: crown(s.form === 'geayi'), petal: petals[s.form === 'brevicaule' ? 'cobble' : 'pachypodium'], tuft,
    }
    return [name, herb('thicket', s, names.indexOf(s.form), ...forms[s.form](s.count), { tables })]
}))
