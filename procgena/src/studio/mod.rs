//! One library, one viewport, and a persistent draft for each recipe.
pub(crate) mod collection;
mod library;
mod project;
mod ui;

use crate::preview::{Preview, TerrainView, View};
use crate::recipes::{BIOME, TERRAIN, WORLD, family};
use bevy::{prelude::*, window::WindowCloseRequested};
use bevy_egui::{EguiContext, EguiPrimaryContextPass, EguiUserTextures, PrimaryEguiContext};
use library::Library;
use procgena_gpu::Specimen;

pub struct StudioPlugin;
impl Plugin for StudioPlugin {
    fn build(&self, app: &mut App) {
        let root = std::env::var_os("PROCGENA_PROJECT")
            .map(std::path::PathBuf::from)
            .or_else(|| {
                dirs::document_dir()
                    .or_else(dirs::home_dir)
                    .map(|dir| dir.join("procgena/default"))
            });
        let state = Editor::launch(Library::open(root.as_deref()), std::env::args_os().skip(1));
        app.insert_resource(state)
            .add_systems(EguiPrimaryContextPass, editor)
            .add_systems(Update, close);
    }
}

#[derive(Default)]
enum Dialog {
    #[default]
    None,
    Save {
        name: String,
        error: Option<String>,
    },
    Quit,
    Library,
}

/// Project reloads can move a recipe to another position in the library.
#[derive(PartialEq)]
struct Neighbour {
    builtin: bool,
    key: String,
}

impl Neighbour {
    fn from_draft(draft: &library::Draft) -> Self {
        Self {
            builtin: draft.builtin,
            key: draft.key.clone(),
        }
    }
}

#[derive(Resource)]
struct Editor {
    world: ui::WorldView,
    terrain: TerrainView,
    neighbour: Option<Neighbour>,
    library: Library,
    search: String,
    reveal: bool,
    library_height: f32,
    visible: Vec<usize>,
    inspector: ui::Inspector,
    group: String,
    dialog: Dialog,
    rotating: bool,
    compare: bool,
    variations: Option<u32>,
    view: View,
    exit: bool,
    initialised: bool,
}

impl Editor {
    fn launch(library: Library, mut args: impl Iterator<Item = std::ffi::OsString>) -> Self {
        let mut state = Self::new(library);
        let mut seeds = false;
        let mut zoom = None;
        let mut kind = None;
        let mut recipe = None;
        while let Some(arg) = args.next() {
            match arg.to_str() {
                Some("--kind") => kind = args.next(),
                Some("--recipe") => recipe = args.next(),
                Some("--ecotope") => kind = Some(crate::recipes::ECOTOPE.into()),
                Some("--biome") => kind = Some(BIOME.into()),
                Some("--world") => kind = Some(WORLD.into()),
                Some("--terrain") => kind = Some(TERRAIN.into()),
                Some("--seeds") => seeds = true,
                Some("--neighbours") => {
                    let name = args.next();
                    if name
                        .as_ref()
                        .is_some_and(|s| s.eq_ignore_ascii_case("self"))
                    {
                        state.neighbour = None;
                    } else if let Some(d) = state.library.items.iter().find(|p| {
                        p.current.kind == TERRAIN
                            && name.as_ref().is_some_and(|key| key == p.key.as_str())
                    }) {
                        state.neighbour = Some(Neighbour::from_draft(d));
                    } else {
                        state.library.note =
                            "Expected self or a terrain recipe after --neighbours".into();
                    }
                }
                Some("--zoom") => zoom = args.next().and_then(|v| v.to_str()?.parse::<f32>().ok()),
                Some("--tags") => state.terrain.show_tags = true,
                Some("--wire") => state.terrain.mode = 2,
                Some("--map") => state.terrain.set_map(true),
                Some("--wide") => state.terrain.extent = TerrainView::WIDE,
                Some("--no-borders") => state.terrain.borders = false,
                _ => {}
            }
        }
        if kind.as_deref() == Some(std::ffi::OsStr::new(TERRAIN)) && recipe.is_none() {
            recipe = Some("mountains".into());
        }
        if kind.as_deref() == Some(std::ffi::OsStr::new(WORLD)) && recipe.is_none() {
            recipe = Some("archipelago".into());
        }
        if kind.as_deref() == Some(std::ffi::OsStr::new(crate::recipes::ECOTOPE))
            && recipe.is_none()
        {
            recipe = Some("pine_forest_floor".into());
        }
        if kind.as_deref() == Some(std::ffi::OsStr::new(BIOME)) && recipe.is_none() {
            recipe = Some("pine_glade".into());
        }
        if let Some(key) = recipe {
            if let Some(i) = state.library.items.iter().position(|p| {
                key == p.key.as_str() && kind.as_ref().is_none_or(|k| k == p.current.kind)
            }) {
                state.select(i);
                if state.is_terrain() || state.is_world() || state.is_patch() {
                    state.group = family(state.library.current().current.kind).into();
                }
            } else {
                state.library.note = format!("Unknown recipe {}", key.to_string_lossy());
            }
        }
        if state.library.current().current.kind == BIOME
            && let Some(z) = zoom.filter(|v| v.is_finite())
        {
            state.view.zoom_at(z, [0.; 2]);
        }
        state.view.landforms =
            state.library.current().current.kind == BIOME && state.terrain.show_tags;
        state.variations =
            (seeds && !state.is_world()).then(|| state.library.current().current.seed());
        state
    }

