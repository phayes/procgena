//! The shape of the flowers that open on each tree and shrub, for the models in
//! `flora_sprig_petals.wesl`.
use procgena_flora::{Recipe, profile};

/// The kind of flower that a model shows. The values match the constants in
/// `flora_sprig_petals.wesl`, as those of [`Truss`] do.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
pub(crate) enum Form {
    /// Separate petals around a centre with stamens.
    Open = 1,
    /// Petals joined into a tube with a lobed lip.
    Tube = 2,
    /// A pea flower: a tall banner above two wings and a keel.
    Pea = 3,
    /// A daisy: many rays around a domed disc.
    Daisy = 4,
    /// A closed bud, or a small round fruit.
    Bud = 5,
    /// One petal or bract of a larger flower.
    Petal = 6,
    /// A burst of long stamens.
    Burst = 7,
    /// A fuchsia: a tube with spreading sepals, around a cup of petals in the throat's
    /// colour.
    Fuchsia = 8,
    /// Petals joined into an urn with a narrow mouth, as on heaths.
    Urn = 9,
}

/// How the flowers of one model are arranged.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
pub(crate) enum Truss {
    /// One flower on a stalk.
    Single = 1,
    /// Stalks that spread from one point.
    Umbel = 2,
    /// Flowers all along a stem, on stalks of their own.
    Spray = 3,
    /// A round head.
    Head = 4,
}

/// The flowers of one model. Lengths are fractions of the model's length.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Flower {
    pub form: Form,
    pub truss: Truss,
    /// Flowers in the truss.
    pub count: u32,
    /// Petals of each flower, lobes of a tube's lip, or rays of a daisy.
    pub petals: u32,
    /// Rows of petals, one inside another, from 1 to 4. Only open flowers have more than one.
    pub rows: u32,
    pub stamens: u32,
    /// Whether the stamens are as long as the petals or longer.
    pub long_stamens: bool,
    /// Radius of an open flower or daisy, or length of any other.
    pub size: f32,
    /// Width of the petals, where 1 closes the gaps between them. For a tube, the radius
    /// of its mouth as a fraction of its length.
    pub breadth: f32,
    /// Angle in radians by which petals lean forward, from 0 for a flat flower. For a
    /// tube, how late it widens: 1 for a funnel, 4 for a pipe.
    pub lean: f32,
    /// How far petals curl forward, or back if negative. For a tube, how far it arches.
    pub bend: f32,
    /// 0 for pointed petals and 1 for round ones. Above 1, their tips are notched. For a
    /// tube, how far its lip spreads, as a fraction of its length.
    pub tip: f32,
    /// Length of each flower's stalk.
    pub stalk: f32,
    /// How far the flowers hang, from 0 to 1.
    pub droop: f32,
    /// Red, green and blue in the middle of the flower, or of a daisy's disc.
    pub throat: u32,
    /// Colours of the stems, and of the sepals and bracts. 0 for the plant's green.
    pub stem: u32,
    pub bract: u32,
    /// Length of the rounded cap that a single hanging bell has, or 0 for none. A cap also
    /// gives the bell a sturdy stalk with bracts, and hangs it straight down.
    pub cap: f32,
    /// How long the arching stem is that bells with caps hang from. 1 is usual, and other
    /// flowers ignore it.
    pub raceme: f32,
    /// Height of the tight barrel that an open flower's stamens form, as a fraction of its
    /// radius, or 0 for stamens that spread.
    pub barrel: f32,
    /// Length of the pointed sepals that show between an open flower's petals, as a
    /// fraction of its radius, or 0 for short ones that clasp its back.
    pub sepals: f32,
}

// Colours of throats and discs.
const PALE: u32 = 0xfff8e4;
const LIME: u32 = 0xd3dc8a;
const GOLD: u32 = 0xf2b632;
const WINE: u32 = 0x74142c;

