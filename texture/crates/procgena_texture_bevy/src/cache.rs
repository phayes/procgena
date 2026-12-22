//! Specimens can share the images that give their surfaces colour and detail.
use crate::{AssetLibrary, Layout, TextureQueue, generate, painted_fingerprint};
use bevy::prelude::*;
use std::collections::HashMap;

/// Stores texture images so specimens can reuse them without generating them again.
///
/// Each texture name has a separate entry for each image size and layout.
/// The layout determines which surface properties the images store.
/// After a recipe edit, the cache refreshes each affected entry on its next use.
///
/// Choose `T` to group the image handles in the form your material expects.
pub struct TextureCache<T> {
    made: HashMap<(String, String, Layout), CachedTexture<T>>,
}

/// The images for one texture and a fingerprint that identifies its settings.
#[derive(Debug, Clone, PartialEq)]
pub struct CachedTexture<T> {
    /// A value computed from the texture settings by [`painted_fingerprint`].
    /// Include it in the material's cache key so an edit under the same name
    /// doesn't reuse a material with the old images.
    pub fingerprint: [u8; 8],
    /// References to the shared images, grouped for use by the material.
    pub images: T,
}

impl<T> Default for TextureCache<T> {
    fn default() -> Self {
        Self {
            made: HashMap::new(),
        }
    }
}

impl<T: Clone> TextureCache<T> {
    /// Returns the named texture at the requested size and layout using the
    /// current recipe in `library`.
    ///
    /// For a new or changed entry, [`generate`] supplies three image handles
    /// for colour, surface orientation and other surface properties. The
    /// `images` function groups these handles into a `T`.
    ///
    /// Use the same conversion for repeated requests. When the cache returns
    /// an existing entry, it skips `images` entirely.
    pub fn get(
        &mut self,
        (queue, library, server): (Option<&TextureQueue>, Option<&AssetLibrary>, &AssetServer),
        name: &str,
        size: &str,
        layout: Layout,
        images: impl FnOnce([Handle<Image>; 3]) -> T,
    ) -> CachedTexture<T> {
        let fingerprint = painted_fingerprint(library, [name]);
        let key = (name.to_owned(), size.to_owned(), layout);
        if let Some(made) = self.made.get(&key)
            && made.fingerprint == fingerprint
        {
            return made.clone();
        }

        let made = CachedTexture {
            fingerprint,
            images: images(generate(queue, library, server, name, size, layout)),
        };
        self.made.insert(key, made.clone());
        made
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BARK: &str = "silver_furrowed_bark";
    const OTHER: &str = "lichen_flecked_grey_bark";

    #[test]
    fn a_texture_is_made_again_only_once_its_own_settings_change() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>();
        crate::install(&mut app);
        let mut cache = TextureCache::default();
        let mut get = |app: &App, name: &str, size: &str, layout| {
            let world = app.world();
            let sources = (
                world.get_resource::<TextureQueue>(),
                world.get_resource::<AssetLibrary>(),
                world.resource::<AssetServer>(),
            );
            cache.get(sources, name, size, layout, |images| images)
        };
        // Simulate completed requests so the queue can't share pending images
        // and hide a failure to reuse the cached ones.
        let paint = |app: &App| {
            let queue = app.world().resource::<TextureQueue>();
            queue.paint.lock().unwrap().clear();
            queue.loading.lock().unwrap().clear();
        };

        // Repeating a request reuses the images. Changing the size or layout
        // requires separate images even when the recipe stays the same.
        let bark = get(&app, BARK, "512", Layout::Orm);
        let other = get(&app, OTHER, "512", Layout::Orm);
        paint(&app);
        assert_eq!(get(&app, BARK, "512", Layout::Orm), bark);
        assert_ne!(other.fingerprint, bark.fingerprint);
        for (size, layout) in [("1k", Layout::Orm), ("512", Layout::Orh)] {
            let apart = get(&app, BARK, size, layout);
            assert_eq!(apart.fingerprint, bark.fingerprint);
            assert_ne!(apart.images, bark.images);
        }

        // The first request after an edit refreshes the bark images. Later
        // requests reuse them, and the other bark texture stays unchanged.
        let mut library = app.world_mut().resource_mut::<AssetLibrary>();
        let mut edited = (**library).clone();
        let text = "name: Edited\ntexture:\n  pattern: bark\n  default_seed: 5\n";
        edited.add("texture", BARK, text, None).unwrap();
        library.set(edited);
        let after = get(&app, BARK, "512", Layout::Orm);
        paint(&app);
        assert_ne!(after.fingerprint, bark.fingerprint);
        assert_ne!(after.images, bark.images);
        assert_eq!(get(&app, BARK, "512", Layout::Orm), after);
        assert_eq!(get(&app, OTHER, "512", Layout::Orm), other);
    }
}