    fn is_patch(&self) -> bool {
        matches!(
            self.library.current().current.kind,
            crate::recipes::ECOTOPE | BIOME
        )
    }

    fn is_world(&self) -> bool {
        self.library.current().current.kind == WORLD
    }

    fn is_terrain(&self) -> bool {
        self.library.current().current.kind == TERRAIN
    }

    fn select(&mut self, index: usize) {
        self.library.active = index;
        self.world.reset_selection();
        self.inspector = ui::Inspector::default();
        self.compare = false;
        self.variations = None;
        self.view.fit();
        self.view.landforms = false;
        self.view.coverage = false;
        self.view.focus = 0;
        self.view.isolate = false;
        if self.is_patch() {
            self.view.pitch = if self.library.current().current.kind == BIOME {
                1.05
            } else {
                0.58
            };
        }
        self.terrain.swap = false;
    }

    fn neighbour(&self) -> Option<&library::Draft> {
        let choice = self.neighbour.as_ref()?;
        self.library.items.iter().find(|d| {
            d.saved.kind == TERRAIN
                && d.builtin == choice.builtin
                && d.key == choice.key
                && !d.detached
        })
    }

    fn displayed(&self) -> &Specimen {
        let item = self.library.current();
        if self.compare
            && self.inspector.inherited
            && let Some(base) = self.library.base()
        {
            &base.saved
        } else if self.compare {
            &item.saved
        } else {
            &item.current
        }
    }
    fn new(library: Library) -> Self {
        Self {
            world: default(),
            terrain: default(),
            neighbour: Some(Neighbour {
                builtin: true,
                key: "plains".into(),
            }),
            library,
            visible: Vec::new(),
            inspector: default(),
            search: String::new(),
            reveal: true,
            library_height: 0.,
            group: String::new(),
            dialog: Dialog::None,
            rotating: false,
            compare: false,
            variations: None,
            view: default(),
            exit: false,
            initialised: false,
        }
    }
}

fn close(
    mut requests: MessageReader<WindowCloseRequested>,
    mut editor: ResMut<Editor>,
    mut exit: MessageWriter<AppExit>,
) {
    if requests.read().count() != 0 {
        if editor.library.dirty() {
            editor.dialog = Dialog::Quit;
        } else {
            editor.exit = true;
        }
    }
    if editor.exit {
        exit.write(AppExit::Success);
    }
}

const FLORA_SEEDS: u32 = 1_000_000;

// Use the same seed for generation, thumbnail matching and selection.
// Backwards navigation wraps in the generator's own domain.
fn seed_offset(kind: &str, start: u32, offset: i32) -> u32 {
    if kind == "flora" {
        (i64::from(start) + i64::from(offset)).rem_euclid(i64::from(FLORA_SEEDS)) as u32
    } else {
        start.wrapping_add_signed(offset)
    }
}

