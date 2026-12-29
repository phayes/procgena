//! Puts off painting a plant's textures while its settings are still changing.
use procgena_gpu::Materials;
use std::time::{Duration, Instant};

/// How long the settings of a plant have to stay the same before its textures
/// and variations are drawn.
pub const QUIET: Duration = Duration::from_millis(150);

/// New textures for a plant on screen, which wears those of its previous
/// settings until then. Drop this when the settings change again: what isn't
/// painted yet is never needed.
pub struct Repaint {
    wanted: [Option<String>; 3],
    due: Instant,
}

fn slots(materials: &mut Materials) -> [&mut Option<String>; 3] {
    [
        &mut materials.surface,
        &mut materials.leaf,
        &mut materials.secondary,
    ]
}

/// What a generated texture shows, such as `flora/bark`, without the settings
/// it is painted from. `None` for textures that aren't painted for one plant.
fn part(key: &str) -> Option<&str> {
    let json = key.strip_prefix("flora/")?.find('/')?;
    Some(&key[.."flora/".len() + json])
}

impl Repaint {
    /// Dresses the plant `grown` in the textures of `worn`, which are those of
    /// the same species with other settings, except where its own are ready.
    /// Returns what is left to paint, or `None` if nothing is.
    ///
    /// `ready` tells whether a texture can be used without painting it.
    pub fn put_off(
        grown: &mut Materials,
        worn: &Materials,
        mut ready: impl FnMut(&str) -> bool,
        now: Instant,
    ) -> Option<Self> {
        // Leaves with cut-out pictures and leaves with their own edges can't
        // wear each other's textures.
        if grown.cutoff != worn.cutoff || grown.projection != worn.projection {
            return None;
        }
        let mut worn = worn.clone();
        let mut wanted = [const { None }; 3];
        for ((own, old), wanted) in slots(grown)
            .into_iter()
            .zip(slots(&mut worn))
            .zip(&mut wanted)
        {
            let (Some(new), Some(old)) = (own.as_deref(), old.as_deref()) else {
                continue;
            };
            if part(new).is_some() && part(new) == part(old) && !ready(new) && ready(old) {
                *wanted = own.replace(old.to_owned());
            }
        }
        wanted.iter().any(Option::is_some).then_some(Self {
            wanted,
            due: now + QUIET,
        })
    }

    /// Whether the settings have stayed the same for long enough at `now`.
    pub fn is_due(&self, now: Instant) -> bool {
        now >= self.due
    }

    /// Gives the plant one more of its own textures, to be painted when it is
    /// drawn. Returns whether that was the last one.
    pub fn paint_next(&mut self, materials: &mut Materials) -> bool {
        let next = slots(materials)
            .into_iter()
            .zip(&mut self.wanted)
            .find(|(_, wanted)| wanted.is_some());
        if let Some((slot, wanted)) = next {
            *slot = wanted.take();
        }
        self.wanted.iter().all(Option::is_none)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(settings: &str) -> Materials {
        Materials {
            surface: Some(format!("flora/bark/{settings}")),
            leaf: Some(format!("flora/leaf/{settings}")),
            ..Default::default()
        }
    }

    #[test]
    fn a_changed_plant_wears_its_old_textures_until_its_settings_rest() {
        let (old, mut new) = (tree("1"), tree("2"));
        let now = Instant::now();
        let mut repaint = Repaint::put_off(&mut new, &old, |key| key.ends_with('1'), now).unwrap();
        assert_eq!(new.surface, old.surface);
        assert_eq!(new.leaf, old.leaf);
        assert!(!repaint.is_due(now + QUIET / 2));
        assert!(repaint.is_due(now + QUIET));

        // One at a time, so that another change can come between them.
        assert!(!repaint.paint_next(&mut new));
        assert_eq!(new.surface, tree("2").surface);
        assert_eq!(new.leaf, old.leaf);
        assert!(repaint.paint_next(&mut new));
        assert_eq!(new.leaf, tree("2").leaf);
    }

    #[test]
    fn another_change_keeps_the_textures_that_were_painted_last() {
        let (first, mut second, mut third) = (tree("1"), tree("2"), tree("3"));
        let ready = |key: &str| key.ends_with('1') || key == "flora/bark/2";
        let now = Instant::now();
        assert!(Repaint::put_off(&mut second, &first, ready, now).is_some());
        assert!(Repaint::put_off(&mut third, &second, ready, now).is_some());
        assert_eq!(third.surface.as_deref(), Some("flora/bark/2"));
        assert_eq!(third.leaf.as_deref(), Some("flora/leaf/1"));
    }

    #[test]
    fn textures_that_are_ready_or_of_another_kind_are_used_at_once() {
        let now = Instant::now();
        let mut new = tree("2");
        assert!(Repaint::put_off(&mut new, &tree("1"), |_| true, now).is_none());
        assert_eq!(new.surface, tree("2").surface);

        // A library texture on the old plant, and leaves of another kind.
        let mut worn = tree("1");
        worn.surface = Some("texture/silver_furrowed_bark".into());
        let old = |key: &str| !key.ends_with('2');
        assert!(Repaint::put_off(&mut new, &worn, old, now).is_some());
        assert_eq!(new.surface, tree("2").surface);
        assert_eq!(new.leaf, worn.leaf);
        let mut cutout = tree("2");
        cutout.cutoff = 0.5;
        assert!(Repaint::put_off(&mut cutout, &tree("1"), old, now).is_none());
    }
}
