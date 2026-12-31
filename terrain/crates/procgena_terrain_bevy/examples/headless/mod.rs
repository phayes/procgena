//! Runs an example without a window, drawing no further ahead of the GPU
//! than a window would let it.

use std::collections::VecDeque;
use std::time::Duration;

use bevy::app::ScheduleRunnerPlugin;
use bevy::prelude::*;
use bevy::render::render_resource::PollType;
use bevy::render::renderer::{RenderDevice, RenderQueue};
use bevy::render::{Render, RenderApp, RenderSystems};

/// Frames the GPU may still be drawing when the next one starts, as many as
/// Bevy allows a window by default.
const FRAMES_IN_FLIGHT: usize = 2;

/// How long one frame waits for the GPU before it carries on regardless, so
/// that a GPU that stops responding can't keep the example from reaching its
/// own time limit.
const LONGEST_WAIT: Duration = Duration::from_secs(5);

/// Runs the app in a loop without a window, at least `frame` apart, or as
/// fast as the CPU and GPU can draw when `frame` is zero.
///
/// Each frame waits until the GPU has at most two frames left to draw.
/// Without that, frames sent faster than the GPU draws them pile up, and all
/// other work on the GPU, such as building terrain, waits behind them.
///
/// Add it after `DefaultPlugins`, with `WinitPlugin` disabled.
pub struct HeadlessPlugin {
    /// The shortest time from the start of one frame to the next.
    pub frame: Duration,
}

impl Plugin for HeadlessPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(ScheduleRunnerPlugin::run_loop(self.frame));
        app.sub_app_mut(RenderApp).add_systems(
            Render,
            wait_for_gpu
                .after(RenderSystems::Render)
                .before(RenderSystems::Cleanup),
        );
    }
}

/// Waits until the GPU has finished all but the last [`FRAMES_IN_FLIGHT`]
/// frames.
fn wait_for_gpu(
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
    mut frames: Local<VecDeque<wgpu::SubmissionIndex>>,
) {
    // Bevy keeps the index of its own submission to itself. An empty one sent
    // straight after it finishes once the frame has. A submission that fails
    // gives no index, and leaves nothing to wait for.
    frames.extend(queue.submit([]));
    if frames.len() <= FRAMES_IN_FLIGHT {
        return;
    }

    // Wait for the oldest frame.
    let waited = device.poll(PollType::Wait {
        submission_index: frames.pop_front(),
        timeout: Some(LONGEST_WAIT),
    });
    if let Err(error) = waited {
        warn!("the GPU didn't finish a frame: {error}");
    }
}
