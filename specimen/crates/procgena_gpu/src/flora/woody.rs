//! TreeGen's growth profile. All sampling, attachment, path construction
//! and tessellation take place in the growth kernels. See flora/LICENSE-TreeGen.
use super::shrub_flowers::Measured;
use super::tree_ferns;
use super::twiglets::Twiglet;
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
        _ if tree_ferns::Parts::of(p).is_some() => number(&p.host["frond"]["trunk"], 0.7),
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
        _ if forked_rosettes(p) => 0.53,
        "Royal Poinciana" | "Golden Trumpet Tree" => 0.76,
        "Monterey Cypress" => 0.9 - 0.29 * p.coastal_exposure,
        _ if p.palm => 0.55 + p.start * 0.31,
        _ if p.bush => number(&p.host["shrub"]["caudex"], 0.028),
        _ => number(&p.host["crown"]["stem"], 0.97),
    };
    height = number(&p.host["scaffold"]["height"], height);
    height = p.stem_height.unwrap_or(height);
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
    p.density / p.leaf_spacing * p.spacing * n * number(&p.foliage["dense"], 1.)
}

// How far the shoots of a tree hang like a curtain, as a share of a weeping willow's, or 0
// for a tree with ordinary shoots.
fn curtain(p: &Settings) -> f64 {
    match p.species.as_str() {
        "Weeping Willow" => 1.,
        "Ghaf Tree" => 0.28,
        _ => number(&p.host["crown"]["curtain"], 0.),
    }
}

pub(super) fn hanging(p: &Settings) -> bool {
    curtain(p) > 0.
}

// How far a tree's crown is rounded off, from 0 for its own outline to 1 for a full dome.
fn dome(p: &Settings) -> f64 {
    let c = &p.host["crown"];
    if p.palm
        || p.bush
        || p.habit == "windswept"
        || p.species == "Monterey Cypress"
        || arm_count(p) > 0
    {
        return 0.;
    }
    if let Some(dome) = p.crown_dome {
        return dome;
    }
    match p.species.as_str() {
        "Ghaf Tree" => return 0.85,
        "Sea Grape" => return 0.5,
        _ if !c.is_object() => return 0.,
        _ => {}
    }
    if let Some(flat) = c["flat"].as_f64() {
        return flat;
    }
    if let Some(dome) = c["dome"].as_f64() {
        return dome;
    }
    let own = c["spire"] == true
        || ["rosette", "tuft", "bole", "tiers", "lowerDrop", "forkStart"]
            .iter()
            .any(|key| !c[key].is_null())
        || number(&c["arch"], 0.) > 0.195
        || matches!(p.shape.as_str(), "needle" | "pine" | "scale");
    if own { 0. } else { 0.7 }
}

// Whether a tree narrows to a single upright leader at its top.
fn spired(p: &Settings) -> bool {
    let c = &p.host["crown"];
    let domed = c["domed"] == true
        || matches!(
            p.species.as_str(),
            "Japanese Black Pine"
                | "Italian Stone Pine"
                | "Great Basin Bristlecone Pine"
                | "English Yew"
                | "Atlas Cedar"
                | "Monterey Cypress"
                | "Scots Pine"
                | "Jack Pine"
        );
    (p.native_fir() || c["pointed"] == true)
        && !p.bush
        && !domed
        && p.habit != "pollarded"
        && !super::cuts::is_pruned(p)
}

// Stems of a tree that branches from the ground like a shrub, or 0 for a single trunk.
fn crown_stems(p: &Settings) -> u32 {
    // Several full trunks take the place of the slender stems.
    if p.habit == "pollarded" || p.stems > 1 {
        return 0;
    }
    p.host["crown"]["stems"].as_u64().unwrap_or(0) as u32
}

// How the sprays of a conifer hang, or 0 for the usual way. The numbers are listed in
// `flora_architecture.wesl`.
fn hanging_sprays(p: &Settings) -> u32 {
    match p.species.as_str() {
        "Rimu" => 1,
        "Western Redcedar" => 2,
        "Alaska Yellow Cedar" => 3,
        _ => 0,
    }
}

