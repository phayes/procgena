// Plans for the grasses of pastures and streams, after src/plants/countries/uk-pasture.js of
// ProcThreeTree. `flora_plan_pasture.wesl` draws them.
import { all, blade, grass, strip, times, tube, when } from './plan-layout.mjs'

// The order is that of the constants in the shader.
const forms = ['floating', 'reed', 'creeping', 'cocksfoot', 'foxtail', 'fog', 'bent', 'fescue', 'brome']

// Panicles: tiers, rays in each tier, how far a ray reaches out and up as fractions of the
// length, spikelets on each ray, and the length of a spikelet in metres.
const panicles = {
    floating: [8, 1, 0.088, 0.29, 2, 0.028],
    reed: [8, 3, 0.39, 0.27, 6, 0.01],
    creeping: [6, 3, 0.205, 0.31, 4, 0.0029],
    fog: [8, 3, 0.217, 0.38, 5, 0.006],
    bent: [5, 3, 0.365, 0.23, 4, 0.0027],
    fescue: [6, 2, 0.17, 0.28, 3, 0.016],
    brome: [5, 2, 0.153, 0.34, 2, 0.024],
}
// Overlapping scales of a spikelet. Others are two short tubes.
const scales = { floating: 10, brome: 7, fescue: 5 }

function pasture(s) {
    const { form } = s
    const leaf = {
        rows: 10, cols: 2, fold: form === 'cocksfoot' ? 0.82 : 0.31, shape: form === 'reed' ? 0.23 : 0.42,
        flare: -0.6, ripple: form === 'fog' ? 0.13 : 0.071,
    }
    const runners = form === 'creeping' || form === 'floating'
    const leaves = form === 'reed' ? 5 : 3
    const [tiers, rays, width, lift, grains, grain] = panicles[form] ?? [0, 0, 0, 0, 0, 0]

    let top
    if (form === 'foxtail') top = all(times(6, tube(7)), times(170, all(strip(3), strip(2))), times(19, strip(2)))
    else if (form === 'cocksfoot') top = all(tube(5), times(6, all(tube(5), times(26, tube(3)))))
    else {
        const spikelet = times(scales[form] ?? 2, all(tube(scales[form] ? 4 : 3), when(form === 'brome', tube(3))))
        top = all(tube(5), times(tiers * rays, all(tube(3), times(grains, all(tube(3), spikelet)))))
    }
    return grass('pasture', s, {
        drift: 0.39, fading: { amount: 0.45, dry: 0.91, leaf: '#bc9755', petal: '#e2c18b', core: '#bc9755' },
        lush: [1.27, 0.38], seeded: 1.5,
        numbers: { form: forms.indexOf(form), tiers, rays, width, lift, grains, grain, scales: scales[form] ?? 0 },
        blades: { leaf },
        colours: {
            straw: '#bc9755', paleStalk: '#c3bc71', dullGreen: '#b9bfa6', silk: '#fffdf2', paleGreen: '#cfd3a0',
            cream: '#f4dec6', purple: '#884665',
        },
        // Runners along the ground, five for every two heads.
        plant: times(runners ? 5 : 0, tube(5)),
        stem: blade(leaf),
        head: all(times(2, tube(5)), times(leaves, all(tube(5), blade(leaf))), top,
            times(form === 'fog' ? 5 : 0, tube(3)), times(runners ? 2.5 : 0, tube(5))),
    })
}

const species = ['Floating Sweet-Grass', 'Reed Sweet-Grass', 'Creeping Bent', "Cock's-Foot", 'Meadow Foxtail',
    'Yorkshire Fog', 'Common Bent', 'Meadow Fescue', 'Upright Brome']
export const pastures = (cover) => Object.fromEntries(species.map((name) => [name, pasture(cover[name])]))
