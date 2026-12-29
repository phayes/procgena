//! Upload original controls for TreeGen crop, flower, fern and nature
//! recipes. Growth, attachment, variation and final dimensions stay on the GPU.
use procgena_flora::{GameLevel, Recipe, plan::plan, profile, srgb};
use serde_json::Value;

pub(super) fn supports(p: &Recipe) -> bool {
    p.asset == "nature" || (!p.planes.is_empty() && p.species != "Western Sword Fern")
}

// The family also determines the units of the artist's width control.
// Nature models are measured and scaled in a separate GPU pass.
pub(super) fn family(info: &Value) -> u32 {
    match info["plantKind"].as_str().unwrap() {
        "grass" => 1,
        "flower" => 2,
        "crop" => 3,
        "fern" => 4,
        "cactus" => 5,
        "succulent" => 6,
        "bamboo" => 7,
        "tropical" => 8,
        "moss" | "liverwort" => 9,
        "herb" | "scrub" | "ornamental" => 10,
        "plantation" => 11,
        "carnivorous" => 12,
        "marine" => 13,
        "aquatic" => 14,
        "climber" => 15,
        "berry" => 16,
        "epiphyte" => 17,
        "marsh" => 18,
        _ => unreachable!("non-botanical family"),
    }
}

/// Whether a plant is drawn as crossed cards instead of a mesh.
fn on_cards(p: &Recipe) -> bool {
    p.asset.is_empty() && p.detail != "closeup"
}

/// The shader that draws a plant without its plan: its entry point is this name after `grow_`.
/// Panics for the mesh of a grass, because all grasses have plans.
pub(super) fn entry(p: &Recipe) -> &'static str {
    if on_cards(p) {
        return "cards";
    }
    match family(profile(&p.species).unwrap()) {
        2 => "flowers",
        3 => "crops",
        4 => "ferns",
        5 => "cactus",
        6 => "succulent",
        7 => "bamboo",
        8 => "tropical",
        9 => "moss",
        10 => "ground",
        11 => "plantation",
        12 => "carnivore",
        13 | 14 => "water",
        15 => "climber",
        16 => "berries",
        17 => "epiphyte",
        18 => "marsh",
        _ => unreachable!("a family with plans for all its plants"),
    }
}

fn form(info: &Value) -> &Value {
    info.get("nature").unwrap_or(&info["cover"])
}

fn value(s: &Value, key: &str, default: f64) -> f64 {
    s[key].as_f64().unwrap_or(default)
}

// These bounds only provision space and invocations. The shader computes
// the counts again from the controls and reserves its own triangle ranges.
fn count(info: &Value) -> f64 {
    let s = form(info);
    if family(info) == 2 {
        value(
            &info["wild"],
            "count",
            value(
                s,
                "stems",
                if !s["arrangement"].is_null() {
                    value(s, "count", 1.)
                } else if info["clustered"] == true {
                    4.
                } else {
                    7.
                },
            ),
        )
    } else {
        value(s, "count", 1.)
    }
}

pub(super) fn axes(p: &Recipe) -> u32 {
    if on_cards(p) {
        return 4;
    }
    let info = profile(&p.species).unwrap();
    let count = count(info);
    if p.asset == "nature" {
        // Allow a separate trunk for multi-armed columnar cacti.
        return count as u32 + u32::from(family(info) == 5);
    }
    let multiplier = match p.variant.as_str() {
        "lush" => 1.35,
        "peak" => 1.55,
        _ => 1.,
    };
    (count * multiplier * p.density).ceil() as u32 + 2
}

pub(super) fn vertices(p: &Recipe, level: GameLevel, axes: u32) -> u32 {
    if p.asset.is_empty() && (p.detail != "closeup" || level != GameLevel::Full) {
        return 4 * 6;
    }
    let info = profile(&p.species).unwrap();
    let model = form(info);
    let name = model["form"].as_str().unwrap();
    // Quads per axis, including side shoots and all reproductive parts.
    let per_axis = match family(info) {
        2 => match name {
            "eye" | "torch" => 8400,
            "daisy" | "fringe" | "rayBand" => 7100,
            _ => 4600,
        },
        3 => match name {
            "sunflower" | "watermelon" => 4200,
            "tomato" => 5600,
            "strawberry" => 5250,
            "lentil" | "chickpea" | "potato" | "pea" | "pumpkin" => 3000,
            "oats" | "sorghum" | "maize" | "millet" | "rice" => 3900,
            "cabbage" | "lettuce" | "beet" | "radish" | "leek" | "onion" => 270,
            _ => 1750,
        },
        4 => match name {
            "bracken" | "lady" | "leather" | "royal" | "painted" | "copper" => 5900,
            "pedatum" => 10736,
            "delta" => 4364,
            _ => 1700,
        },
        5 => match name {
            "galapageia" => 8600,
            "pear" | "ears" | "beavertail" => 6500,
            "wool" => 6800,
            "thouarsii" => 5400,
            "barrel" | "fishhook" | "globose" | "melocactus" => 660,
            _ => 4400,
        },
        6 if axes > 40 => 600,
        7 => 4000,
        9 => 1250,
        10 if name == "grasstree" => 90,
        10 if axes > 60 => 360,
        14 if name == "duckweed" => 120,
        10 if name == "rose" => 3000,
        15 if name == "grape" => 6000,
        15 => 3500,
        16 => match name {
            "raspberry" => 9000,
            "blackberry" => 11000,
            "redcurrant" => 9500,
            "blackcurrant" => 8000,
            "gooseberry" => 6000,
            _ => 3800,
        },
        17 if name == "oncidium" => 8500,
        _ if axes > 48 => 480,
        _ => 2600,
    };
    let detail = if p.asset == "nature" && p.detail == "closeup" {
        2
    } else {
        1
    };
    (per_axis * axes + 2800) * 6 * detail
}

