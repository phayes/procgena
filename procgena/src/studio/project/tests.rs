use super::*;
use procgena_core::library::Layer;
use procgena_gpu::Specimen;

/// A new, missing folder for one test.
/// The built-in full English oak, as a specimen.
fn oak() -> Specimen {
    let library = crate::recipes::builtin_library();
    let oak = library
        .resolve::<procgena_flora::FloraRecipe>("tg_english_oak_full")
        .unwrap();
    Specimen::of(&*oak)
}

fn folder(name: &str) -> PathBuf {
    let folder =
        std::env::temp_dir().join(format!("procgena_project_{}_{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    folder
}

#[test]
fn a_new_project_has_its_file_folders_and_gitignore() {
    let root = folder("new");
    let project = Project::create(&root, "my_forest", "My forest").unwrap();
    assert_eq!(project.manifest().name, "My forest");
    assert_eq!(
        project.library().namespace(Layer::Project),
        Some("my_forest")
    );
    assert!(root.join("recipes").is_dir());
    assert_eq!(
        std::fs::read_to_string(root.join(MANIFEST)).unwrap(),
        "format: 1\nid: my_forest\nname: My forest\n"
    );
    assert_eq!(
        std::fs::read_to_string(root.join(".gitignore")).unwrap(),
        ".cache/\n"
    );

    // It opens again, and a second project can't be made over it.
    let again = Project::open_or_create(&root, "other", "Other").unwrap();
    assert_eq!(again.manifest().name, "My forest");
    assert!(matches!(
        Project::create(&root, "other", "Other"),
        Err(ProjectError::NotEmpty(_))
    ));
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn the_base_seed_is_kept_in_the_project_file() {
    let root = folder("base_seed");
    let mut project = Project::create(&root, "my_forest", "My forest").unwrap();
    assert_eq!(project.manifest().base_seed, 0);
    let text = || std::fs::read_to_string(root.join(MANIFEST)).unwrap();

    // Another program has renamed the project since.
    let renamed = text().replace("My forest", "Our forest");
    std::fs::write(root.join(MANIFEST), renamed).unwrap();
    project.set_base_seed(4_000_000_000).unwrap();
    assert_eq!(project.manifest().base_seed, 4_000_000_000);
    assert_eq!(
        text(),
        "format: 1\nid: my_forest\nname: Our forest\nbase_seed: 4000000000\n"
    );
    let again = Project::open(&root).unwrap();
    assert_eq!(again.manifest().base_seed, 4_000_000_000);

    // A base seed that can't be saved isn't used.
    std::fs::remove_file(root.join(MANIFEST)).unwrap();
    assert!(project.set_base_seed(3).is_err());
    assert_eq!(project.manifest().base_seed, 4_000_000_000);
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn an_unknown_format_is_refused() {
    let root = folder("format");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join(MANIFEST), "format: 2\nid: later\nname: Later\n").unwrap();
    let error = Project::open(&root).unwrap_err();
    assert!(error.to_string().contains("format 2"), "{error}");
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_bundle_manifest_opens_as_a_project() {
    // The manifest saved-file-format.md gives a bundle.
    let root = folder("bundle");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join(MANIFEST),
        "format: 1\nid: alpine_pack\nname: Alpine pack\nversion: 0.3.0\n\
         description: Pines and edelweiss.\nlicence: CC0-1.0\nauthors: [Jo Example]\n\
         made_with: 0.1.0\nroots: [biome/alpine]\n",
    )
    .unwrap();
    let project = Project::open(&root).unwrap();
    let manifest = project.manifest();
    assert_eq!(manifest.licence.as_deref(), Some("CC0-1.0"));
    assert_eq!(manifest.authors, ["Jo Example"]);
    assert_eq!(manifest.roots, ["biome/alpine"]);
    assert_eq!(
        project.library().namespace(Layer::Project),
        Some("alpine_pack")
    );
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn updating_a_recipe_keeps_its_tags_and_aliases() {
    let root = folder("tags");
    let mut project = Project::create(&root, "forest", "Forest").unwrap();
    let doc = Document {
        base: Some("tg_english_oak_full".into()),
        tags: vec!["broadleaf".into(), "old".into()],
        aliases: vec!["big_oak".into()],
        settings: Some((*oak().seeded(5).value).clone()),
        ..Default::default()
    };
    let path = project.save_new("flora", "oak", &doc).unwrap();

    // Saving edits starts from the recipe's own document, as Studio does.
    let mut project = Project::open(&root).unwrap();
    let mut edited = project
        .library()
        .project_recipe("flora", "oak")
        .unwrap()
        .document
        .clone();
    edited.settings = Some((*oak().seeded(6).value).clone());
    project.update("flora", "oak", &edited).unwrap();

    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("seed: 6"), "{text}");
    let saved = &project
        .library()
        .project_recipe("flora", "oak")
        .unwrap()
        .document;
    assert_eq!(saved.tags, ["broadleaf", "old"]);
    assert_eq!(saved.aliases, ["big_oak"]);
    let reread = Document::parse("flora", &text).unwrap();
    assert_eq!(reread.tags, saved.tags);
    assert_eq!(reread.aliases, saved.aliases);
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn gpu_variants_survive_reopening_and_external_edits_are_protected() {
    let root = folder("variants");
    let mut project = Project::create(&root, "forest", "Forest").unwrap();
    let spec = oak().seeded(989);
    let doc = Document {
        base: Some("tg_english_oak_full".into()),
        settings: Some((*spec.value).clone()),
        ..Default::default()
    };
    let path = project.save_new("flora", "spiky", &doc).unwrap();
    assert_eq!(path, root.join("recipes/flora/spiky.flora.yml"));
    assert!(project.save_new("flora", "spiky", &doc).is_err());
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("seed: 989") && !text.contains("palette"));
    let mut project = Project::open(&root).unwrap();
    let read = Specimen::resolve(project.library(), "flora", "spiky", Layer::Project).unwrap();
    assert_eq!(read.seed(), 989);
    assert!(project.is_free("mushroom", "spiky"));
    std::fs::write(path.with_file_name(".DS_Store"), "metadata").unwrap();
    project.update("flora", "spiky", &doc).unwrap();
    std::fs::write(&path, "base: sedge\n").unwrap();
    assert!(project.update("flora", "spiky", &doc).is_err());
    assert_eq!(std::fs::read_to_string(path).unwrap(), "base: sedge\n");
    std::fs::remove_dir_all(&root).unwrap();
}
