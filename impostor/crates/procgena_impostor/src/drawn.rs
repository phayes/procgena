//! Impostors whose first level the caller draws itself, on the GPU, for
//! objects that exist only in GPU buffers and so can't be drawn by the
//! plugin's bake cameras. Ask for one with
//! [`Impostors::request_drawn`](crate::Impostors::request_drawn); the
//! plugin then finishes, keeps and saves it as it does its own bakes.

use bevy::prelude::*;
use bevy::render::render_resource::Buffer;
use procgena_impostor_bake::BakeConfig;

use crate::key::ImpostorKey;

/// One impostor waiting for its caller to draw its first level, in
/// [`FirstLevelsToDraw`].
#[derive(Clone, Debug)]
pub struct FirstLevelToDraw {
    /// The impostor's key.
    pub key: ImpostorKey,
    /// The layout to draw: views, texels per view and samples per texel,
    /// from the key's [`BakeSettings`](crate::BakeSettings). Its
    /// `coverage` field says how the smaller levels are made, not what to
    /// draw; the views' directions follow the key's settings.
    pub config: BakeConfig,
    /// The colour texture to draw, made from
    /// [`BakeConfig::first_level_descriptors`].
    pub colour: AssetId<Image>,
    /// The normal and depth texture to draw, made from
    /// [`BakeConfig::first_level_descriptors`].
    pub detail: AssetId<Image>,
    /// The material texture to draw, made from the first of
    /// [`BakeConfig::material_descriptors`], when the key's settings ask
    /// for a material.
    pub material: Option<AssetId<Image>>,
}

/// In the render world: the impostors asked for with
/// [`Impostors::request_drawn`](crate::Impostors::request_drawn) whose
/// first level is waiting for its caller to draw it.
///
/// The caller looks up its key in a render system that runs before
/// [`RenderSystems::Cleanup`](bevy::render::RenderSystems::Cleanup), takes
/// the textures from `RenderAssets<GpuImage>` once they are there, clears
/// them to zero, and draws the first level into them as
/// `procgena_impostor_bake` describes: covered texels with alpha above 0,
/// colour not multiplied by coverage, and normals, depth and material
/// written with its `drawing` shader module. In the same submission, before
/// or after drawing, it fills a buffer with the sphere the views are framed
/// around, as `procgena_impostor_bake::Measurer` writes one. Once that
/// submission is on the queue, it calls [`drawn`](Self::drawn) with the
/// buffer. If it can't draw the impostor, it calls [`fail`](Self::fail).
#[derive(Resource, Default)]
pub struct FirstLevelsToDraw {
    /// First levels the app is waiting for, refreshed every frame.
    pub(crate) waiting: Vec<FirstLevelToDraw>,
    /// What the caller handed over for each key: the sphere's buffer, or
    /// why it couldn't draw the first level. Kept until the app stops
    /// asking for the key.
    pub(crate) handed: Vec<(ImpostorKey, Result<Buffer, String>)>,
}

impl FirstLevelsToDraw {
    /// The first level waiting to be drawn for `key`, if any.
    pub fn get(&self, key: ImpostorKey) -> Option<&FirstLevelToDraw> {
        self.waiting.iter().find(|first| first.key == key)
    }

    /// Every first level waiting to be drawn.
    pub fn iter(&self) -> impl Iterator<Item = &FirstLevelToDraw> {
        self.waiting.iter()
    }

    /// Hands over the first level of `key`, drawn by work already submitted
    /// to the render queue, with `sphere`: a buffer filled by that work
    /// with the centre's x, y and z and the radius, each an `f32`, which
    /// can be copied from. The impostor is framed around the sphere,
    /// reaching past it by the frame margin given to
    /// [`Impostors::request_drawn`](crate::Impostors::request_drawn).
    ///
    /// A sphere that is empty or not finite fails the impostor. Does
    /// nothing for a key that isn't waiting.
    pub fn drawn(&mut self, key: ImpostorKey, sphere: impl Into<Buffer>) {
        self.hand_over(key, Ok(sphere.into()));
    }

    /// Fails the impostor of `key`, because its first level can't be drawn,
    /// for `reason`. Does nothing for a key that isn't waiting.
    pub fn fail(&mut self, key: ImpostorKey, reason: impl Into<String>) {
        self.hand_over(key, Err(reason.into()));
    }

    /// Records what the caller handed over for `key`, if it is waiting.
    fn hand_over(&mut self, key: ImpostorKey, handed: Result<Buffer, String>) {
        let Some(index) = self.waiting.iter().position(|first| first.key == key) else {
            return;
        };
        self.waiting.remove(index);
        self.handed.push((key, handed));
    }
}