const OPEN: Flower = Flower {
    form: Form::Open,
    truss: Truss::Single,
    count: 1,
    petals: 5,
    rows: 1,
    stamens: 9,
    long_stamens: false,
    size: 0.5,
    breadth: 1.08,
    lean: 0.3,
    bend: -0.08,
    tip: 0.9,
    stalk: 0.4,
    droop: 0.,
    throat: LIME,
    stem: 0,
    bract: 0,
    cap: 0.,
    raceme: 1.,
    barrel: 0.,
    sepals: 0.,
};
// Five narrow petals with gaps between them.
const STAR: Flower = Flower {
    breadth: 0.55,
    lean: 0.2,
    tip: 0.35,
    ..OPEN
};
// Tiny flowers in a small cluster that forms part of a larger one.
const TINY: Flower = Flower {
    truss: Truss::Umbel,
    count: 5,
    stamens: 5,
    size: 0.2,
    stalk: 0.72,
    ..OPEN
};
const CHERRY: Flower = Flower {
    truss: Truss::Umbel,
    count: 5,
    stamens: 14,
    size: 0.31,
    breadth: 1.1,
    lean: 0.32,
    tip: 1.4,
    stalk: 0.5,
    droop: 0.3,
    ..OPEN
};
const PEA: Flower = Flower {
    form: Form::Pea,
    stamens: 0,
    size: 0.55,
    breadth: 1.,
    lean: 0.35,
    tip: 1.1,
    stalk: 0.38,
    throat: PALE,
    ..OPEN
};
// The long, curved flowers of coral trees, whose banner folds over the rest.
const CLAW: Flower = Flower {
    form: Form::Pea,
    stamens: 5,
    size: 0.72,
    breadth: 0.55,
    lean: 0.95,
    bend: 0.22,
    tip: 0.4,
    stalk: 0.24,
    droop: 0.2,
    throat: 0xffb050,
    ..PEA
};
const FUNNEL: Flower = Flower {
    form: Form::Tube,
    stamens: 0,
    size: 0.62,
    breadth: 0.2,
    lean: 1.2,
    bend: 0.25,
    tip: 0.27,
    stalk: 0.2,
    throat: PALE,
    ..OPEN
};
// A thin pipe that opens into a flat star, as on lilacs.
const PIPE: Flower = Flower {
    size: 0.62,
    breadth: 0.06,
    lean: 3.,
    bend: 0.,
    tip: 0.34,
    ..FUNNEL
};
// Round heads of trumpets, as on ipês.
const TRUMPET_HEAD: Flower = Flower {
    truss: Truss::Head,
    count: 11,
    size: 0.32,
    breadth: 0.22,
    tip: 0.34,
    stalk: 0.14,
    droop: 0.12,
    throat: GOLD,
    ..FUNNEL
};
const DAISY: Flower = Flower {
    form: Form::Daisy,
    petals: 11,
    stamens: 0,
    size: 0.5,
    breadth: 1.,
    lean: 0.05,
    bend: -0.12,
    tip: 0.7,
    stalk: 0.45,
    throat: GOLD,
    ..OPEN
};
const MAGNOLIA: Flower = Flower {
    petals: 9,
    stamens: 16,
    size: 0.62,
    breadth: 1.7,
    lean: 0.75,
    bend: 0.1,
    tip: 0.75,
    stalk: 0.3,
    ..OPEN
};
const BRACTS: Flower = Flower {
    petals: 4,
    stamens: 12,
    size: 0.46,
    breadth: 0.85,
    lean: 0.22,
    bend: -0.12,
    tip: 1.4,
    stalk: 0.45,
    throat: 0xe4e2a4,
    ..OPEN
};
const GLORY: Flower = Flower {
    truss: Truss::Umbel,
    count: 3,
    stamens: 10,
    long_stamens: true,
    size: 0.38,
    breadth: 1.02,
    lean: 0.12,
    tip: 1.,
    stalk: 0.46,
    throat: PALE,
    ..OPEN
};
const CASSIA: Flower = Flower {
    truss: Truss::Spray,
    count: 11,
    stamens: 7,
    long_stamens: true,
    size: 0.19,
    breadth: 0.95,
    lean: 0.5,
    bend: 0.12,
    stalk: 0.24,
    throat: 0xe89a1c,
    ..OPEN
};
const FUCHSIA: Flower = Flower {
    form: Form::Fuchsia,
    petals: 4,
    stamens: 6,
    long_stamens: true,
    size: 0.4,
    breadth: 0.17,
    lean: 1.3,
    bend: 0.,
    tip: 0.6,
    stalk: 0.2,
    throat: 0x5b2d86,
    ..OPEN
};
// The plant itself hangs these flowers from stalks.
const URN: Flower = Flower {
    form: Form::Urn,
    stamens: 0,
    size: 0.85,
    breadth: 0.33,
    lean: 1.,
    bend: 0.,
    tip: 0.13,
    stalk: 0.06,
    throat: PALE,
    ..OPEN
};
const BURST: Flower = Flower {
    form: Form::Burst,
    ..OPEN
};
const BEAD: Flower = Flower {
    form: Form::Bud,
    stamens: 0,
    size: 0.5,
    stalk: 0.4,
    ..OPEN
};

