// Plans for berry plants, after `berries` in src/nature/edible.js of ProcThreeTree. Their leaves
// are our own, except those of the cranberry. `flora_plan_berries.wesl` draws them.
import { all, either, grid, herb, times } from './plan-layout.mjs'
import { ball, flower, hair, leaf, lobed, ownLeaf, petal, sheet, stamens, toothed, traced } from './plan-growth.mjs'

const calyx = sheet({ rows: 3, cols: 2, tip: 1 })
const openPetal = petal({ tip: 0.5 })
const smallPetal = petal({ tip: 0.55, rows: 4, cols: 2 })
const sepal = sheet({ tile: 0, tip: 1, rows: 4, cols: 2 })
const cranberryLeaf = sheet({ rows: 3, cols: 2, narrow: 0.5, widest: 0.5, tip: 0.55 })

const leaves = {
    raspberry: toothed({ half: 0.34, veins: 8, teeth: 2, large: 0.13, small: 0.09, bare: 0, foot: 0.45, tip: 0.85, crease: 0.8, climb: 0.26, point: 0.8, belly: 0, skew: 0.18 }),
    blackberry: toothed({ half: 0.36, veins: 8, teeth: 2, large: 0.07, small: 0.07, bare: 0.05, foot: 0.55, tip: 0.62, crease: 0.6, climb: 0.26, point: 0.6, belly: 0, skew: 0.1 }),
    woodberry: toothed({ half: 0.35, veins: 9, teeth: 1, large: 0.22, small: 0, bare: 0.3, foot: 0.95, tip: 0.66, crease: 0.75, climb: 0.32, point: 0.8, belly: 0.6, skew: 0.15 }),
    blackcurrant: lobed({ rows: 3, crease: 0.7, pleat: 0.07, count: 5, spread: 1.8, depth: 0.27, blunt: 1.25, outer: 0.6, heel: 0.22, teeth: 3, finer: 2, tooth: 0.08, small: 0.05, round: 1.2 }),
    redcurrant: lobed({ rows: 3, crease: 0.6, pleat: 0.07, count: 5, spread: 1.85, depth: 0.24, blunt: 1.7, outer: 0.66, heel: 0.2, teeth: 3, finer: 2, tooth: 0.075, small: 0.04, round: 1.8 }),
    gooseberry: lobed({ rows: 4, crease: 0.45, pleat: 0.08, count: 5, spread: 1.7, depth: 0.42, blunt: 1.9, outer: 0.7, heel: 0.24, teeth: 2, finer: 2, tooth: 0.14, small: 0.05, round: 1.9 }),
    cloudberry: lobed({ rows: 4, crease: 0.75, pleat: 0.16, count: 5, spread: 2, depth: 0.2, blunt: 1.8, outer: 0.8, heel: 0.24, teeth: 4, finer: 1, tooth: 0.075, small: 0, round: 1.5 }),
}

// Fruit, with the leaves at its stalk.
const fruit = {
    cloudberry: all(ball(4, 7), times(17, ball(4, 6)), times(5, leaf(calyx))),
    woodberry: all(ball(7, 11), times(26, ball(2, 4)), times(8, leaf(calyx))),
    raspberry: all(ball(6, 10), times(30, ball(3, 5)), times(5, leaf(calyx))),
    gooseberry: all(ball(6, 16), ball(2, 5)),
    currant: all(ball(5, 7), ball(2, 5)),
}

// A berry on a stalk of its own.
const stalkedCurrant = all(grid(1, 4), fruit.currant)

// The space for the leaflets of a leaf with its stalks, and for a group of fruit.
const compound = (shape, leaflets) => all(hair(2), times(leaflets, all(hair(1), ownLeaf(shape))))
const truss = (n) => all(traced(3, 1), times(n, all(hair(2), either(fruit.raspberry, all(flower(5, smallPetal), stamens(10))))))
const leafy = (shape) => all(hair(1), ownLeaf(shape))
const shoot = (shape, ...more) => all(grid(1, 7), times(3, leafy(shape)), ...more)
const openFlower = all(flower(5, openPetal, times(5, leaf(sepal))), stamens(18))

// For each form the number of stalks that bend on their own, and the space for all of them.
const forms = {
    woodberry: (n) => [3 * n, all(times(2 * n, all(traced(4, 5), compound(leaves.woodberry, 3))),
        times(n, all(traced(5, 5), either(openFlower, times(2, all(hair(2), fruit.woodberry))))))],
    cloudberry: (n) => [n, times(n, all(traced(4, 5), times(2, all(grid(1, 7), ownLeaf(leaves.cloudberry))),
        traced(5, 5), either(openFlower, fruit.cloudberry)))],
    cranberry: (n) => [2 * n, times(2 * n, all(traced(7, 4),
        times(6, all(hair(2), times(10, leaf(cranberryLeaf)), hair(2), fruit.currant))))],
    raspberry: (n) => [n, times(n, all(traced(17, 6), times(11, compound(leaves.raspberry, 5)), times(4, truss(4)), times(12, hair(1))))],
    blackberry: (n) => [n + 4, times(n + 4, all(traced(17, 6), times(3, compound(leaves.blackberry, 5)),
        times(12, compound(leaves.blackberry, 3)), times(4, truss(5)), times(26, hair(1))))],
    gooseberry: (n) => [n, times(n, all(traced(17, 6), times(3, leafy(leaves.gooseberry)),
        times(4, shoot(leaves.gooseberry, times(3, hair(1)), times(2, all(hair(1), fruit.gooseberry))))))],
    redcurrant: (n) => [n, times(n, all(traced(17, 6), times(3, leafy(leaves.redcurrant)),
        times(3, shoot(leaves.redcurrant, traced(4, 1), times(8, stalkedCurrant)))))],
    blackcurrant: (n) => [n, times(n, all(traced(17, 6), times(3, leafy(leaves.blackcurrant)),
        times(3, shoot(leaves.blackcurrant, traced(4, 1), times(6, stalkedCurrant)))))],
}

const names = Object.keys(forms)
const species = ['Wild Strawberry', 'Cloudberry', 'American Cranberry', 'Red Raspberry', 'Blackberry Bramble', 'Gooseberry',
    'Redcurrant', 'Blackcurrant']
export const berries = (nature) => Object.fromEntries(species.map((name) => {
    const s = nature[name], [limbs, space] = forms[s.form](s.count)
    const leaf = leaves[s.form] ?? leaves.raspberry
    // Every plan of a kind has the same tables, so a short one is filled up.
    const ownLeaf = [...leaf, ...Array(15 - leaf.length).fill(0)]
    return [name, herb('berries', s, names.indexOf(s.form), limbs, space,
        { tables: { calyx, openPetal, smallPetal, sepal, cranberryLeaf, ownLeaf } })]
}))
