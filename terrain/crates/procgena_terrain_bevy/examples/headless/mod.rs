//! Runs an example without a window, drawing no further ahead of the GPU
//! than a window would let it, and never for longer than a time limit.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use bevy::app::ScheduleRunnerPlugin;
use bevy::prelude::*;
use bevy::render::render_resource::PollType;
use bevy::render::renderer::{RenderDevice, RenderQueue};
use bevy::render::{Render, RenderApp, RenderSystems};

/// The most frames the GPU may have waiting or being drawn at once, as many
/// as Bevy allows a window by default.
const FRAMES_IN_FLIGHT: usize = 2;

/// How long after its time limit an example may take to exit by itself
/// before it is ended.
const GRACE: Duration = Duration::from_secs(10);

/// How long an example may take. Clones share one clock.
#[derive(Resource, Clone)]
pub struct TimeLimit {
    limit: Duration,
    ends: Arc<Mutex<Instant>>,
}

impl TimeLimit {
    /// A limit of `seconds`, the value of `--timeout`, or 900 seconds
    /// without one. Time starts now.
    ///
    /// # Panics
    ///
    /// If `seconds` isn't a number of seconds, zero or more.
    pub fn from_option(seconds: Option<String>) -> Self {
        let limit = seconds.map_or(Duration::from_secs(900), |s| {
            s.parse()
                .ok()
                .and_then(|s| Duration::try_from_secs_f64(s).ok())
                .expect("--timeout needs a number of seconds")
        });
        Self {
            limit,
            ends: Arc::new(Mutex::new(Instant::now() + limit)),
        }
    }

    /// The whole limit, in seconds.
    pub fn seconds(&self) -> f64 {
        self.limit.as_secs_f64()
    }

    /// Gives the example its whole limit again from now.
    #[allow(dead_code, reason = "not every example restarts its limit")]
    pub fn restart(&self) {
        *self.ends.lock().unwrap_or_else(PoisonError::into_inner) = Instant::now() + self.limit;
    }

    /// Whether the time is up.
    pub fn passed(&self) -> bool {
        Instant::now() > self.ends()
    }

    /// Ends the process with an error if it is still running 10 seconds after
    /// the limit, without saving anything more. This works even while the
    /// rest of the example waits for a GPU that has stopped responding.
    ///
    /// Call it once, before adding `DefaultPlugins`, which wait for the GPU
    /// to be set up. The example should still exit by itself once the limit
    /// has [passed](Self::passed).
    pub fn enforce(&self) {
        let limit = self.clone();
        std::thread::Builder::new()
            .name("time-limit".to_owned())
            .spawn(move || {
                // The limit may have been restarted during each sleep.
                loop {
                    let left = (limit.ends() + GRACE).saturating_duration_since(Instant::now());
                    if left.is_zero() {
                        break;
                    }
                    std::thread::sleep(left);
                }

                // Bevy's log may not be running yet.
                eprintln!(
                    "error: still running {} seconds after the time limit of {} seconds; \
                     the GPU may have stopped responding",
                    GRACE.as_secs(),
                    limit.seconds()
                );
                std::process::exit(1);
            })
            .expect("the time limit's thread starts");
    }

    /// When the time is up.
    fn ends(&self) -> Instant {
        *self.ends.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Runs the app in a loop without a window, at least `frame` apart, or as
/// fast as the CPU and GPU can draw when `frame` is zero.
///
/// The GPU never has more than two frames to draw: the next one waits until
/// the older of them is finished. Without that, frames sent faster than the
/// GPU draws them pile up, and all other work on the GPU, such as building
/// terrain, waits behind them.
///
/// A frame waits for as long as the GPU takes, so
/// [enforce](TimeLimit::enforce) a time limit as well.
///
/// Add it after `DefaultPlugins`, with `WinitPlugin` disabled.
pub struct HeadlessPlugin {
    /// The shortest time from the start of one frame to the next.
    pub frame: Duration,
}

impl Plugin for HeadlessPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(ScheduleRunnerPlugin::run_loop(self.frame));
        app.sub_app_mut(RenderApp)
            .init_resource::<FramesInFlight>()
            .add_systems(
                Render,
                (
                    wait_for_room.before(RenderSystems::Render),
                    note_frame
                        .after(RenderSystems::Render)
                        .before(RenderSystems::Cleanup),
                ),
            );
    }
}

/// The frames sent to the GPU and not known to be finished, oldest first.
#[derive(Resource, Default)]
struct FramesInFlight(VecDeque<wgpu::SubmissionIndex>);

/// Waits, for as long as it takes, until the GPU has room for another frame.
fn wait_for_room(device: Res<RenderDevice>, mut frames: ResMut<FramesInFlight>) {
    while frames.0.len() >= FRAMES_IN_FLIGHT {
        device
            .poll(PollType::Wait {
                submission_index: frames.0.front().cloned(),
                timeout: None,
            })
            .expect("a frame sent to this GPU can be waited for");
        frames.0.pop_front();
    }
}

/// Remembers the frame just sent to the GPU.
fn note_frame(queue: Res<RenderQueue>, mut frames: ResMut<FramesInFlight>) {
    // Bevy keeps the index of its own submission to itself. An empty one sent
    // straight after it finishes once the frame has. A submission that fails
    // gives no index, and leaves nothing to wait for.
    frames.0.extend(queue.submit([]));
}
