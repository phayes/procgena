//! TreeGen's growth profile. All sampling, attachment, path construction
//! and tessellation take place in the growth kernels. See flora/LICENSE-TreeGen.
use procgena_flora::Settings;
use serde_json::Value;

fn number(v: &Value, fallback: f64) -> f64 {
    v.as_f64().unwrap_or(fallback)
}

fn stem(p: &Settings) -> f64 {
    let mut height = match p.species.as_str() {
        "Grandidier’s Baobab" => 0.804,
        "Pōhutukawa" | "Persian Silk Tree" | "Blue Palo Verde" | "Fever Tree" => 0.68,
        "Quindío Wax Palm" => 0.79 + 0.13 * p.start,
        "Traveller’s Tree" => 0.348,
        "Cuban Royal Palm" => 0.698 + 0.133 * p.start,
        "Canary Island Date Palm" => 0.514 + 0.26 * p.start,
        "California Fan Palm" => 0.727 + 0.11 * p.start,
        "English Yew" => 0.689,
        "Silver Tree Fern" => 0.72,
        "Mountain Birch" | "Argan Tree" | "Sea Grape" | "Andean Polylepis" => 0.61,
        s if s.starts_with("Polylepis") => 0.61,
        "Himalayan Rhododendron" | "Apple Tree" | "Sweet Orange" | "Ghaf Tree" => 0.68,
        "Doum Palm" => 0.29 + 0.22 * p.start,
        "Quiver Tree" => 0.406,
        "Guanacaste" | "Desert Ironwood" => 0.66,
        "Kauri" | "Brazil Nut Tree" | "Tualang" => 0.84,
        "Cork Oak" | "Moreton Bay Fig" | "Marula" => 0.67,
        "Silk Floss Tree" | "Japanese Black Pine" => 0.79,
        "Italian Stone Pine" | "Kapok" => 0.83,
        "Loop-root Mangrove"
        | "Red Mangrove"
        | "Rhizophora racemosa"
        | "Eastern Redbud"
        | "Golden Chain Tree" => 0.74,
        "Cabbage Tree" | "Joshua Tree" => 0.64,
        "Flat-top Acacia" => 0.78,
        "English Oak" | "Northern Red Oak" => 0.82,
        "African Baobab" | "Mediterranean Olive" | "Indian Banyan" => 0.68,
        "Dragon's Blood Tree" => 0.53,
        "Royal Poinciana" | "Golden Trumpet Tree" => 0.76,
        "Monterey Cypress" => 0.9 - 0.29 * p.coastal_exposure,
        _ if p.palm => 0.55 + p.start * 0.31,
        _ if p.bush => number(&p.host["shrub"]["caudex"], 0.028),
        _ => number(&p.host["crown"]["stem"], 0.97),
    };
    height = number(&p.host["scaffold"]["height"], height);
    if !p.palm && p.habit == "pollarded" {
        return 0.51;
    }
    if p.habit == "charred" {
        height *= 0.85;
    }
    if p.palm {
        height = (1. - (1. - height) * p.lateral).max(0.18);
    }
    height
}

pub(super) fn density(p: &Settings) -> f64 {
    let n = match p.species.as_str() {
        "Giant Sequoia" | "Dawn Redwood" if p.native_fir() => 13.,
        "Coast Redwood" | "Bald Cypress" | "Tamarack" | "European Larch" | "Japanese Larch"
            if p.native_fir() =>
        {
            9.
        }
        _ if p.fir => 9.,
        "English Oak" | "Northern Red Oak" => 19.,
        _ => 17.,
    };
    p.density / p.leaf_spacing * p.spacing * n
}

pub(super) fn hanging(p: &Settings) -> bool {
    matches!(p.species.as_str(), "Weeping Willow" | "Ghaf Tree")
}

