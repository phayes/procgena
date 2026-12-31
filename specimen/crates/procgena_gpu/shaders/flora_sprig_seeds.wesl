// Random numbers for the models of twigs, leaves, flowers and fruit that all plants of a recipe
// share. They depend only on `paint.seed`, which `sprig_root` in `procgena_core` makes from the
// base seed, and never on the seed of one plant.

import package::flora_paint_common::p as paint;
import nibe_gpu::hash::integer::pcg;

// Separate streams, so that a twiglet, a flower or a cluster of fruit doesn't repeat the numbers
// of a model with the same index. Models themselves use `paint.seed` as it is.
const TWIGLETS = 1u;
const FLOWERS = 2u;
const HARVEST = 3u;
const LEAFLETS = 4u;
const SPRAYS = 5u;

fn pcg2(a: u32, b: u32) -> u32 {
    return pcg(a ^ pcg(b));
}

// The seed of model `id`.
fn sprig_seed(id: u32) -> u32 {
    return pcg2(paint.seed, id);
}

// The seed of item `i` of one of the streams above.
fn stream_seed(stream: u32, i: u32) -> u32 {
    return pcg2(pcg2(~paint.seed, stream), i);
}

// A number from 0 up to 1 for item `i` of one of the streams above.
fn stream_unit(stream: u32, i: u32) -> f32 {
    return f32(stream_seed(stream, i) >> 8u) / 16777216.0;
}