pub(super) fn words(p: &Recipe) -> [u32; 32] {
    let info = profile(&p.species).unwrap();
    let variant = match p.variant.as_str() {
        "sparse" => 1,
        "lush" => 2,
        "dry" => 3,
        "unfurling" => 4,
        "short" => 5,
        "seeded" => 6,
        "windswept" => 7,
        "buds" => 8,
        "peak" => 9,
        "faded" => 10,
        "young" => 11,
        "ripe" => 12,
        "compact" => 13,
        "spreading" => 14,
        _ => 0,
    };
    // A plan holds everything else about its plant.
    if plan(&p.species).is_some() {
        return std::array::from_fn(|i| match i {
            0 => family(info),
            3 => variant,
            _ => 0,
        });
    }
    let s = form(info);
    let wild = &info["wild"];
    let colour = srgb(s["core"].as_str().unwrap_or("#e9af32")).map(|x| {
        if x < 0.04045 {
            x / 12.92
        } else {
            ((x + 0.055) / 1.055).powf(2.4)
        }
    });
    let ff = |x: f64| (x as f32).to_bits();
    let uf = |x: &str, d: f64| ff(value(s, x, d));
    let u = |x: &str, d: f64| value(s, x, d) as u32;
    let width = value(
        wild,
        "width",
        value(s, "width", value(s, "bladeWidth", 0.023)),
    );
    let stature = value(
        wild,
        "stature",
        value(
            s,
            "stature",
            if info["clustered"] == true { 0.6 } else { 0.86 },
        ),
    );
    let mut words = [
        family(info),
        info["form"].as_u64().unwrap() as u32,
        count(info) as u32,
        variant,
        ff(width),
        uf("spread", 1.),
        uf("size", 0.01),
        uf("stipe", 0.2),
        uf("rise", 0.62),
        uf("arch", 0.16),
        0,
        0,
        u("pairs", 0.),
        u("count", 1.),
        info["head"].as_u64().unwrap() as u32,
        u("nodes", 8.),
        ff(colour[0]),
        ff(colour[1]),
        ff(colour[2]),
        ff(stature),
        uf("length", value(s, "bladeLength", 0.16)),
        uf("girth", 0.0043),
        uf("radius", value(s, "size", 0.05)),
        u("rays", value(s, "petals", value(s, "count", 5.))),
        0,
        0,
        (wild.is_object()) as u32,
        (info["basal"] == true || s["basal"] == true || s["arrangement"] == "basal") as u32,
        0,
        match p.species.as_str() {
            "Christmas Fern" => 1,
            "Cinnamon Fern" => 2,
            _ => 0,
        },
        0,
        0,
    ];
    if family(info) == 2 {
        // Meadow flowers use these slots for the original petal profile.
        for (i, v) in info["petal"].as_array().unwrap().iter().enumerate() {
            words[8 + i] = ff(v.as_f64().unwrap());
        }
        words[7] = uf("height", 1.);
        words[11] = ff(info["disc"].as_f64().unwrap());
        words[12] = uf("spike", 0.33);
        words[26] = match wild["leaf"].as_str() {
            Some("spoon") => 1,
            Some("rough") => 3,
            Some("lance") => 4,
            Some("rosette") => 7,
            Some("thread") => 8,
            Some("broad") => 9,
            _ => 0,
        };
        words[29] = match p.species.as_str() {
            "Blue Flag Iris" => 1,
            "Blanketflower" => 2,
            "Tidy Tips" => 3,
            "Flannel Flower" => 7,
            "Royal Bluebell" => 8,
            _ => 0,
        };
    }
    words
}
