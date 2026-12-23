//! Draws the World's cover regions before neighbouring plants and stones
//! mix in patches along borders.
use super::*;
use procgena_terrain::cover_map::CoverMap;
use std::{
    collections::{HashMap, HashSet},
    thread::JoinHandle,
};

/// Map resolution in pixels along the longer axis.
const PIXELS: f64 = 1100.;

/// World and visible area requested for a map image.
#[derive(Clone)]
struct Subject {
    world: Arc<World>,
    lo: DVec2,
    size: DVec2,
}

impl Subject {
    fn shows(&self, world: &Arc<World>) -> bool {
        Arc::ptr_eq(&self.world, world)
    }

    /// Checks that the World, view origin and extent all match.
    fn is(&self, other: &Self) -> bool {
        self.shows(&other.world) && self.lo == other.lo && self.size == other.size
    }
}

/// Map colours, border visibility and selection.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Look {
    pub(super) layer: Layer,
    /// Hides region borders.
    pub(super) plain: bool,
    /// Region to highlight with a white outline, if any.
    pub(super) selected: Option<RegionKey>,
}

/// Pixel-to-region mapping and details of the visible regions.
struct Regions {
    subject: Subject,
    /// Image width and height in pixels.
    pixels: [usize; 2],
    keys: Vec<RegionKey>,
    known: HashMap<RegionKey, map::Cell>,
    /// Pin marker positions in world metres.
    pins: Vec<DVec2>,
}

impl Regions {
    fn build(subject: Subject) -> Result<Self, String> {
        let world = &subject.world;
        let graph = world.terrain().graph();
        let step = subject.size.max_element() / PIXELS;

        // Sample pixel centres at the displayed resolution. Finer bends
        // are invisible and expensive to compute when zoomed out.
        let map = CoverMap::new(graph, world.options().seed).coarser(step);
        let pixels = (subject.size / step).ceil().max(DVec2::ONE).as_uvec2();
        let mut keys = Vec::with_capacity(pixels.element_product() as usize);
        for z in 0..pixels.y {
            for x in 0..pixels.x {
                let at = DVec2::new(f64::from(x) + 0.5, f64::from(z) + 0.5);
                let owner = map.owner(subject.lo + at * step);
                keys.push(owner.map_err(|e| e.to_string())?);
            }
        }

        // Fetch Biomes for all visible regions together.
        let distinct: HashSet<_> = keys.iter().copied().collect();
        let distinct: Vec<_> = distinct.into_iter().collect();
        let ids: Vec<_> = distinct.iter().map(|key| key.id()).collect();
        let choices = world.biomes(&ids);
        let mut known = HashMap::new();
        let mut pins = Vec::new();
        for (&key, choice) in distinct.iter().zip(&choices) {
            known.insert(key, map::Cell::new(choice, graph.site(key)));

            // Put the pin on the region's pixel closest to its centre.
            if choice.pinned {
                let own = || {
                    let own = keys.iter().enumerate().filter(|&(_, &k)| k == key);
                    own.map(|(i, _)| {
                        let i = i as u32;
                        DVec2::new((i % pixels.x).into(), (i / pixels.x).into()) + 0.5
                    })
                };
                let mean = own().sum::<DVec2>() / own().count() as f64;
                let gap = |p: &DVec2| p.distance_squared(mean);
                let nearest = own().min_by(|a, b| gap(a).total_cmp(&gap(b)));
                pins.extend(nearest.map(|at| subject.lo + at * step));
            }
        }
        Ok(Self {
            pixels: pixels.to_array().map(|n| n as usize),
            keys,
            known,
            pins,
            subject,
        })
    }

    /// Returns the region key at world position `p` in metres, or `None`
    /// outside the image.
    fn region_at(&self, p: DVec2) -> Option<RegionKey> {
        let step = self.subject.size.max_element() / PIXELS;
        let at = ((p - self.subject.lo) / step).floor();
        let [width, height] = self.pixels.map(|n| n as f64);
        let within = at.cmpge(DVec2::ZERO).all() && at.x < width && at.y < height;
        within.then(|| self.keys[at.y as usize * self.pixels[0] + at.x as usize])
    }

