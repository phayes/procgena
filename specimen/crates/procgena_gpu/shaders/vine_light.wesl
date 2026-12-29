// How much light reaches a place among the leaves of a vine. After ProcThreeTree 2.31.0,
// hanging/grow.js. See flora/LICENSE-TreeGen.

import package::vine_common::{setup, tallies, unit, cell_key, SHADE, SHADE_MASK, UP};

// From 0.5 for a place behind many leaves to 1 for one in the open, on a shoot whose outward
// direction is `out`.
fn light_at(p: vec3f, out: vec3f) -> f32 {
    let ray = unit(out + UP * 0.55, UP);
    var covered = 0.0;
    for (var i = 1u; i < 5u; i++) {
        let cell = cell_key(p + ray * (setup.light_cell * f32(i)), setup.light_cell) & SHADE_MASK;
        covered += f32(atomicLoad(&tallies[SHADE + cell])) / (1.0 + 0.25 * f32(i));
    }
    return 0.5 + 0.5 * exp(-0.17 * covered);
}
