//! The perspective camera of scenes: where it stands, what it looks at, and how
//! large things appear.
use super::render::View;
use bevy::math::Vec3;
use glam::{DMat4, DVec3, Mat4, Vec2, camera::rh::proj::directx::perspective_infinite_reverse};

/// Tangent of half the angle that the camera sees across the shorter side of
/// the view, which is 45 degrees.
const LENS: f32 = std::f32::consts::SQRT_2 - 1.;
/// Nothing closer to the camera than this many metres is drawn.
const NEAR: f32 = 0.05;
/// How many metres the camera stays above the ground.
const HEADROOM: f32 = 1.5;
/// The same as a share of the distance to the focus, which counts instead close
/// up. Low enough that no view of flat ground is lifted.
const CLOSE_HEADROOM: f32 = 0.25;

/// How many metres from its focus the perspective camera stands to show something
/// `width` metres wide as large as `view` does. Views with parallel rays have no
/// camera at a distance, but show things as large as one there would.
pub fn distance(view: View, width: f32) -> f32 {
    width * view.half() / LENS
}

/// A camera on a scene. Positions are in metres from the origin of its stage.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eye {
    /// Where the camera stands.
    pub at: Vec3,
    /// The point in the middle of the picture.
    pub focus: Vec3,
    /// Metres in one stage unit.
    pub width: f32,
}

impl Eye {
    /// Looks at `focus` from the direction and distance of `view`. `width` is
    /// the size in metres of the scene that fills the picture at zoom 1.
    pub fn new(view: View, width: f32, focus: Vec3) -> Self {
        Self {
            at: focus + distance(view, width) * view.axes()[2],
            focus,
            width,
        }
    }

    /// The camera of an Ecotope, whose view pans freely.
    pub fn free(view: View) -> Self {
        let width = super::ecotope::WIDTH;
        Self::new(view, width, width * view.focus())
    }

    /// Lifts the camera out of the ground, whose height below it is `ground`.
    pub fn above(mut self, ground: f32) -> Self {
        let headroom = HEADROOM.min(CLOSE_HEADROOM * self.distance());
        self.at.y = self.at.y.max(ground + headroom);
        self
    }

    /// The distance in metres to the focus.
    pub fn distance(&self) -> f32 {
        self.at.distance(self.focus)
    }

    /// The directions to the right, up and towards the camera.
    pub fn axes(&self) -> [Vec3; 3] {
        let back = (self.at - self.focus).normalize();
        let right = Vec3::Y.cross(back).normalize();
        [right, back.cross(right), back]
    }

    /// How many pixels one metre covers, one metre in front of the camera.
    pub fn pixels(&self, size: [u32; 2]) -> f32 {
        size[0].min(size[1]).max(1) as f32 / (2. * LENS)
    }

    /// The picture's right and top edges, one metre in front of the camera.
    fn edges(&self, size: [u32; 2]) -> Vec2 {
        let size = Vec2::from(size.map(|v| v.max(1) as f32));
        LENS * size / size.min_element()
    }

    /// How much larger something can look in a corner of the picture than in the
    /// middle, at the same distance from the camera.
    pub fn stretch(&self, size: [u32; 2]) -> f32 {
        self.edges(size).extend(1.).length()
    }

    /// The least steep angle in radians at which the camera looks down anywhere
    /// in the picture. Negative above the horizon.
    pub fn lowest_pitch(&self, size: [u32; 2]) -> f32 {
        let [_, up, back] = self.axes();
        let edges = self.edges(size);
        let rise = back.y - edges.y * up.y;
        // Angles are closer to level in the corners than between them.
        let across = if rise > 0. { edges.x } else { 0. };
        (rise / Vec3::new(across, edges.y, 1.).length()).asin()
    }

    /// The matrix into the camera's own space, then the one from there into
    /// clip space. The first takes metres, with the stage's origin at `origin`.
    pub fn camera(&self, [w, h]: [u32; 2], origin: Vec3) -> (DMat4, Mat4) {
        let [at, focus] = [self.at, self.focus].map(|p| p.as_dvec3() + origin.as_dvec3());
        let view = glam::dcamera::rh::view::look_at_mat4(at, focus, DVec3::Y);
        // Stay in front of the focus, however close that is.
        let near = NEAR.min(0.1 * self.distance());
        let (w, h) = (w.max(1) as f32, h.max(1) as f32);
        let angle = 2. * (LENS * h / w.min(h)).atan();
        (view, perspective_infinite_reverse(angle, w / h, near))
    }

