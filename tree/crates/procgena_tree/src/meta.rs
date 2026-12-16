//! What tools that edit tree recipes need to know about
//! each setting.

use procgena_core::meta::{Choice, ChoiceLists};

use crate::{BARK_KINDS, LEAF_KINDS};

/// The text of `tree.meta.yml`: the tree kind's name, parts, and each
/// setting's label, description, range and conditions. Read it with
/// [`KindMeta::parse`](procgena_core::meta::KindMeta::parse), and give
/// [`meta_choices`] to anything that shows its choices.
pub const TREE_META: &str = include_str!("../recipes/tree.meta.yml");

/// The choice lists `tree.meta.yml` names: `bark_kinds` and `leaf_kinds`,
/// the shipped bark and leaf texture kinds.
#[must_use]
pub fn meta_choices() -> ChoiceLists {
    ChoiceLists::new()
        .with("bark_kinds", names(&BARK_KINDS))
        .with("leaf_kinds", names(&LEAF_KINDS))
}

/// One choice per name, labelled with the name itself.
fn names(names: &[&str]) -> Vec<Choice> {
    names
        .iter()
        .map(|name| Choice {
            value: (*name).into(),
            label: (*name).to_owned(),
        })
        .collect()
}
