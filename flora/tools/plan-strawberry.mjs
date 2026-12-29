// The plan for Virginia Wild Strawberry, after `woodland` in src/plants/herb.js of ProcThreeTree.
// Its leaflets are our own. `flora_plan_strawberry.wesl` draws it.
import { all, bead, blade, layout, times, tube } from './plan-layout.mjs'
import { ownLeaf, toothed } from './plan-growth.mjs'

const leaflet = toothed({ half: 0.27, veins: 7, teeth: 1, large: 0.22, small: 0, bare: 0.72, foot: 1.1, tip: 0.55, crease: 0.35, climb: 0.32, point: 0.9, belly: 0.7, skew: 0.12 })
const petal = { panel: 1, shape: 0.48, flare: 0.64, rows: 6 }

export const strawberries = (cover) => {
    const name = 'Virginia Wild Strawberry', s = cover[name]
    return { [name]: layout('strawberry', s, {
        crowd: 1.3, thin: 0.55, drift: 0.18,
        fading: { amount: 0.75, leaf: '#b99452', petal: s.tips, core: s.core },
        // Lengths are given in metres. `metre` is how many times the height of the plant that is.
        numbers: { metre: 1 / s.height },
        blades: { petal },
        colours: { runner: '#994f37', wilted: '#dec194' },
        tables: { leaflet },
        // Two runners, two stalks with three leaflets each, and a flower on its stalk.
        stem: all(times(5, tube(4)), times(6, ownLeaf(leaflet)), times(5, blade(petal)), bead()),
    }) }
}
