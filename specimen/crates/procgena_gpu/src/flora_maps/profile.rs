//! Bind species data and overrides. The atlas itself and all relief are evaluated in WGSL.
use procgena_flora::{Recipe, leaf_donor, profile, srgb};
use serde_json::Value;

/// The crops whose leaves and skins `flora_crop_surface.wesl` paints. It has the same order, from 1,
/// and depends on it: straight nerves up to the onion, then the gourds.
const CROP_FORMS: [&str; 32] = [
    "wheat",
    "rice",
    "maize",
    "barley",
    "millet",
    "oats",
    "rye",
    "sorghum",
    "leek",
    "onion",
    "pumpkin",
    "watermelon",
    "cucumber",
    "courgette",
    "cabbage",
    "lettuce",
    "beet",
    "carrot",
    "radish",
    "eggplant",
    "pepper",
    "tomato",
    "sunflower",
    "strawberry",
    "canola",
    "soy",
    "bean",
    "pea",
    "peanut",
    "potato",
    "lentil",
    "chickpea",
];

fn select(key: &str, list: &[&str]) -> u32 {
    list.iter()
        .position(|&v| v == key)
        .map_or(0, |i| i as u32 + 1)
}

pub(super) fn organ(r: &Recipe) -> u32 {
    let shape = r.shape.as_str();
    let organ = match r.organ.as_str() {
        "none" => "",
        "flower" if r.species == "Silver Wattle" => "wattle",
        "flower" => "bloom",
        "fruit" => "apple",
        "cone" => "cone",
        "native" if shape == "tulip" => "",
        _ => shape,
    };
    select(
        organ,
        &[
            "bloom",
            "apple",
            "citrus",
            "cone",
            "flame",
            "wattle",
            "redbud",
            "magnolia",
            "tulip",
            "brush",
            "rhododendron",
            "firebush",
            "silk",
            "raceme",
            "floss",
        ],
    )
}

/// Modelled flowers that come in several shapes and have close-up pictures of their own, in
/// `flora_heads.wesl`. The values match the constants in `flora_organ.wesl`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
pub(crate) enum Blossom {
    /// Fluffy heads and buds along a drooping stem.
    WattleSprays = 1,
    /// Fluffy heads and buds on long stalks of their own.
    WattleHeads = 2,
    /// Fluffy spikes.
    WattleSpikes = 3,
    /// Flat heads of tiny white flowers.
    ElderHeads = 4,
    /// Flowers with petals, whose shape [`flower`](super::flower) gives.
    Petals = 5,
    /// Whole heads of flowers or fruit, which [`bloom`](super::bloom) describes.
    Blooms = 6,
}

/// The flowers of that sort on the plant's sprigs, or `None` if it has others or none.
pub(crate) fn blossom(r: &Recipe) -> Option<Blossom> {
    if super::blooms(r) {
        return Some(Blossom::Blooms);
    }
    let native = r.organ == "native";
    match (r.species.as_str(), organ(r)) {
        ("Golden Wattle" | "Silver Wattle", 6) => Some(Blossom::WattleSprays),
        ("Babul" | "Vachellia caven" | "Vachellia macracantha", 6) => Some(Blossom::WattleHeads),
        ("Sunshine Wattle", 1) if native => Some(Blossom::WattleHeads),
        ("Coastal Wattle", 1) if native => Some(Blossom::WattleSpikes),
        ("American Elderberry", 1) if native => Some(Blossom::ElderHeads),
        _ => super::flower(r).map(|_| Blossom::Petals),
    }
}

/// How deeply the plant's leaves are parted into two round lobes, from 0 to 1, or `None` if
/// they have another shape.
pub(crate) fn cleft(r: &Recipe) -> Option<f64> {
    let foliage = &profile(leaf_donor(r)).or_else(|| profile(&r.species))?["foliage"];
    let form = match r.leaf_form.as_str() {
        "" | "native" => foliage["form"].as_str().unwrap_or(""),
        form => form,
    };
    foliage["cleft"].as_f64().filter(|_| form == "bilobed")
}

/// The colour of the plant's bark in the condition that it is in, as `#rrggbb`.
pub(super) fn bark_colour(r: &Recipe) -> &str {
    match r.habit.as_str() {
        "dead" => "#897b66",
        "charred" => "#342e2b",
        "snow" => "#c9c9c2",
        _ => &r.bark,
    }
}

