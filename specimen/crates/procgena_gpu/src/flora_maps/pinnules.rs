//! The outline of tree fern leaflets, which are cut into narrow segments called pinnules.
//! `flora_pinnules.wesl` draws them.
use procgena_flora::{Recipe, leaf_donor, profile, srgb};
use serde_json::Value;

// How a species without numbers of its own cuts its leaflets: the slant of the pinnules, half
// their width, the depth and number of the lobes on them, and how bluntly pinnules and leaflets
// end.
const TASMANIAN: [f64; 6] = [0.16, 0.46, 0.22, 79., 3., 0.41];
const SILVER: [f64; 6] = [0.104, 0.413, 0.13, 61., 3., 0.5];

fn foliage(r: &Recipe) -> Option<&'static Value> {
    let foliage = &profile(leaf_donor(r))?["foliage"];
    (r.shape == "fern" && foliage["blade"].is_string()).then_some(foliage)
}

/// The number of pinnules on each side of a leaflet, or `None` for leaves without them.
pub(crate) fn pinnules(r: &Recipe) -> Option<u32> {
    let foliage = foliage(r)?;
    let pairs = r.leaf_pairs.or(foliage["pairs"].as_f64()).unwrap_or(6.);
    Some(pairs.ceil() as u32)
}

/// The words of `Pinnules` in `flora_paint_common.wesl`, all 0 for leaves without them.
pub(super) fn words(r: &Recipe) -> [u32; 9] {
    let Some(foliage) = foliage(r) else {
        return [0; 9];
    };
    let cut = &foliage["pinnule"];
    let shape = if cut.is_object() {
        let n = |key: &str| cut[key].as_f64().unwrap_or(0.);
        [
            0.16,
            n("half"),
            n("depth"),
            n("lobes"),
            n("tip"),
            n("round"),
        ]
    } else if foliage["blade"] == "Silver Tree Fern" {
        SILVER
    } else {
        TASMANIAN
    };
    let dry = foliage["dry"].as_str().map_or([0.; 3], srgb);

    let mut words = [0; 9];
    for (word, value) in words.iter_mut().zip(shape.into_iter().chain(dry)) {
        *word = (value as f32).to_bits();
    }
    words
}
