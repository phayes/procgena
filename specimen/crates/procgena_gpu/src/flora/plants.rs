//! Upload original controls for TreeGen meadow, crop, flower, fern and nature
//! recipes. Growth, attachment, variation and final dimensions stay on the GPU.
use super::scrub;
use procgena_flora::{GameLevel, Recipe, Winter, profile, srgb};
use serde_json::Value;

pub(super) fn supports(p: &Recipe) -> bool {
    p.asset == "nature" || (!p.planes.is_empty() && p.species != "Western Sword Fern")
}

// The family also determines the units of the artist's width control.
// Nature models are measured and scaled in a separate GPU pass.
pub(super) fn family(info: &Value) -> u32 {
    if let Some(family) = scrub::family(info) {
        return family;
    }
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

fn form(info: &Value) -> &Value {
    info.get("nature")
        .or_else(|| info.get("meadow"))
        .unwrap_or(&info["cover"])
}

fn value(s: &Value, key: &str, default: f64) -> f64 {
    s[key].as_f64().unwrap_or(default)
}

// These bounds only provision space and invocations. The shader computes
// the counts again from the controls and reserves its own triangle ranges.
fn count(info: &Value) -> f64 {
    if let Some(branches) = scrub::branches(info) {
        return branches.into();
    }
    let s = form(info);
    if family(info) == 1 && s["tuft"].is_string() {
        value(s, "stems", value(s, "count", 1.))
    } else if family(info) == 2 {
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
    if p.asset.is_empty() && p.detail != "closeup" {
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
    let heads = if family(info) == 1 {
        if form(info)["form"] == "paramo" {
            23.
        } else {
            value(form(info), "heads", 11.) * 1.65
        }
    } else {
        0.
    };
    (count * multiplier * p.density).ceil() as u32 + (heads * p.density).ceil() as u32 + 2
}

pub(super) fn vertices(p: &Recipe, level: GameLevel, axes: u32) -> u32 {
    if p.asset.is_empty() && (p.detail != "closeup" || level != GameLevel::Full) {
        return 4 * 6;
    }
    let info = profile(&p.species).unwrap();
    if let Some(quads) = scrub::quads(info) {
        return quads * 6;
    }
    let model = form(info);
    let name = model["form"].as_str().unwrap();
    // Quads per axis, including side shoots and all reproductive parts.
    let per_axis = match family(info) {
        1 => {
            let heads = (value(model, "heads", 11.) * p.density * 1.65).ceil() as u32;
            if let Some(tuft) = model["tuft"].as_str() {
                let quads = match tuft {
                    "panicle" => axes * 22 + axes.div_ceil(13) * 2100,
                    "june" => axes * 26 + axes.div_ceil(9) * 469,
                    "mound" => axes * 44 + axes.div_ceil(29) * 76,
                    "fountain" => axes * 11 + axes.div_ceil(47) * 204,
                    _ => axes * 10,
                };
                return quads * 6;
            }
            let quads = match name {
                "digits" => 16 * 19 * 4 + 4,
                "cloud" | "silk" | "fine" => 360,
                _ => 760,
            };
            return (axes * 32 + (heads + 1) * quads) * 6;
        }
        2 => match name {
            "spire" | "umbel" | "raceme" | "eye" | "torch" => 8400,
            "daisy" | "fringe" | "gerbera" | "ice" | "rayBand" | "lily" => 7100,
            _ if model["head"] == "axillary" => 6200,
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
    // A plan holds everything else about its plant.
    if p.plan().is_some() {
        return std::array::from_fn(|i| if i == 0 { family(info) } else { 0 });
    }
    let s = form(info);
    let wild = &info["wild"];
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
    let habit = s["habit"].as_str().unwrap_or_default();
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
            match s["form"].as_str() {
                Some("ice" | "primrose") => 0.55,
                Some("wool") => 0.62,
                _ if info["clustered"] == true => 0.6,
                _ => 0.86,
            },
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
        uf("panicle", 0.22),
        u("heads", 11.),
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
        matches!(habit, "reed" | "sasa" | "basket" | "tier") as u32,
        match habit {
            "tumble" => 16,
            "spokes" => 7,
            "pennant" | "comb" => 1,
            _ => 3,
        },
        (wild.is_object()) as u32,
        (info["basal"] == true || s["basal"] == true || s["arrangement"] == "basal") as u32,
        (s["arrangement"] == "opposite" || s["opposite"] == true) as u32,
        match p.species.as_str() {
            "Christmas Fern" => 1,
            "Cinnamon Fern" => 2,
            "Dallisgrass" => 3,
            "Brownseed Paspalum" => 4,
            _ => 0,
        },
        u("florets", 12.),
        (s["whiteTips"] == true) as u32,
    ];
    if family(info) == 4 {
        // One bit each: has a day, grows new fronds each year, has spores. Dead fronds with
        // spores stay up over the winter.
        words[31] = p.season.as_ref().map_or(0, |season| {
            let dead_spores = season.resting && season.winter == Winter::Standing;
            let spores = season.ripe_fruit() > 0. || dead_spores;
            1 | u32::from(season.fern) << 1 | u32::from(spores) << 2
        });
    }
    if family(info) == 2 {
        // Meadow flowers use these slots for the original petal profile.
        for (i, v) in info["petal"].as_array().unwrap().iter().enumerate() {
            words[8 + i] = ff(v.as_f64().unwrap());
        }
        words[7] = uf("height", 1.);
        words[11] = ff(info["disc"].as_f64().unwrap());
        words[12] = uf("spike", 0.33);
        words[24] = u("whorl", if words[28] == 1 { 2. } else { 1. });
        words[25] = u("branches", 0.);
        words[26] = match wild["leaf"].as_str() {
            Some("spoon") => 1,
            Some("lobed") => 2,
            Some("rough") => 3,
            Some("lance") => 4,
            Some("palmate") => 5,
            Some("divided") => 6,
            Some("rosette") => 7,
            Some("thread") => 8,
            Some("broad") => 9,
            Some("feather") => 10,
            _ => 0,
        };
        words[29] = match p.species.as_str() {
            "Blue Flag Iris" => 1,
            "Blanketflower" => 2,
            "Tidy Tips" => 3,
            "Chinese Pink" => 4,
            "Common Milkweed" => 5,
            "Wild Geranium" => 6,
            "Flannel Flower" => 7,
            "Royal Bluebell" => 8,
            _ => 0,
        };
        words[31] = u("leaflets", 1.);
    } else if family(info) == 1 {
        words[29] = match habit {
            "comb" => 5,
            "oats" => 6,
            "flameBlade" => 7,
            _ => words[29],
        };
    } else if let Some(mound) = scrub::words(info) {
        words[4..17].copy_from_slice(&mound);
    }
    words
}
