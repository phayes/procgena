//! Colliders as grass interactors, without depending on a physics engine.
//!
//! [`PlantInteractorFromCollider`] asks for an interactor that follows a
//! collider, and a [`PlantColliderBounds`] says how big the collider is. The
//! game writes the bounds from its own collider type; this module turns them
//! into a [`PlantInteractor`] with a [`PlantInteractorFootprint`].
//!
//! Nothing here reads a physics transform. Physics engines for Bevy write
//! `Transform`/`GlobalTransform`, and the grass reads `GlobalTransform`, so
//! the bridge works with interpolation and custom physics schedules.

use bevy::app::{App, Update};
use bevy::ecs::prelude::*;
use bevy::log::warn;
use bevy::math::Vec3;
use bevy::reflect::Reflect;
use bevy::reflect::std_traits::ReflectDefault;
use bevy::transform::components::GlobalTransform;

use crate::{PlantInteractor, PlantInteractorFootprint};

/// Derive a [`PlantInteractor`] from this entity's physics collider.
///
/// Add it next to a collider; the plugin fills in a
/// [`PlantInteractorFootprint`] from the collider's size and shape, so the
/// grass is flattened under the whole body as one shape. A capsule character
/// is a disc; a vehicle, crate, wall or large creature a box whose sides push
/// the grass out while the grass under it lies the way it moves; a capsule or
/// log that falls over a strip along its length.
///
/// The size comes from a [`PlantColliderBounds`] on the same entity, which you
/// insert from your physics engine's collider. If no bounds arrive within a
/// few frames the plugin warns once, and the entity flattens nothing.
///
/// Put it on the entity that has the collider; for a body made of several
/// child colliders, put one on each child that should touch the grass.
///
/// Write the bounds again whenever the collider's shape, the body's scale or
/// whether it takes part changes: the plugin doesn't watch your physics
/// engine. Moving or turning the body needs no update.
///
/// `PlantInteractor` is a required component: adding this one adds it too.
/// While the adapter is present it owns the interactor's strength, height and
/// footprint; change this component's fields rather than editing the derived
/// ones. Removing this component leaves the last derived interactor in place,
/// so a game can switch from automatic to hand-written interaction without
/// losing its tuning. Removing only the bounds stops the interaction
/// (strength becomes 0) but leaves the last footprint until bounds return;
/// removing the entity removes both.
#[derive(Component, Debug, Clone, Copy, PartialEq, Reflect)]
#[reflect(Component, Default, Debug, PartialEq)]
#[require(PlantInteractor, PlantInteractorFootprint, PlantInteractorFit)]
pub struct PlantInteractorFromCollider {
    /// Scales the footprint around its centre. 1.0 uses the collider as it
    /// is; 1.2 makes a character's trail a little wider. Below 0 is 0, and a
    /// non-finite value is treated as 1.
    pub scale: f32,
    /// How flat the grass lies under the body, 0 (untouched) to 1 (flat).
    pub strength: f32,
    /// How high above the ground the entity's position may be and still
    /// flatten grass, in metres. `None` means any height; a flying creature
    /// wants `Some(height)`.
    pub max_height: Option<f32>,
}

impl Default for PlantInteractorFromCollider {
    fn default() -> Self {
        Self {
            scale: 1.0,
            strength: 1.0,
            max_height: None,
        }
    }
}

/// The collider a [`PlantInteractorFromCollider`] flattens grass under: its
/// bounding box along the entity's own axes, and how rounded it is.
///
/// Write it from your physics engine's collider in
/// [`PlantColliderSystems::Bounds`], or by hand with no physics engine at all:
///
/// ```
/// # use bevy::prelude::*;
/// # use procgena_plant_bevy::prelude::*;
/// # fn setup(mut commands: Commands) {
/// // A 6 × 2 × 3 m cart.
/// commands.spawn((
///     Transform::from_xyz(0.0, 1.0, 0.0),
///     PlantColliderBounds::new(Vec3::ZERO, Vec3::new(3.0, 1.0, 1.5)),
///     PlantInteractorFromCollider::default(),
/// ));
/// # }
/// ```
///
/// The sizes are what the physics engine simulates: in metres, along the
/// entity's local axes, with the entity's scale already applied. Write them
/// again after changing the scale, or the footprint keeps its old size in
/// metres. Remove this component when you remove the collider, or the body
/// goes on flattening grass.
#[derive(Component, Debug, Clone, Copy, PartialEq, Reflect)]
#[reflect(Component, Default, Debug, PartialEq)]
pub struct PlantColliderBounds {
    /// The centre of the box, from the entity's origin, in metres along its
    /// local axes.
    pub center: Vec3,
    /// Half the size of the box along each local axis, in metres.
    pub half_extents: Vec3,
    /// How rounded the collider looks from above, in metres: 0 for a box, the
    /// radius for a ball or a capsule. See
    /// [`PlantInteractorFootprint::rounding`].
    pub rounding: f32,
    /// Whether the collider pushes grass. Set it to `false` for a disabled
    /// collider, a disabled rigid body or a sensor.
    pub active: bool,
}

impl PlantColliderBounds {
    /// An active box of `half_extents` around `center`, with square corners.
    #[must_use]
    pub fn new(center: Vec3, half_extents: Vec3) -> Self {
        Self {
            center,
            half_extents,
            rounding: 0.0,
            active: true,
        }
    }
}