/// What the leaves, petals and stems of a small plant are like: the bits of `tissue` in
/// `flora_nature.wesl`. `host` is the plant's profile.
fn tissue(host: &Value) -> u32 {
    let kind = host["plantKind"].as_str().unwrap_or("");
    let form = host["nature"]["form"].as_str().unwrap_or("");
    [
        matches!(
            kind,
            "succulent" | "epiphyte" | "tropical" | "ornamental" | "climber"
        ),
        matches!(
            kind,
            "aquatic" | "berry" | "marsh" | "herb" | "moss" | "plantation" | "carnivorous"
        ) || matches!(form, "rose" | "peony" | "dahlia" | "marigold" | "globose"),
        matches!(kind, "tropical" | "plantation") || form == "waterLettuce",
        matches!(form, "monstera" | "split"),
        kind == "tropical" || matches!(form, "pothos" | "napuka"),
        form == "lithops",
        form == "lettuce",
        host["nature"]["collection"] == "epiphytes",
        form == "alpineEximia",
    ]
    .iter()
    .enumerate()
    .fold(0, |mask, (i, &x)| mask | (u32::from(x) << i))
}

/// Appends the species' profile to `words`, which already hold the recipe's own settings.
///
/// `joined` joins the small leaflets along each side stalk of a leaf that is divided twice.
/// `weathered` also changes the bark, leaves and lichen of plants that are dead, charred, mossy
/// or under snow.
pub(super) fn pack(r: &Recipe, joined: bool, weathered: bool, words: &mut Vec<u32>) {
    let host = profile(&r.species).unwrap_or(&Value::Null);
    let donor = profile(leaf_donor(r)).unwrap_or(host);
    let f = &donor["foliage"];
    let s = |key: &str| f[key].as_str().unwrap_or("");
    let n = |key: &str, fallback: f64| f[key].as_f64().unwrap_or(fallback);
    let b = |key: &str| f[key].as_bool().unwrap_or(false);
    let bits = |x: f64| (x as f32).to_bits();
    let shape = r.shape.as_str();
    let native_leaf = matches!(r.leaf_form.as_str(), "" | "native");
    let form = match r.leaf_form.as_str() {
        "" | "native" => match s("form") {
            "elliptic" | "oval" => "ellipse",
            form => form,
        },
        v => v,
    };
    let kind = host["plantKind"].as_str().unwrap_or("");
    let organ = organ(r);
    let palm = select(
        s("palm"),
        &[
            "sugar", "red", "broad", "rounded", "fine", "star", "silver", "hawthorn", "trident",
        ],
    );
    let terminal = match r.terminal_leaf.as_str() {
        "absent" => false,
        "present" => true,
        _ => b("terminal"),
    };
    let parallel = matches!(
        kind,
        "bamboo" | "marine" | "succulent" | "epiphyte" | "marsh"
    ) || matches!(
        host["nature"]["form"].as_str(),
        Some(
            "banana"
                | "ti"
                | "cane"
                | "tulip"
                | "cattail"
                | "espeletia"
                // The texture of a round leaf goes around its stalk, so these veins run outwards.
                | "lily"
                | "lotus"
                | "nouchali"
                | "whiteLotus"
                | "hydrocleys"
                | "victoria"
                | "cotton"
                | "redcurrant"
                | "blackcurrant"
                | "gooseberry"
                | "cloudberry"
                | "alpineLyallii"
                | "alpineHortensia"
                | "alpineCirratum"
                | "alpineIxioides"
                | "alpineSemicordata"
                | "alpineAurea"
                | "alpineFragrans"
                | "alpineCorymbifera"
                | "alpineSpeciosum"
                | "alpineRossii"
                | "harakeke"
                | "wharariki"
        )
    );
    if words[48] == 0 {
        words[61] = bits(0.5);
        if weathered && matches!(r.habit.as_str(), "dead" | "charred" | "moss" | "snow") {
            let (weather, scar, lichen, rough) = match r.habit.as_str() {
                "dead" => (0.97, 1., 0.66, 0.95),
                "charred" => {
                    words[18] = bits(1.88);
                    (0.09, 0.81, 0., 0.97)
                }
                "snow" => {
                    words[32..35].copy_from_slice(&srgb("#e7edf3").map(bits));
                    words[40..43].copy_from_slice(&srgb("#f7fcff").map(bits));
                    (r.weathering, r.scars, r.lichen, 0.93)
                }
                _ => (1., r.scars, 1., 0.91),
            };
            words[36..39].copy_from_slice(&srgb(bark_colour(r)).map(bits));
            words[15] = bits(scar);
            words[16] = bits(weather);
            words[17] = bits(rough);
            words[19] = bits(lichen);
        }
    }
    for (i, field, value) in [
        (20, "bend", r.leaf_bend),
        (21, "ribs", r.leaf_ribs),
        (22, "lobes", r.leaf_lobes),
        (23, "depth", r.lobe_depth),
        (24, "teeth", r.leaf_teeth),
    ] {
        words[i] = bits(value.unwrap_or_else(|| n(field, -1.)));
    }
    words[47] = u32::from(organ != 0);
    let pairs = r.leaf_pairs.unwrap_or_else(|| n("pairs", 6.));
    let divided = f.get("pairs").is_some()
        && (f.get("blade").is_some() || f.get("slender").is_some() || b("divided"));
    let toothed = super::toothed(r);
    let lobes = super::lobes(r);
    let profile_flags = [
        b("gumBlade"),
        b("waist"),
        b("deepSinus"),
        b("pointedHeart"),
        b("acuminate"),
        b("blunt"),
        b("pointed"),
        b("divided"),
        b("serrated"),
        b("lobed"),
        b("bifoliate"),
        b("compound"),
        f["bracts"] != Value::Null,
        b("scales"),
        b("rounded"),
        b("threeLobed"),
        divided,
        b("equalPairs"),
        b("largeUpperPair"),
        b("lobedPinnae"),
        b("finePinnules"),
        b("alternatePinnules"),
        b("butterfly"),
        b("obovate"),
        f.get("fingers").is_some(),
        toothed.is_some(),
        lobes.is_some(),
        host["nature"]["foldedLeaves"] == true,
        joined,
        b("angled"),
        b("basalRibs"),
        host["nature"]["form"] == "whipcord",
    ]
    .iter()
    .enumerate()
    .fold(0, |mask, (i, &x)| mask | (u32::from(x) << i));
    words.extend([
        select(
            shape,
            &[
                "oak",
                "maple",
                "star",
                "compound",
                "palmate",
                "frond",
                "pleated",
                "fan",
                "round",
                "lance",
                "wattle",
                "bloom",
                "fern",
                "sword",
                "paddle",
                "succulent",
                "seagrape",
                "scale",
                "pine",
                "needle",
            ],
        ),
        // Species with an outline of their own count on from the common forms.
        super::native_form(r).map(|i| 26 + i).unwrap_or(select(
            form,
            &[
                "ovate",
                "obovate",
                "mucronate",
                "ellipse",
                "elm",
                "lance",
                "strap",
                "chestnut",
                "triangle",
                "diamond",
                "pointed",
                "oblong",
                "hackberry",
                "cordate",
                "fiddle",
                "mitten",
                "lobed",
                "bilobed",
                "spoon",
                "mixed",
                "notched",
                "rhombic",
                "round",
                "scale",
                "sword",
            ],
        )),
        palm,
        select(s("oak"), &["round", "pointed", "waist"]),
        select(
            &r.margin,
            &["entire", "serrate", "double", "scalloped", "spiny", "wavy"],
        ),
        select(
            if b("arcuate") && r.venation == "native" {
                "arcuate"
            } else {
                &r.venation
            },
            &[
                "pinnate", "palmate", "parallel", "arcuate", "marginal", "forked",
            ],
        ),
        organ,
        profile_flags,
        u32::from(terminal),
        u32::from(parallel),
        tissue(host),
        select(kind, &["tree", "shrub", "grass", "flower", "crop", "fern"]),
    ]);
    words.extend(
        [
            n("petiole", 0.069),
            n(
                "tooth",
                if palm != 0 || matches!(shape, "maple" | "star") {
                    0.023
                } else {
                    0.
                },
            ),
            pairs,
            r.pinnae.unwrap_or_else(|| n("pinnae", 0.)),
            n("slender", if b("butterfly") { 0.62 } else { 0.427 }),
            n("stagger", 0.),
            r.needle_rise.unwrap_or_else(|| {
                n(
                    "rise",
                    if b("scales") {
                        0.37
                    } else if matches!(shape, "needle" | "pine") {
                        0.32
                    } else {
                        0.145
                    },
                )
            }),
            r.leaf_fingers.unwrap_or_else(|| n("fingers", 5.)),
            r.tooth_depth,
            r.asymmetry,
            r.apex,
            r.basal_notch,
            r.split_tip,
            r.taper,
            r.leaf_age,
            n(
                "spread",
                match palm {
                    2 => 0.64,
                    9 => 3.52,
                    _ => 0.,
                },
            ),
            n("fingerWidth", 1.),
            n("terminalWidth", if pairs == 1. { 0.309 } else { 0.176 }),
            n("curve", 0.),
            n("petiolule", 0.),
            n("firstPair", 0.117),
            n("lastPair", if terminal { 0.671 } else { 0.799 }),
            r.scale_rows.unwrap_or_else(|| n("rows", 7.)),
            r.needle_bundle.unwrap_or_else(|| n("tuft", 1.)),
            host["cover"]["spread"].as_f64().unwrap_or(1.12)
                * procgena_flora::plan::reach(&r.species),
            match r.habit.as_str() {
                "short" => 0.58,
                "young" => 0.66,
                _ => 1.,
            },
            if r.habit == "windswept" { 0.3 } else { 0. },
            if r.habit == "young" { 0.66 } else { 0.95 },
        ]
        .map(bits),
    );
    words.extend([
        bits(n("gumJuvenile", 0.0)),
        u32::from(f.get("petiole").is_some()),
        u32::from(s("blade") == "English Oak"),
        bits(n("secondary", 0.)),
    ]);
    words.extend(
        if matches!(r.organ.as_str(), "fruit" | "flower" | "cone") && !r.organ_colour.is_empty() {
            srgb(&r.organ_colour).map(bits)
        } else {
            [0; 3]
        },
    );
    words.push(u32::from(matches!(
        r.organ.as_str(),
        "fruit" | "flower" | "cone"
    )));
    let cover = host["cover"]["form"].as_str().unwrap_or("");
    let straight = kind == "grass" || matches!(cover, "iris" | "bract" | "torch" | "bells");
    // Some wild grasses have the form of a cereal, but the texture of a grass.
    let crop_form = select(if kind == "crop" { cover } else { "" }, &CROP_FORMS);
    words.extend([
        if r.species == "Common Poppy" {
            8
        } else {
            select(
                cover,
                &[
                    "iris", "lily", "fiveSpot", "trout", "eye", "apple", "citrus",
                ],
            )
        },
        u32::from(straight),
        crop_form,
        select(
            &r.species,
            &[
                "Common Milkweed",
                "Wild Geranium",
                "Sassafras",
                "Staghorn Sumac",
                "American Beech",
            ],
        ),
    ]);
    let (layout, shoot) = if f["pine"].is_object() {
        ("pine", &f["pine"])
    } else if f["spruce"].is_object() {
        ("spruce", &f["spruce"])
    } else {
        let branchlet = &f["branchlet"];
        let arrangement = branchlet["plan"].as_str().or(branchlet["layout"].as_str());
        (arrangement.unwrap_or(""), branchlet)
    };
    let q = |key: &str, default: f64| shoot[key].as_f64().unwrap_or(default);
    let length = q("length", 0.57);
    let width = r.leaf_width.unwrap_or_else(|| n("width", 0.4));
    let forks = q("forks", 8.);
    let forks = if matches!(layout, "trimerous" | "cypress") {
        r.scale_rows.unwrap_or(forks)
    } else {
        forks
    };
    let size = q("needle", q("size", q("max", 28.) * 0.001));
    words.extend([
        select(
            layout,
            &[
                "pine",
                "spruce",
                "fir",
                "awl",
                "lance",
                "ranks",
                "whorl",
                "spur",
                "larch",
                "coastal",
                "opposite",
                "alternate",
                "sequoia",
                "fan",
                "cypress",
                "trimerous",
                "yew",
                "cord",
                "fern",
            ],
        ),
        forks.round() as u32,
        u32::from(b("tipSpray")),
        u32::from(r.habit == "sapling"),
    ]);
    words.extend(
        [
            length,
            width * length * q("aspect", 0.92),
            size,
            q("width", 0.00083),
            q("weep", 0.),
            0.001 * q("min", 10.),
            q("sweep", 0.39),
            q("depth", 1.),
        ]
        .map(bits),
    );
    // ProcThreeTree paintLeaves. The host supplies the flowers and fruit
    // even when a different species supplies the leaves.
    let shrub = &host["shrub"];
    let bloom = shrub["bloom"].as_str().unwrap_or("");
    let name = r.species.as_str();
    let native = r.organ == "native";
    let head = match name {
        "Serviceberry" => 1,
        "Common Ninebark" => 2,
        "American Elderberry" => 3,
        "Staghorn Sumac" => 4,
        _ => 0,
    };
    let cutout = match name {
        "Indian Gooseberry" => 1,
        "Surinam Cherry" => 2,
        "Babul" => 3,
        "Coast Banksia" => 4,
        "Firewood Banksia" => 5,
        "Brittlebush" => 6,
        "Sickle Bush" => 7,
        "Buttonbush" => 8,
        "Poinsettia" => 9,
        "King Protea" => 10,
        "Flowering Dogwood" => 11,
        "Jungle Geranium" => 12,
        "Sage-leaved Rockrose" => 13,
        "Kerda" => 14,
        "Aak" => 15,
        "Andean Fuchsia" => 16,
        "Red Angel’s Trumpet" => 17,
        "Blushing Bride" => 18,
        "Mānuka" => 19,
        _ => 0,
    };
    let flags = [
        native && organ == 1 && shrub["berries"].as_u64().unwrap_or(0) > 0,
        shrub["funnel"] == true,
        r.organ == "flower" && host["foliage"]["gumBlade"] == true,
        native && organ == 1 && s("axillary") == "longstalk",
        native && organ == 1 && s("axillary") == "ulmo",
        matches!(name, "Black Chokeberry" | "Black Cherry"),
        super::harvest(r).is_some() || super::shrub_heads(r).is_some(),
        // Leaves and needles that models show rather than cards.
        r.uses_sprigs(),
    ]
    .into_iter()
    .enumerate()
    .fold(0, |f, (i, value)| f | (u32::from(value) << i));
    words.extend([
        select(
            bloom,
            &[
                "bells",
                "trumpets",
                "lacecap",
                "pincushion",
                "forsythia",
                "pendant",
                "bracts",
            ],
        ),
        if native && organ == 1 { head } else { 0 },
        cutout,
        flags,
        bits(n("bracts", 0.)),
        bits(n("gumWax", 0.)),
        // Flat cards keep pictures of whole flowers.
        blossom(r)
            .filter(|_| r.uses_sprigs())
            .map_or(0, |b| b as u32),
    ]);
    words.extend(super::flower(r).map_or([0; 15], |flower| flower.words()));
    words.extend(toothed.map_or([0; 25], |leaflets| leaflets.words(n("width", 0.4))));
    words.extend(lobes.map_or([0; 16], |lobes| lobes.words(n("width", 0.4))));
    words.extend([
        bits(q("angle", 0.)),
        bits(q("fingers", 0.)),
        bits(q("tilt", 0.)),
        bits(0.001 * q("gap", 3.)),
        u32::from(shoot["square"] == true),
        bits(cleft(r).unwrap_or(0.)),
        bits(n("acuminate", 0.) * f64::from(native_leaf)),
        bits(n("marble", 0.)),
        bits(n("wave", 0.)),
        super::marks(r),
    ]);
    words.extend(super::native_teeth(r).map_or([0; 9], |teeth| teeth.words()));
    words.extend(super::sprays::words(r));
    words.extend(super::pinnules::words(r));
    // The skin of a cactus.
    let coat = procgena_flora::plan::plan(&r.species)
        .and_then(|plan| plan.layout.as_ref()?.tables.get("coat"));
    words.extend((0..18).map(|i| bits(coat.map_or(0., |coat| coat[i]))));
    if !layout.is_empty() {
        words[20] = bits(r.leaf_bend.unwrap_or_else(|| n("bend", 0.)));
        words[82] = bits(r.leaf_pairs.unwrap_or_else(|| n("pairs", 10.)));
        words[86] = bits(r.needle_rise.unwrap_or_else(|| n("rise", 0.34)));
        words[103] = bits(r.needle_bundle.unwrap_or_else(|| {
            n(
                "tuft",
                if matches!(layout, "larch" | "spur") {
                    6.
                } else {
                    1.
                },
            )
        }));
    }
}
