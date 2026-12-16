use crate::TextureOptions;
use std::borrow::Cow;

/// Named surface recipe for the shared recipe registry.
#[derive(Clone, Debug, PartialEq)]
pub struct TextureRecipe {
    pub key: Cow<'static, str>,
    pub name: Cow<'static, str>,
    pub description: Cow<'static, str>,
    pub group: Cow<'static, str>,
    pub texture: TextureOptions,
}

macro_rules! embedded {
    ($key:ident) => {
        procgena_core::recipe::read::<TextureRecipe>(
            stringify!($key),
            include_str!(concat!("../recipes/", stringify!($key), ".texture.yml")),
        )
        .expect("valid built-in texture")
        .texture
    };
}
procgena_core::catalogue! {
    TextureRecipe {texture:TextureOptions, check: |options| options.validate(),}
 "Soil" {
  mud_forest {name:"Mud Forest",description:"Soil surface for Mud Forest."} => embedded!(mud_forest);
 }
 "Litter" {
  forrest_ground_03 {name:"Forrest Ground 03",description:"Litter surface for Forrest Ground 03."} => embedded!(forrest_ground_03);
  leaves_forest_ground {name:"Leaves Forest Ground",description:"Litter surface for Leaves Forest Ground."} => embedded!(leaves_forest_ground);
  dry_decay_leaves {name:"Dry Decay Leaves",description:"Litter surface for Dry Decay Leaves."} => embedded!(dry_decay_leaves);
  leaves_dry_decay {name:"Leaves Dry Decay",description:"Litter surface for Leaves Dry Decay."} => embedded!(leaves_dry_decay);
  leaves_forest_03 {name:"Leaves Forest 03",description:"Litter surface for Leaves Forest 03."} => embedded!(leaves_forest_03);
 }
 "Moss" {
  moss_002 {name:"Moss 002",description:"Moss surface for Moss 002."} => embedded!(moss_002);
  moss_003 {name:"Moss 003",description:"Moss surface for Moss 003."} => embedded!(moss_003);
  moss_004 {name:"Moss 004",description:"Moss surface for Moss 004."} => embedded!(moss_004);
 }
 "Rock" {
  rock_face_03 {name:"Rock Face 03",description:"Rock surface for Rock Face 03."} => embedded!(rock_face_03);
  rock_boulder_dry {name:"Rock Boulder Dry",description:"Rock surface for Rock Boulder Dry."} => embedded!(rock_boulder_dry);
  rock_01 {name:"Rock 01",description:"Rock surface for Rock 01."} => embedded!(rock_01);
  lichen_rock_02 {name:"Lichen Rock 02",description:"Rock surface for Lichen Rock 02."} => embedded!(lichen_rock_02);
  rock_05 {name:"Rock 05",description:"Rock surface for Rock 05."} => embedded!(rock_05);
  rock_08 {name:"Rock 08",description:"Rock surface for Rock 08."} => embedded!(rock_08);
  rock_04 {name:"Rock 04",description:"Rock surface for Rock 04."} => embedded!(rock_04);
  rock_06 {name:"Rock 06",description:"Rock surface for Rock 06."} => embedded!(rock_06);
  rock_pitted_mossy {name:"Rock Pitted Mossy",description:"Rock surface for Rock Pitted Mossy."} => embedded!(rock_pitted_mossy);
  lichen_rock {name:"Lichen Rock",description:"Rock surface for Lichen Rock."} => embedded!(lichen_rock);
  rock_boulder_cracked {name:"Rock Boulder Cracked",description:"Rock surface for Rock Boulder Cracked."} => embedded!(rock_boulder_cracked);
  worn_rock_natural_01 {name:"Worn Rock Natural 01",description:"Rock surface for Worn Rock Natural 01."} => embedded!(worn_rock_natural_01);
  seaside_rock {name:"Seaside Rock",description:"Rock surface for Seaside Rock."} => embedded!(seaside_rock);
  rock_surface {name:"Rock Surface",description:"Rock surface for Rock Surface."} => embedded!(rock_surface);
  rock_2 {name:"Rock 2",description:"Rock surface for Rock 2."} => embedded!(rock_2);
  rock_3 {name:"Rock 3",description:"Rock surface for Rock 3."} => embedded!(rock_3);
  rock_face {name:"Rock Face",description:"Rock surface for Rock Face."} => embedded!(rock_face);
  marble_rock_01 {name:"Marble Rock 01",description:"Marble surface for Marble Rock 01."} => embedded!(marble_rock_01);
  dark_rock {name:"Dark Rock",description:"Rock surface for Dark Rock."} => embedded!(dark_rock);
  metal {name:"Metal",description:"Metal surface for Metal."} => embedded!(metal);
  amethyst_1 {name:"Amethyst 1",description:"Marble surface for Amethyst 1."} => embedded!(amethyst_1);
  rock_ore_002 {name:"Rock Ore 002",description:"Rock surface for Rock Ore 002."} => embedded!(rock_ore_002);
  ice {name:"Ice",description:"Ice surface for Ice."} => embedded!(ice);
 }
 "Bark" {
  bark_brown_02 {name:"Bark Brown 02",description:"Bark surface for Bark Brown 02."} => embedded!(bark_brown_02);
  bark_brown_01 {name:"Bark Brown 01",description:"Bark surface for Bark Brown 01."} => embedded!(bark_brown_01);
  bark_willow {name:"Bark Willow",description:"Scaly surface for Bark Willow."} => embedded!(bark_willow);
  bark_willow_02 {name:"Bark Willow 02",description:"Scaly surface for Bark Willow 02."} => embedded!(bark_willow_02);
  pine_bark {name:"Pine Bark",description:"Scaly surface for Pine Bark."} => embedded!(pine_bark);
  tree_bark_03 {name:"Tree Bark 03",description:"Scaly surface for Tree Bark 03."} => embedded!(tree_bark_03);
  palm_tree_bark {name:"Palm Tree Bark",description:"Bark surface for Palm Tree Bark."} => embedded!(palm_tree_bark);
  sakura_bark {name:"Sakura Bark",description:"Bark surface for Sakura Bark."} => embedded!(sakura_bark);
  japanese_sycamore {name:"Japanese Sycamore",description:"Bark surface for Japanese Sycamore."} => embedded!(japanese_sycamore);
  japanese_hackberry_bark {name:"Japanese Hackberry Bark",description:"Scaly surface for Japanese Hackberry Bark."} => embedded!(japanese_hackberry_bark);
  chinese_cedar_bark {name:"Chinese Cedar Bark",description:"Scaly surface for Chinese Cedar Bark."} => embedded!(chinese_cedar_bark);
  japanese_zelkova_bark {name:"Japanese Zelkova Bark",description:"Bark surface for Japanese Zelkova Bark."} => embedded!(japanese_zelkova_bark);
  japanese_camphor_bark {name:"Japanese Camphor Bark",description:"Bark surface for Japanese Camphor Bark."} => embedded!(japanese_camphor_bark);
  knotted_pine_bark {name:"Knotted Pine Bark",description:"Scaly surface for Knotted Pine Bark."} => embedded!(knotted_pine_bark);
  jolcham_oak_bark_01 {name:"Jolcham Oak Bark 01",description:"Scaly surface for Jolcham Oak Bark 01."} => embedded!(jolcham_oak_bark_01);
  eucalyptus_bark {name:"Eucalyptus Bark",description:"Bark surface for Eucalyptus Bark."} => embedded!(eucalyptus_bark);
  trident_maple_bark {name:"Trident Maple Bark",description:"Scaly surface for Trident Maple Bark."} => embedded!(trident_maple_bark);
  palm_bark {name:"Palm Bark",description:"Bark surface for Palm Bark."} => embedded!(palm_bark);
  japanese_cedar_bark {name:"Japanese Cedar Bark",description:"Scaly surface for Japanese Cedar Bark."} => embedded!(japanese_cedar_bark);
  bark_platanus {name:"Bark Platanus",description:"Scaly surface for Bark Platanus."} => embedded!(bark_platanus);
  bark_bluegum {name:"Bark Bluegum",description:"Scaly surface for Bark Bluegum."} => embedded!(bark_bluegum);
  metasequoia_bark {name:"Metasequoia Bark",description:"Scaly surface for Metasequoia Bark."} => embedded!(metasequoia_bark);
  chinese_hackberry_bark {name:"Chinese Hackberry Bark",description:"Bark surface for Chinese Hackberry Bark."} => embedded!(chinese_hackberry_bark);
  bark001 {name:"Bark001",description:"Bark surface for Bark001."} => embedded!(bark001);
  bark002 {name:"Bark002",description:"Bark surface for Bark002."} => embedded!(bark002);
  bark003 {name:"Bark003",description:"Bark surface for Bark003."} => embedded!(bark003);
  bark009 {name:"Bark009",description:"Scaly surface for Bark009."} => embedded!(bark009);
  bark014 {name:"Bark014",description:"Scaly surface for Bark014."} => embedded!(bark014);
  bark016 {name:"Bark016",description:"Bark surface for Bark016."} => embedded!(bark016);
 }
 "End" {
  treeend003 {name:"Treeend003",description:"End surface for Treeend003."} => embedded!(treeend003);
  treeend005 {name:"Treeend005",description:"End surface for Treeend005."} => embedded!(treeend005);
 }
 "Snow" {
  snow_02 {name:"Snow 02",description:"Snow surface for Snow 02."} => embedded!(snow_02);
  snow_005 {name:"Snow 005",description:"Snow surface for Snow 005."} => embedded!(snow_005);
  snow_014 {name:"Snow 014",description:"Snow surface for Snow 014."} => embedded!(snow_014);
 }
 "Cap" {
  mushroom_top_001 {name:"Mushroom Top 001",description:"Cap surface for Mushroom Top 001."} => embedded!(mushroom_top_001);
 }
 "Stem" {
  creamy_tan {name:"Creamy Tan",description:"Stem surface for Creamy Tan."} => embedded!(creamy_tan);
  brown_net {name:"Brown Net",description:"Stem surface for Brown Net."} => embedded!(brown_net);
 }
}
