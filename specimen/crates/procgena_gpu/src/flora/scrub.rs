//! Dense shrubs, climbers and rock daisies that `flora_scrub.wesl`, `flora_vines.wesl` and
//! `flora_rock_daisy.wesl` grow.
use serde_json::Value;

/// The entry point that grows the plant of this profile, as a family code for `ENTRIES` in
/// `flora.rs`, or `None` for plants that share one with others.
pub(super) fn family(info: &Value) -> Option<u32> {
    let form = info["nature"]["form"].as_str()?;
    match form {
        "nzClematis" | "nzKiekie" => Some(17),
        "alpineInsignis" => Some(18),
        _ => mound(form).map(|_| 16),
    }
}

/// How the branches of a dense shrub fill a rounded mound: `Mound` in `flora_scrub.wesl`, which
/// describes the fields. Lengths are in metres.
struct Mound {
    height: f32,
    wide: f32,
    canes: u32,
    forks: u32,
    shoots: u32,
    shoot: f32,
    girth: f32,
    crook: f32,
    rough: f32,
    belly: f32,
    foot: f32,
    sag: f32,
    kinked: bool,
}

const MOUND: Mound = Mound {
    height: 1.,
    wide: 0.6,
    canes: 10,
    forks: 5,
    shoots: 300,
    shoot: 0.1,
    girth: 0.012,
    crook: 0.25,
    rough: 0.12,
    belly: 0.36,
    foot: 0.1,
    sag: 0.12,
    kinked: false,
};

// The shader has room for 12 canes and 80 forks.
fn mound(form: &str) -> Option<Mound> {
    Some(match form {
        "koromiko" => Mound {
            height: 1.6,
            wide: 0.78,
            shoots: 340,
            shoot: 0.17,
            girth: 0.013,
            rough: 0.11,
            ..MOUND
        },
        "napuka" => Mound {
            height: 0.92,
            wide: 0.62,
            canes: 9,
            shoots: 265,
            belly: 0.34,
            ..MOUND
        },
        "whipcord" => Mound {
            height: 0.27,
            wide: 0.22,
            canes: 12,
            shoots: 400,
            shoot: 0.06,
            girth: 0.0042,
            crook: 0.3,
            belly: 0.3,
            foot: 0.2,
            sag: 0.2,
            ..MOUND
        },
        "kakabeak" => Mound {
            height: 1.22,
            wide: 0.68,
            canes: 9,
            shoots: 266,
            shoot: 0.15,
            girth: 0.0115,
            crook: 0.2,
            belly: 0.38,
            ..MOUND
        },
        "matagouri" => Mound {
            height: 1.12,
            wide: 0.64,
            canes: 11,
            forks: 7,
            shoots: 470,
            shoot: 0.22,
            girth: 0.0125,
            crook: 0.8,
            rough: 0.13,
            foot: 0.16,
            sag: 0.05,
            ..MOUND
        },
        "wireNetting" => Mound {
            height: 0.98,
            wide: 0.62,
            forks: 6,
            shoots: 270,
            shoot: 0.19,
            girth: 0.0095,
            crook: 0.5,
            foot: 0.14,
            sag: 0.05,
            kinked: true,
            ..MOUND
        },
        _ => return None,
    })
}

impl Mound {
    // Canes, forks and shoots.
    fn branches(&self) -> u32 {
        self.canes * (1 + self.forks) + self.shoots
    }
}

/// How many canes, forks and shoots a dense shrub has, or `None` for other plants.
pub(super) fn branches(info: &Value) -> Option<u32> {
    let mound = mound(info["nature"]["form"].as_str()?)?;
    Some(mound.branches())
}

/// The most quads of one plant, or `None` for plants that these shaders don't grow.
pub(super) fn quads(info: &Value) -> Option<u32> {
    let form = info["nature"]["form"].as_str()?;
    let count = info["nature"]["count"].as_u64().unwrap_or(0) as u32;
    if let Some(mound) = mound(form) {
        let wood = mound.canes * 8 * 6 + mound.canes * mound.forks * 6 * 4;
        // Quads of every shoot, then those of all the flowers.
        let (shoot, flowers) = match form {
            // Up to two spikes on a third of the shoots in the outer half.
            "koromiko" => (9 + 6 * 2 * 8, mound.shoots.div_ceil(5) * 2 * 420),
            "napuka" => (9 + 5 * 2 * 10, mound.shoots.div_ceil(4) * 2 * 440),
            "whipcord" => (9 + (5 + 4 + 4) * 8, mound.shoots.div_ceil(3) * 7 * 12),
            "kakabeak" => (9 + 3 * (6 + 17 * 4), 18 * (16 + 9 * 110)),
            "matagouri" => (12 + 6 * 2 * (3 + 2 * 3) + 3 * 3 * 4, 0),
            _ => ((10 + 5 + 5) * 3 + 3 * 7 * 4 + 3 * 60, 0),
        };
        return Some(wood + mound.shoots * shoot + flowers);
    }
    Some(match form {
        // Up to 13 nodes, each with two leaves, and three flowers on every other one.
        "nzClematis" => 3 * 26 * 12 + count * (40 + 13 * 2 * 33 + 7 * 3 * 111),
        "nzKiekie" => count * (65 * 8 + 36 * 4 + 46 * 16 + 6 + 9 * 12 + 3 * 42),
        "alpineInsignis" => count * (72 + 8 * (5 + 56) + 24 + 710),
        _ => return None,
    })
}

/// The words of `Mound` in `flora_scrub.wesl`, or `None` for other plants. They start at
/// `p.plant[1]`.
pub(super) fn words(info: &Value) -> Option<[u32; 13]> {
    let m = mound(info["nature"]["form"].as_str()?)?;
    let whole = |n: u32| (n as f32).to_bits();
    Some([
        m.height.to_bits(),
        m.wide.to_bits(),
        whole(m.canes),
        whole(m.forks),
        whole(m.shoots),
        m.shoot.to_bits(),
        m.girth.to_bits(),
        m.crook.to_bits(),
        m.rough.to_bits(),
        m.belly.to_bits(),
        m.foot.to_bits(),
        m.sag.to_bits(),
        u32::from(m.kinked),
    ])
}
