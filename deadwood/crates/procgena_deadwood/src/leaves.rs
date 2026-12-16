//! Leaf frames retained for public attachment queries.

use glam::{Quat, Vec3};

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Card {
    pub origin: Vec3,
    pub orientation: Quat,
    pub size: f32,
    /// GPU-computed retention threshold, shared by every card in the spray.
    pub keep: f32,
}