pub(super) fn spray(p: &Settings) -> f64 {
    if p.foliage["tipSpray"] == true {
        0.59
    } else if hanging(p) {
        1.86
    } else if p.shape == "redbud" {
        0.32
    } else if p.host["scaffold"]["adultLength"].is_number() {
        1.22
    } else {
        1.
    }
}

pub(super) fn cane(p: &Settings) -> bool {
    p.shape == "bloom" && procgena_flora::grows_canes(&p.species)
}

// Whether a shrub's stems are long wands with short leafy branches, which
// `flora_shrub.wesl` grows.
fn wand(p: &Settings) -> bool {
    p.stem_form == "wand"
}

fn arm_count(p: &Settings) -> u32 {
    if p.habit == "pollarded" {
        return 0;
    }
    let form = &p.host["scaffold"];
    let arms = form["arms"].as_u64().unwrap_or(0) as u32;
    if form["adultLength"].is_number() {
        arms
    } else {
        arms.min((p.branches as u32).saturating_sub(1))
    }
}

// A gum may grow one more scaffold arm, plus an offset leader. Only the
// compute kernel samples the number and weight of the leaders it grows.
fn arm_slots(p: &Settings) -> u32 {
    let arms = arm_count(p);
    let form = &p.host["scaffold"];
    if arms > 0 && form["adultLength"].is_number() {
        (arms + 1).min((p.branches as u32).saturating_sub(1))
            + u32::from(form["basal"] != true && p.branches >= 4)
    } else {
        arms
    }
}

pub(super) fn spines(p: &Settings) -> u32 {
    match p.species.as_str() {
        "Babul" => 6,
        "Ber Tree" | "Hingot" => 3,
        _ => 0,
    }
}

pub(super) fn trumpet(p: &Settings) -> bool {
    p.species == "Trumpet Tree"
        && p.shape == "maple"
        && p.organ == "native"
        && p.habit != "pollarded"
        && !p.uses_card()
}

// Slots between the nine anchoring roots and the first bough. The growth
// pass fills these before the parallel crown pass reads leader positions.
fn roots(p: &Settings) -> u32 {
    let roots = match p.species.as_str() {
        "Grey Mangrove" | "Black Mangrove" if p.habit != "uprooted" => 170,
        "Walking Palm" | "Iriartea deltoidea" => 15,
        "Loop-root Mangrove" | "Red Mangrove" | "Rhizophora racemosa" => 33,
        "Bald Cypress" => 14,
        _ => 0,
    };
    roots + if p.habit == "uprooted" { 102 } else { 0 }
}

pub(super) fn basal(p: &Settings) -> u32 {
    let leaders = match p.species.as_str() {
        "Doum Palm" => 6,
        "Grey Mangrove" | "Black Mangrove" | "Paper Birch" | "Himalayan Birch" | "River Birch"
        | "Black Alder" | "Açaí Palm" | "Mountain Birch" | "Andean Polylepis" => 2,
        name if name.starts_with("Polylepis") => 2,
        _ => (number(&p.host["frond"]["canes"], 1.) as u32).saturating_sub(1),
    };
    roots(p) + leaders + arm_slots(p) + p.stems.saturating_sub(1)
}

pub(super) fn stride(p: &Settings, extra: u32) -> u32 {
    let forks = p.forks as u32;
    let standard = (1 + forks * (1 + p.shoots as u32 + extra + spines(p))).max(5);
    if p.habit == "pollarded" && !p.palm && !p.bush && !cane(p) {
        return 31;
    }
    if p.palm {
        return 5;
    } // broken fronds retain four splinters
    if cane(p) {
        return 2 + forks * 8;
    }
    if p.bush {
        return 2 + forks * (1 + shrub_shoots(p));
    }
    match p.species.as_str() {
        "Indian Banyan" => standard + 4,
        "Loop-root Mangrove" => standard + 1,
        "Monkey Puzzle" | "Cabbage Tree" | "Joshua Tree" => (1 + forks).max(5),
        "Quiver Tree" => {
            if forks >= 6 {
                15
            } else {
                7
            }
        }
        "Dragon's Blood Tree" => (4 * forks - 1).max(5),
        "Norfolk Island Pine" => (1 + 2 * forks).max(5),
        "Paraná Pine" => 1 + 8 * forks,
        _ => standard,
    }
}

