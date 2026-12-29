// Plans for hawkbits, scabious and other flowers above a rosette of leaves, after
// src/plants/countries/uk-rosettes.js of ProcThreeTree. Its burdock has a plan of its own there.
// `flora_plan_rosettes.wesl` draws these.
import { all, bead, blade, either, grid, layout, times, tube, when } from './plan-layout.mjs'

const species = ["Devil's-Bit Scabious", 'Mouse-Ear Hawkweed', 'Rough Hawkbit', 'Field Scabious', 'Autumn Hawkbit',
    "Goat's-Beard", "Cat's-Ear", 'Scabiosa atropurpurea']

function rosette(s) {
    const is = (...forms) => forms.includes(s.form)
    const devil = is('succisa'), field = is('knautia'), wine = is('scabiosa'), mouse = is('pilosella')
    const rough = is('leontodon'), cat = is('hypochaeris'), goat = is('tragopogon'), autumn = is('scorzoneroides')
    const cushion = devil || field || wine, hairy = rough || mouse || cat
    const lobes = cat ? 4 : wine ? 7 : 5
    const numbers = {
        devil, mouse, rough, goat, autumn, cushion, hairy, banded: mouse || rough || autumn,
        // Whether the leaves of the rosette, and those on the stem, are undivided blades.
        plainRosette: goat || cushion, plainStem: goat || devil,
        lobes, lobeRows: mouse ? 14 : lobes * 8, lobeDepth: mouse ? 0 : cat ? 0.47 : rough ? 0.59 : field ? 0.81 : 0.94,
        lobeTaper: mouse ? 1.4 : 0.66, lobeRound: autumn || wine ? 0.55 : 1.5,
        lobeSweep: wine || field ? 0.53 : autumn ? -0.68 : -0.32, hair: mouse ? 0.21 : 0.105,
        cushionWidth: devil ? 0.76 : 0.65, cushionDepth: devil ? 0.86 : wine ? 0.48 : 0.24, florets: wine ? 5 : 4,
        bracts: goat ? 8 : 13, clockSeeds: goat ? 86 : 44, clockWidth: goat ? 2.04 : 0.81, rayWidth: goat ? 0.132 : cat ? 0.097 : 0.085,
        basal: mouse ? 7 : 13, lift: cat || mouse ? 0.24 : goat ? 1.18 : 0.59,
        branches: autumn || cat || field || wine ? 2 : 0, branchStart: cat ? 0.54 : 0.39,
        branchReach: cat ? 0.37 : 0.28, elbowReach: cat ? 0.11 : 0.21,
    }
    const plain = { shape: goat ? 0.24 : 0.63, fold: goat ? 0.72 : 0.24, serration: wine ? 0.15 : 0, rows: 14 }
    const blades = {
        leaf: { ...plain, flare: goat ? -1.56 : 0.52 }, stemLeaf: { ...plain, flare: goat ? -1.56 : -0.53 },
        scale: { rows: 4, cols: 2 }, cushionBract: { rows: 4, cols: 2, flare: -0.7 },
        floretLobe: { panel: 1, rows: 5, cols: 2, shape: 0.42, flare: 0.5, fold: 0.32 },
        bract: { rows: 7, cols: 4, flare: -0.87, fold: 0.5 },
    }

    const lobed = all(grid(numbers.lobeRows, 6), when(hairy, times(3 * Math.floor(numbers.lobeRows / 2), tube(3))))
    const basal = numbers.plainRosette ? blade(blades.leaf) : lobed
    const upper = numbers.plainStem ? blade(blades.stemLeaf) : lobed
    const floret = either(all(bead(7, 4), tube(3)), all(tube(5), times(numbers.florets, blade(blades.floretLobe)), tube(3), bead(4, 2)))
    const pincushion = all(bead(12, 6), times(9, blade(blades.cushionBract)), times(s.count, floret))
    const rays = (ring) => Math.round(s.count * (1 - 0.23 * ring))
    const open = all(bead(10, 4), times(19, bead(5, 3)), times(rays(0) + rays(1) + rays(2), grid(4, 10)),
        when(numbers.banded, times(rays(0), grid(4, 2))), times(rays(2), all(tube(4), times(2, tube(3)))))
    const clock = times(8 * numbers.clockSeeds, tube(3))
    const daisy = all(bead(9, 5), times(numbers.bracts, blade(blades.bract)), either(open, bead(9, 6), clock))
    const head = all(when(rough, times(5, tube(5))), when(autumn, tube()), cushion ? pincushion : daisy)
    return layout('rosettes', s, {
        crowd: 1.4, drift: 0.19, fading: { amount: 0.48, dry: 0.96, leaf: '#af8e51', petal: '#e2b083', core: s.core },
        numbers, blades,
        colours: { stalk: '#c7d780', dryCushion: '#92633e', straw: '#eee4c9', stripe: '#a14b32' },
        plant: mouse ? undefined : times(numbers.basal, basal),
        stem: all(when(mouse, all(tube(4), times(numbers.basal, basal))), times(12, tube()),
            times(goat || cushion ? 8 : 0, upper), head,
            times(numbers.branches, all(times(2, tube(5)), cushion ? upper : blade(blades.scale), head))),
    })
}

export const rosettes = (cover) => Object.fromEntries(species.map((name) => [name, rosette(cover[name])]))
