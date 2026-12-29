// The plan for the bunchgrass of the Andean páramo, after src/plants/tussock.js of ProcThreeTree.
// `flora_plan_paramo.wesl` draws it.
import { all, blade, grass, times, tube } from './plan-layout.mjs'

const leaf = { rows: 11, ripple: 0.09, cols: 2, fold: 0.48, shape: 0.49 }
export const paramoGrasses = (cover) => ({
    'Páramo Grass': grass('paramo', { ...cover['Páramo Grass'], heads: 11 }, {
        drift: 0.3, stretched: true, fading: { amount: 0, dry: 0, leaf: '#000000', petal: '#000000', core: '#000000' },
        // 4 and 23 flower stems instead of 11. The numbers are rounded up.
        lush: [1.35, 0.3636363], seeded: 2.0909090,
        numbers: { rise: 0, arch: 0, panicle: 0 }, blades: { leaf },
        stem: blade(leaf), head: all(tube(5), times(9, all(tube(3), times(4, tube(4))))),
    }),
})
