//! Organ edits belong to the local draft and keep the source untouched.
use super::*;

#[test]
fn local_organ_edits_keep_placement_and_reopen_without_modifying_the_source() {
    let folder = std::env::temp_dir().join(format!("procgena-attachments-{}", std::process::id()));
    let mut library = Library::open(Some(&folder));
    for key in ["tg_apple_tree", "tg_flowering_dogwood"] {
        library.active = library
            .items
            .iter()
            .position(|d| d.current.kind == "flora" && d.key == key)
            .unwrap();
        let saved = library.current().saved.clone();
        let mut tree = saved.clone();
        let initial = tree.value["recipe"]["organSize"].clone();
        flora::apply(&mut tree, "organSize", 1.235.into());
        assert_ne!(tree, saved);
        let name = format!("local_{key}");
        library.selected().edit(tree.clone(), false);
        library.save(Some(&name)).unwrap();
        let opened = Library::open(Some(&folder));
        let variant = opened.items.iter().find(|d| d.key == name).unwrap();
        let recipe = &variant.saved.value["recipe"];
        assert_eq!(recipe["organSize"], 1.235);
        assert_eq!(
            recipe["organDensity"],
            saved.value["recipe"]["organDensity"]
        );
        assert_eq!(recipe["branches"], saved.value["recipe"]["branches"]);
        assert_eq!(
            opened
                .items
                .iter()
                .find(|d| d.key == key && d.current.kind == "flora")
                .unwrap()
                .saved,
            saved
        );
        flora::apply(&mut tree, "organSize", initial);
        assert_eq!(tree, saved);
    }
    std::fs::remove_dir_all(folder).unwrap();
}
