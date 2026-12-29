// Helpers for the plans of plants that a shader of their own places. `Model` in
// `procgena_flora::plan` explains the format.

/** Adds up the room for several parts, each `[pieces, vertices]`. */
export const all = (...parts) => parts.reduce(([a, b], [c, d]) => [a + c, b + d], [0, 0])
/** The room for `n` copies of a part. */
export const times = (n, [pieces, vertices]) => [n * pieces, n * vertices]
/** The room for one piece that is a mesh of `rows` by `cols` squares. */
export const grid = (rows, cols) => [1, 6 * rows * cols]
/** The room for a straight tube, by its number of sides. */
export const rod = (sides) => grid(1, sides)
/** The room for a ribbon of the plan. */
export const leaf = ({ rows, cols }) => grid(rows, cols)

/**
 * The plan of a tufted grass. `s` is its recipe in ProcThreeTree, and `more` holds the fields
 * that the layout adds. The measurements of the recipe come first in `numbers`, in the order
 * of the `GRASS_` constants of `flora_plan_model.wesl`.
 */
export function grass(s, form, { numbers = [], ...more }) {
    return { model: {
        form, short: 0.58,
        numbers: [s.size, s.rise, s.arch, s.panicle, s.height, ...numbers],
        ...more,
    } }
}

/** The same for a plant with single stems, with the `FLOWER_` constants. */
export function flower(s, form, { numbers = [], peak = 1.4, ...more }) {
    return { model: {
        form, stems: { n: s.stems, times: { sparse: 0.5, peak } },
        numbers: [s.count, s.size, s.bladeLength, s.bladeWidth, s.stature, s.height, ...numbers],
        ...more,
    } }
}