    /// Checks whether pixel `i` belongs to `key` and a pixel two places
    /// away horizontally or vertically belongs to another region.
    fn rims(&self, i: usize, key: RegionKey) -> bool {
        let [width, height] = self.pixels.map(|n| n as isize);
        let (x, z) = (i as isize % width, i as isize / width);
        self.keys[i] == key
            && [(2, 0), (-2, 0), (0, 2), (0, -2)].iter().any(|(dx, dz)| {
                let (x, z) = (x + dx, z + dz);
                let within = (0..width).contains(&x) && (0..height).contains(&z);
                within && self.keys[(z * width + x) as usize] != key
            })
    }

    /// Renders the regions with the colours and outlines in `look`.
    fn picture(&self, look: Look) -> ColorImage {
        let Look {
            layer,
            plain,
            selected,
        } = look;
        let shades: HashMap<_, _> = self
            .known
            .iter()
            .map(|(&key, cell)| (key, map::shade(layer, cell)))
            .collect();
        let [width, _] = self.pixels;
        let colours = self.keys.iter().enumerate().map(|(i, key)| {
            let right = (i + 1) % width != 0 && self.keys[i + 1] != *key;
            let below = self.keys.get(i + width).is_some_and(|other| other != key);
            let shade = shades[key];
            if selected.is_some_and(|selected| self.rims(i, selected)) {
                Color32::WHITE
            } else if !plain && (right || below) {
                shade.lerp_to_gamma(Color32::BLACK, 0.42)
            } else {
                shade
            }
        });
        ColorImage::new(self.pixels, colours.collect())
    }
}

type Worker = JoinHandle<Result<Regions, String>>;

/// Current cover map image and pending view updates.
#[derive(Default)]
pub(super) struct Cover {
    regions: Option<Regions>,
    worker: Option<(Worker, Subject)>,
    /// Most recent view request since [`clear`], if any.
    ///
    /// [`clear`]: Self::clear
    wanted: Option<Subject>,
    error: Option<(Subject, String)>,
    /// Cached texture and the display settings used to draw it.
    drawn: Option<(TextureHandle, Look)>,
}

impl Cover {
    pub(super) fn pending(&self) -> bool {
        self.worker.is_some()
    }

    /// Accepts an image of the requested World until the exact view is
    /// available, so earlier views can fill in while the map moves.
    fn wants(&self, subject: &Subject) -> bool {
        let shown = self.regions.as_ref().map(|r| &r.subject);
        self.wanted.as_ref().is_some_and(|wanted| {
            subject.shows(&wanted.world) && !shown.is_some_and(|s| s.is(wanted))
        })
    }

