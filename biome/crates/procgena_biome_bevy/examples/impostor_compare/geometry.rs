//! Where the camera stands and what it sees, worked out without a GPU: the
//! distance that gives a copy its size on screen, the square picture that
//! keeps a 1440p screen's pixel size, the chains that hold one step, and the
//! fixed list of view directions.

use bevy::math::{UVec2, Vec3};
use procgena_core::chain::{DistanceChain, Step, ViewScale};
use procgena_impostor::{BakeLayout, BakeSettings, view_direction};

/// The height in pixels of the screen the sizes refer to.
pub const SCREEN_HEIGHT: f32 = 1440.0;

/// The vertical view angle of that screen, in radians: 45 degrees.
pub const SCREEN_FOV: f32 = std::f32::consts::FRAC_PI_4;

/// How many pixels one unit of tangent covers at the middle of the screen:
/// a point `x` metres off the view axis, `d` metres ahead, lands
/// `focal_pixels() * x / d` pixels from the middle.
pub fn focal_pixels() -> f32 {
    0.5 * SCREEN_HEIGHT / (0.5 * SCREEN_FOV).tan()
}

/// How far from the camera a copy `size` metres across (its
/// [`InstancedCopy::size`](procgena_core_bevy::instanced::InstancedCopy::size))
/// must be to cover `share` of the screen's height, as the drawing chain
/// measures it.
///
/// `size` and `share` must be positive.
pub fn distance_for(size: f32, share: f32) -> f32 {
    size * ViewScale::DEFAULT.get() / share
}

/// The camera's sideways move, in metres, that shifts something `distance`
/// metres away by half a pixel on the screen.
pub fn half_pixel(distance: f32) -> f32 {
    0.5 * distance / focal_pixels()
}

/// A square picture of one copy, drawn at the screen's own pixel size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    /// Pixels along each side. Always even.
    pub pixels: u32,
    /// The picture's view angle, in radians, across and down.
    pub fov: f32,
}

/// The smallest square picture that holds a sphere of `radius` metres seen
/// from `distance` metres away (to its centre), with a small margin, at the
/// same pixels per unit of tangent as the screen ([`focal_pixels`]).
///
/// Returns `None` when the camera is inside or almost touching the sphere.
pub fn frame(distance: f32, radius: f32) -> Option<Frame> {
    // Margin around the sphere, as a share of its radius and in pixels.
    const MARGIN: f32 = 1.05;
    const BORDER: f32 = 2.0;

    let radius = radius * MARGIN;
    if distance <= radius * 1.01 {
        return None;
    }
    let tan_half = radius / (distance * distance - radius * radius).sqrt();
    let half = (focal_pixels() * tan_half + BORDER).ceil() as u32;
    let pixels = 2 * half.max(4);
    let fov = 2.0 * (0.5 * pixels as f32 / focal_pixels()).atan();
    Some(Frame { pixels, fov })
}

/// A drawing chain under which a copy is drawn at `step` at every distance
/// and [`Quality`](procgena_core::Quality) this tool can reach, with no fade
/// to another step.
///
/// Sizes on screen from 1/1000 to 100 screen heights are held, which is far
/// wider than any picture here needs: the narrow pictures of small sizes
/// make copies look up to about 25 times larger to the renderer.
pub fn forced_chain(step: Step) -> DistanceChain {
    let [lower_below, impostor_below, cull_below] = match step {
        Step::Game => [1e-5, 1e-6, 1e-7],
        Step::Lower => [1e4, 1e-5, 1e-6],
        Step::Impostor => [1e5, 1e4, 1e-6],
    };
    DistanceChain {
        lower_below,
        impostor_below,
        cull_below,
        hysteresis: 0.0,
    }
}

/// One direction the copy is looked at from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    /// Degrees above the horizon: negative looks up at the copy from below.
    pub elevation: f32,
    /// Degrees around the vertical axis, from +X towards +Z.
    pub azimuth: f32,
}

impl View {
    /// The unit direction from the copy towards the camera.
    pub fn direction(self) -> Vec3 {
        let (e, a) = (self.elevation.to_radians(), self.azimuth.to_radians());
        Vec3::new(e.cos() * a.cos(), e.sin(), e.cos() * a.sin())
    }
}

/// Every view, from a little below the horizon to nearly overhead. Their
/// azimuths step by the golden angle from an odd start, so no two share a
/// meridian. None comes within [`MIN_BAKED_CLEARANCE`] of a direction any
/// subject's impostor was baked from, seen by its copy as this tool places
/// it, so the impostor is seen between its baked views, as in a game.
/// Views 0, 7 and 11 are moved off that pattern for this reason.
pub const VIEWS: [View; 12] = {
    // The last is 84 degrees: at 79, it is 1 degree from a stone's baked
    // view.
    const ELEVATIONS: [f32; 12] = [
        8.0, -5.0, 2.0, 13.0, 19.0, 26.0, 33.0, 41.0, 50.0, 59.0, 68.0, 84.0,
    ];
    const GOLDEN: f32 = 137.507_77;
    let mut views = [View {
        elevation: 0.0,
        azimuth: 0.0,
    }; 12];
    let mut i = 0;
    while i < 12 {
        let azimuth = 17.0 + GOLDEN * i as f32;
        views[i] = View {
            elevation: ELEVATIONS[i],
            azimuth: azimuth - 360.0 * ((azimuth / 360.0) as u32 as f32),
        };
        i += 1;
    }
    // At 17 degrees, view 0 is 3 degrees from a stone's baked view; at
    // 259.6, view 7 is 3 degrees from the placed branch's and mushroom's.
    views[0].azimuth = 25.0;
    views[7].azimuth = 250.5;
    views
};