/// The flowers of the species, or `None` if a model of its own shows them.
fn species(name: &str) -> Option<Flower> {
    Some(match name {
        // Trees that open flowers in place of leaves.
        "Cherry Bloom" | "Japanese Cherry" => CHERRY,
        "Fuji Cherry" => Flower { count: 3, ..CHERRY },
        "Common Hawthorn" => Flower {
            count: 8,
            size: 0.2,
            tip: 1.,
            stalk: 0.6,
            droop: 0.,
            ..CHERRY
        },
        "Jacaranda" | "Jacaranda copaia" => Flower {
            truss: Truss::Spray,
            count: 13,
            size: 0.24,
            breadth: 0.2,
            bend: 0.75,
            tip: 0.2,
            stalk: 0.17,
            droop: 0.55,
            ..FUNNEL
        },
        "Golden Trumpet Tree" | "Yellow Ipê" | "Handroanthus chrysanthus" => Flower {
            throat: 0xe89a10,
            ..TRUMPET_HEAD
        },
        "Pink Lapacho" | "Pink Trumpet Tree" => TRUMPET_HEAD,
        "Silver Trumpet Tree" => Flower {
            count: 7,
            size: 0.38,
            ..TRUMPET_HEAD
        },
        "Flowering Dogwood" => BRACTS,
        "Kousa Dogwood" | "Pacific Dogwood" => Flower {
            tip: 0.45,
            ..BRACTS
        },
        "Illawarra Flame Tree" => Flower {
            truss: Truss::Spray,
            count: 13,
            size: 0.16,
            breadth: 0.42,
            lean: 0.6,
            bend: 0.,
            tip: 0.16,
            stalk: 0.2,
            droop: 0.6,
            throat: 0xc92512,
            ..FUNNEL
        },
        "Cape Chestnut" => Flower {
            truss: Truss::Umbel,
            count: 7,
            stamens: 5,
            long_stamens: true,
            size: 0.33,
            breadth: 0.26,
            lean: 0.15,
            bend: -0.3,
            tip: 0.4,
            stalk: 0.48,
            throat: WINE,
            ..OPEN
        },
        "Flame of the Forest" | "Erythrina velutina" => Flower {
            truss: Truss::Head,
            count: 9,
            size: 0.36,
            stalk: 0.12,
            ..CLAW
        },
        "Brazilwood" => Flower {
            throat: 0xb23a14,
            ..CASSIA
        },
        "Cenostigma pyramidale" | "Leopard Tree" | "Golden Wonder Tree" => CASSIA,
        "Purple Glory Tree" | "Pleroma mutabile" | "Andesanthus lepidotus" => GLORY,
        "Kielmeyera coriacea" => Flower {
            count: 3,
            stamens: 26,
            size: 0.36,
            tip: 1.3,
            droop: 0.,
            throat: PALE,
            ..CHERRY
        },
        "Hancornia speciosa" => Flower {
            truss: Truss::Umbel,
            count: 5,
            size: 0.42,
            tip: 0.36,
            stalk: 0.26,
            ..PIPE
        },
        "Bowdichia virgilioides" => Flower {
            truss: Truss::Spray,
            count: 13,
            size: 0.2,
            stalk: 0.2,
            ..PEA
        },
        "Qualea parviflora" => Flower {
            truss: Truss::Umbel,
            count: 3,
            petals: 3,
            stamens: 1,
            long_stamens: true,
            size: 0.36,
            breadth: 0.8,
            tip: 1.4,
            stalk: 0.46,
            throat: PALE,
            ..OPEN
        },
        "Red Cinchona" => Flower {
            truss: Truss::Spray,
            count: 11,
            size: 0.22,
            breadth: 0.1,
            tip: 0.24,
            stalk: 0.2,
            ..PIPE
        },
        "Buttercup Tree" => Flower {
            truss: Truss::Umbel,
            count: 3,
            stamens: 30,
            size: 0.42,
            stalk: 0.42,
            lean: 0.4,
            throat: 0xe89a10,
            ..OPEN
        },
        "Sea Hibiscus" => Flower {
            stamens: 6,
            size: 0.48,
            breadth: 1.45,
            lean: 0.8,
            stalk: 0.4,
            throat: WINE,
            ..OPEN
        },
        "Pagoda Dogwood" => Flower {
            truss: Truss::Umbel,
            count: 15,
            petals: 4,
            stamens: 4,
            long_stamens: true,
            size: 0.12,
            stalk: 0.62,
            ..STAR
        },
        "Serviceberry" => Flower {
            truss: Truss::Spray,
            count: 8,
            size: 0.25,
            breadth: 0.45,
            stalk: 0.2,
            tip: 0.6,
            ..STAR
        },
        "Staghorn Sumac" => Flower {
            truss: Truss::Spray,
            count: 90,
            size: 0.075,
            stalk: 0.15,
            ..BEAD
        },

        // Trees with flowers beside their leaves.
        "Royal Poinciana" => Flower {
            stamens: 8,
            long_stamens: true,
            size: 0.6,
            breadth: 0.85,
            lean: 0.2,
            tip: 1.2,
            throat: 0xe8b04a,
            ..OPEN
        },
        "Blue Palo Verde" => Flower {
            breadth: 0.95,
            throat: 0xe08a18,
            ..OPEN
        },
        "Desert Ironwood"
        | "Black Locust"
        | "Japanese Pagoda Tree"
        | "Indian Beech"
        | "Golden Chain Tree"
        | "Tree Wisteria"
        | "Eastern Redbud"
        | "Judas Tree"
        | "Red Sesbania"
        | "Spanish Broom"
        | "Western Gorse"
        | "Indian Indigo" => PEA,
        "Mountain Immortelle"
        | "Swamp Immortelle"
        | "Andean Coral Tree"
        | "Brazilian Coral Tree"
        | "Cockspur Coral Tree" => CLAW,
        "Kōwhai" => Flower {
            lean: 1.15,
            breadth: 0.6,
            droop: 0.6,
            throat: 0xb98a20,
            ..CLAW
        },
        "Strawberry Snowball Tree" => TINY,
        "Chinese Wingnut" => Flower {
            petals: 2,
            stamens: 0,
            breadth: 0.55,
            lean: 0.5,
            tip: 0.8,
            ..OPEN
        },
        "Decary’s Delonix" | "Dwarf Delonix" | "Yellow Delonix" => Flower {
            stamens: 10,
            long_stamens: true,
            size: 0.55,
            tip: 1.3,
            throat: GOLD,
            ..OPEN
        },
        "Colville’s Glory" => Flower {
            size: 0.62,
            stalk: 0.34,
            ..BEAD
        },
        "Ant Tree" => Flower {
            petals: 3,
            stamens: 0,
            breadth: 0.4,
            lean: 0.7,
            size: 0.6,
            ..STAR
        },
        "Southern Magnolia" | "Sweetbay Magnolia" => MAGNOLIA,
        "Kobushi Magnolia" => Flower {
            petals: 6,
            breadth: 1.05,
            lean: 0.4,
            ..MAGNOLIA
        },
        "Star Magnolia" => Flower {
            petals: 14,
            breadth: 1.05,
            lean: 0.4,
            bend: -0.2,
            ..MAGNOLIA
        },
        "Silk Floss Tree" | "Ceiba insignis" => Flower {
            stamens: 3,
            long_stamens: true,
            size: 0.6,
            breadth: 0.72,
            lean: 0.45,
            bend: -0.35,
            tip: 0.8,
            throat: PALE,
            ..OPEN
        },
        "Himalayan Rhododendron" => Flower {
            truss: Truss::Head,
            count: 10,
            size: 0.3,
            breadth: 0.4,
            lean: 0.8,
            bend: 0.,
            tip: 0.2,
            stalk: 0.16,
            throat: WINE,
            ..FUNNEL
        },
        "Orchid Tree" => Flower {
            stamens: 5,
            long_stamens: true,
            size: 0.58,
            breadth: 0.8,
            tip: 0.6,
            throat: 0xf3d3e6,
            ..OPEN
        },
        "Northern Catalpa" => Flower {
            breadth: 0.36,
            size: 0.52,
            tip: 0.36,
            throat: 0xf0c34a,
            ..FUNNEL
        },
        "Empress Tree" => Flower {
            size: 0.7,
            breadth: 0.24,
            bend: 0.45,
            tip: 0.2,
            droop: 0.35,
            ..FUNNEL
        },
        "African Tulip Tree" => Flower {
            size: 0.66,
            breadth: 0.4,
            lean: 0.8,
            bend: 0.4,
            tip: 0.2,
            throat: 0xf6c33c,
            ..FUNNEL
        },
        "Bird Cherry" => Flower {
            truss: Truss::Spray,
            count: 15,
            stamens: 6,
            size: 0.13,
            stalk: 0.12,
            ..CHERRY
        },
        "Cherry Plum" | "Almond-leaved Pear" => Flower {
            count: 3,
            tip: 0.95,
            droop: 0.,
            ..CHERRY
        },
        "Mahaleb Cherry" => Flower {
            count: 6,
            size: 0.24,
            tip: 0.9,
            droop: 0.,
            ..CHERRY
        },
        "European Crab Apple" => Flower {
            count: 4,
            lean: 0.45,
            tip: 0.95,
            droop: 0.,
            ..CHERRY
        },
        "Japanese Snowbell" => Flower {
            truss: Truss::Umbel,
            count: 3,
            stamens: 8,
            size: 0.36,
            breadth: 0.8,
            lean: 0.95,
            tip: 0.5,
            stalk: 0.5,
            droop: 0.9,
            throat: PALE,
            ..OPEN
        },
        "Japanese Stewartia" => Flower {
            stamens: 30,
            size: 0.5,
            breadth: 1.25,
            lean: 0.5,
            throat: PALE,
            ..OPEN
        },
        // Two hanging bracts of unequal size around a small round head.
        "Dove Tree" => Flower {
            petals: 2,
            stamens: 24,
            size: 0.72,
            breadth: 0.75,
            lean: 0.75,
            bend: -0.2,
            tip: 0.2,
            stalk: 0.25,
            droop: 0.9,
            throat: 0xf6f2dc,
            ..OPEN
        },
        "Manna Ash" => Flower {
            petals: 4,
            count: 8,
            size: 0.28,
            breadth: 0.16,
            lean: 0.4,
            stalk: 0.62,
            ..TINY
        },
        "Golden Rain Tree" => Flower {
            truss: Truss::Spray,
            count: 11,
            petals: 4,
            stamens: 6,
            long_stamens: true,
            size: 0.17,
            breadth: 0.4,
            lean: 0.1,
            stalk: 0.22,
            throat: 0xd84a1e,
            ..STAR
        },
        "Indian Laburnum" => Flower { count: 9, ..CASSIA },
        "Tree Fuchsia" => Flower {
            size: 0.45,
            stalk: 0.3,
            droop: 1.,
            ..FUCHSIA
        },
        // The plant itself points these flowers down.
        "Magellan Fuchsia" | "Climbing Fuchsia" => FUCHSIA,
        "Andean Fuchsia" => Flower {
            size: 0.62,
            breadth: 0.1,
            tip: 0.24,
            throat: 0xc81e3a,
            ..FUCHSIA
        },
        "Red Angel’s Trumpet" => Flower {
            size: 0.9,
            breadth: 0.16,
            lean: 2.2,
            bend: 0.,
            tip: 0.16,
            stalk: 0.1,
            throat: 0xf2c04a,
            ..FUNNEL
        },
        "White Angel’s Trumpet" => Flower {
            size: 0.9,
            breadth: 0.28,
            lean: 2.2,
            bend: 0.,
            tip: 0.2,
            stalk: 0.1,
            throat: LIME,
            ..FUNNEL
        },
        "Blue Iochroma" => Flower {
            size: 0.85,
            breadth: 0.11,
            lean: 1.6,
            bend: 0.1,
            tip: 0.1,
            stalk: 0.15,
            ..FUNNEL
        },
        "Red Flowering Currant" => Flower {
            size: 0.55,
            breadth: 0.15,
            lean: 1.4,
            bend: 0.,
            tip: 0.32,
            stalk: 0.25,
            ..FUNNEL
        },
        // Bells that hang from stalks. Species left out here have plain urns.
        "Bell Heather" => Flower {
            breadth: 0.36,
            tip: 0.09,
            petals: 4,
            ..URN
        },
        "Winter Heath" => Flower {
            petals: 4,
            stamens: 8,
            breadth: 0.22,
            tip: 0.05,
            throat: 0x5a1a2a,
            ..URN
        },
        // Wide bells with lobes that spread, or no narrow mouth.
        "White Arctic Heather" => Flower {
            size: 0.75,
            breadth: 0.4,
            lean: 0.4,
            bend: 0.,
            tip: 0.1,
            stalk: 0.1,
            ..FUNNEL
        },
        // Open white bells with four curled lobes and a long style, under green caps.
        "Lingonberry" => Flower {
            petals: 4,
            stamens: 1,
            long_stamens: true,
            size: 0.55,
            breadth: 0.45,
            lean: 0.36,
            bend: 0.,
            tip: 0.3,
            stalk: 0.2,
            throat: 0xe8e6b4,
            bract: 0xc4574f,
            cap: 0.16,
            raceme: 1.05,
            ..FUNNEL
        },
        // Egg-shaped urns that blush near their red caps, along red stems.
        "Salal" => Flower {
            size: 0.62,
            breadth: 0.4,
            tip: 0.08,
            stalk: 0.42,
            throat: 0xf0a9b2,
            stem: 0xb4505c,
            bract: 0xd57c86,
            cap: 0.13,
            raceme: 1.65,
            ..URN
        },
        // Long, narrow bells.
        "Common Heath" => Flower {
            size: 0.92,
            breadth: 0.15,
            lean: 0.7,
            bend: 0.,
            tip: 0.15,
            stalk: 0.04,
            ..FUNNEL
        },
        "Native Fuchsia" => Flower {
            petals: 4,
            stamens: 8,
            size: 0.9,
            breadth: 0.2,
            lean: 0.8,
            bend: 0.,
            tip: 0.14,
            stalk: 0.05,
            throat: LIME,
            ..FUNNEL
        },
        "Cavendishia bracteata" => Flower {
            size: 0.92,
            breadth: 0.21,
            tip: 0.06,
            ..URN
        },
        // Overlapping petals that stay half closed.
        "Brachyotum ledifolium" => Flower {
            lean: 2.,
            bend: 0.,
            tip: 0.08,
            throat: 0xefe58a,
            ..FUNNEL
        },
        "Apache Plume" => Flower {
            stamens: 22,
            breadth: 1.05,
            tip: 1.,
            throat: 0xe6c24a,
            ..OPEN
        },
        "Vallea stipularis" => Flower {
            size: 0.75,
            breadth: 1.25,
            lean: 1.15,
            bend: 0.1,
            tip: 1.1,
            stalk: 0.08,
            ..OPEN
        },
        "Darwin’s Barberry" | "Indian Barberry" => Flower {
            petals: 6,
            stamens: 6,
            size: 0.5,
            breadth: 1.3,
            lean: 0.85,
            bend: 0.25,
            tip: 1.,
            stalk: 0.3,
            throat: GOLD,
            ..OPEN
        },
        // Small flowers between overlapping bracts.
        "Himalayan Honeysuckle" => Flower {
            stamens: 5,
            long_stamens: true,
            size: 0.7,
            breadth: 0.9,
            lean: 0.85,
            tip: 0.2,
            stalk: 0.08,
            throat: PALE,
            ..OPEN
        },
        "Weeping Boer-bean" => Flower {
            truss: Truss::Head,
            count: 8,
            stamens: 6,
            long_stamens: true,
            size: 0.3,
            breadth: 0.75,
            lean: 0.95,
            stalk: 0.16,
            throat: WINE,
            ..OPEN
        },
        "Silky Oak" | "Malay Apple" | "Combretum lanceolatum" => BURST,

        // Shrubs with large clusters of small flowers.
        "Blue Blossom" | "New Jersey Tea" => Flower {
            count: 8,
            size: 0.15,
            lean: 0.8,
            breadth: 0.8,
            ..TINY
        },
        "Panicle Hydrangea" | "Oakleaf Hydrangea" | "Bigleaf Hydrangea" => Flower {
            truss: Truss::Umbel,
            count: 3,
            petals: 4,
            stamens: 0,
            size: 0.4,
            breadth: 0.88,
            lean: 0.12,
            tip: 1.,
            stalk: 0.6,
            ..OPEN
        },
        "Common Lilac" => Flower {
            truss: Truss::Umbel,
            count: 5,
            petals: 4,
            size: 0.4,
            breadth: 0.07,
            tip: 0.4,
            stalk: 0.42,
            ..PIPE
        },
        "Sweet Bursaria" => Flower {
            truss: Truss::Umbel,
            count: 4,
            stamens: 5,
            size: 0.3,
            stalk: 0.62,
            ..STAR
        },
        "Whitebrush" => Flower {
            truss: Truss::Spray,
            count: 7,
            size: 0.2,
            breadth: 0.12,
            tip: 0.35,
            stalk: 0.08,
            ..PIPE
        },
        "Miconia theaezans" | "Miconia robinsoniana" | "Croton blanchetianus" => TINY,
        "Baccharis dracunculifolia" => Flower {
            truss: Truss::Umbel,
            petals: 8,
            count: 4,
            size: 0.22,
            breadth: 0.4,
            lean: 0.9,
            ..DAISY
        },
        "Common Heather" => Flower {
            petals: 4,
            stamens: 0,
            breadth: 0.9,
            lean: 0.85,
            size: 0.6,
            droop: 0.4,
            ..STAR
        },
        "Leadplant" => Flower {
            stamens: 6,
            long_stamens: true,
            petals: 2,
            size: 0.5,
            breadth: 0.7,
            lean: 1.,
            throat: GOLD,
            ..OPEN
        },
        "Chamise" => Flower {
            count: 5,
            size: 0.24,
            breadth: 0.65,
            long_stamens: true,
            ..TINY
        },
        "Mexican Bush Sage" => Flower {
            petals: 4,
            size: 0.72,
            breadth: 0.15,
            bend: 0.5,
            tip: 0.16,
            ..FUNNEL
        },
        "Malabar Nut" => Flower {
            petals: 4,
            size: 0.55,
            breadth: 0.2,
            bend: 0.5,
            tip: 0.36,
            throat: 0xc9a3bd,
            ..FUNNEL
        },
        "Brazilian Plume" => Flower {
            petals: 4,
            size: 0.8,
            breadth: 0.09,
            lean: 2.,
            bend: 0.8,
            tip: 0.2,
            ..FUNNEL
        },
        "Japanese Spirea" => Flower {
            count: 8,
            stamens: 8,
            size: 0.17,
            long_stamens: true,
            throat: WINE,
            ..TINY
        },
        "Mountain Laurel" => Flower {
            truss: Truss::Umbel,
            count: 3,
            petals: 5,
            stamens: 10,
            size: 0.4,
            breadth: 1.35,
            lean: 0.65,
            bend: -0.3,
            tip: 0.4,
            stalk: 0.55,
            throat: 0xe29aa8,
            ..OPEN
        },
        "Arrowwood Viburnum" | "Arizona Rosewood" | "California Buckwheat" => Flower {
            count: 9,
            size: 0.15,
            ..TINY
        },
        "Guelder Rose" | "American Cranberrybush" => Flower {
            size: 0.6,
            stamens: 0,
            lean: 0.12,
            tip: 1.1,
            stalk: 0.35,
            ..OPEN
        },
        "Rubber Rabbitbrush" => Flower {
            truss: Truss::Umbel,
            count: 7,
            size: 0.55,
            breadth: 0.06,
            tip: 0.1,
            stalk: 0.4,
            ..PIPE
        },
        "Saskatoon Serviceberry" => Flower {
            stamens: 12,
            size: 0.55,
            breadth: 0.5,
            tip: 0.6,
            ..STAR
        },
        "Dombeya spectabilis" => Flower {
            truss: Truss::Umbel,
            count: 3,
            size: 0.4,
            tip: 1.1,
            stalk: 0.52,
            ..OPEN
        },
        "Brazilian Ragwort" | "Gynoxys buxifolia" => DAISY,
        "Brittlebush" => Flower {
            petals: 12,
            throat: 0x9a4f12,
            size: 0.6,
            stalk: 0.2,
            ..DAISY
        },
        "Lecocarpus pinnatifidus" => Flower {
            petals: 9,
            size: 0.55,
            ..DAISY
        },
        "Scalesia affinis" | "Scalesia helleri" => Flower {
            petals: 10,
            throat: 0xf4eccb,
            ..DAISY
        },
        "Labrador Tea" | "Dwarf Labrador Tea" => Flower {
            stamens: 8,
            long_stamens: true,
            breadth: 0.72,
            lean: 0.15,
            tip: 0.75,
            ..OPEN
        },
        "Common Ninebark" => Flower {
            truss: Truss::Head,
            count: 26,
            stamens: 8,
            size: 0.105,
            breadth: 1.,
            lean: 0.45,
            stalk: 0.25,
            throat: 0xe8b5a0,
            ..OPEN
        },
        "Jungle Geranium" => Flower {
            petals: 4,
            size: 0.75,
            breadth: 0.035,
            tip: 0.36,
            ..PIPE
        },
        "Trailing Lantana" => Flower {
            size: 0.65,
            breadth: 0.08,
            throat: GOLD,
            ..PIPE
        },
        "American Witch-hazel" => Flower {
            petals: 4,
            stamens: 4,
            size: 0.8,
            breadth: 0.12,
            lean: 0.45,
            bend: -0.2,
            tip: 1.,
            stalk: 0.12,
            throat: 0xa0632a,
            ..OPEN
        },
        "Oleander" => Flower {
            size: 0.5,
            breadth: 0.18,
            lean: 1.6,
            bend: 0.,
            tip: 0.6,
            ..FUNNEL
        },
        "Alpine Rose" => Flower {
            breadth: 0.32,
            bend: 0.1,
            tip: 0.26,
            ..FUNNEL
        },

        // Shrubs with larger flowers that stand alone or a few together.
        "Satsuki Azalea" => Flower {
            size: 0.45,
            breadth: 0.45,
            lean: 0.8,
            bend: 0.,
            tip: 0.6,
            stalk: 0.25,
            throat: 0xb01844,
            ..FUNNEL
        },
        "Mānuka" => Flower {
            stamens: 16,
            breadth: 0.95,
            lean: 0.1,
            tip: 1.,
            throat: WINE,
            ..OPEN
        },
        "Princess Flower" => Flower {
            stamens: 10,
            long_stamens: true,
            lean: 0.1,
            throat: PALE,
            ..OPEN
        },
        "Creosote Bush" => Flower {
            breadth: 0.5,
            stamens: 10,
            tip: 0.7,
            ..STAR
        },
        "Sage-leaved Rockrose" => Flower {
            stamens: 26,
            breadth: 1.25,
            tip: 1.3,
            throat: GOLD,
            ..OPEN
        },
        "Gum Rockrose" => Flower {
            stamens: 28,
            breadth: 1.35,
            tip: 1.1,
            throat: 0x6d1030,
            ..OPEN
        },
        "Common Rock Rose" | "California Flannelbush" | "Cochlospermum regium" => Flower {
            stamens: 24,
            breadth: 1.2,
            throat: 0xe89a10,
            ..OPEN
        },
        "Coastal Rosemary" => Flower {
            size: 0.4,
            breadth: 0.2,
            tip: 0.7,
            bend: 0.,
            ..FUNNEL
        },
        "Japanese Kerria" | "Antelope Bitterbrush" => Flower {
            stamens: 16,
            throat: GOLD,
            ..OPEN
        },
        "Dog Rose" | "Japanese Rose" => Flower {
            stamens: 30,
            breadth: 1.2,
            lean: 0.25,
            tip: 1.6,
            throat: PALE,
            ..OPEN
        },
        "Myrtle" => Flower {
            stamens: 34,
            long_stamens: true,
            tip: 1.,
            ..OPEN
        },
        "Japanese Quince" => Flower {
            stamens: 22,
            breadth: 1.2,
            lean: 0.6,
            throat: PALE,
            ..OPEN
        },
        "White Correa" => Flower {
            petals: 4,
            stamens: 8,
            long_stamens: true,
            size: 0.6,
            breadth: 0.5,
            lean: 0.85,
            bend: -0.3,
            tip: 0.2,
            droop: 0.5,
            ..OPEN
        },
        "Sweet Mock Orange" => Flower {
            petals: 4,
            stamens: 24,
            breadth: 0.95,
            tip: 0.8,
            ..OPEN
        },
        "Cape Jasmine" => Flower {
            petals: 6,
            rows: 3,
            stamens: 0,
            breadth: 1.25,
            lean: 0.15,
            tip: 1.,
            throat: 0xefd98c,
            ..OPEN
        },
        "Japanese Camellia" => Flower {
            petals: 7,
            rows: 2,
            stamens: 34,
            breadth: 1.7,
            lean: 0.55,
            tip: 1.2,
            throat: PALE,
            ..OPEN
        },
        "Salmonberry" => Flower {
            stamens: 26,
            size: 0.4,
            breadth: 0.76,
            lean: 0.55,
            bend: 0.06,
            tip: 0.1,
            stalk: 0.75,
            droop: 0.95,
            throat: 0xe2a77c,
            barrel: 0.4,
            sepals: 0.6,
            ..OPEN
        },
        "Hawaiian Hibiscus" | "Darwin’s Cotton" | "Annatto" => Flower {
            stamens: 14,
            long_stamens: true,
            breadth: 1.35,
            lean: 0.35,
            throat: WINE,
            ..OPEN
        },
        "Brunfelsia uniflora" => Flower {
            size: 0.5,
            breadth: 0.06,
            tip: 0.8,
            ..PIPE
        },
        "Wolf Apple" => Flower {
            stamens: 5,
            breadth: 0.95,
            lean: 0.05,
            bend: -0.2,
            tip: 0.2,
            throat: 0x6d4a94,
            ..OPEN
        },
        "Jatropha mollissima" => Flower {
            stamens: 6,
            breadth: 0.95,
            lean: 0.35,
            throat: 0xc9b04a,
            ..OPEN
        },
        "Black Sage" => Flower {
            petals: 3,
            stamens: 2,
            long_stamens: true,
            breadth: 0.8,
            lean: 0.7,
            throat: 0x8b76a8,
            ..OPEN
        },
        "Kerda" => Flower {
            petals: 4,
            stamens: 12,
            long_stamens: true,
            breadth: 0.55,
            lean: 0.3,
            tip: 0.4,
            ..OPEN
        },
        "Aak" => Flower {
            stamens: 0,
            breadth: 0.8,
            lean: 0.35,
            tip: 0.3,
            throat: 0xf3ecf2,
            ..OPEN
        },
        "Wild Dagga" => Flower {
            petals: 3,
            size: 0.85,
            breadth: 0.12,
            lean: 1.4,
            bend: 0.7,
            tip: 0.14,
            stalk: 0.08,
            ..FUNNEL
        },
        "Grey Spider Flower" => Flower {
            truss: Truss::Single,
            petals: 14,
            stamens: 0,
            size: 0.7,
            breadth: 0.45,
            lean: 0.35,
            bend: 0.55,
            tip: 0.9,
            stalk: 0.2,
            throat: 0x9a6a62,
            ..OPEN
        },

        "Hairpin Banksia" => BURST,
        "Candle Bush" => Flower {
            breadth: 1.3,
            lean: 1.,
            bend: 0.2,
            size: 0.6,
            stalk: 0.25,
            throat: 0xe89a1c,
            ..OPEN
        },
        "Ulmo" => Flower {
            truss: Truss::Umbel,
            count: 5,
            petals: 4,
            stamens: 28,
            size: 0.42,
            breadth: 1.1,
            tip: 1.1,
            stalk: 0.62,
            throat: PALE,
            ..OPEN
        },

        // Single bracts and petals, which the plant arranges into heads.
        "Golden Conebush" | "Blushing Bride" | "Chuquiraga jussieui" => Flower {
            form: Form::Petal,
            stamens: 0,
            size: 1.,
            breadth: 0.4,
            bend: 0.14,
            tip: 0.,
            stalk: 0.,
            throat: PALE,
            ..OPEN
        },

        // Small two-lipped flowers, a few together among the needles.
        "Rosemary" => Flower {
            truss: Truss::Umbel,
            count: 3,
            stamens: 2,
            long_stamens: true,
            size: 0.24,
            breadth: 0.75,
            stalk: 0.2,
            ..PEA
        },

        // Spikes of pea flowers.
        "Black Broom" | "German Broom" | "Dyer's Greenweed" => Flower {
            truss: Truss::Umbel,
            count: 3,
            size: 0.3,
            breadth: 0.8,
            stalk: 0.25,
            throat: 0xe89a10,
            ..PEA
        },
        "Common Broom" => Flower {
            throat: 0xe89a10,
            ..PEA
        },

        // Spikes and round heads crowded with small flowers.
        "Mimosa tenuiflora" => BURST,
        "Bridewort" => Flower {
            count: 8,
            stamens: 6,
            long_stamens: true,
            size: 0.13,
            stalk: 0.5,
            ..TINY
        },
        "Wild Privet" => Flower {
            count: 6,
            petals: 4,
            stamens: 2,
            size: 0.16,
            breadth: 0.7,
            stalk: 0.5,
            tip: 0.4,
            ..TINY
        },
        "Common Dogwood" => Flower {
            count: 12,
            petals: 4,
            stamens: 4,
            size: 0.21,
            breadth: 0.6,
            tip: 0.3,
            ..TINY
        },
        "Wayfaring Tree" => Flower {
            count: 12,
            size: 0.2,
            ..TINY
        },
        "Chinese Snowball" | "Pink Ball Tree" => Flower {
            stamens: 0,
            size: 0.42,
            lean: 0.2,
            tip: 1.,
            stalk: 0.6,
            ..OPEN
        },

        // Flowers on bare or barely leafy branches.
        "Golden Bell" => Flower {
            petals: 4,
            stamens: 2,
            size: 0.55,
            breadth: 0.62,
            lean: 0.55,
            bend: -0.15,
            tip: 0.75,
            stalk: 0.2,
            throat: 0xe08a08,
            ..OPEN
        },
        "Mezereon" => Flower {
            petals: 4,
            stamens: 4,
            size: 0.52,
            breadth: 0.85,
            tip: 0.45,
            stalk: 0.2,
            throat: GOLD,
            ..OPEN
        },

        // Wild roses.
        "Sweet Briar" | "Common Alpine Rose" | "French Rose" | "Burnet Rose" => Flower {
            rows: if name == "French Rose" { 2 } else { 1 },
            stamens: 30,
            breadth: 1.2,
            lean: 0.25,
            tip: 1.6,
            throat: PALE,
            ..OPEN
        },
        "European Dewberry" => Flower {
            stamens: 22,
            breadth: 0.9,
            lean: 0.2,
            ..OPEN
        },

        // Narrow pointed bracts in a flat star.
        "Poinsettia" => Flower {
            petals: 7,
            rows: 3,
            stamens: 14,
            breadth: 0.8,
            lean: 0.1,
            bend: -0.1,
            tip: 0.1,
            barrel: 0.1,
            throat: 0xc9b83a,
            ..OPEN
        },

        // Shrubs with long trumpets.
        "Cape Honeysuckle" => Flower {
            size: 0.75,
            breadth: 0.13,
            bend: 0.7,
            tip: 0.22,
            stalk: 0.05,
            throat: 0xf6a53c,
            ..FUNNEL
        },
        "Firebush" => Flower {
            size: 0.9,
            breadth: 0.09,
            bend: 0.2,
            tip: 0.06,
            stalk: 0.05,
            ..FUNNEL
        },
        "Uncarina grandidieri" | "Uncarina roeoesliana" | "Yellow Cordia" => Flower {
            size: 0.6,
            breadth: 0.24,
            lean: 1.4,
            bend: 0.1,
            tip: 0.5,
            stalk: 0.05,
            throat: 0x8a3a10,
            ..FUNNEL
        },
        "Silky Emu Bush"
        | "Glossy Abelia"
        | "Texas Sage"
        | "Sticky Monkeyflower"
        | "Ruellia asperula"
        | "Northern Bush-honeysuckle" => Flower {
            size: 0.78,
            stalk: 0.05,
            ..FUNNEL
        },

        // Broad sprays of tiny flowers.
        "Rangiora" => Flower {
            count: 26,
            stamens: 0,
            size: 0.085,
            breadth: 0.75,
            stalk: 0.5,
            stem: 0xe4dcc0,
            throat: 0xf6ecb8,
            ..TINY
        },
        // Stiff candles, crowded with tiny fruit.
        "Kawakawa" => Flower {
            truss: Truss::Spray,
            count: 44,
            size: 0.075,
            stalk: 0.012,
            stem: 0x6d8a3a,
            ..BEAD
        },
        // Loose bunches of small, nodding bells.
        "Inaka" => Flower {
            truss: Truss::Umbel,
            count: 9,
            size: 0.13,
            breadth: 0.3,
            tip: 0.2,
            stalk: 0.2,
            droop: 0.7,
            stem: 0xa8793f,
            ..URN
        },
        _ => return None,
    })
}

