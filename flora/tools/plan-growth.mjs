// Shapes of the leaves and petals that `flora_plan_growth.wesl` in `procgena_gpu` draws, as
// tables for `layout` in plan-layout.mjs, and the space that they need. The names of the options
// and their usual values are those of `sheet` and `fan` in src/nature/parts.js of ProcThreeTree
// 2.31, and of `blade` in src/nature/brush.js.
import { all, grid, times } from './plan-layout.mjs'

/** The numbers of markings and lobes, as in `flora_plan_looks.wesl`. */
export const looks = { plain: 0, paleVeins: 1, domed: 2, pebbled: 3, chevron: 4, spiny: 5 }

/** The shape of a leaf or petal whose middle bends along an arc. */
export function sheet(options = {}) {
    const {
        rows = 10, cols = 4, tile = 1, widest = 0.55, narrow = 0.2, tip = 0.6, cup = 0.2, fold = 0, back = 0,
        corner = 1.4, wave = 0, waves = 3, tooth = 0, bite = 4, light = [0.8, 1.06], rib = tile === 1 ? 0.16 : 0,
        look = 'plain',
    } = options
    return [rows, cols, tile, widest, narrow, tip, cup, fold, back, corner, wave, waves, tooth, bite, ...light, rib, looks[look]]
}

/** The shape of a leaf with lobes that spread from the end of its stalk. */
export function fan(options = {}) {
    const {
        lobes = 5, depth = 0.35, teeth = 3, tooth = 0.06, span = 2.6, droop = 0.25, pleat = 0.05, rows = 5,
        basal = 0.62, light = [0.82, 1.05], round = 0.7, seg = 8,
    } = options
    return [rows, lobes * seg, lobes, depth, teeth, tooth, span, droop, pleat, basal, ...light, round]
}

/** The space for a leaf of one of these shapes. */
export const leaf = ([rows, cols]) => grid(rows, cols)

/** The space for a tube, or a ribbon of one column, through `rows` + 1 points of its own. */
export const traced = (rows, cols) => ({ pieces: 1 + ((rows + 2) >> 1), vertices: grid(rows, cols).vertices })
/** The space for a ribbon through at most three points. */
export const hair = (rows = 2) => grid(rows, 1)
export const ball = (rows = 7, cols = 11) => grid(rows, cols)
export const stamens = (n) => times(n, grid(2, 1))
/** The space for a small open flower of `n` points. */
export const floret = (n) => grid(2, 2 * n)
export const speck = grid(1, 5)
/** The space for a surface with `knots` corners that the shader gives one by one. */
export const net = (rows, cols, knots = (rows + 1) * (cols + 1)) => ({ pieces: 1 + ((knots + 1) >> 1), vertices: grid(rows, cols).vertices })

/** The space for a flower with `n` petals of this shape, a small ball below them and `more`. */
export const flower = (n, petal, ...more) => all(times(n, leaf(petal)), ball(3, 6), ...more)

/** The usual shape of the petals of such a flower. */
export const petal = (options = {}) => sheet({
    tile: 2, tip: 0.6, cup: 0.3, narrow: 0.34, widest: 0.58, rows: 9, light: [0.9, 1.05], ...options,
})

/**
 * Our own leaflet with teeth. The options are those of `Serrate` in `flora_leaf_halves.wesl`, with
 * `half`: half the width as a share of the length.
 */
export function toothed({ half, veins, teeth, large, small, bare, foot, tip, crease, climb, point, belly, skew }) {
    return [0, half, veins, teeth, large, small, bare, foot, tip, crease, climb, point, belly, skew]
}
/**
 * Our own leaf with lobes. The options are those of `Lobes` in `flora_lobes.wesl`. `rows` is the
 * number of side veins on each side of a lobe, `crease` how deep the grooves at the veins are,
 * and `pleat` how far the gaps between lobes stand above them.
 */
export function lobed({ rows, crease, pleat, count, spread, depth, blunt, outer, heel, teeth, finer, tooth, small, round }) {
    return [1, rows, crease, pleat, count, spread, depth, blunt, outer, heel, teeth, finer, tooth, small, round]
}
/** The space for a leaf of one of these two shapes. */
export function ownLeaf([kind, ...shape]) {
    if (kind === 0) {
        const [, veins, teeth] = shape, belly = shape[11]
        return { pieces: 1, vertices: 2 * veins * 3 * ((belly > 0 ? 3 : 2) * teeth + 3) }
    }
    const [rows, , , count] = shape, points = 2 * shape[9] * Math.max(1, shape[10])
    return { pieces: 1, vertices: 2 * count * rows * 3 * (points / rows + 3) }
}