pub(super) fn shrub_shoots(p: &Settings) -> u32 {
    if wand(p) {
        // Each fork is a single short branch. The other half of the room is for a second
        // stem and its branches.
        return 1;
    }
    match p.species.as_str() {
        "Kerda" => 9,
        "Gugal" => 3,
        _ => 5,
    }
}

pub(super) fn frond_pairs(p: &Settings) -> u32 {
    let base = match p.species.as_str() {
        "Quindío Wax Palm" => 42 + 3 * p.forks,
        "Silver Tree Fern" | "Tasmanian Tree Fern" => 12 + p.forks,
        _ if p.host["frond"].is_object() => 41 + 2 * p.forks,
        _ => 26 + 2 * p.forks,
    };
    (p.density * base as f64).round() as u32
}

pub(super) fn rosette(p: &Settings) -> u32 {
    let blades = match p.species.as_str() {
        "Dragon's Blood Tree" => 38.,
        "Quiver Tree" => 68.,
        "Cabbage Tree" => 142.,
        "Joshua Tree" => 172.,
        _ => 0.,
    };
    (p.density * blades).round() as u32
}

pub(super) fn organ(p: &Settings) -> u32 {
    if p.organ == "none" {
        return 0;
    }
    if p.organ != "native" {
        return 10;
    }
    match p.shape.as_str() {
        "bloom" => 1,
        "flame" | "floss" => 2,
        "magnolia" => 3,
        "redbud" => 4,
        "raceme" => 5,
        "apple" => 6,
        "citrus" => 7,
        "rhododendron" | "wattle" | "firebush" | "silk" | "brush" => 8,
        _ => 0,
    }
}

pub(super) fn shrub_bloom(p: &Settings) -> u32 {
    match p.host["shrub"]["bloom"].as_str().unwrap_or("") {
        "bells" => 1,
        "trumpets" => 2,
        "berries" => 3,
        "sphere" => 4,
        "spire" => 5,
        "panicle" => 6,
        "candle" => 7,
        "globe" => 8,
        "flat" => 9,
        "protea" => 10,
        "single" => 11,
        "cluster" => 12,
        "pendant" => 13,
        "rays" => 14,
        "cylinder" => 15,
        "rings" => 16,
        "lacecap" => 17,
        "lantern" => 18,
        "capparis" => 19,
        "calotropis" => 20,
        "bracts" => 21,
        "forsythia" => 22,
        "pincushion" => 23,
        "catkin" => 24,
        _ => 0,
    }
}

pub(super) fn shrub_flowers(p: &Settings) -> u32 {
    if p.organ == "none" || p.shape != "bloom" || p.density == 0. {
        return 0;
    }
    match shrub_bloom(p) {
        1 => 30,
        2 => 12,
        3 => {
            2 * number(&p.host["shrub"]["berries"], 1.) as u32
                * number(&p.host["shrub"]["nodes"], 1.) as u32
        }
        4 => 58,
        5 => 13,
        6 => 14,
        7 => 34,
        8 => 23,
        9 => 21,
        10 => 56,
        11 => 3,
        12 => 5,
        13 => 10,
        14 => 2,
        15 => 64,
        16 => 36,
        17 => 48,
        18 => 24,
        19 => 6,
        20 => 8,
        21 => 10,
        22 => 20,
        23 => 111,
        24 => 5,
        _ => 0,
    }
}

/// The most flowers and fruit that one fork of a shrub can carry, on all its shoots.
pub(super) fn flowers_per_fork(p: &Settings) -> u64 {
    // Some kinds only open on the last two shoots. `shrub_cluster` in
    // `flora_buds.wesl` makes the same choice.
    let shoots = match shrub_bloom(p) {
        _ if wand(p) => 1,
        1..=3 | 15..=18 | 23 => 2,
        _ => shrub_shoots(p),
    };
    u64::from(shoots) * u64::from(shrub_flowers(p))
}