/// Leafy shoots at the very top of a spired tree: the leader and its nine side shoots.
pub(super) fn leader_shoots(p: &Settings) -> u32 {
    if spired(p) { 10 } else { 0 }
}

/// Whether the shrub is a forsythia in flower, whose leaves only open later.
pub(super) fn flowers_first(p: &Settings) -> bool {
    shrub_bloom(p) == 22 && crate::flora_maps::shrub_heads(p).is_some()
}

/// The most leafy shoots that one main limb or shrub cane has besides those on its forks.
pub(super) fn side_shoots(p: &Settings) -> u32 {
    // A tree with a crown of its own grows none.
    let bare = p.bush || drawn(p).is_some();
    skirt(p) + if bare { 0 } else { tip_twigs(p) }
}

/// How a shrub differs from the usual thicket of slender, leafy canes.
struct ShrubHabit {
    /// Thickness of the canes.
    stout: f64,
    /// Whether the canes are bare at the foot.
    leggy: bool,
    /// Brightness of the leaves.
    light: f64,
    /// How high the canes of a creeping shrub arch, or 0 if they do not trail.
    trailing: f64,
    /// Thickness of the swollen joints along the canes, or 0 for smooth canes.
    joints: f64,
    /// Thickness of the leafy twigs.
    twigs: f64,
}

fn shrub_habit(p: &Settings) -> ShrubHabit {
    let usual = ShrubHabit {
        stout: 1.,
        leggy: false,
        light: 1.,
        trailing: 0.,
        joints: 0.,
        twigs: 1.,
    };
    let leggy = |stout| ShrubHabit {
        stout,
        leggy: true,
        ..usual
    };
    match p.species.as_str() {
        "Lychnophora ericoides" => leggy(2.3),
        "Cochlospermum regium" => leggy(1.3),
        "Dwarf Delonix" => leggy(2.4),
        "Rangiora" => leggy(1.7),
        "Inaka" => leggy(1.1),
        "Kawakawa" => ShrubHabit {
            joints: 1.35,
            twigs: 1.9,
            ..leggy(1.2)
        },
        "Wolf Apple" => ShrubHabit {
            stout: 1.7,
            ..usual
        },
        "Taupata" => ShrubHabit {
            stout: 1.3,
            ..usual
        },
        "Golden Bell" => ShrubHabit {
            stout: 0.8,
            ..usual
        },
        "Goji" => ShrubHabit {
            stout: 0.62,
            ..usual
        },
        "King Protea" => ShrubHabit {
            light: 1.3,
            ..usual
        },
        "Silky Emu Bush" => ShrubHabit {
            light: 1.4,
            ..usual
        },
        "European Dewberry" => ShrubHabit {
            stout: 0.8,
            trailing: 0.45,
            ..usual
        },
        _ => usual,
    }
}

/// Whether a shrub shows most of its bare wood, as its few leaves grow on spurs, on green
/// twigs or straight on the branches.
pub(super) fn sparse_canes(p: &Settings) -> bool {
    matches!(
        p.species.as_str(),
        "Kerda" | "Gugal" | "Pilu" | "Ber" | "Aak"
    )
}

fn architecture(p: &Settings) -> &str {
    match p.variant.as_str() {
        "natural" | "sparse" | "compact" | "spreading" => {
            p.host["shrub"]["architecture"].as_str().unwrap_or("")
        }
        variant => variant,
    }
}

// Low side shoots that cover the foot of each of a shrub's canes.
fn skirt(p: &Settings) -> u32 {
    let shape = architecture(p);
    if !p.bush
        || cane(p)
        || wand(p)
        || shape == "prostrate"
        || p.host["shrub"]["caudex"].is_number()
        || p.host["shrub"]["bloom"] == "catkin"
        || shrub_habit(p).leggy
        || sparse_canes(p)
    {
        0
    } else if shape == "fountain" {
        4
    } else {
        2
    }
}

