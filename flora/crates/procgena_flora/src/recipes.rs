use crate::FloraOptions;
use std::borrow::Cow;

/// Named TreeGen recipe for the shared recipe registry.
#[derive(Clone, Debug, PartialEq)]
pub struct FloraRecipe {
    pub key: Cow<'static, str>,
    pub name: Cow<'static, str>,
    pub description: Cow<'static, str>,
    pub group: Cow<'static, str>,
    pub flora: FloraOptions,
}

macro_rules! embedded {
    ($key:ident) => {
        procgena_core::recipe::read::<FloraRecipe>(
            stringify!($key),
            include_str!(concat!("../recipes/", stringify!($key), ".flora.yml")),
        )
        .expect("valid built-in flora")
        .flora
    };
}
procgena_core::catalogue! {
    FloraRecipe {flora:FloraOptions, check: |options| options.validate(),}
    "Broadleaf trees" {
        tg_english_oak {name:"English Oak Woodland",description:"Spreading branches at game detail."} => embedded!(tg_english_oak);
        tg_english_oak_full {name:"English Oak",description:"The catalogue oak at full detail."} => embedded!(tg_english_oak_full);
    }
    "Conifers" {
        tg_douglas_fir {name:"Douglas Fir",description:"Tall evergreen with tiered branches."} => embedded!(tg_douglas_fir);
    }
    "Shrubs" {
        tg_salal {name:"Salal",description:"A low evergreen shrub for the forest understory."} => embedded!(tg_salal);
    }
    "Ferns" {
        tg_western_sword_fern {name:"Western Sword Fern",description:"A spreading crown of finely divided fronds."} => embedded!(tg_western_sword_fern);
    }
}