    /// Call each frame to collect a completed map image or its error.
    pub(super) fn poll(&mut self, ctx: &Context) {
        if self.worker.as_ref().is_some_and(|(w, _)| w.is_finished())
            && let Some((worker, subject)) = self.worker.take()
        {
            match worker.join().expect("World map worker") {
                _ if !self.wants(&subject) => (),
                Ok(regions) => {
                    self.regions = Some(regions);
                    self.drawn = None;
                }
                Err(problem) => self.error = Some((subject, problem)),
            }
        }
        if self.worker.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(16));
        }
    }

    /// Returns the displayed region ID at `p` in world metres, or `None`
    /// if no image covers that point.
    pub(super) fn region_at(&self, p: DVec2) -> Option<RegionId> {
        let key = self.regions.as_ref()?.region_at(p)?;
        Some(key.id())
    }

    /// Returns visible pin positions in world metres.
    pub(super) fn pins(&self) -> &[DVec2] {
        self.regions.as_ref().map_or(&[], |r| &r.pins)
    }

    /// Iterates over the distinct regions in the displayed image.
    pub(super) fn cells(&self) -> impl Iterator<Item = &map::Cell> {
        self.regions.iter().flat_map(|r| r.known.values())
    }

    /// Draws the cover map in `rect` for the area starting at `lo` with
    /// extent `size` in metres. Keeps the previous image during updates.
    /// Returns true if the image shows `world`, even for an earlier view.
    pub(super) fn show(
        &mut self,
        p: &Painter,
        rect: Rect,
        world: &Arc<World>,
        [lo, size]: [DVec2; 2],
        look: Look,
    ) -> bool {
        let label = |text: &str| {
            let font = FontId::proportional(17.);
            p.text(rect.center(), Align2::CENTER_CENTER, text, font, TEXT);
        };

        // Request a new image when the World or visible area changes.
        let wanted = Subject {
            world: world.clone(),
            lo,
            size,
        };
        self.wanted = Some(wanted.clone());
        let shown = self.regions.as_ref();
        let shown = shown.is_some_and(|r| r.subject.is(&wanted));
        if let Some((_, problem)) = self.error.as_ref().filter(|(s, _)| s.is(&wanted)) {
            label(problem);
            return false;
        }
        if !shown && self.worker.is_none() {
            let subject = wanted.clone();
            let worker = std::thread::spawn(move || Regions::build(subject));
            self.worker = Some((worker, wanted));
            p.ctx().request_repaint();
        }

        // Align the image with its world coordinates in the current view.
        if let Some(regions) = &self.regions {
            if self.drawn.as_ref().is_none_or(|(_, drawn)| *drawn != look) {
                let picture = regions.picture(look);
                let texture = p
                    .ctx()
                    .load_texture("World map", picture, TextureOptions::LINEAR);
                self.drawn = Some((texture, look));
            }
            if let Some((texture, _)) = &self.drawn {
                let metres = size.x / f64::from(rect.width().max(1.));
                let step = regions.subject.size.max_element() / PIXELS;
                let [width, height] = regions.pixels.map(|n| (n as f64 * step / metres) as f32);
                let from = (regions.subject.lo - lo) / metres;
                let at = Rect::from_min_size(
                    rect.min + vec2(from.x as f32, from.y as f32),
                    vec2(width, height),
                );
                let whole = Rect::from_min_max(pos2(0., 0.), pos2(1., 1.));
                p.image(texture.id(), at, whole, Color32::WHITE);
            }
        }

        // Dim the map until an image of the requested World arrives.
        let current = self.regions.as_ref();
        let current = current.is_some_and(|r| r.subject.shows(world));
        if !current {
            p.rect_filled(rect, 0., Color32::from_black_alpha(80));
            label("Updating regions…");
        }
        current
    }

    /// Clears the displayed map, pending request and last error.
    pub(super) fn clear(&mut self) {
        self.wanted = None;
        self.regions = None;
        self.drawn = None;
        self.error = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use procgena_world::WorldRecipe;

    /// Loads built-in World `key` and applies `edit`.
    fn world(key: &str, edit: impl Fn(&mut WorldOptions)) -> Arc<World> {
        let library = crate::recipes::builtin_library();
        let biomes = BiomeRecipe::built_in(&library).unwrap();
        let mut recipe = library.resolve::<WorldRecipe>(key).unwrap();
        edit(&mut Arc::make_mut(&mut recipe).world);
        Arc::new(World::with_biomes(recipe.world.clone(), biomes).unwrap())
    }

    /// Biome colours with an outline around `selected`.
    fn look(plain: bool, selected: Option<RegionKey>) -> Look {
        Look {
            layer: Layer::Biomes,
            plain,
            selected,
        }
    }

    #[test]
    fn a_picture_shows_each_region_of_the_map_in_its_biomes_colour() {
        let (lo, size) = (DVec2::new(-4000., -2500.), DVec2::new(8000., 5000.));
        for key in ["headlands", "medium_small"] {
            let world = world(key, |_| ());
            let subject = Subject {
                world: world.clone(),
                lo,
                size,
            };
            let regions = Regions::build(subject).unwrap();
            let picture = regions.picture(look(true, None));
            assert_eq!(picture.size, regions.pixels);

            let map = CoverMap::new(world.terrain().graph(), world.options().seed);
            let [width, height] = regions.pixels;
            let step = size.x / width as f64;
            for i in (0..width * height).step_by(997) {
                let pixel = DVec2::new((i % width) as f64, (i / width) as f64) + 0.5;
                let key = map.owner(lo + pixel * step).unwrap();
                let biome = world.biome(key.id());
                assert_eq!(picture.pixels[i], colour(&biome.recipe.key));

                // A click must identify the region shown at this pixel.
                assert_eq!(regions.region_at(lo + pixel * step), Some(key));
            }
            for outside in [lo - 1., lo + size + 2. * step] {
                assert_eq!(regions.region_at(outside), None);
            }

            // Selection must leave neighbouring pixels untouched.
            let selected = map.owner(DVec2::ZERO).unwrap();
            let outlined = regions.picture(look(true, Some(selected)));
            let mut rim = 0;
            for (i, (a, b)) in picture.pixels.iter().zip(&outlined.pixels).enumerate() {
                if a != b {
                    assert_eq!((regions.keys[i], *b), (selected, Color32::WHITE));
                    rim += 1;
                }
            }
            assert!(rim > 100, "{rim}");

            // Borders should darken only part of the image.
            let lined = regions.picture(look(false, None));
            let pairs = picture.pixels.iter().zip(&lined.pixels);
            let drawn = pairs.filter(|(a, b)| a != b).count();
            assert!(drawn > width && drawn < width * height / 10, "{drawn}");
        }
    }

    #[test]
    fn a_pinned_region_is_marked_inside_itself() {
        let key = RegionKey(IVec2::new(1, -1));
        let world = world("headlands", |options| {
            options.pins.push(BiomePin::region(key.id(), "desert"));
        });
        let subject = Subject {
            world,
            lo: DVec2::splat(-6000.),
            size: DVec2::splat(12_000.),
        };
        let regions = Regions::build(subject).unwrap();
        let marked = |&&pin: &&DVec2| regions.region_at(pin) == Some(key);
        assert_eq!(regions.pins.iter().filter(marked).count(), 1);
    }

    #[test]
    fn a_wide_view_of_large_regions_shows_them_all() {
        let world = world("headlands", |options| options.regions.size = 50_000.);
        let size = DVec2::new(950_000., 600_000.);
        let subject = Subject {
            world: world.clone(),
            lo: size * -0.5,
            size,
        };
        let regions = Regions::build(subject).unwrap();

        // Check the displayed cover region at each site.
        let graph = world.terrain().graph();
        let map = CoverMap::new(graph, world.options().seed);
        let mut agreeing = 0;
        for &key in regions.known.keys() {
            let site = graph.site(key);
            if let Some(shown) = regions.region_at(site) {
                agreeing += usize::from(map.owner(site) == Ok(shown));
            }
        }
        assert!(agreeing > 200, "{agreeing} of {}", regions.known.len());
    }

    #[test]
    fn a_picture_nobody_wants_any_more_is_dropped() {
        let worlds = ["headlands", "medium_small"].map(|key| world(key, |_| ()));
        let subject = |world: usize, x: f64| Subject {
            world: worlds[world].clone(),
            lo: DVec2::new(x, 0.),
            size: DVec2::splat(4000.),
        };
        // Simulate completion of `made` while the current request is `wanted`.
        let ctx = Context::default();
        let finish = |cover: &mut Cover, made: Subject, wanted: Option<Subject>| {
            let own = made.clone();
            let worker = std::thread::spawn(move || Regions::build(own));
            while !worker.is_finished() {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            cover.worker = Some((worker, made));
            cover.wanted = wanted;
            cover.poll(&ctx);
        };
        let shown = |cover: &Cover, subject: &Subject| {
            let regions = cover.regions.as_ref();
            regions.is_some_and(|r| r.subject.is(subject))
        };

        // Allow an older view while the requested view is pending.
        let mut cover = Cover::default();
        let (first, second) = (subject(0, 0.), subject(0, 500.));
        finish(&mut cover, first.clone(), Some(second.clone()));
        assert!(shown(&cover, &first));
        finish(&mut cover, second.clone(), Some(second.clone()));
        assert!(shown(&cover, &second));

        // Reject stale views and other Worlds once the requested view arrives.
        finish(&mut cover, first, Some(second.clone()));
        assert!(shown(&cover, &second));
        finish(&mut cover, subject(1, 0.), Some(subject(0, 900.)));
        assert!(shown(&cover, &second));

        // A late result must leave a cleared map empty.
        cover.clear();
        finish(&mut cover, second, None);
        assert!(cover.regions.is_none() && !cover.pending());
    }

    #[test]
    fn a_picture_of_another_world_is_replaced() {
        let worlds = ["headlands", "medium_small"].map(|key| world(key, |_| ()));
        let ctx = Context::default();
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(400., 300.));
        let mut cover = Cover::default();
        for world in &worlds {
            let mut show = || {
                let mut current = false;
                let mut output = ctx.run_ui(RawInput::default(), |ui| {
                    cover.poll(ui.ctx());
                    let area = [DVec2::ZERO, DVec2::new(4000., 3000.)];
                    current = cover.show(ui.painter(), rect, world, area, look(false, None));
                });
                output.textures_delta.clear();
                current
            };
            assert!(!show());
            let start = std::time::Instant::now();
            while !show() {
                assert!(start.elapsed().as_secs() < 60, "no picture");
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            assert!(!cover.pending() && cover.cells().count() > 1);
        }
    }
}
