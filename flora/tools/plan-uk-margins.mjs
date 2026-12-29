// Plans for plants of wet margins and shallow water, after src/plants/countries/uk-margins.js of
// ProcThreeTree. `flora_plan_margins.wesl` draws them.
import { all, bead, blade, either, layout, nothing, times, tube, when } from './plan-layout.mjs'

// The order is that of the constants in the shader.
const forms = ['umbel', 'scorpioid', 'axillary', 'spikelet', 'panicle', 'fringe', 'spike', 'raceme']

function margin(s) {
    const { form } = s
    const is = (...names) => names.includes(form)
    const rush = is('umbel'), sedge = is('spikelet'), plantain = is('panicle'), bean = is('fringe')
    const brook = is('axillary'), cress = is('raceme'), curled = is('scorpioid'), bistort = is('spike')
    const numbers = {
        form: forms.indexOf(form), petals: rush ? 6 : plantain ? 3 : cress || brook ? 4 : 5,
        stalkTint: sedge ? 0.07 : 0.32, girth: sedge ? 0.0022 : rush || plantain ? 0.005 : curled ? 0.004 : 0.009,
        raceme: bean ? 0.303 : bistort ? 0.218 : brook ? 0.196 : cress ? 0.121 : 0.092,
    }
    const blades = {
        leaf: { shape: brook || cress ? 0.39 : 0.68, flare: plantain || bistort ? -0.7 : 0.24, serration: brook ? 0.078 : 0,
            ripple: 0.083, rows: brook ? 16 : 10, cols: 4 },
        sword: { shape: 0.29, flare: -0.88, fold: 0.7, rows: 16, cols: 2 },
        petal: { panel: 1, shape: bean ? 0.83 : 0.46, flare: bean ? -0.42 : 0.93, ripple: 0.046, rows: bistort ? 4 : 7,
            cols: bistort ? 2 : 4 },
        hair: { rows: 3, cols: 1 }, bract: {}, glume: { rows: 4, cols: 2, fold: 0.46 },
    }

    const stalk = tube(6), leaf = blade(blades.leaf)
    const stamen = all(tube(3), bead(5, 3))
    const petal = all(blade(blades.petal), when(bean, times(14, blade(blades.hair))), when(plantain, times(2, stamen)),
        when(rush || bean || brook, stamen))
    const floret = either(bead(6, 4), all(when(bean, stalk), bead(7, 3), when(curled, bead(6, 3)), times(numbers.petals, petal)))
    const raceme = times(s.count, all(times(2, stalk), either(stalk, floret)))
    const foliage = cress ? all(stalk, times(5, leaf)) : all(stalk, leaf)

    const basal = rush ? times(12, blade(blades.sword)) : plantain ? times(7, all(stalk, leaf))
        : when(bean, times(4, all(stalk, times(3, leaf))))
    const leafy = sedge || rush || plantain || bean ? 0 : bistort ? 5 : brook ? 20 : 8
    const branches = brook || cress || curled ? times(2, all(times(2, stalk), when(!brook, times(2, foliage)), raceme)) : nothing
    const top = rush ? all(times(3, blade(blades.bract)), times(s.count, all(stalk, floret)))
        : sedge ? all(bead(7, 5), times(s.count, blade(blades.glume)))
        : plantain ? times(s.count * 3, all(stalk, times(6, all(stalk, floret)))) : when(!brook, raceme)
    return layout('margins', s, {
        crowd: 1.4, drift: 0.19, fading: { amount: 0.43, ripe: 0.22, dry: 0.92, leaf: '#af8b48', petal: '#deb285', core: '#936934' },
        numbers, blades,
        colours: {
            stemTint: brook || bistort || bean ? '#a24243' : '#b1c965', sheath: '#934b39', oldSheath: '#926533',
            bud: rush ? '#ae426b' : '#ef96ae', oldBud: '#cf9c74',
        },
        stem: all(times(10 + (sedge ? 1 : bistort ? 5 : 0), stalk), basal, times(leafy, foliage), branches, top),
    })
}

const species = ['Flowering Rush', 'Water Forget-Me-Not', 'Brooklime', 'Common Spike-Rush', 'Water Plantain', 'Bogbean',
    'Amphibious Bistort', 'Watercress']
export const margins = (cover) => Object.fromEntries(species.map((name) => [name, margin(cover[name])]))
