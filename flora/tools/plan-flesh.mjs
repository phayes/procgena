// Shapes of the broad and the thick leaves that `flora_plan_flesh.wesl` in `procgena_gpu` draws, as
// tables for `layout` in plan-layout.mjs. The names of the options and their usual values are
// those of `lamina` and `pulp` in src/nature/organs.js of ProcThreeTree. The space for one is that
// of `leaf` in plan-growth.mjs.

/** The numbers of markings and outlines, as in `flora_plan_flesh.wesl`. */
const markings = { plain: 0, flecked: 1, velvet: 2, silvered: 3, paleRibs: 4, netted: 5, quilted: 6, redRim: 7 }
const pulpOutlines = { usual: 0, claw: 1, spoon: 2, sickle: 3, paddle: 4, thorn: 5 }
const pulpMarkings = { plain: 0, bract: 1, blush: 2, lightTip: 3, paleRim: 4, powdered: 5 }

/** An outline that is widest in the middle, for `lamina`. `scallop` is the height of its ripples. */
export const oval = (width, waist = 0.8, blunt = 0.62, scallop = 0) => [0, width, waist, blunt, scallop, 0]
/** The outline of a heart, for `lamina`. */
export const heart = ({ lobe = 0.3, width = 0.45, sharp = 1, gap = 0.06, shoulder = 0.12 } = {}) => [1, lobe, width, sharp, gap, shoulder]
/** The outline of a leaf that is far wider on one side, for `lamina`. */
export const lopsided = () => [2, 0, 0, 0, 0, 0]

/**
 * The shape of a broad leaf. With `bunched`, the rows stand close together around every third one,
 * and `veined` gives the midrib a colour.
 */
export function lamina({ outline, rows, cols, tile = 1, droop = 0.25, fold = 0.16, quilt = 0.02, wave = 0, waves = 5, bunched = false, look = 'plain', veined = false }) {
    return [rows, cols, tile, ...outline, droop, fold, quilt, wave, waves, +bunched, markings[look], +veined]
}

/** The shape of a thick leaf. */
export function pulp({ rows = 12, cols = 12, tile = 3, outline = 'usual', neck = 0.14, keel = 0.4, bend = 0, look = 'plain' }) {
    return [rows, cols, tile, pulpOutlines[outline], neck, keel, bend, pulpMarkings[look]]
}