/// The flowers that the recipe's sprigs carry, or `None` if they have fruit, or flowers
/// with models of their own.
pub(crate) fn flower(r: &Recipe) -> Option<Flower> {
    let host = profile(&r.species)?;
    match r.organ.as_str() {
        // Gums keep their bursts of stamens.
        "flower" if host["foliage"]["gumBlade"] == true => None,
        "flower" => Some(species(&r.species).unwrap_or(OPEN)),
        "native"
            if host["shrub"]["berries"].as_u64().unwrap_or(0) > 0
                && !super::shrub_heads(r).is_some_and(|heads| heads.flower()) =>
        {
            None
        }
        // Leaves of another shape come with the flowers of that shape, or with none.
        "native" if host["settings"]["shape"] != r.shape.as_str() => unnamed(r, host),
        "native" => species(&r.species)
            .or_else(|| unnamed(r, host))
            // Some shrubs only have models of their flowers on the days that they open.
            .or_else(|| super::shrub_heads(r)?.dated_flower()),
        _ => None,
    }
}

// The flowers of a species that `species` doesn't name.
fn unnamed(r: &Recipe, host: &serde_json::Value) -> Option<Flower> {
    match r.shape.as_str() {
        "bloom" => match host["shrub"]["bloom"].as_str().unwrap_or("") {
            "trumpets" => Some(FUNNEL),
            // `flora_sprig_organs.wesl` has models for these.
            "bells" => Some(URN),
            "pendant" | "pincushion" | "sphere" | "cylinder" | "catkin" | "forsythia"
            | "bracts" | "lantern" | "protea" => None,
            _ if host["foliage"]["axillary"] == "longstalk" => None,
            _ => Some(OPEN),
        },
        "flame" | "redbud" | "raceme" => Some(PEA),
        "magnolia" => Some(MAGNOLIA),
        "rhododendron" | "floss" => Some(OPEN),
        _ => None,
    }
}