/// The least angle, in degrees, that a view should keep from every
/// direction an impostor was baked from: about a sixth of the angle
/// between neighbouring baked views, which is 23 degrees for 8 views along
/// each side and 31 for 6.
pub const MIN_BAKED_CLEARANCE: f32 = 4.0;

/// The angle in degrees between `direction` (from the copy towards the
/// camera, in the copy's own coordinates) and the nearest direction an
/// impostor baked with `settings` was baked from.
///
/// # Panics
///
/// If `settings` uses the elevations layout, which no subject does.
pub fn baked_clearance(direction: Vec3, settings: &BakeSettings) -> f32 {
    assert!(
        matches!(settings.layout, BakeLayout::Octahedral),
        "only octahedral impostors are compared"
    );
    let d = direction.normalize();
    let frames = settings.frames;
    (0..frames * frames)
        .map(|i| {
            let baked = view_direction(
                UVec2::new(i % frames, i / frames),
                frames,
                settings.coverage,
            );
            d.angle_between(baked.normalize()).to_degrees()
        })
        .fold(f32::INFINITY, f32::min)
}

#[cfg(test)]
mod tests {
    use super::*;
    use procgena_core::Quality;

    /// The pixels a span of `tan` (in tangent units) covers in `frame`.
    fn pixels_for_tan(frame: Frame, tan: f32) -> f32 {
        tan * 0.5 * frame.pixels as f32 / (0.5 * frame.fov).tan()
    }

    #[test]
    fn a_copy_at_its_distance_covers_its_share_of_the_screen() {
        for size in [0.7_f32, 3.0, 28.0] {
            for share in [0.02_f32, 0.1, 0.6] {
                let d = distance_for(size, share);
                let factor = DistanceChain::factor(size, ViewScale::DEFAULT);
                assert!((factor / d - share).abs() < share * 1e-5);
                // On a 1440-pixel, 45 degree screen, `size` metres at `d`
                // span `share` of the height, to first order.
                let pixels = focal_pixels() * size / d;
                assert!((pixels / SCREEN_HEIGHT - share).abs() < share * 1e-5);
            }
        }
        assert_eq!(distance_for(2.0, 0.1), 2.0 * distance_for(2.0, 0.2));
    }

    #[test]
    fn a_frame_keeps_the_screens_pixel_size() {
        for (distance, radius) in [(100.0_f32, 1.0_f32), (12.0, 5.0), (3.0, 1.4)] {
            let f = frame(distance, radius).unwrap();
            assert_eq!(f.pixels % 2, 0);
            let per_tan = pixels_for_tan(f, 1.0);
            assert!(
                (per_tan - focal_pixels()).abs() < focal_pixels() * 1e-4,
                "{per_tan} pixels per tangent, the screen has {}",
                focal_pixels()
            );
        }
    }

    #[test]
    fn a_frame_holds_the_whole_sphere_with_little_to_spare() {
        for share in [0.02_f32, 0.04, 0.18, 0.5, 0.6] {
            let size = 10.0;
            let d = distance_for(size, share);
            let f = frame(d, size / 2.0).unwrap();
            let tangent_edge = (0.5 * size) / (d * d - 0.25 * size * size).sqrt();
            let sphere = 2.0 * pixels_for_tan(f, tangent_edge);
            assert!(
                sphere <= f.pixels as f32,
                "{share}: {sphere} > {}",
                f.pixels
            );
            assert!(f.pixels as f32 <= sphere * 1.15 + 8.0, "{share}: too loose");
            // The sphere is about `share` of the screen's height across.
            assert!(sphere >= share * SCREEN_HEIGHT * 0.99);
        }
    }

    #[test]
    fn no_frame_from_inside_the_sphere() {
        assert_eq!(frame(1.0, 2.0), None);
        assert_eq!(frame(1.0, 1.0), None);
    }

    #[test]
    fn half_a_pixel_moves_the_picture_by_half_a_pixel() {
        for d in [3.0_f32, 50.0, 2000.0] {
            let pixels = focal_pixels() * half_pixel(d) / d;
            assert!((pixels - 0.5).abs() < 1e-5);
        }
    }

    #[test]
    fn forced_chains_are_valid_and_hold_their_step() {
        for step in Step::ALL {
            let chain = forced_chain(step);
            chain.validate().unwrap();
            for quality in Quality::ALL {
                for share in [1e-3_f32, 0.01, 0.1, 1.0, 10.0, 100.0] {
                    let factor = 1.0;
                    let distance = factor / share;
                    assert_eq!(
                        chain.step_at(distance, factor, quality),
                        Some(step),
                        "{step:?} at {share} of the screen, {quality:?}"
                    );
                    // Each band edge is far from this distance, so no fade
                    // can reach it either.
                    for range in chain.ranges(factor, quality) {
                        for edge in [range.fade_in.end, range.fade_out.start] {
                            assert!(
                                edge == 0.0 || !(distance / 10.0..distance * 10.0).contains(&edge)
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn views_go_from_below_the_horizon_to_nearly_overhead() {
        let elevations: Vec<f32> = VIEWS.iter().map(|v| v.elevation).collect();
        assert!(elevations.iter().any(|&e| e < 0.0));
        assert!(elevations.iter().all(|&e| (-10.0..=85.0).contains(&e)));
        assert!(elevations.iter().any(|&e| e > 75.0));
        for (i, a) in VIEWS.iter().enumerate() {
            assert!((0.0..360.0).contains(&a.azimuth));
            assert!((a.direction().length() - 1.0).abs() < 1e-5);
            assert!((a.direction().y - a.elevation.to_radians().sin()).abs() < 1e-5);
            for b in &VIEWS[i + 1..] {
                assert!(a.direction().angle_between(b.direction()) > 5f32.to_radians());
            }
        }
    }
}
