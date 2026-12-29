// Plans for the grasses of pastures and streams, which ProcThreeTree draws with code of its own
// in src/plants/countries/uk-pasture.js. `flora_plan_pasture.wesl` places them.
import { all, grass, leaf, rod, times } from './plan-models.mjs'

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
    const blade = {
        rows: 10, cols: 2, fold: form === 'cocksfoot' ? 0.82 : 0.31, shape: form === 'reed' ? 0.23 : 0.42,
        flare: -0.6, ripple: form === 'fog' ? 0.13 : 0.071,
    }
    const runners = form === 'creeping' || form === 'floating'
    const leaves = form === 'reed' ? 5 : 3

    let top
    if (form === 'foxtail') top = all(times(6, rod(7)), times(170, [2, 18]), times(19, [1, 6]))
    else if (form === 'cocksfoot') top = all(rod(5), times(6, all(rod(5), times(26, rod(3)))))
    else {
        const [tiers, rays, , , grains] = panicles[form]
        const spikelet = times(scales[form] ?? 2, all(rod(scales[form] ? 4 : 3), form === 'brome' ? rod(3) : [0, 0]))
        top = all(rod(5), times(tiers * rays, all(rod(3), times(grains, all(rod(3), spikelet)))))
    }
    return grass(s, forms.indexOf(form), {
        layout: 'pasture',
        stems: { n: s.count, up: true, times: { lush: 1.27 } },
        heads: { n: s.heads, up: true, times: { lush: 0.38, seeded: 1.5 } },
        fade: { dry: 0.91 },
        numbers: [...(panicles[form] ?? [0, 0, 0, 0, 0, 0]), scales[form] ?? 0],
        colours: ['#bc9755', '#c3bc71', '#e2c18b', '#b9bfa6', '#fffdf2', '#cfd3a0', '#f4dec6', '#884665'],
        ribbons: [blade],
        room: {
            // Runners along the ground, five for every two heads.
            plant: times(runners ? 3 : 0, rod(5)),
            stem: leaf(blade),
            head: all(times(2, rod(5)), times(leaves, all(rod(5), leaf(blade))), top,
                times(form === 'fog' ? 5 : 0, rod(3)), times(runners ? 3 : 0, rod(5))),
        },
    })
}

/** Plans for the plants of this file. `cover` holds their recipes. */
export const pastures = (cover) => Object.fromEntries(['Floating Sweet-Grass', 'Reed Sweet-Grass', 'Creeping Bent',
    "Cock's-Foot", 'Meadow Foxtail', 'Yorkshire Fog', 'Common Bent', 'Meadow Fescue', 'Upright Brome']
    .map((name) => [name, pasture(cover[name])]))
