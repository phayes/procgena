// Shapes of the broad and the thick leaves that `flora_plan_flesh.wesl` in `procgena_gpu` draws, as
// tables for `layout` in plan-layout.mjs. The names of the options and their usual values are
// those of `lamina` and `pulp` in src/nature/organs.js of ProcThreeTree. The space for one is that
// of `leaf` in plan-growth.mjs.

/** The numbers of markings and outlines, as in `flora_plan_flesh.wesl`. */
const markings = { plain: 0, flecked: 1, velvet: 2, silvered: 3, paleRibs: 4, netted: 5, quilted: 6, redRim: 7, ribbed: 8, faintRibs: 9, panelled: 10, waxy: 11, hooded: 12, painted: 13, jewelled: 14, felt: 15, marbled: 16 }
const pulpOutlines = { usual: 0, claw: 1, spoon: 2, sickle: 3, paddle: 4, thorn: 5, finger: 6, spatula: 7, wedge: 8, scallop: 9, crenate: 10 }
const pulpMarkings = { plain: 0, bract: 1, blush: 2, lightTip: 3, paleRim: 4, powdered: 5, spottedRim: 6, paleBack: 7, lightRim: 8, rimmed: 9 }

/** An outline that is widest in the middle, for `lamina`. `scallop` is the height of its ripples. */
export const oval = (width, waist = 0.8, blunt = 0.62, scallop = 0) => [0, width, waist, blunt, scallop, 0]
/** The outline of a heart, for `lamina`. */
export const heart = ({ lobe = 0.3, width = 0.45, sharp = 1, gap = 0.06, shoulder = 0.12 } = {}) => [1, lobe, width, sharp, gap, shoulder]
/** The outline of a leaf that is far wider on one side, for `lamina`. */
export const lopsided = () => [2, 0, 0, 0, 0, 0]

/**
 * An outline like an egg, for `lamina`. It is `width` wide on each side, with `waist` above 1 widest
 * towards the tip and below 1 towards the foot, and its ends are the rounder the smaller `blunt`
 * is. `start` cuts off that share of the outline at the foot, and `ahead` moves the edge forward.
 */
export const egg = ({ width, waist, blunt, start = 0, ahead }) => [3, width, waist, blunt, start, ahead]
/** The same with an edge that starts at the stalk, for `lamina`. */
export const lance = ({ width, waist, blunt, ahead }) => [4, width, waist, blunt, 0, ahead]
/** The outline of a hood that is broad near its foot, for `lamina`. */
export const hood = ({ width, waist, blunt, start, ahead }) => [5, width, waist, blunt, start, ahead]
/** The outline of a blunt triangle with an ear on each side of its foot and wavy edges, for `lamina`. */
export const eared = () => [6, 0, 0, 0, 0, 0]
/** The outline of an ivy leaf, for `lamina`. `deep` is how deep the gaps between its five lobes are. */
export const palmate = (deep) => [7, deep, 0, 0, 0, 0]

/**
 * The shape of a broad leaf. `veined` gives the midrib a colour. With `bunched`, every third row is
 * a side vein, and the rows beside it are this share of the usual distance nearer to it. `sweep`
 * is how far the side veins run forward from the midrib, for leaves without a heart as outline.
 */
export function lamina({ outline, rows, cols, tile = 1, droop = 0.25, fold = 0.16, quilt = 0.02, wave = 0, waves = 5, bunched = 0, look = 'plain', veined = false, sweep = 0 }) {
    return [rows, cols, tile, ...outline, droop, fold, quilt, wave, waves, bunched, markings[look], +veined, sweep]
}

/** The shape of a thick leaf. */
export function pulp({ rows = 12, cols = 12, tile = 3, outline = 'usual', neck = 0.14, keel = 0.4, bend = 0, look = 'plain' }) {
    return [rows, cols, tile, pulpOutlines[outline], neck, keel, bend, pulpMarkings[look]]
}