impl Flower {
    /// The flower of shrubs whose species has no model: a pale tube, or five open petals.
    pub fn usual(tube: bool) -> Self {
        if tube { FUNNEL } else { OPEN }
    }

    /// The words that describe the flower to the shaders, in the order of `Paint` in
    /// `flora_paint_common.wesl`.
    pub fn words(&self) -> [u32; 15] {
        let stamens = self.stamens | u32::from(self.long_stamens) << 7;
        let shape = self.form as u32
            | (self.truss as u32) << 4
            | self.count << 8
            | self.petals << 16
            | (self.rows - 1) << 22
            | stamens << 24;
        let bits = f32::to_bits;
        [
            shape,
            bits(self.size),
            bits(self.breadth),
            bits(self.lean),
            bits(self.bend),
            bits(self.tip),
            bits(self.stalk),
            bits(self.droop),
            self.throat,
            self.stem,
            self.bract,
            bits(self.cap),
            bits(self.raceme),
            bits(self.barrel),
            bits(self.sepals),
        ]
    }

    /// Width of one flower, or its length if `long` is set, as a fraction of the model's length.
    /// Only tubes and urns are ever measured along their length.
    pub fn span(&self, long: bool) -> f32 {
        let mouth = 2. * self.size * (self.breadth + self.tip);
        match self.form {
            Form::Tube if long => self.size.max(mouth),
            Form::Tube => mouth,
            Form::Open | Form::Daisy => 2. * self.size * self.lean.min(1.2).cos().max(0.5),
            Form::Pea => 1.5 * self.size,
            _ => self.size,
        }
    }