    /// The matrix from metres to clip space.
    pub fn clip(&self, size: [u32; 2]) -> Mat4 {
        let (view, lens) = self.camera(size, Vec3::ZERO);
        lens * view.as_mat4()
    }

    /// The matrix from stage units to clip space. The w it returns is a
    /// distance in stage units too.
    pub fn stage(&self, size: [u32; 2]) -> Mat4 {
        let clip = self.clip(size) * Mat4::from_scale(Vec3::splat(self.width));
        // Dividing everything by the same number shows the same picture.
        clip * self.width.recip()
    }

    /// The direction that a pixel looks in. `screen` is its offset from the
    /// middle, right and down, as a share of half the view's shorter side.
    pub fn ray(&self, screen: Vec2) -> Vec3 {
        let [right, up, back] = self.axes();
        (LENS * (screen.x * right - screen.y * up) - back).normalize()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eye() -> Eye {
        let view = View {
            yaw: 0.7,
            pitch: 0.5,
            zoom: 8.,
            ..Default::default()
        };
        Eye::new(view, 3000., Vec3::new(120., 40., -310.))
    }

    #[test]
    fn rays_meet_the_pixels_they_belong_to() {
        let (eye, size) = (eye(), [1600, 900]);
        for screen in [Vec2::ZERO, Vec2::new(1.2, -0.7), Vec2::new(-0.4, 0.9)] {
            let point = eye.at + 250. * eye.ray(screen);
            for clip in [
                eye.clip(size) * point.extend(1.),
                eye.stage(size) * (point / eye.width).extend(1.),
            ] {
                let at = clip.truncate() / clip.w;
                let expected = screen * Vec2::new(900. / 1600., -1.);
                assert!(
                    (at.truncate() - expected).length() < 1e-3,
                    "{at} {expected}"
                );
            }
        }
    }

    #[test]
    fn a_metre_covers_as_many_pixels_as_reported() {
        let (eye, size) = (eye(), [1600, 900]);
        let [right, ..] = eye.axes();
        let clip = eye.clip(size) * (eye.focus + right).extend(1.);
        let pixels = 0.5 * 1600. * clip.x / clip.w;
        assert!((pixels - eye.pixels(size) / eye.distance()).abs() < 1e-3 * pixels);
        assert!((clip.w - eye.distance()).abs() < 0.01);
    }

    #[test]
    fn no_pixel_looks_down_less_steeply_or_stretches_more_than_reported() {
        let ways = || (0..=40).map(|i| i as f32 / 20. - 1.);
        for (pitch, size) in [(1.05, [1600, 900]), (0.3, [900, 1600]), (0.5, [800, 800])] {
            let view = View {
                pitch,
                ..Default::default()
            };
            let eye = Eye::new(view, 3000., Vec3::ZERO);
            let [.., back] = eye.axes();
            let reach = Vec2::from(size.map(|v| v as f32)) / size[0].min(size[1]) as f32;
            let rays = ways().flat_map(|y| ways().map(move |x| Vec2::new(x, y) * reach));
            let rays: Vec<_> = rays.map(|screen| eye.ray(screen)).collect();

            let lowest = rays.iter().map(|ray| (-ray.y).asin());
            let lowest = lowest.fold(f32::INFINITY, f32::min);
            assert!((eye.lowest_pitch(size) - lowest).abs() < 1e-3, "{pitch}");
            let most = rays
                .iter()
                .map(|ray| -1. / ray.dot(back))
                .fold(0., f32::max);
            assert!((eye.stretch(size) - most).abs() < 1e-3);
        }
    }

    #[test]
    fn the_camera_stays_above_the_ground() {
        let eye = eye();
        assert_eq!(eye.above(eye.at.y - 100.), eye);
        assert_eq!(eye.above(500.).at.y, 500. + HEADROOM);
    }
}
