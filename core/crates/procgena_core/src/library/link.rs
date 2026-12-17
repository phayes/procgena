//! Links: a reference to another recipe kept beside the settings it names.

use serde_json::{Map, Value};

/// The key that holds what the author wrote.
const REFERENCE: &str = "$reference";
/// The key that holds the full settings the reference names.
const SETTINGS: &str = "$resolved";

/// Makes a link: `reference`, as the author wrote it, kept beside the full
/// `settings` it names.
///
/// [`restore_references`] turns links back into what the author wrote, and
/// [`fill_in_references`] into their settings.
#[must_use]
pub fn link(reference: Value, settings: Value) -> Value {
    let mut map = Map::new();
    map.insert(REFERENCE.to_owned(), reference);
    map.insert(SETTINGS.to_owned(), settings);
    Value::Object(map)
}

/// The reference and the settings of a link made by [`link`], or `None`
/// when `value` isn't a link.
#[must_use]
pub fn link_parts(value: &Value) -> Option<(&Value, &Value)> {
    let map = value.as_object()?;
    if map.len() != 2 {
        return None;
    }
    Some((map.get(REFERENCE)?, map.get(SETTINGS)?))
}

/// The reference and the settings of `value` when it is a link made by
/// [`link`], and `None` when it isn't one.
///
/// # Errors
///
/// Returns a message saying what a link must hold when `value` is a map
/// with a `$reference` or `$resolved` key that isn't such a link.
pub fn read_link(value: &Value) -> Result<Option<(&Value, &Value)>, String> {
    if let Some(parts) = link_parts(value) {
        return Ok(Some(parts));
    }
    match value.as_object() {
        Some(map) if map.contains_key(REFERENCE) || map.contains_key(SETTINGS) => Err(format!(
            "a link holds `{REFERENCE}` and `{SETTINGS}`, and nothing else"
        )),
        _ => Ok(None),
    }
}

/// Replaces every link in `value`, at any depth, with the reference its
/// author wrote. Values without links are left unchanged.
pub fn restore_references(value: &mut Value) {
    replace_links(value, |reference, _| reference);
}

/// Replaces every link in `value`, at any depth, with its settings, and
/// any links inside those settings with theirs. Values without links are
/// left unchanged.
pub fn fill_in_references(value: &mut Value) {
    replace_links(value, |_, settings| settings);
}

/// Replaces each link in `value` with `pick(reference, settings)`, then
/// does the same inside what it picked and inside every list and map.
fn replace_links(value: &mut Value, pick: fn(Value, Value) -> Value) {
    // A link becomes what `pick` chose, which may hold links of its own.
    if link_parts(value).is_some()
        && let Value::Object(map) = value
        && let (Some(reference), Some(settings)) = (map.remove(REFERENCE), map.remove(SETTINGS))
    {
        *value = pick(reference, settings);
        replace_links(value, pick);
        return;
    }

    // Anything else: look inside lists and maps.
    match value {
        Value::Array(items) => {
            for item in items {
                replace_links(item, pick);
            }
        }
        Value::Object(map) => {
            for item in map.values_mut() {
                replace_links(item, pick);
            }
        }
        _ => {}
    }
}
