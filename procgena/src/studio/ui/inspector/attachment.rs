//! Local edits to a cluster belong to the tree. Referenced presets remain
//! untouched. Expand the reference only when an actual edit is made.
use super::*;
use procgena_core::preset::{from_value, to_value};

fn slot(kind: &str) -> &'static str {
    if kind == "flower" { "flowers" } else { "fruit" }
}

fn cluster(tree: &Specimen, kind: &'static str) -> Option<Specimen> {
    let value = tree.value.get(slot(kind))?;
    if value.is_null() {
        return None;
    }
    let attached: procgena_tree::AttachedFruit = from_value(value.clone(), slot(kind)).ok()?;
    Some(Specimen {
        kind,
        value: Arc::new(to_value(&attached.fruit)),
    })
}

fn apply(tree: &mut Specimen, child: Specimen, saved: &Specimen, original: Option<&Specimen>) {
    let key = slot(child.kind);
    let value = if original == Some(&child) {
        saved.value[key]["fruit"].clone()
    } else {
        Arc::unwrap_or_clone(child.value)
    };
    Arc::make_mut(&mut tree.value)[key]["fruit"] = value;
}

pub(super) fn show(ui: &mut Ui, kind: &'static str, tree: &mut Specimen, saved: &Specimen) {
    let Some(initial) = cluster(tree, kind) else {
        return;
    };
    let original = cluster(saved, kind);
    let comparison = original.as_ref().unwrap_or(&initial);
    let mut next = initial.clone();
    let (meta, lists) = metadata(kind);
    let label = if kind == "flower" {
        "Edit flowers on this tree"
    } else {
        "Edit fruit on this tree"
    };
    CollapsingHeader::new(RichText::new(label).color(LIME))
        .id_salt(("attached", kind))
        .show_unindented(ui, |ui| {
            ui.weak("Changes stay on this tree. The source preset stays intact.");
            for section in meta.layout(&initial.value) {
                let title = &section.section.title;
                caption(ui, title);
                for group in &section.groups {
                    let rows = group.settings.iter().filter(|row| row.shown);
                    if rows.clone().next().is_none() {
                        continue;
                    }
                    let body = |ui: &mut Ui| {
                        for row in rows {
                            ui.push_id(row.path.to_string(), |ui| {
                                setting(ui, row, lists, &[], &mut next, comparison, None);
                            });
                        }
                    };
                    if let Some(group_title) = &group.group.title {
                        CollapsingHeader::new(group_title)
                            .id_salt((kind, title, group_title))
                            .show_unindented(ui, body);
                    } else {
                        body(ui);
                    }
                }
            }
        });
    if initial != next {
        meta.revive(&initial.value, Arc::make_mut(&mut next.value));
        apply(tree, next, saved, original.as_ref());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_cluster_edits_keep_placement_and_reopen_without_modifying_the_source() {
        let folder =
            std::env::temp_dir().join(format!("procgena-attachments-{}", std::process::id()));
        let mut library = Library::open(Some(&folder));
        for (key, kind) in [("apple", "fruit"), ("flowering_dogwood", "flower")] {
            library.active = library
                .items
                .iter()
                .position(|d| d.current.kind == "tree" && d.key == key)
                .unwrap();
            let saved = library.current().saved.clone();
            let mut tree = saved.clone();
            let initial = cluster(&tree, kind).unwrap();
            let mut child = initial.clone();
            Arc::make_mut(&mut child.value)["size"] = 0.235.into();
            apply(&mut tree, child, &saved, Some(&initial));
            assert_ne!(tree, saved);
            let name = format!("local_{key}");
            library.selected().edit(tree.clone(), false);
            library.save(Some(&name)).unwrap();
            let opened = Library::open(Some(&folder));
            let variant = opened.items.iter().find(|d| d.key == name).unwrap();
            let edited = cluster(&variant.saved, kind).unwrap();
            assert!((edited.value["size"].as_f64().unwrap() - 0.235).abs() < 1e-6);
            assert_eq!(
                variant.saved.value[slot(kind)]["placement"],
                saved.value[slot(kind)]["placement"]
            );
            assert_eq!(
                opened
                    .items
                    .iter()
                    .find(|d| d.key == key && d.current.kind == "tree")
                    .unwrap()
                    .saved,
                saved
            );
            apply(&mut tree, initial.clone(), &saved, Some(&initial));
            assert_eq!(tree, saved);
        }
        std::fs::remove_dir_all(folder).unwrap();
    }
}