/// Short cones that make the swollen joints along a shrub's cane, two for each of nine.
pub(super) fn joints(p: &Settings) -> u32 {
    if shrub_habit(p).joints > 0. { 18 } else { 0 }
}

/// Woody spurs along each fork of a shrub.
pub(super) fn spurs(p: &Settings) -> u32 {
    if matches!(p.species.as_str(), "Kerda" | "Gugal" | "Ber") {
        2
    } else {
        0
    }
}

// Lightens dark leaves, which would lose their shape in shade.
fn lively(p: &Settings) -> f64 {
    let hex = u32::from_str_radix(p.leaf.trim_start_matches('#'), 16).unwrap_or_default();
    let channel = |shift: u32| f64::from((hex >> shift) & 255) / 255.;
    let luma = 0.3 * channel(16) + 0.59 * channel(8) + 0.11 * channel(0);
    let lift = (0.37 / luma.max(0.05)).max(1.).powf(0.85);
    lift.min(1.45) * shrub_habit(p).light
}

pub(super) fn spray(p: &Settings) -> f64 {
    if p.foliage["tipSpray"] == true {
        0.59
    } else if hanging(p) {
        1.86
    } else if drawn(p) == Some(Drawn::Kanuka) {
        // Few, whole leafy shoots.
        6.9 * p.density / density(p).max(1e-6)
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
pub(super) fn wand(p: &Settings) -> bool {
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

/// Leaves in the tuft at the end of each shoot of a pioneer tree such as cecropia, or 0 for
/// other trees.
pub(super) fn parasol(p: &Settings) -> u32 {
    if p.habit == "pollarded" || p.uses_card() {
        return 0;
    }
    if p.species == "Trumpet Tree" && p.shape == "maple" && p.organ == "native" {
        return 6;
    }
    p.host["crown"]["parasol"].as_u64().unwrap_or(0) as u32
}

// Slots between the nine anchoring roots and the first bough. The growth
// pass fills these before the parallel crown pass reads leader positions.
fn roots(p: &Settings) -> u32 {
    let roots = match p.species.as_str() {
        "Grey Mangrove" | "Black Mangrove" if p.habit != "uprooted" => 170,
        "Walking Palm" | "Iriartea deltoidea" => 32,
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
        _ => {
            (number(&p.host["frond"]["canes"], 1.) as u32).saturating_sub(1)
                + crown_stems(p).saturating_sub(1)
        }
    };
    roots(p) + leader_shoots(p) + ropes(p) + leaders + arm_slots(p) + p.stems.saturating_sub(1)
}

// Roots that clasp the trunk of a tree that began its life on the branches of another.
fn ropes(p: &Settings) -> u32 {
    number(&p.host["crown"]["ropes"], 0.) as u32
}

// Leafy twigs around the tip of a stem, which grow with its highest limb.
fn tip_twigs(p: &Settings) -> u32 {
    if p.species == "Andean Polylepis" || p.species.starts_with("Polylepis") {
        9
    } else if crown_stems(p) > 0 {
        5
    } else {
        0
    }
}

pub(super) fn stride(p: &Settings, extra: u32) -> u32 {
    let forks = p.forks as u32;
    let standard = (1 + tip_twigs(p) + forks * (1 + p.shoots as u32 + extra + spines(p))).max(5);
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
        let shoots = shrub_shoots(p) * (1 + green_twigs(p));
        return 2 + skirt(p) + joints(p) + forks * (1 + spurs(p) + shoots);
    }
    match drawn(p) {
        Some(Drawn::Ferox) => return 1,
        // Each fork carries four twigs.
        Some(Drawn::Kanuka) => return 1 + (forks + 1) * 5,
        Some(Drawn::Neinei) => return 7,
        None => {}
    }
    if tuft(p) > 0 {
        return (1 + forks).max(5);
    }
    match p.species.as_str() {
        // Four hanging roots, up to three more fused with the first one, and three rootlets.
        "Indian Banyan" => standard + 10,
        "Monkey Puzzle" | "Cabbage Tree" | "Joshua Tree" => (1 + forks).max(5),
        "Quiver Tree" => {
            if forks >= 6 {
                15
            } else {
                7
            }
        }
        _ if forked_rosettes(p) => (4 * forks - 1).max(5),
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
        // Its leaves grow straight on the forks.
        "Aak" => 0,
        _ => 5,
    }
}

/// Bare green twigs near the end of each of a shrub's shoots.
pub(super) fn green_twigs(p: &Settings) -> u32 {
    if p.species == "Kerda" { 3 } else { 0 }
}

pub(super) fn frond_pairs(p: &Settings) -> u32 {
    if tree_ferns::Parts::of(p).is_some() {
        return tree_ferns::pairs(p)[0];
    }
    let base = match p.species.as_str() {
        "Quindío Wax Palm" => 42 + 3 * p.forks,
        "Silver Tree Fern" | "Tasmanian Tree Fern" => 12 + p.forks,
        _ if p.host["frond"].is_object() => 41 + 2 * p.forks,
        _ => 26 + 2 * p.forks,
    };
    (p.density * base as f64).round() as u32
}

// Whether a tree's limbs fork in two again and again, and each ends in a rosette.
pub(super) fn forked_rosettes(p: &Settings) -> bool {
    p.species == "Dragon's Blood Tree" || p.host["crown"]["rosette"].is_number()
}

// Blades in each head of a tree that ends in a few large tufts, or 0 for other trees.
pub(super) fn tuft(p: &Settings) -> u32 {
    p.host["crown"]["tuft"].as_u64().unwrap_or(0) as u32
}

/// Crowns that are neither a set of boughs nor a plain rosette. The values match the constants
/// in `flora_drawn_crowns.wesl`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
pub(super) enum Drawn {
    /// A bare pole hung with long leaves: a young toothed lancewood.
    Ferox = 1,
    /// Steep boughs from several stems that end in upswept plumes.
    Kanuka = 2,
    /// Bare arms that fork like a candelabrum, each with a head of long leaves.
    Neinei = 3,
}

/// The crown of that sort that the plant has, or `None`.
pub(super) fn drawn(p: &Settings) -> Option<Drawn> {
    match p.host["crown"]["draw"].as_str()? {
        "ferox" => Some(Drawn::Ferox),
        "kanuka" => Some(Drawn::Kanuka),
        "neinei" => Some(Drawn::Neinei),
        _ => None,
    }
}

/// How many main limbs the plant has, for a recipe that asks for `p.branches`. Settings that
/// already hold the result must not be passed again.
pub(super) fn limbs(p: &Settings) -> usize {
    match drawn(p) {
        Some(Drawn::Ferox) => 1,
        Some(Drawn::Kanuka) => (1.45 * p.branches as f64).round() as usize,
        _ => p.branches,
    }
}

pub(super) fn rosette(p: &Settings) -> u32 {
    let blades = match p.species.as_str() {
        _ if drawn(p) == Some(Drawn::Ferox) => 92.,
        _ if drawn(p) == Some(Drawn::Neinei) => 52.,
        _ if tuft(p) > 0 => f64::from(tuft(p)),
        _ if forked_rosettes(p) => number(&p.host["crown"]["rosette"], 38.),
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
    if crate::flora_maps::blooms(p) {
        // Whole heads of flowers or fruit, which grow apart from the leaves.
        return 11;
    }
    if p.organ != "native" {
        return 10;
    }
    let own = match p.shape.as_str() {
        "bloom" => 1,
        "flame" | "floss" => 2,
        "magnolia" => 3,
        "redbud" => 4,
        "raceme" => 5,
        "apple" => 6,
        "citrus" => 7,
        "rhododendron" | "wattle" | "firebush" | "silk" | "brush" => 8,
        _ => 0,
    };
    // The flowers and fruit of a plant with a season grow apart from its leaves, which can be
    // out at other times. `shrub_flowers` sees to other shrubs.
    if own != 0 && p.season.is_some() && (!p.bush || cane(p)) {
        return 11;
    }
    own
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
    let heads = crate::flora_maps::shrub_heads(p).is_some();
    if p.organ == "none" || p.shape != "bloom" || p.density == 0. || heads {
        return 0;
    }
    // Every shrub with a season has whole heads. Only its cards need these flowers.
    if let Some(season) = &p.season
        && (p.uses_sprigs() || !season.showing())
    {
        return 0;
    }
    let measured = Measured::of(p);
    if let Some(measured) = measured.as_ref().filter(|measured| measured.lone) {
        return measured.flowers;
    }
    let head = match shrub_bloom(p) {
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
        // Two on each of Kerda's green twigs.
        19 => 2,
        20 => 8,
        21 => 10,
        22 => 20,
        23 => 111,
        24 => 5,
        _ => 0,
    };
    measured.map_or(head, |measured| measured.flowers * measured.fill(head))
}

/// Whether the bells of a shrub stand in an upright spike instead of hanging in a row.
pub(super) fn bell_spike(p: &Settings) -> bool {
    p.host["shrub"]["bellSpike"] == true || p.species == "Common Heath"
}

/// The most flowers and fruit that one fork of a shrub can carry, on all its shoots.
pub(super) fn flowers_per_fork(p: &Settings) -> u64 {
    // Some kinds only open on the last two shoots. `shrub_cluster` in
    // `flora_buds.wesl` makes the same choice.
    let shoots = match shrub_bloom(p) {
        _ if wand(p) => 1,
        // Measured flowers open on the last three shoots, or on all.
        20 => 1,
        _ if Measured::of(p).is_some() => shrub_shoots(p),
        1..=3 | 15..=18 | 23 => 2,
        // Kerda flowers on three green twigs along each shoot, and Aak, above, at the end of
        // the fork itself.
        19 => green_twigs(p) * shrub_shoots(p),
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
// The kind of loose bark that hangs from the trunk, and how many strips. The kinds are
// constants in `flora_wood.wesl`.
fn peels(p: &Settings) -> (u32, u32) {
    let bare = matches!(p.species.as_str(), "Red Snakebark Maple" | "Ant Tree");
    if p.peel_amount <= 0. || p.peel_lift <= 0. || bare {
        return (0, 0);
    }
    let (kind, n) = match (p.species.as_str(), p.bark_type.as_str()) {
        ("Kōtukutuku", "scroll") => (6, 150. * p.peel_amount),
        (_, "paper" | "scroll") => (1, 46. * p.peel_amount),
        ("Shagbark Hickory" | "Shellbark Hickory", "shaggy") => (5, 120.),
        (_, "shaggy") => (2, 34. * p.peel_amount),
        (_, "stringybark" | "fibrous") => (3, 90. * p.peel_amount),
        (_, "ribbon") => (4, 34. * p.peel_amount),
        _ => return (0, 0),
    };
    (kind, (n * if p.close { 1. } else { 0.57 }).round() as u32)
}
pub(super) fn peel_vertices(p: &Settings) -> u64 {
    let (kind, amount) = peels(p);
    u64::from(amount)
        * 6
        * match kind {
            1 | 6 => 9 * 4,
            3 => 7,
            5 => 5 * 3,
            _ => 7 * 3,
        }
}

// How far the buttresses at the foot of a trunk stand out: 1 for thin planks, less for low
// rounded flutes and 0 for none.
fn plank(p: &Settings) -> f64 {
    match p.species.as_str() {
        "Moreton Bay Fig" | "Kapok" | "Tualang" => 1.,
        "Water Tupelo" => 0.12,
        _ if p.host["crown"]["buttress"] == true => 1.,
        _ => number(&p.host["crown"]["buttress"], 0.),
    }
}

// Extra girth at the foot of a stem that swells above the soil, and the share of its height
// over which it tapers away.
fn swelling(species: &str) -> (f64, f64) {
    match species {
        "Water Tupelo" => (0.85, 0.15),
        _ => (0., 1.),
    }
}

// How much wider a bottle trunk is than its nominal radius for most of its height.
fn bole_girth(p: &Settings) -> f64 {
    let bole = &p.host["crown"]["bole"];
    if !bole.is_array() {
        return 1.;
    }
    let sum: f64 = (0..3).map(|i| number(&bole[i], 1.)).sum();
    (sum / 3.).max(1.)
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
    let measured = Measured::of(p);
    let name = p.species.as_str();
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
    let native = match architecture(p) {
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
            number(&l["bloom"], 0.7),
            number(&l["bloomScale"], 1.),
            p.organ_size,
            p.organ_density,
            measured.as_ref().map_or_else(
                || number(&s["flowerScale"], 1.) * number(&s["bellScale"], 1.),
                |measured| measured.scale,
            ),
            number(&s["flowerFrequency"], 1.),
            measured
                .as_ref()
                .map_or_else(|| number(&s["fruitScale"], 1.), |measured| measured.fruit),
            number(&s["flowerDrop"], 0.),
            number(&s["tubeLength"], 1.08),
            number(&s["funnel"], 0.),
        ]
        .map(bits),
    );
    data.extend(
        [
            matches!(name, "English Oak" | "Northern Red Oak"), // oak
            hanging(p),                                         // willow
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
            matches!(name, "Ber" | "Gugal" | "Kawakawa"),       // zigzag
            matches!(name, "Monkey Puzzle"),                    // monkey
            matches!(name, "Norfolk Island Pine"),              // norfolk
            matches!(name, "Paraná Pine"),                      // parana
            matches!(name, "Quiver Tree"),                      // quiver
            forked_rosettes(p),                                 // dragon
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
            p.donor() == "Sydney Red Gum" || number(&l["gumJuvenile"], 0.) > 0.45, // opposite
            l["pine"].is_object(),                              // pine
            l["tipSpray"] == true,                              // tip_spray
            l["axillary"].is_string(),                          // axillary
            matches!(name, "Brazilian Coral Tree"),             // coral
            banksia(name),                                      // banksia
            parasol(p) > 0,                                     // trumpet
            s["caudex"].is_number(),                            // caudex
            bell_spike(p),                                      // spike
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
            matches!(name, "Winterberry") && p.season.is_none(), // bare
            matches!(name, "Serviceberry"),                     // service
            matches!(name, "Common Ninebark"),                  // ninebark
        ]
        .map(u32::from),
    );
    let (peel_kind, count) = peels(p);
    // Trees whose leader hangs over at the tip, and by how much.
    let limp = p.species.contains("Hemlock")
        || matches!(
            name,
            "Deodar Cedar" | "Western Redcedar" | "Alaska Yellow Cedar"
        );
    let nod = match name {
        "Alaska Yellow Cedar" => 0.95,
        _ if limp => 0.42,
        _ => 0.06,
    };
    let scaly = matches!(
        l["branchlet"]["layout"].as_str(),
        Some("fan" | "cypress" | "trimerous" | "awl" | "sequoia" | "lance")
    );
    let band = if c["pointed"] == true {
        0.5
    } else if l["pine"].is_object() || p.narrow || name == "Deodar Cedar" {
        0.27
    } else {
        0.2
    };
    let build = shrub_habit(p);
    let stout = if sparse_canes(p) || s["caudex"].is_number() || wand(p) {
        1.
    } else {
        0.74 * build.stout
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
        bits(plank(p)),
        u32::from(matches!(name, "Red Tingle" | "Yellow Tingle")),
        u32::from(name == "Hingot"),
        u32::from(p.branching == "continuation"),
        bits(p.stem_spacing),
        u32::from(wand(p)),
        bits(p.new_growth),
        bits(dome(p)),
        bits(number(&c["flat"], 0.)),
        u32::from(spired(p)),
        bits(band),
        crown_stems(p),
        bits(curtain(p)),
        c["parasol"].as_u64().unwrap_or(0) as u32,
        bits(number(&c["sag"], 0.)),
        u32::from(tuft(p) > 0),
        c["rosette"].as_u64().unwrap_or(0) as u32,
        bits(number(&c["plates"], 0.)),
        bits(number(&c["forkStart"], -1.)),
        u32::from(name == "Fever Tree"),
        hanging_sprays(p),
        u32::from(scaly),
        bits(nod),
        bits(number(&f["splay"], 1.)),
        bits(lively(p)),
        bits(build.trailing),
        skirt(p),
        bits(build.joints),
        bits(build.twigs),
        bits(stout),
        u32::from(s["bellScale"].is_number()),
        u32::from(name == "Tualang"),
        bits(p.crook),
        // The limbs of a pollard all sprout from the head of its stem.
        bits(if p.habit == "pollarded" {
            0.
        } else {
            p.leader_girth
        }),
        bits(p.branch_girth.unwrap_or(0.)),
        bits(p.fork_angle.map_or(-1., f64::to_radians)),
        bits(p.fork_length.unwrap_or(0.)),
        bits(p.bark_drift),
    ]);

    // The girth and the bark of the trunk.
    let bark = p.bark_type.as_str();
    let paper = matches!(bark, "paper" | "scroll");
    let gum = g["adultLength"].is_number();
    let mottled = gum
        && p.habit != "pollarded"
        && matches!(
            bark,
            "ribbon" | "spotted" | "smooth" | "satin" | "mottled" | "lace"
        );
    let tile = match bark {
        "rainbow" => 2.2,
        _ if mottled => 1.8,
        _ => 1.,
    };
    let girdled = paper
        || matches!(bark, "ringed" | "satin" | "lenticel")
        || name == "Cavanillesia platanifolia";
    let tight = matches!(
        bark,
        "smooth"
            | "satin"
            | "lenticel"
            | "fine"
            | "mottled"
            | "lace"
            | "spotted"
            | "scribbly"
            | "paper"
    );
    let sleek = paper
        || matches!(bark, "smooth" | "fine" | "lenticel" | "ringed" | "lace")
        || name == "Queensland Kauri";
    let lobes = if p.palm {
        0.07
    } else {
        let depth = match bark {
            "lace" => 0.17,
            _ if p.grounded() => 0.35,
            _ => 0.56,
        };
        depth * (1. - 3. * plank(p)).max(0.)
    };
    let (girth, reach) = swelling(name);
    data.extend([
        bits(girth),
        bits(reach),
        bits(bole_girth(p)),
        bits(tile),
        u32::from(mottled),
        u32::from(girdled),
        u32::from(tight),
        u32::from(sleek),
        u32::from(paper),
        bits(lobes),
        u32::from(name == "Iriartea deltoidea"),
        u32::from(gum),
    ]);

    // How the leaves sit on the twigs.
    data.extend([
        u32::from(p.shoot["burst"] == true),
        bits(number(&p.shoot["weep"], 0.)),
        // Kanuka's leafy shoots all sweep up.
        bits(if drawn(p) == Some(Drawn::Kanuka) {
            1.6
        } else {
            number(&l["upright"], 0.)
        }),
        bits(number(&l["sunTile"], 0.)),
        ropes(p),
        drawn(p).map_or(0, |crown| crown as u32),
    ]);
    let arc = match drawn(p).filter(|_| p.donor() == name) {
        Some(Drawn::Ferox) => [0.13, 0.23, 0.3],
        Some(Drawn::Neinei) => [1.2, 1.75, 0.55],
        _ => [0.; 3],
    };
    data.extend(arc.map(bits));
    data.extend(tree_ferns::words(p));
    data.extend(tree_ferns::shaft_words(p));
    data.extend(Measured::words(p, measured.as_ref()));
    data.extend(Twiglet::words(Twiglet::of(p)));
}