/// The share of a tree's leaves that trusses of flowers replace, or 0 if its flowers grow
/// elsewhere. `opens` in `flora_sprigs.wesl` makes the same choice.
pub(super) fn opened(p: &Settings) -> f64 {
    if organ(p) == 1 && !p.bush && !p.foliage["axillary"].is_string() {
        number(&p.foliage["bloom"], 0.7)
    } else {
        0.
    }
}

// Whether the species is a tree with banksia spikes.
fn banksia(name: &str) -> bool {
    matches!(name, "Coast Banksia" | "Firewood Banksia")
}

pub(super) fn tree_flowers(p: &Settings) -> u32 {
    if p.density == 0. {
        return 0;
    }
    match organ(p) {
        4 => (p.density * 7. * 1.43).round() as u32 * 6,
        5 => (p.density * 2.).round() as u32 * 17,
        6 | 7 | 10 => 2,
        // A banksia's shoot ends in a single spike.
        8 if banksia(&p.species) => 1,
        8 => (p.density
            * if p.shape == "silk" {
                3.
            } else if p.species == "Chinese Fringetree" {
                8.
            } else {
                5.
            })
        .round() as u32,
        1 if p.foliage["axillary"].is_string() => 1,
        _ => 0,
    }
}

// Type and quantity of the hanging sheets in TreeGen peeling.js.
fn peels(p: &Settings) -> (u32, u32) {
    if p.peel_amount <= 0. || p.peel_lift <= 0. {
        return (0, 0);
    }
    let (kind, n) = match p.bark_type.as_str() {
        "paper" | "scroll" => (1, 54.),
        "shaggy" => (2, 34.),
        "stringybark" | "fibrous" => (3, 112.),
        "ribbon" => (4, 34.),
        _ => return (0, 0),
    };
    (
        kind,
        (p.peel_amount * n * if p.close { 1. } else { 0.57 }).round() as u32,
    )
}
pub(super) fn peel_vertices(p: &Settings) -> u64 {
    let (kind, amount) = peels(p);
    u64::from(amount)
        * 6
        * match kind {
            1 => 10 * 5,
            3 => 7,
            _ => 7 * 3,
        }
}