    /// Upper bound on the triangles of one flower without its stalk, at each level of detail.
    /// Keep the counts in step with `flora_sprig_petals.wesl`.
    pub fn single(&self) -> [u64; 3] {
        let [petals, stamens] = [self.petals, self.stamens].map(u64::from);
        // Stamens, the dome in the middle and the sepals.
        let middle = if self.barrel > 0. {
            [stamens * 5 + 6 + 5, stamens / 2 * 3 + 4, 0]
        } else {
            [stamens * 3 + 6 + 5, stamens / 2 + 4, 0]
        };
        let flower = match self.form {
            Form::Open => {
                std::array::from_fn(|i| [12, 8, 2][i] * petals * u64::from(self.rows) + middle[i])
            }
            Form::Tube | Form::Fuchsia | Form::Urn => std::array::from_fn(|i| {
                [22, 14, 4][i] * petals + [stamens * 3 + 5, stamens / 2, 0][i]
            }),
            Form::Pea => std::array::from_fn(|i| [12, 8, 2][i] * 5 + middle[i]),
            Form::Daisy => [8 * petals + 24 + 5, 2 * petals + 12, 2 * petals + 4],
            Form::Bud => [24, 24, 8],
            Form::Petal => [12, 8, 2],
            Form::Burst => [6 + 56 * 3, 6 + 24 * 3, 10 * 3],
        };
        // A cap and its two bracts, and the extra sides of the bell below it.
        let cap = if self.cap > 0. {
            [22 + 22 * petals, 22, 0]
        } else {
            [0; 3]
        };
        // Some flowers are still in bud.
        std::array::from_fn(|i| cap[i] + flower[i].max(8))
    }

    /// Upper bound on the triangles of one model at each level of detail.
    pub fn triangles(&self) -> [u64; 3] {
        let flower = self.single();
        if self.form == Form::Burst {
            return flower;
        }
        // The stem, then a stalk for each flower. Those of single flowers that hang are
        // bent.
        let stalk = if self.truss == Truss::Single && self.droop > 0. {
            [8, 2, 2]
        } else {
            [2; 3]
        };
        std::array::from_fn(|i| [18, 12, 6][i] + u64::from(self.count) * (stalk[i] + flower[i]))
    }
}