impl Default for PlantColliderBounds {
    fn default() -> Self {
        Self::new(Vec3::ZERO, Vec3::ZERO)
    }
}

/// The collider bridge's systems, in `Update`, in this order.
///
/// Your system that writes [`PlantColliderBounds`] belongs `.in_set(PlantColliderSystems::Bounds)`, so its bounds are
/// fitted the same frame:
///
/// ```no_run
/// # use bevy::prelude::*;
/// # use procgena_plant_bevy::prelude::*;
/// # fn my_collider_bounds() {}
/// # let mut app = App::new();
/// app.add_systems(Update, my_collider_bounds.in_set(PlantColliderSystems::Bounds));
/// ```
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum PlantColliderSystems {
    /// The game's systems write [`PlantColliderBounds`] from its colliders.
    Bounds,
    /// Every [`PlantInteractorFromCollider`] is fitted to its bounds.
    Fit,
}

/// How many frames an adapter may wait for its bounds before it is worth a
/// warning: long enough for a body spawned in `Startup` to get its collider.
const MISSING_BOUNDS_FRAMES: u8 = 3;

/// Whether bounds ever arrived for an adapter, and how long it has waited.
/// Private: it is an implementation detail of [`PlantInteractorFromCollider`].
#[derive(Component, Debug, Clone, Copy, Default, PartialEq)]
struct PlantInteractorFit {
    bounded: bool,
    frames_waiting: u8,
}

/// Adds the collider bridge.
pub(super) fn plugin(app: &mut App) {
    app.configure_sets(
        Update,
        (PlantColliderSystems::Bounds, PlantColliderSystems::Fit).chain(),
    )
    .add_systems(Update, fit_interactors.in_set(PlantColliderSystems::Fit));
}

/// Fits every adapted entity to its bounds. It runs in `Update`, before the
/// `PostUpdate` extraction, with the scale the last frame propagated; a
/// collider or scale changed during physics is seen one frame later, which
/// is fine for a footprint. Only a change of shape or scale writes anything:
/// a moving or turning body is laid on the ground at extraction.
#[expect(clippy::type_complexity, reason = "Bevy query types are verbose")]
fn fit_interactors(
    mut query: Query<(
        Entity,
        &PlantInteractorFromCollider,
        Option<&PlantColliderBounds>,
        &GlobalTransform,
        &mut PlantInteractor,
        &mut PlantInteractorFootprint,
        &mut PlantInteractorFit,
    )>,
) {
    for (entity, source, bounds, transform, mut interactor, mut footprint, mut fit) in &mut query {
        let Some(bounds) = bounds else {
            if interactor.strength != 0.0 {
                interactor.strength = 0.0;
            }
            if !fit.bounded && fit.frames_waiting < MISSING_BOUNDS_FRAMES {
                fit.frames_waiting += 1;
                if fit.frames_waiting == MISSING_BOUNDS_FRAMES {
                    warn_missing_bounds(entity);
                }
            }
            continue;
        };
        if !fit.bounded {
            fit.bounded = true;
        }

        let scale = if source.scale.is_finite() {
            source.scale.max(0.0)
        } else {
            1.0
        };
        // The bounds are in metres, scale applied; the footprint is in the
        // local space `GlobalTransform` maps to the world.
        let local = transform.scale().map(snapped);
        let fitted = PlantInteractorFootprint {
            center: unscaled(bounds.center, local),
            half_extents: unscaled(bounds.half_extents * scale, local),
            rounding: bounds.rounding * scale,
        };
        if *footprint != fitted {
            *footprint = fitted;
        }
        let strength = if bounds.active { source.strength } else { 0.0 };
        if interactor.strength != strength {
            interactor.strength = strength;
        }
        if interactor.max_height != source.max_height {
            interactor.max_height = source.max_height;
        }
    }
}

/// `scale` without the last few bits of noise. A turning body's
/// `GlobalTransform` decomposes to a scale of 0.99999994 one frame and 1 the
/// next; unsnapped, the footprint would be rewritten every frame. About 3e-5
/// of the value is kept, far below what grass can show.
fn snapped(scale: f32) -> f32 {
    if scale.is_finite() {
        f32::from_bits(scale.to_bits().wrapping_add(0x80) & !0xFF)
    } else {
        scale
    }
}

/// `value` (in metres) in the local space of a transform with `scale`. An
/// axis scaled to nothing has nothing on it.
fn unscaled(value: Vec3, scale: Vec3) -> Vec3 {
    let axis = |value: f32, scale: f32| {
        if scale == 0.0 || !scale.is_finite() {
            0.0
        } else {
            value / scale
        }
    };
    Vec3::new(
        axis(value.x, scale.x),
        axis(value.y, scale.y),
        axis(value.z, scale.z),
    )
}

/// Warns that an adapter got no bounds, and how to give it some.
fn warn_missing_bounds(entity: Entity) {
    warn!(
        "procgena_plant: {entity} has a PlantInteractorFromCollider but no collider size, so it \
         flattens nothing. Insert a PlantColliderBounds on the same entity."
    );
}

#[cfg(test)]
mod tests;
