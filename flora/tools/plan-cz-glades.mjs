// Plans for flowers of glades and banks, after src/plants/countries/cz-glades.js of
// ProcThreeTree. `flora_plan_glades.wesl` draws them. The geraniums and meadow saxifrage have
// plans without a layout.
import { all, bead, blade, either, grid, layout, nothing, times, tube, when } from './plan-layout.mjs'

// The order is that of the constants in the shader.
const forms = ['carthusian', 'maiden', 'repens', 'cinquefoil', 'columbine', 'pratensis', 'cyparissias']

function glade(s) {
    const { form } = s
    const cluster = form === 'carthusian', pink = cluster || form === 'maiden', cinquefoil = form === 'cinquefoil'
    const runner = cinquefoil || form === 'repens', columbine = form === 'columbine', pasque = form === 'pratensis'
    const spurge = form === 'cyparissias'
    const numbers = {
        form: forms.indexOf(form), root: runner ? 0.48 : 0.087, reach: runner ? 0.091 : pink ? 0.56 : 0.45,
        basal: pink ? 7 : spurge ? 0 : 3, nodes: spurge ? 14 : 6, girth: pasque ? 0.009 : pink ? 0.0031 : 0.0056,
    }
    const small = { rows: 5, cols: 2 }, tiny = { rows: 4, cols: 2 }
    const blades = {
        leaflet: { shape: 0.53, flare: 0.74, serration: 0.24, rows: 14, cols: 2 },
        basalLeaf: { rows: 7, cols: 2 }, stemLeaf: { rows: 6, cols: 2 }, small, tiny, hair: { rows: 2, cols: 1 },
        frond: { rows: 4, cols: 2, shape: 0.64 }, sepal: { rows: 4, cols: 2, flare: -0.55 },
        headBract: { rows: 5, cols: 2, flare: -0.65 }, cup: { rows: 5, cols: 4, shape: 0.42, flare: -0.57, fold: 0.34 },
        plume: { rows: 5, cols: 1 }, petalSepal: { panel: 1, rows: 9, shape: 0.84, ripple: 0.051 },
    }

    const stalk = tube(5)
    const fan = grid(4, 3 * (runner ? 8 : 6))
    const foliage = all(stalk, cinquefoil ? times(5, blade(blades.leaflet))
        : times(3, all(stalk, columbine ? times(3, all(stalk, fan)) : fan)))
    const anthers = (n) => times(n, all(tube(3), bead(5, 3)))
    const bloom = all(
        pink ? all(tube(8), times(5, blade(small))) : all(bead(6, 3), times(cinquefoil ? 10 : 5, blade(blades.sepal))),
        either(bead(7, 4), all(times(s.count, pink ? grid(8, 14) : grid(6, 10)), bead(9, 5), anthers(runner ? 18 : 10))))
    const bell = either(bead(10, 6), all(times(s.count, columbine ? all(grid(12, 8), blade(blades.petalSepal))
        : all(grid(9, 6), times(16, blade(blades.hair)))), tube(6), anthers(23)))
    const nodding = all(times(7, all(stalk, when(pasque, times(10, blade(blades.hair))))), bell)
    const ruff = all(stalk, times(5 * 2 * 3, blade(blades.frond)))
    const spurgeHead = times(s.count, all(stalk, blade(small), times(2, all(blade(small), stalk, times(2, blade(blades.cup)),
        bead(6, 3), times(4, bead(4, 2))))))

    const top = spurge ? spurgeHead : pasque || columbine ? nodding : cluster ? all(times(9, blade(blades.headBract)),
        times(6, all(stalk, bloom))) : bloom
    const basal = pink ? blade(blades.basalLeaf) : pasque ? ruff : foliage
    const branches = form === 'maiden' || form === 'repens' || columbine ? times(2, all(times(2, stalk), columbine ? nodding : bloom)) : nothing
    return layout('glades', s, {
        crowd: 1.3, drift: 0.17,
        fading: {
            amount: 0.39, ripe: 0.94, dry: 0.94, leaf: '#c6a46c', petal: spurge ? '#df7054' : '#c6a46c', dryPetal: '#c6a46c',
            core: '#c6a46c',
        },
        numbers, blades,
        colours: { straw: '#c6a46c', stalkTint: '#bcb876', silk: '#eee6d7', husk: '#703942', bract: '#532b35' },
        stem: all(when(runner, all(times(2, stalk), foliage)), times(numbers.basal, basal), times(numbers.nodes, stalk),
            when(spurge, all(times(14 * 4, blade(small)), times(2, all(stalk, times(18, blade(tiny)))))),
            when(pink, times(10, blade(blades.stemLeaf))), when(pasque, times(4, ruff)),
            when(columbine || form === 'repens', times(3, foliage)), branches, top),
    })
}

const species = ['Carthusian Pink', 'Maiden Pink', 'Creeping Buttercup', 'Creeping Cinquefoil', 'Common Columbine',
    'Small Pasque Flower', 'Cypress Spurge']
export const glades = (cover) => Object.fromEntries(species.map((name) => [name, glade(cover[name])]))
