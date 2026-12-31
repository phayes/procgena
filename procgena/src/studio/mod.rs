//! One library, one viewport, and a persistent draft for each recipe.
mod library;
mod project;
mod ui;

use crate::preview::{Preview, TerrainMode, TerrainView, View};
use crate::recipes::{BIOME, RecipeId, TERRAIN, WORLD, family};
use bevy::{prelude::*, window::WindowCloseRequested};
use bevy_egui::{EguiContext, EguiPrimaryContextPass, EguiUserTextures, PrimaryEguiContext};
use library::Library;
#[cfg(test)]
pub(crate) use library::Library as StudioLibrary;
#[cfg(test)]
pub(crate) use library::STUDIO_GROUP;
use procgena_gpu::Specimen;
use procgena_terrain::BorderWarp;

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

/// The recipe chosen for the regions around the one being edited, for each
/// kind that has neighbours. `None` puts the edited recipe there too.
struct Neighbours {
    terrain: Option<Neighbour>,
    biome: Option<Neighbour>,
}

impl Neighbours {
    /// The choice for recipes of `kind`: Biomes have their own, and all
    /// others share the Terrain editor's.
    fn of(&self, kind: &str) -> &Option<Neighbour> {
        if kind == BIOME {
            &self.biome
        } else {
            &self.terrain
        }
    }

    /// As [`of`](Self::of), to change the choice.
    fn of_mut(&mut self, kind: &str) -> &mut Option<Neighbour> {
        if kind == BIOME {
            &mut self.biome
        } else {
            &mut self.terrain
        }
    }
}

#[derive(Resource)]
struct Editor {
    world: ui::WorldView,
    terrain: TerrainView,
    neighbours: Neighbours,
    library: Library,
    search: String,
    reveal: bool,
    library_height: f32,
    /// The recipes whose thumbnails were on screen this frame.
    visible: Vec<RecipeId>,
    /// Whether the seed strip was on screen this frame.
    seeds_visible: bool,
    /// The recipes on screen that couldn't be read for a thumbnail.
    unreadable: std::collections::HashSet<RecipeId>,
    inspector: ui::Inspector,
    lodlets: ui::LodletsMenu,
    picker: ui::Picker,
    group: String,
    dialog: Dialog,
    rotating: bool,
    compare: bool,
    variations: Option<u32>,
    view: View,
    exit: bool,
    initialised: bool,
}

/// Maximum border displacement in metres for previews and World settings.
const WIDEST_WARP: f64 = 5000.;

/// Parses and validates `--warp` (for example, `1600,2400,4`). Supply maximum
/// displacement and longest wavelength in metres, then the number of detail levels.
fn border_warp(value: Option<std::ffi::OsString>) -> Result<BorderWarp, String> {
    let value = value.unwrap_or_default();
    let parts: Vec<_> = value.to_str().unwrap_or_default().split(',').collect();
    let read = || {
        let &[amplitude, wavelength, octaves] = parts.as_slice() else {
            return None;
        };
        Some(BorderWarp {
            amplitude: amplitude.trim().parse().ok()?,
            wavelength: wavelength.trim().parse().ok()?,
            octaves: octaves.trim().parse().ok()?,
        })
    };
    let warp = read().ok_or("Expected --warp <metres>,<wiggle length>,<wiggle detail>")?;
    warp.validate().map_err(|e| format!("--warp: {e}"))?;
    if warp.amplitude > WIDEST_WARP {
        return Err(format!(
            "--warp: borders can wander at most {WIDEST_WARP} m here"
        ));
    }
    Ok(warp)
}

