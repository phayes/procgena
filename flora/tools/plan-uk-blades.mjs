// Plans for orchids and other flowers with sword-shaped leaves, after
// src/plants/countries/uk-blades.js of ProcThreeTree. `flora_plan_orchids.wesl` draws them. The
// larkspur has a plan without a layout.
import { all, bead, blade, either, grid, layout, times, tube, when } from './plan-layout.mjs'

// The order is that of the constants in the shader.
const forms = ['snowflake', 'spottedOrchid', 'marshOrchid', 'gladiolus', 'sisyrinchium']

function orchid(s) {
    const { form } = s
    const snow = form === 'snowflake', sword = form === 'gladiolus', eye = form === 'sisyrinchium'
    const spotted = form === 'spottedOrchid', orchids = spotted || form === 'marshOrchid'
    const leaves = eye ? 8 : sword ? 5 : 6
    const blades = {
        leaf: orchids ? { shape: 0.63, flare: -0.47, fold: 0.38, rows: 12 }
            : { rows: 16, shape: snow ? 0.21 : 0.48, flare: snow ? 0 : -0.97, fold: 0.36 },
        spathe: {},
        sideBract: { rows: 5, cols: 2, flare: -0.81, fold: 0.49 }, bract: { rows: 5, cols: 2, flare: -0.91, fold: 0.47 },
        wing: { panel: 1, rows: 5, cols: 2 }, upperWing: { panel: 1, rows: 4, cols: 2 },
        hoodPetal: { panel: 1, fold: -0.55, rows: 5, cols: 2 },
    }
    const leaf = spotted ? grid(28, 12) : blade(blades.leaf)
    const face = orchids
        ? all(times(2, all(blade(blades.wing), blade(blades.upperWing))), blade(blades.hoodPetal), grid(12, 16), tube(5), bead(7, 4))
        : all(times(6, grid(9, 8)), bead(7, 4), times(3, all(tube(4), bead(6, 4))))
    const flower = all(either(tube(5), all(tube(6), tube(8))), either(bead(7, 4), face))
    const bells = all(blade(blades.spathe), times(s.count, all(times(10, tube(5)), bead(9, 5),
        times(6, all(grid(12, 8), tube(4), bead(5, 3))))))
    const spike = times(s.count, all(when(eye, blade(blades.sideBract)), blade(blades.bract), times(eye ? 4 : 1, flower)))
    return layout('orchids', s, {
        crowd: 1.4, drift: 0.22, fading: { amount: 0.53, dry: 0.94, leaf: '#b59954', petal: '#dcb88a', core: '#95612e' },
        numbers: { form: forms.indexOf(form), leaves, spikeStart: orchids ? 0.78 : eye ? 0.53 : 0.64 },
        blades,
        colours: { stalkTint: '#bdd272', ivory: '#fff7ec', pollen: '#f4be22' },
        stem: all(times(12, tube(6)), times(leaves, leaf), snow ? bells : spike),
    })
}

const species = ['Summer Snowflake', 'Common Spotted Orchid', 'Southern Marsh Orchid', 'Byzantine Gladiolus',
    'Pale Yellow-Eyed Grass']
export const orchids = (cover) => Object.fromEntries(species.map((name) => [name, orchid(cover[name])]))
