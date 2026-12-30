//! A recipe editor with GPU previews of individual specimens.
//!
//! `procgena assets build|check|prune` makes, checks or prunes the files
//! derived from the built-in recipes instead of opening the editor.
mod assets;
mod bc7;
mod download;
mod files;
mod preview;
mod recipes;
mod regions;
mod studio;

use bevy::{prelude::*, window::WindowResizeConstraints};
use bevy_egui::EguiPlugin;

fn main() -> AppExit {
    // The asset command runs without a window.
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(ok) = assets::run(&args) {
        return if ok {
            AppExit::Success
        } else {
            AppExit::error()
        };
    }

    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: "Procgena".into(),
            // A screenshot is taken without showing the window.
            visible: !cfg!(debug_assertions) || std::env::var_os("PROCGENA_SCREENSHOT").is_none(),
            resolution: (1440, 900).into(),
            resize_constraints: WindowResizeConstraints {
                min_width: 760.,
                min_height: 540.,
                ..default()
            },
            ..default()
        }),
        close_when_requested: false,
        ..default()
    }))
    .add_plugins((
        EguiPlugin::default(),
        preview::PreviewPlugin,
        studio::StudioPlugin,
    ));
    #[cfg(debug_assertions)]
    if let Some(path) = std::env::var_os("PROCGENA_SCREENSHOT") {
        use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk};
        app.add_systems(
            Update,
            move |mut commands: Commands,
                  mut frames: Local<usize>,
                  mut started: Local<Option<std::time::Instant>>,
                  mut capture_frame: Local<Option<usize>>,
                  context: Single<Entity, With<bevy_egui::PrimaryEguiContext>>,
                  mut input: MessageWriter<bevy_egui::input::EguiInputEvent>,
                  preview: Res<preview::Preview>| {
                *frames += 1;
                // Click the window's controls, one place after another.
                if let Ok(points) = std::env::var("PROCGENA_CLICK") {
                    use bevy_egui::egui::{Event, Modifiers, PointerButton, pos2};
                    for (i, point) in points.split(';').enumerate() {
                        let Some((x, y)) = point.split_once(',') else {
                            continue;
                        };
                        let (Ok(x), Ok(y)) = (x.parse(), y.parse()) else {
                            continue;
                        };
                        let start = 20 + i * 6;
                        let mut send = |event| {
                            input.write(bevy_egui::input::EguiInputEvent {
                                context: *context,
                                event,
                            });
                        };
                        if *frames == start {
                            send(Event::PointerMoved(pos2(x, y)));
                        } else if *frames == start + 1 || *frames == start + 2 {
                            send(Event::PointerButton {
                                pos: pos2(x, y),
                                button: PointerButton::Primary,
                                pressed: *frames == start + 1,
                                modifiers: Modifiers::NONE,
                            });
                        }
                    }
                }
                if *frames == 24
                    && let Ok(point) = std::env::var("PROCGENA_PICK")
                    && let Some((x, y)) = point.split_once(',')
                    && let (Ok(x), Ok(y)) = (x.parse(), y.parse())
                {
                    preview.pick([x, y]);
                }
                // Interactive refinement can span hundreds of fast frames.
                // Bound the capture wait by elapsed time, independent of FPS.
                let elapsed = started
                    .get_or_insert_with(std::time::Instant::now)
                    .elapsed();
                let pending = (preview.main.specimen.kind == recipes::TERRAIN
                    && preview.terrain_stats().is_none())
                    || (matches!(
                        preview.main.specimen.kind,
                        recipes::BIOME | recipes::ECOTOPE
                    ) && !preview.settled());
                // Give egui time to upload newly used glyphs in the footer.
                if *frames >= 51 && capture_frame.is_none() && (!pending || elapsed.as_secs() >= 90)
                {
                    if pending {
                        warn!("Scene still refining after 90 seconds. Capturing the live preview.");
                    }
                    *capture_frame = Some(*frames + 4);
                }
                if *capture_frame == Some(*frames) {
                    commands
                        .spawn(Screenshot::primary_window())
                        .observe(save_to_disk(std::path::PathBuf::from(&path)))
                        .observe(
                            |_: On<ScreenshotCaptured>, mut exit: MessageWriter<AppExit>| {
                                exit.write(AppExit::Success);
                            },
                        );
                }
            },
        );
    }
    // On macOS the final release of a native window needs the main
    // thread. Keep it alive while Bevy waits for the last render frame,
    // including any terrain work still in flight during shutdown.
    #[cfg(target_os = "macos")]
    let _primary_window = {
        use bevy::window::{PrimaryWindow, RawHandleWrapper};
        use std::sync::{Arc, OnceLock};
        let keep = Arc::new(OnceLock::new());
        let handle = keep.clone();
        app.add_systems(
            Startup,
            move |window: Single<&RawHandleWrapper, With<PrimaryWindow>>| {
                let _ = handle.set((*window).clone());
            },
        );
        keep
    };
    app.run()
}