// Five native options documents can be large. Reuse their shared values
// while the camera moves or the user inspects the same page of seeds.
struct SeedPage {
    original: Specimen,
    start: u32,
    variants: [Specimen; 5],
}

fn editor(
    mut context: Single<&mut EguiContext, With<PrimaryEguiContext>>,
    mut editor: ResMut<Editor>,
    mut preview: ResMut<Preview>,
    mut images: ResMut<Assets<Image>>,
    mut textures: ResMut<EguiUserTextures>,
    time: Res<Time>,
    mut page: Local<Option<SeedPage>>,
) {
    let ctx = context.get_mut();
    if !editor.initialised {
        ui::theme(ctx);
        editor.initialised = true;
    }
    if let Some(message) = preview.message() {
        editor.library.note = message;
    }
    if editor.rotating {
        if editor.is_terrain() {
            editor.terrain.yaw += time.delta_secs() * 0.42;
        } else {
            editor.view.yaw += time.delta_secs() * 0.42;
            if editor.library.current().current.kind == BIOME
                && let Some(pivot) = preview.pivot()
            {
                editor.view.centre_on(pivot);
            }
        }
    }
    let specimen = editor.library.current().current.clone();
    if let Some(id) = preview.selection(&specimen) {
        if editor.is_patch() {
            editor.inspector.picked_entry = preview
                .ecotope_status(&specimen)
                .and_then(|(_, names)| names.get(id.wrapping_sub(1) as usize).cloned());
        } else {
            editor.inspector.select(specimen.kind, id);
        }
    }
    editor.visible.clear();
    if let Some(start) = editor.variations {
        if page
            .as_ref()
            .is_none_or(|p| p.start != start || p.original != specimen)
        {
            *page = Some(SeedPage {
                variants: std::array::from_fn(|i| {
                    specimen.seeded(seed_offset(specimen.kind, start, i as i32))
                }),
                original: specimen,
                start,
            });
        }
        let first = editor.library.items.len();
        editor.visible.extend(first..first + 5);
    } else {
        *page = None;
    }
    let variants = page.iter().flat_map(|p| p.variants.iter().cloned());
    preview.thumbnails(
        &mut images,
        &mut textures,
        editor
            .library
            .items
            .iter()
            .map(|p| p.saved.clone())
            .chain(variants),
    );
    let size = editor.show(ctx, &preview);

    preview.project_textures.clear();
    preview.project_textures.extend(
        editor
            .library
            .items
            .iter()
            .filter(|d| !d.builtin && !d.detached && d.saved.kind == "texture")
            .map(|d| (d.key.clone(), d.saved.clone())),
    );
    preview.terrain = editor.terrain;
    preview.terrain.provisional = editor.library.current().adjusting();
    preview.neighbour = editor.neighbour().map(|d| d.saved.clone());
    preview.visible.clone_from(&editor.visible);
    // The first layout pass can run before the window reports its size.
    let pixels = size * ctx.pixels_per_point();
    let pixels = (pixels * (3072. / pixels.max_elem()).min(1.)).round();
    preview.resize(
        &mut images,
        UVec2::new(
            pixels.x.clamp(1., 4096.) as u32,
            pixels.y.clamp(1., 4096.) as u32,
        ),
    );
    preview.main.specimen = editor.displayed().clone();
    preview.view = editor.view;
}

#[cfg(test)]
mod seed_tests {
    use super::*;

    #[test]
    fn neighbouring_flora_seeds_wrap_across_both_ends() {
        let page: [u32; 5] = std::array::from_fn(|i| seed_offset("flora", 999_998, i as i32));
        assert_eq!(page, [999_998, 999_999, 0, 1, 2]);
        assert_eq!(seed_offset("flora", 999_998, 5), 3);
        assert_eq!(seed_offset("flora", 3, -5), 999_998);
        assert_eq!(seed_offset("tree", 0, -1), u32::MAX);
    }
}