impl Editor {
    fn launch(library: Library, mut args: impl Iterator<Item = std::ffi::OsString>) -> Self {
        let mut state = Self::new(library);
        let mut seeds = false;
        let mut zoom = None;
        let mut kind = None;
        let mut recipe = None;
        let mut around = None;
        while let Some(arg) = args.next() {
            match arg.to_str() {
                Some("--kind") => kind = args.next(),
                Some("--recipe") => recipe = args.next(),
                Some("--ecotope") => kind = Some(crate::recipes::ECOTOPE.into()),
                Some("--biome") => kind = Some(BIOME.into()),
                Some("--world") => kind = Some(WORLD.into()),
                Some("--terrain") => kind = Some(TERRAIN.into()),
                Some("--seeds") => seeds = true,
                Some("--neighbours") => around = Some(args.next()),
                Some("--zoom") => zoom = args.next().and_then(|v| v.to_str()?.parse::<f32>().ok()),
                Some("--tags") => state.terrain.show_tags = true,
                Some("--wire") => state.terrain.mode = TerrainMode::Wire,
                Some("--map") => state.terrain.set_map(true),
                Some("--wide") => state.terrain.extent = TerrainView::WIDE,
                Some("--no-borders") => state.terrain.borders = false,
                Some("--warp") => match border_warp(args.next()) {
                    Ok(warp) => state.terrain.warp = warp,
                    Err(problem) => state.library.note = problem,
                },
                Some("--trunk") => state.view.host = crate::preview::SampleHost::Trunk,
                Some("--figure") => {
                    state.view.figure = true;
                    state.terrain.figure = true;
                }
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
            let kind = kind.as_ref().and_then(|k| k.to_str());
            if let Some(id) = key
                .to_str()
                .and_then(|key| state.library.find_any(kind, key))
            {
                state.select(id);
                if state.is_terrain() || state.is_world() || state.is_patch() {
                    state.group = family(state.library.current().current.kind).into();
                }
            } else {
                state.library.note = format!("Unknown recipe {}", key.to_string_lossy());
            }
        }
        // The neighbours are of the same kind as the recipe being edited.
        if let Some(name) = around {
            state.choose_neighbour(name.as_deref().and_then(|name| name.to_str()));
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
        state.open_neighbour();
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

    /// Opens the recipe `id` for editing. If it can't be read, the note
    /// says why and the active recipe stays.
    fn select(&mut self, id: RecipeId) {
        if let Err(err) = self.library.activate(id) {
            self.library.note = err;
            return;
        }
        self.world.reset_selection();
        self.inspector = ui::Inspector::default();
        self.compare = false;
        self.variations = None;
        self.view.fit();
        self.view.landforms = false;
        self.view.coverage = false;
        self.view.biomes = false;
        self.view.focus = 0;
        self.view.isolate = false;
        // Positions in one recipe's frame mean nothing in another's.
        self.view.figure_at = None;
        self.terrain.figure_at = None;
        // Single assets keep the camera's tilt.
        if self.is_patch() {
            self.view.pitch = self.usual_pitch();
        }
        self.terrain.swap = false;
    }

    /// The camera's usual tilt for the open recipe, in radians above the
    /// horizon. Biomes and Ecotopes are seen from higher up than single assets.
    fn usual_pitch(&self) -> f32 {
        match self.library.current().current.kind {
            BIOME => 1.05,
            _ if self.is_patch() => 0.58,
            _ => View::default().pitch,
        }
    }

    /// The kind of recipe the neighbouring regions hold: Biomes around a
    /// Biome, and Terrains otherwise.
    fn neighbour_kind(&self) -> &'static str {
        if self.library.current().current.kind == BIOME {
            BIOME
        } else {
            TERRAIN
        }
    }

    /// The recipe chosen for the neighbouring regions, or `None` for the
    /// one being edited.
    fn neighbour_id(&self) -> Option<RecipeId> {
        let kind = self.neighbour_kind();
        let choice = self.neighbours.of(kind).as_ref()?;
        Some(RecipeId::recipe(kind, &choice.key, choice.builtin))
    }

    /// Chooses the neighbours by the key of a recipe, or `self`. The note
    /// says so if there is no such recipe.
    fn choose_neighbour(&mut self, name: Option<&str>) {
        let kind = self.neighbour_kind();
        if name.is_some_and(|name| name.eq_ignore_ascii_case("self")) {
            *self.neighbours.of_mut(kind) = None;
        } else if let Some(RecipeId::Recipe { layer, key, .. }) =
            name.and_then(|name| self.library.find_any(Some(kind), name))
        {
            *self.neighbours.of_mut(kind) = Some(Neighbour {
                builtin: layer == procgena_core::library::Layer::BuiltIn,
                key,
            });
        } else {
            self.library.note = format!("Expected self or a {kind} recipe after --neighbours");
        }
    }

    /// The draft of the chosen neighbour, once it is open (see
    /// [`open_neighbour`](Self::open_neighbour)).
    fn neighbour(&self) -> Option<&library::Draft> {
        let draft = self.library.draft(&self.neighbour_id()?)?;
        (!draft.detached).then_some(draft)
    }

    /// Opens the chosen neighbour's draft. If it can't be read, the note
    /// says why.
    fn open_neighbour(&mut self) {
        if let Some(id) = self.neighbour_id()
            && let Err(err) = self.library.open_draft(&id)
        {
            self.library.note = err;
        }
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
            neighbours: Neighbours {
                terrain: Some(Neighbour {
                    builtin: true,
                    key: "plains".into(),
                }),
                biome: None,
            },
            library,
            visible: Vec::new(),
            seeds_visible: false,
            unreadable: default(),
            inspector: default(),
            lodlets: default(),
            picker: default(),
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
    if let Some((id, ground)) = preview.selection(&specimen) {
        let bare = if editor.is_patch() {
            editor.inspector.picked_entry = preview
                .ecotope_status(&specimen)
                .and_then(|(_, names)| names.get(id.wrapping_sub(1) as usize).cloned());
            editor.inspector.picked_entry.is_none()
        } else {
            editor.inspector.select(specimen.kind, id);
            id == 0
        };
        // A click on bare ground moves the scale figure there.
        if bare && editor.view.figure && ground.is_some() {
            editor.view.figure_at = ground;
        }
    }
    editor.visible.clear();
    editor.seeds_visible = false;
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
        editor.seeds_visible = true;
    } else {
        *page = None;
    }
    let variants = page.iter().flat_map(|p| p.variants.iter().cloned());
    preview.base_seed = editor.library.base_seed();
    preview.seed_thumbnails(&mut images, &mut textures, variants);
    if editor.library.take_stale() == library::Stale::All {
        preview.forget_thumbnails(&mut textures);
        editor.unreadable.clear();
        editor.world.forget_biomes();
    }
    let size = editor.show(ctx, &preview);
    thumbnails(&mut editor, &mut preview, &mut images, &mut textures);
    preview.load_thumbnails(&mut images);

    preview.library = editor.library.core().clone();
    preview.terrain = editor.terrain;
    preview.terrain.provisional = editor.library.current().adjusting();
    editor.open_neighbour();
    preview.neighbour = editor.neighbour().map(|d| d.saved.clone());
    preview.visible.clone_from(&editor.visible);
    preview.seeds_visible = editor.seeds_visible;
    preview.keep_thumbnails(&mut textures);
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

/// How long one frame may spend reading recipes for their thumbnails.
const THUMBNAIL_BUDGET: std::time::Duration = std::time::Duration::from_millis(8);

/// Gives each recipe on screen its thumbnail: an open draft's saved
/// settings, and a recipe that isn't open read from the library, as many
/// as fit in [`THUMBNAIL_BUDGET`] each frame.
fn thumbnails(
    editor: &mut Editor,
    preview: &mut Preview,
    images: &mut Assets<Image>,
    textures: &mut EguiUserTextures,
) {
    let start = std::time::Instant::now();
    let visible = editor.visible.clone();
    for id in visible {
        let shown = preview.thumbnail(&id).map(|pic| &pic.specimen);
        if let Some(draft) = editor.library.draft(&id) {
            if shown != Some(&draft.saved) {
                let saved = editor.library.saved_picture(&id, &draft.saved);
                preview.set_thumbnail(images, textures, id, draft.saved.clone(), saved);
            }
            continue;
        }
        if shown.is_some() || editor.unreadable.contains(&id) || start.elapsed() > THUMBNAIL_BUDGET
        {
            continue;
        }
        match editor.library.saved(&id) {
            Some(specimen) => {
                let saved = editor.library.saved_picture(&id, &specimen);
                preview.set_thumbnail(images, textures, id, specimen, saved);
            }
            None => {
                editor.unreadable.insert(id);
            }
        }
    }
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
