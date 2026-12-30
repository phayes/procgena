use super::*;
use crate::{
    preview::{TerrainMode, TerrainView},
    studio::ui::lodlets::tests::Hidden,
};
use std::path::PathBuf;

/// A picture to take, written as `kind/key`, then settings such as `zoom=2`.
struct Shot {
    kind: String,
    key: String,
    settings: Vec<(String, f32)>,
}

impl Shot {
    /// Reads `kind/key,zoom=2,yaw=0.3`.
    fn parse(text: &str) -> Self {
        let mut parts = text.split(',');
        let (kind, key) = parts.next().unwrap().split_once('/').unwrap();
        let settings = parts.map(|part| {
            let (name, value) = part.split_once('=').unwrap();
            (name.to_owned(), value.parse().unwrap())
        });
        Self {
            kind: kind.into(),
            key: key.into(),
            settings: settings.collect(),
        }
    }

    /// Points the camera of `editor` at it.
    fn aim(&self, editor: &mut Editor) {
        let (view, terrain) = (&mut editor.view, &mut editor.terrain);
        for (name, value) in &self.settings {
            let value = *value;
            match name.as_str() {
                "zoom" => (view.zoom, terrain.zoom) = (value, value),
                "yaw" => (view.yaw, terrain.yaw) = (value, value),
                "pitch" => (view.pitch, terrain.pitch) = (value, value),
                "x" => view.pan[0] = value,
                "y" => view.pan[1] = value,
                "sun" => view.sun = value,
                "reference" => {
                    view.mode = Mode::Reference;
                    terrain.mode = TerrainMode::Reference;
                }
                "lodlets" => {}
                _ => panic!("no setting {name}"),
            }
        }
    }

    /// Whether to open the LODlets menu.
    fn lodlets(&self) -> bool {
        self.settings.iter().any(|(name, _)| name == "lodlets")
    }
}

/// Takes pictures of the preview in Studio itself. Set `PROCGENA_SCENE_IMAGES`
/// to a folder to save them, and `PROCGENA_SCENES` to a list such as
/// `flora/tg_salal stone/boulder,zoom=2 flora/tg_salal,lodlets=1` to choose
/// them. Building the models of a scene can take minutes.
#[test]
#[ignore = "requires a GPU"]
fn pictures() {
    let folder = std::env::var_os("PROCGENA_SCENE_IMAGES").map(PathBuf::from);
    let shots = std::env::var("PROCGENA_SCENES");
    let shots = shots.unwrap_or("flora/tg_salal flora/tg_salal,lodlets=1".into());
    let mut studio = Hidden::sized([1900, 1200]);
    for (index, text) in shots.split_whitespace().enumerate() {
        let shot = Shot::parse(text);
        let mut editor = studio.editor();
        let id = editor.library.find(&shot.kind, &shot.key, true);
        editor.select(id.unwrap_or_else(|| panic!("no {}/{}", shot.kind, shot.key)));
        let shown = editor.displayed().clone();
        editor.view = View::default();
        editor.terrain = TerrainView::default();
        editor.lodlets.set_open(false);
        shot.aim(&mut editor);

        // Wait until nothing changes any more.
        let scene = matches!(shot.kind.as_str(), "ecotope" | "biome");
        let terrain = shot.kind == "terrain";
        studio.wait(text, |own| {
            own.settled()
                && match (scene, terrain) {
                    (true, _) => own.lodlets_counts().is_some(),
                    (_, true) => {
                        let detail = own.terrain_detail();
                        detail.is_some_and(|detail| detail.preparing.is_none())
                    }
                    _ => own.dimensions(&shown).is_some(),
                }
        });
        if shot.lodlets() {
            studio.editor().lodlets.set_open(true);
            studio.wait("the model", |own| {
                own.settled() && own.lodlets_counts().is_some()
            });
        }
        for _ in 0..20 {
            studio.app.update();
        }

        let picture = studio.capture_preview();
        let first = picture.get_pixel(0, 0);
        assert!(picture.pixels().any(|pixel| pixel != first), "{text}");
        if let Some(folder) = &folder {
            let suffix = if shot.lodlets() { "_lodlets" } else { "" };
            let name = format!("{index:02}_{}{suffix}.png", shot.key);
            picture.save(folder.join(name)).unwrap();
        }
    }
}