// Keep the order below in lockstep with Wood in flora_common.wesl.
// Contiguous scalar fields allow the shader to read the two five-station
// curves without extra per-recipe bind groups.
pub(super) fn pack(p: &Settings, data: &mut Vec<u32>) {
    let c = &p.host["crown"];
    let b = &p.host["broadleaf"];
    let f = &p.host["frond"];
    let s = &p.host["shrub"];
    let g = &p.host["scaffold"];
    let l = p.foliage;
    let name = p.species.as_str();
    let architecture = match p.variant.as_str() {
        "natural" | "sparse" | "compact" | "spreading" => s["architecture"].as_str().unwrap_or(""),
        variant => variant,
    };
    let habit = match p.habit.as_str() {
        "dead" => 1,
        "charred" => 2,
        "lightning" => 3,
        "storm" => 4,
        "pollarded" => 5,
        "pruned" => 6,
        "snow" => 7,
        "moss" => 8,
        "uprooted" => 9,
        _ => 0,
    };
    let native = match architecture {
        "prostrate" => 1,
        "fountain" => 2,
        "columnar" => 3,
        "vase" => 4,
        "cushion" => 5,
        "layered" => 6,
        "hedge" => 7,
        _ => 0,
    };
    let larch = matches!(name, "Tamarack" | "European Larch" | "Japanese Larch");
    let tiers = p.native_fir()
        && (l["spruce"].is_object()
            || p.fir
            || larch
            || matches!(name, "Coast Redwood" | "Bald Cypress"))
        && !c["tiers"].is_number();
    let gum_scale = if p.donor() == name && p.leaf_form == "native" && l["adultLength"].is_number()
    {
        (0.29 * (number(&p.host["settings"]["height"], 1.) / number(&l["adultLength"], 1.)).sqrt())
            .clamp(1.8, 6.)
    } else {
        0.
    };
    data.extend([
        10 + basal(p),
        habit,
        p.palm as u32,
        tiers as u32,
        c.is_object() as u32,
        c["bole"].is_array() as u32,
        number(&c["tiers"], 0.) as u32,
        arm_count(p),
        native,
        shrub_bloom(p),
        shrub_shoots(p),
        shrub_flowers(p),
        number(&s["berries"], 0.) as u32,
        number(&s["nodes"], 0.) as u32,
        organ(p),
        tree_flowers(p),
        frond_pairs(p),
        rosette(p),
        cane(p) as u32,
        number(&f["canes"], 1.) as u32,
    ]);
    let bits = |n: f64| (n as f32).to_bits();
    for curve in ["widths", "bole"] {
        for i in 0..5 {
            data.push(bits(number(&c[curve][i], 1.)));
        }
    }
    data.extend(
        [
            stem(p),
            number(&c["arch"], 0.),
            number(&c["forkLift"], 1.),
            number(&c["lowerDrop"], 0.),
            number(&b["lower"], 1.),
            number(&b["upper"], 1.),
            number(&b["fork"], 1.),
            number(&b["tip"], 0.),
            number(&g["reach"], 0.),
            number(&g["drop"], 0.),
            number(&g["bend"], 0.),
            p.coastal_exposure,
            p.wind_angle.to_radians(),
            number(&f["low"], 0.),
            number(&f["high"], 0.),
            number(&f["arch"], 0.),
            number(&f["start"], 0.),
            number(&f["pitch"], 0.),
            number(&f["scatter"], 0.),
            number(&f["stalk"], 0.),
            p.leaf_fingers.unwrap_or(number(&l["fingers"], 21.)),
            number(&l["split"], 0.3),
            p.blade_length,
            number(&p.shoot["aspect"], 1.),
            spray(p),
            gum_scale,
            number(&l["bloom"], 0.7),
            number(&l["bloomScale"], 1.),
            p.organ_size,
            p.organ_density,
            number(&s["flowerScale"], 1.) * number(&s["bellScale"], 1.),
            number(&s["flowerFrequency"], 1.),
            number(&s["fruitScale"], 1.),
            number(&s["flowerDrop"], 0.),
            number(&s["tubeLength"], 1.08),
            number(&s["funnel"], 0.),
        ]
        .map(bits),
    );
    data.extend(
        [
            matches!(name, "English Oak" | "Northern Red Oak"), // oak
            matches!(name, "Weeping Willow" | "Ghaf Tree"),     // willow
            matches!(name, "Ghaf Tree"),                        // ghaf
            larch,                                              // larch
            matches!(name, "Tamarack"),                         // tamarack
            matches!(name, "Coast Redwood"),                    // redwood
            matches!(name, "Bald Cypress"),                     // bald
            matches!(name, "Dawn Redwood"),                     // dawn
            matches!(name, "Giant Sequoia"),                    // giant
            matches!(
                name,
                "Eastern White Pine"
                    | "Japanese Black Pine"
                    | "Deodar Cedar"
                    | "Atlas Cedar"
                    | "Japanese Maple"
            ), // layered
            matches!(name, "Eastern White Pine"),               // white_pine
            matches!(name, "Japanese Black Pine"),              // black_pine
            matches!(name, "Deodar Cedar"),                     // deodar
            matches!(name, "Atlas Cedar"),                      // cedar
            matches!(name, "Italian Stone Pine"),               // stone
            matches!(name, "Italian Cypress"),                  // cypress
            matches!(name, "English Yew"),                      // yew
            matches!(name, "Outeniqua Yellowwood"),             // yellowwood
            matches!(name, "Flat-top Acacia"),                  // umbrella
            matches!(name, "Silver Birch"),                     // silver
            matches!(name, "Paper Birch" | "River Birch" | "Himalayan Birch"), // birch
            matches!(name, "River Birch"),                      // river
            matches!(name, "Himalayan Birch"),                  // himalayan
            matches!(name, "Black Alder"),                      // alder
            matches!(name, "Mountain Birch"),                   // mountain
            matches!(name, "Quaking Aspen"),                    // aspen
            matches!(name, "Ginkgo"),                           // ginkgo
            matches!(name, "European Beech" | "European Hornbeam"), // beech
            matches!(name, "American Tulip Tree"),              // tulip
            matches!(name, "Snow Gum"),                         // snow_gum
            matches!(name, "Snow Gum" | "American Sycamore" | "River Red Gum"), // gum
            matches!(name, "Lenga Beech"),                      // lenga
            matches!(name, "Rainbow Eucalyptus"),               // rainbow
            matches!(name, "Black Cherry"),                     // cherry
            matches!(name, "Sassafras"),                        // sassafras
            matches!(name, "Sweetgum"),                         // sweetgum
            matches!(name, "Southern Magnolia"),                // magnolia
            matches!(name, "Mango"),                            // mango
            matches!(name, "Black Tupelo"),                     // tupelo
            matches!(name, "Tawa"),                             // tawa
            matches!(name, "Andean Oak"),                       // andean_oak
            matches!(name, "African Baobab"),                   // baobab
            matches!(name, "Grandidier’s Baobab"),              // grandidier
            matches!(name, "Australian Boab"),                  // boab
            matches!(name, "Mediterranean Olive"),              // olive
            matches!(name, "Indian Banyan"),                    // banyan
            matches!(name, "Royal Poinciana" | "Golden Trumpet Tree"), // poinciana
            matches!(name, "Moreton Bay Fig" | "Marula"),       // fig
            matches!(name, "Cork Oak"),                         // cork
            matches!(name, "Silk Floss Tree"),                  // floss
            matches!(name, "Kapok"),                            // kapok
            matches!(name, "Eastern Redbud"),                   // redbud
            matches!(name, "Golden Chain Tree"),                // chain
            matches!(
                name,
                "Loop-root Mangrove" | "Red Mangrove" | "Rhizophora racemosa"
            ), // mangrove
            matches!(name, "Loop-root Mangrove"),               // loop_root
            matches!(name, "Grey Mangrove" | "Black Mangrove"), // grey_mangrove
            matches!(name, "Walking Palm" | "Iriartea deltoidea"), // stilt
            matches!(name, "Great Basin Bristlecone Pine"),     // bristle
            matches!(name, "Swiss Stone Pine"),                 // swiss
            matches!(name, "Mexican Weeping Pine"),             // patula
            matches!(name, "Norway Spruce"),                    // norway
            matches!(name, "Jack Pine"),                        // jack
            matches!(name, "Monterey Cypress"),                 // coast
            matches!(name, "Himalayan Rhododendron"),           // rhodo
            name.starts_with("Polylepis"),                      // quadrijuga
            name == "Andean Polylepis" || name.starts_with("Polylepis"), // andean
            matches!(name, "Sea Grape"),                        // sea_grape
            matches!(name, "Argan Tree"),                       // argan
            matches!(name, "Apple Tree"),                       // apple
            matches!(name, "Sweet Orange"),                     // orange
            matches!(name, "Tualang" | "Brazil Nut Tree"),      // high_crown
            matches!(name, "Guanacaste"),                       // guanacaste
            matches!(name, "Kauri"),                            // kauri
            matches!(name, "Pōhutukawa" | "Fever Tree"),        // pohutukawa
            matches!(name, "Blue Palo Verde"),                  // palo
            matches!(name, "Persian Silk Tree"),                // silk
            matches!(name, "Babul"),                            // babul
            matches!(name, "Ber Tree" | "Hingot"),              // jujube
            matches!(name, "Ber" | "Gugal"),                    // zigzag
            matches!(name, "Monkey Puzzle"),                    // monkey
            matches!(name, "Norfolk Island Pine"),              // norfolk
            matches!(name, "Paraná Pine"),                      // parana
            matches!(name, "Quiver Tree"),                      // quiver
            matches!(name, "Dragon's Blood Tree"),              // dragon
            matches!(name, "Cabbage Tree" | "Joshua Tree"),     // joshua
            matches!(name, "Cabbage Tree"),                     // cabbage
            matches!(name, "Doum Palm"),                        // doum
            matches!(name, "Açaí Palm"),                        // acai
            matches!(name, "Cuban Royal Palm"),                 // royal
            matches!(name, "Chilean Wine Palm"),                // wine
            matches!(name, "Coconut Palm"),                     // coconut
            matches!(name, "Quindío Wax Palm"),                 // wax
            matches!(name, "Canary Island Date Palm"),          // date
            matches!(name, "Date Palm"),                        // desert_date
            matches!(name, "Windmill Palm"),                    // windmill
            matches!(name, "California Fan Palm"),              // washingtonia
            p.host["settings"]["shape"] == "pleated",           // fan
            p.shape == "pleated",                               // pleated
            f.is_object(),                                      // feather
            matches!(name, "Tasmanian Tree Fern" | "Silver Tree Fern"), // tree_fern
            matches!(name, "Silver Tree Fern"),                 // silver_fern
            matches!(name, "Traveller’s Tree"),                 // traveller
            g["basal"] == true,                                 // basal
            g["fill"] == true,                                  // fill
            g["adultLength"].is_number() && p.habit != "pollarded", // gum_crown
            l["adultLength"].is_number() && p.leaf_form == "native", // gum_leaf
            p.donor() == "Sydney Red Gum",                      // opposite
            l["pine"].is_object(),                              // pine
            l["tipSpray"] == true,                              // tip_spray
            l["axillary"].is_string(),                          // axillary
            matches!(name, "Brazilian Coral Tree"),             // coral
            banksia(name),                                      // banksia
            trumpet(p),                                         // trumpet
            s["caudex"].is_number(),                            // caudex
            s["bellSpike"] == true,                             // spike
            matches!(name, "Common Box"),                       // boxwood
            matches!(name, "Rosemary"),                         // rosemary
            matches!(name, "Big Sagebrush"),                    // sage
            matches!(name, "Dwarf Birch"),                      // dwarf
            matches!(name, "Pilu"),                             // pilu
            matches!(name, "Ber"),                              // ber
            matches!(name, "Gugal"),                            // gugal
            matches!(name, "Staghorn Sumac"),                   // sumac
            matches!(name, "American Elderberry"),              // elder
            matches!(name, "Black Chokeberry"),                 // choke
            matches!(name, "Winterberry"),                      // bare
            matches!(name, "Serviceberry"),                     // service
            matches!(name, "Common Ninebark"),                  // ninebark
        ]
        .map(u32::from),
    );
    let (peel_kind, count) = peels(p);
    let buttress = match name {
        "Moreton Bay Fig" => 2,
        "Kapok" | "Tualang" => 1,
        _ => u32::from(c["buttress"] == true),
    };
    data.extend([
        p.stems.max(1),
        bits(p.stem_angle.to_radians()),
        u32::from(p.uses_card()),
        u32::from(p.organ == "cone"),
        roots(p),
        peel_kind,
        count,
        bits(p.peel_lift),
        buttress,
        u32::from(matches!(name, "Red Tingle" | "Yellow Tingle")),
        u32::from(name == "Hingot"),
        u32::from(p.branching == "continuation"),
        bits(p.stem_spacing),
        u32::from(wand(p)),
        bits(p.new_growth),
    ]);
}
