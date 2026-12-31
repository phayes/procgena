//! Which chunks a terrain builds and draws at each chunk level, in what
//! order, and when the drawn chunks change. Plain Rust, generic over what
//! a built chunk is, so it can be tested without a renderer or real
//! ground.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use glam::DVec2;
use procgena_terrain::{ChunkKey, ChunkSelection};

/// How far around the viewers each chunk level is built, whether it is
/// drawn there or not: the ground Ecotopes place on.
///
/// A chunk is built when it is drawn, or when its nearest point is within
/// its level's radius of a viewer, measured on the ground. Levels past the
/// last radius are built only where they are drawn.
#[derive(Debug, Clone, PartialEq)]
pub struct BuildRadii {
    /// The radius in metres for each chunk level, finest first, at the
    /// default quality. Lower qualities scale them down as they scale draw
    /// distances.
    pub radii: Vec<f32>,
}

impl Default for BuildRadii {
    /// Level 0 to 150 m, 1 to 500 m, 2 to 1.5 km and 3 to 4 km.
    fn default() -> Self {
        Self {
            radii: vec![150.0, 500.0, 1500.0, 4000.0],
        }
    }
}

/// How far past its radius a built chunk stays built, as a share of the
/// radius, so a viewer moving along a radius doesn't rebuild chunks.
const RADIUS_HYSTERESIS: f64 = 0.1;

impl BuildRadii {
    /// The chunks within their level's radius × `factor` of any of
    /// `viewers` (x and z), keeping those in `previous` until they are 10%
    /// past it.
    pub(crate) fn around(
        &self,
        factor: f32,
        viewers: &[DVec2],
        previous: &BTreeSet<ChunkKey>,
    ) -> BTreeSet<ChunkKey> {
        let mut chunks = BTreeSet::new();
        for (level, &radius) in self.radii.iter().enumerate() {
            let enter = f64::from(radius * factor);
            for &v in viewers {
                chunks_near(level as u8, v, enter, previous, &mut chunks);
            }
        }
        chunks
    }
}

/// Adds to `chunks` the chunks at `level` within `radius` metres of `p`
/// (x and z), keeping those in `previous` until they are 10% past it.
pub(crate) fn chunks_near(
    level: u8,
    p: DVec2,
    radius: f64,
    previous: &BTreeSet<ChunkKey>,
    chunks: &mut BTreeSet<ChunkKey>,
) {
    let stay = radius * (1.0 + RADIUS_HYSTERESIS);
    let lo = ChunkKey::containing(p - stay, level);
    let hi = ChunkKey::containing(p + stay, level);
    for z in lo.z..=hi.z {
        for x in lo.x..=hi.x {
            let key = ChunkKey::new(x, z, level);
            let distance = key.distance_to(p);
            if distance < radius || distance < stay && previous.contains(&key) {
                chunks.insert(key);
            }
        }
    }
}

/// A built chunk, or `None` if it could not be built: it is then drawn as
/// a hole rather than holding up the chunks around it.
pub(crate) type Built<R> = Option<Arc<R>>;

/// A built chunk's ground, for heights under a point.
pub(crate) trait Ground {
    /// The ground's height under `p`, if `p` is in the chunk.
    fn height(&self, p: DVec2) -> Option<f32>;
}

/// What to change in the drawn chunks.
pub(crate) struct Swap<R> {
    /// Chunks no longer drawn, or drawn from another build.
    pub(crate) remove: Vec<ChunkKey>,
    /// Chunks to draw (replacing one in `remove` with the same key).
    pub(crate) add: Vec<(ChunkKey, Built<R>)>,
}

/// What to change in the chunks held for collision.
pub(crate) struct Held<R> {
    /// Chunks no longer held, or held from another build.
    pub(crate) removed: Vec<ChunkKey>,
    /// Chunks to hold (replacing one in `removed` with the same key).
    pub(crate) added: Vec<(ChunkKey, Arc<R>)>,
}

/// One terrain's chunks: which are wanted, built, being built and drawn.
///
/// The chunks to draw (the draw selection), the chunks within a build
/// radius and those pinned for collision are all built; see
/// [`wanted`](Self::wanted) for the order. The drawn chunks never overlap.
/// Until a chunk to draw is built, a coarser chunk holding it is drawn
/// instead: a chunk is replaced by its four children only once all four can
/// be drawn.
///
/// After a reset, the drawn chunks don't change until the new top-level
/// chunks can all be drawn, so old and new ground are never drawn side by
/// side. The old chunks held for collision stay too, until the new ones
/// beside them are built. Where ground is drawn over them, both change in
/// the same step: call [`swap`](Self::swap) and then [`hold`](Self::hold).
pub(crate) struct LevelStream<R> {
    /// Counts resets, so builds started before one can be told apart.
    pub(crate) generation: u64,
    /// The generation the drawn chunks were built in.
    drawn_generation: u64,
    /// The chunks to draw once built.
    target: BTreeSet<ChunkKey>,
    /// Every chunk holding a chunk to draw, up to the top level, without
    /// being one.
    above: HashSet<ChunkKey>,
    /// The top-level chunks holding the chunks to draw.
    roots: BTreeSet<ChunkKey>,
    /// The chunks within a build radius.
    radius: BTreeSet<ChunkKey>,
    /// The chunks collision needs, whatever is drawn, all at one level.
    pinned: BTreeSet<ChunkKey>,
    /// When each was pinned, as a count of the changes to `pinned`.
    pinned_at: HashMap<ChunkKey, u64>,
    /// How many times `pinned` has changed.
    pins: u64,
    /// Where they are needed (x and z).
    anchors: Vec<DVec2>,
    /// How many chunks have been built for collision.
    collision_builds: u64,
    /// Whether the last chunk built was for collision.
    built_for_collision: bool,
    /// The chunks held for collision now.
    held: BTreeMap<ChunkKey, Arc<R>>,
    /// Those of them built before the last reset.
    held_old: BTreeSet<ChunkKey>,
    /// Whether anything that decides the held chunks changed since they
    /// were last chosen.
    held_stale: bool,
    /// Chunks built in this generation.
    built: HashMap<ChunkKey, Built<R>>,
    /// Chunks being built, and whether each was for collision when it was
    /// started. Its anchor may have moved on since.
    reading: HashMap<ChunkKey, bool>,
    /// The chunks drawn now.
    drawn: BTreeMap<ChunkKey, Built<R>>,
    /// Whether the target or the builds changed since the drawn chunks were
    /// last chosen.
    stale: bool,
}

impl<R> Default for LevelStream<R> {
    fn default() -> Self {
        Self {
            generation: 0,
            drawn_generation: 0,
            target: BTreeSet::new(),
            above: HashSet::new(),
            roots: BTreeSet::new(),
            radius: BTreeSet::new(),
            pinned: BTreeSet::new(),
            pinned_at: HashMap::new(),
            pins: 0,
            anchors: Vec::new(),
            collision_builds: 0,
            built_for_collision: false,
            held: BTreeMap::new(),
            held_old: BTreeSet::new(),
            held_stale: false,
            built: HashMap::new(),
            reading: HashMap::new(),
            drawn: BTreeMap::new(),
            stale: false,
        }
    }
}

/// Where a chunk stands against the chunks to draw.
#[derive(Clone, Copy, PartialEq)]
enum Place {
    /// One of the chunks to draw.
    Target,
    /// Holds chunks to draw without being one.
    Above,
    /// Neither: nothing is drawn there.
    Outside,
}

/// The distance from `key` to the nearest of `points` (x and z), in metres.
fn nearest(key: ChunkKey, points: &[DVec2]) -> f64 {
    let distances = points.iter().map(|&p| key.distance_to(p));
    distances.fold(f64::INFINITY, f64::min)
}

/// `key` and the eight chunks of its level around it.
fn around(key: ChunkKey) -> impl Iterator<Item = ChunkKey> {
    (-1..=1).flat_map(move |z| (-1..=1).map(move |x| key.offset(x, z)))
}

/// `key` and every coarser chunk holding it.
fn holding(key: ChunkKey) -> impl Iterator<Item = ChunkKey> {
    std::iter::successors(Some(key), |key| key.parent())
}

/// The chunks of both lists, taken from each in turn, starting with
/// `first`. A chunk in both comes once, at its earlier turn.
fn take_turns(first: Vec<ChunkKey>, second: Vec<ChunkKey>) -> Vec<ChunkKey> {
    let mut order = Vec::with_capacity(first.len() + second.len());
    let mut taken = HashSet::new();
    let mut lists = [first.into_iter(), second.into_iter()];
    let (mut turn, mut empty) = (0, 0);
    while empty < 2 {
        match lists[turn].find(|key| taken.insert(*key)) {
            Some(key) => {
                order.push(key);
                empty = 0;
            }
            None => empty += 1,
        }
        turn = 1 - turn;
    }
    order
}

impl<R> LevelStream<R> {
    /// Starts over with new ground: builds so far are dropped, and the drawn
    /// and held chunks stay until the new ones can replace them.
    pub(crate) fn reset(&mut self) {
        self.generation += 1;
        self.built.clear();
        self.reading.clear();
        self.held_old = self.held.keys().copied().collect();
        self.stale = true;
        self.held_stale = true;
    }

    /// Wants `pinned` built for collision from now on, for things at
    /// `anchors` (x and z). They must all be at one level.
    pub(crate) fn pin(&mut self, pinned: BTreeSet<ChunkKey>, anchors: Vec<DVec2>) {
        self.anchors = anchors;
        if pinned != self.pinned {
            self.pins += 1;
            self.pinned_at.retain(|key, _| pinned.contains(key));
            for &key in &pinned {
                self.pinned_at.entry(key).or_insert(self.pins);
            }
            self.pinned = pinned;
            self.held_stale = true;
            self.stale = true;
        }
    }

    /// The chunks pinned now.
    pub(crate) fn pinned(&self) -> &BTreeSet<ChunkKey> {
        &self.pinned
    }

    /// The held chunks from before the last reset that are still pinned, in
    /// groups: chunks that touch are in the same group.
    fn old_groups(&self) -> Vec<Vec<ChunkKey>> {
        let mut left: BTreeSet<ChunkKey> =
            self.held_old.intersection(&self.pinned).copied().collect();
        let mut groups = Vec::new();
        while let Some(first) = left.pop_first() {
            let mut group = vec![first];
            let mut at = 0;
            while at < group.len() {
                let beside = around(group[at]);
                group.extend(beside.filter(|key| left.remove(key)));
                at += 1;
            }
            groups.push(group);
        }
        groups
    }

    /// Whether every chunk of `group` is built again since the last reset.
    fn is_rebuilt(&self, group: &[ChunkKey]) -> bool {
        group.iter().all(|key| self.built.contains_key(key))
    }

    /// Whether ground from before the last reset is still drawn over `key`.
    fn under_old_drawing(&self, key: ChunkKey) -> bool {
        self.drawn_generation != self.generation
            && holding(key).any(|key| self.drawn_of(key).is_some())
    }

    /// The held chunks that must keep their ground from before the last
    /// reset for now, because their group isn't built again.
    fn waiting_old(&self) -> Vec<ChunkKey> {
        let groups = self.old_groups().into_iter();
        let waiting = groups.filter(|group| !self.is_rebuilt(group));
        waiting.flatten().collect()
    }

    /// The changes that bring the chunks held for collision closer to the
    /// pinned ones, or `None` when nothing changes.
    ///
    /// After a reset, touching old chunks change together, once all of them
    /// are built again, and new chunks beside them wait for that. Where
    /// ground is drawn over them they also wait for the drawn ground to
    /// change, so call this after [`swap`](Self::swap).
    pub(crate) fn hold(&mut self) -> Option<Held<R>> {
        if !std::mem::take(&mut self.held_stale) {
            return None;
        }

        // The old chunks that must stay for now.
        let old: BTreeSet<ChunkKey> = self
            .old_groups()
            .into_iter()
            .filter(|group| {
                !self.is_rebuilt(group) || group.iter().any(|&key| self.under_old_drawing(key))
            })
            .flatten()
            .collect();

        // Every other pinned chunk that is built, unless it would lie
        // beside old ground or under it.
        let mut next: BTreeMap<ChunkKey, Arc<R>> = BTreeMap::new();
        for &key in &self.pinned {
            if old.contains(&key) {
                next.insert(key, Arc::clone(&self.held[&key]));
            } else if let Some(Some(read)) = self.built.get(&key)
                && !self.under_old_drawing(key)
                && !around(key).any(|beside| old.contains(&beside))
            {
                next.insert(key, Arc::clone(read));
            }
        }
        self.held_old = old;

        // Chunks gone or built again go; chunks new or built again come.
        let same = |other: &BTreeMap<ChunkKey, Arc<R>>, key: &ChunkKey, read: &Arc<R>| {
            other.get(key).is_some_and(|o| Arc::ptr_eq(o, read))
        };
        let removed: Vec<ChunkKey> = self
            .held
            .iter()
            .filter(|(key, read)| !same(&next, key, read))
            .map(|(&key, _)| key)
            .collect();
        let added: Vec<(ChunkKey, Arc<R>)> = next
            .iter()
            .filter(|(key, read)| !same(&self.held, key, read))
            .map(|(&key, read)| (key, Arc::clone(read)))
            .collect();
        self.held = next;
        (!removed.is_empty() || !added.is_empty()).then_some(Held { removed, added })
    }

    /// Wants `drawn` drawn and `radius` built from now on.
    pub(crate) fn retarget(&mut self, drawn: &ChunkSelection, radius: BTreeSet<ChunkKey>) {
        let target: BTreeSet<ChunkKey> = drawn.iter().map(|(key, _)| key).collect();
        let top = target.iter().map(|k| k.level).max().unwrap_or(0);
        let mut above = HashSet::new();
        let mut roots = BTreeSet::new();
        for &key in &target {
            let mut at = key;
            while at.level < top {
                at = at.parent().expect("no chunk is above the top level");
                if !target.contains(&at) {
                    above.insert(at);
                }
            }
            roots.insert(at);
        }
        self.target = target;
        self.above = above;
        self.roots = roots;
        self.radius = radius;
        self.stale = true;
    }

    /// The chunks to build that are neither built nor being built, in the
    /// order to build them. Chunks for collision take turns with the rest,
    /// and the turns carry on from the last chunk built, so neither can keep
    /// the other waiting.
    ///
    /// The chunks for collision (those pinned) are by turns the nearest to
    /// an anchor, so each anchor soon has ground under it, and the one
    /// pinned longest ago, so none waits for ever while others come and go.
    ///
    /// The rest come in this order:
    ///
    /// 1. top-level chunks holding chunks to draw that aren't all built
    ///    yet, so a cold view is drawn soon, if coarsely;
    /// 2. chunks to draw, with those holding them that are within a build
    ///    radius, coarse and near first (by distance from the nearest of
    ///    `viewers` over chunk size);
    /// 3. the other chunks within a build radius, in the same order.
    pub(crate) fn wanted(&self, viewers: &[DVec2]) -> Vec<ChunkKey> {
        // A chunk being built counts as the last one built.
        let building = self.reading.values().filter(|&&collision| collision);
        let building = building.count() as u64;
        let collision_last = match self.reading.is_empty() {
            true => self.built_for_collision,
            false => building > 0,
        };
        let collision = self.wanted_for_collision(self.collision_builds + building);
        let rest = self.wanted_for_the_rest(viewers);
        if collision_last {
            take_turns(rest, collision)
        } else {
            take_turns(collision, rest)
        }
    }

    /// The pinned chunks to build, in order, after `done` of them.
    fn wanted_for_collision(&self, done: u64) -> Vec<ChunkKey> {
        let mut missing: Vec<(u64, f64, ChunkKey)> = self
            .pinned
            .iter()
            .filter(|key| !self.built.contains_key(key) && !self.reading.contains_key(key))
            .map(|&key| (self.pinned_at[&key], nearest(key, &self.anchors), key))
            .collect();
        let keys = |chunks: &[(u64, f64, ChunkKey)]| chunks.iter().map(|c| c.2).collect();
        missing.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.2.cmp(&b.2)));
        let near = keys(&missing);
        // The sort keeps the nearest first among those pinned together.
        missing.sort_by_key(|chunk| chunk.0);
        let waiting = keys(&missing);
        if done.is_multiple_of(2) {
            take_turns(near, waiting)
        } else {
            take_turns(waiting, near)
        }
    }

    /// The other chunks to build, in order.
    fn wanted_for_the_rest(&self, viewers: &[DVec2]) -> Vec<ChunkKey> {
        let missing = |key: &ChunkKey| {
            !self.built.contains_key(key)
                && !self.reading.contains_key(key)
                && !self.pinned.contains(key)
        };

        // Top-level chunks are needed while a chunk to draw inside them
        // isn't built.
        let unbuilt_roots: HashSet<ChunkKey> = self
            .target
            .iter()
            .filter(|key| !self.built.contains_key(key))
            .map(|&key| self.root_of(key))
            .collect();
        let mut order: Vec<(u8, f64, ChunkKey)> = Vec::new();
        let rank = |key: ChunkKey| nearest(key, viewers) / key.size();
        for &key in self.roots.iter().filter(|k| unbuilt_roots.contains(k)) {
            if missing(&key) {
                order.push((1, rank(key), key));
            }
        }
        let drawing = |key: &ChunkKey| {
            self.target.contains(key) || self.above.contains(key) && self.radius.contains(key)
        };
        for &key in self.target.iter().chain(&self.radius) {
            if missing(&key) && !(unbuilt_roots.contains(&key) && self.roots.contains(&key)) {
                let class = if drawing(&key) { 2 } else { 3 };
                order.push((class, rank(key), key));
            }
        }
        order.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)).then(a.2.cmp(&b.2)));
        order.dedup_by_key(|entry| entry.2);
        order.into_iter().map(|(_, _, key)| key).collect()
    }

    /// The top-level chunk holding `key`, which must be a chunk to draw or
    /// hold one.
    fn root_of(&self, key: ChunkKey) -> ChunkKey {
        let mut at = key;
        while !self.roots.contains(&at) {
            at = at.parent().expect("every chunk to draw has a root");
        }
        at
    }

    /// How many chunks are being built.
    pub(crate) fn reading(&self) -> usize {
        self.reading.len()
    }

    /// How many of the chunks wanted (to draw, within a build radius or
    /// for collision) are built, and how many are wanted.
    pub(crate) fn builds(&self) -> (usize, usize) {
        let drawing = self.target.union(&self.radius);
        let wanted = drawing.chain(
            self.pinned
                .iter()
                .filter(|key| !self.target.contains(key) && !self.radius.contains(key)),
        );
        let (mut built, mut all) = (0, 0);
        for key in wanted {
            all += 1;
            built += usize::from(self.built.contains_key(key));
        }
        (built, all)
    }

    /// How many chunks to draw there are.
    pub(crate) fn target_len(&self) -> usize {
        self.target.len()
    }

    /// How many chunks to draw are drawn by a coarser chunk for now.
    pub(crate) fn standing_in(&self) -> usize {
        self.target
            .iter()
            .filter(|key| !self.drawn.contains_key(key))
            .count()
    }

    /// Whether the drawn chunks are the chunks to draw, every chunk within
    /// a build radius or pinned is built, and nothing is being built.
    pub(crate) fn is_settled(&self) -> bool {
        self.reading.is_empty()
            && self.drawn_generation == self.generation
            && self.drawn.len() == self.target.len()
            && self.target.iter().all(|key| self.drawn.contains_key(key))
            && self.radius.iter().all(|key| self.built.contains_key(key))
            && self.pinned.iter().all(|key| self.built.contains_key(key))
    }

    /// Marks `key` as being built.
    pub(crate) fn start(&mut self, key: ChunkKey) {
        self.reading.insert(key, self.pinned.contains(&key));
    }

    /// Marks `key` as no longer being built, its build dropped before it
    /// started. It is then wanted again.
    pub(crate) fn cancel(&mut self, key: ChunkKey) {
        self.reading.remove(&key);
    }

    /// Keeps the result of building `key` in `generation`; a result from an
    /// earlier generation is dropped.
    pub(crate) fn finish(&mut self, key: ChunkKey, generation: u64, built: Built<R>) {
        if generation != self.generation {
            return;
        }
        self.built_for_collision = self.reading.remove(&key).unwrap_or(false);
        self.collision_builds += u64::from(self.built_for_collision);
        self.built.insert(key, built);
        self.stale = true;
        self.held_stale = true;
    }

    /// Where `key` stands against the chunks to draw.
    fn place(&self, key: ChunkKey) -> Place {
        if self.target.contains(&key) {
            Place::Target
        } else if self.above.contains(&key) {
            Place::Above
        } else {
            Place::Outside
        }
    }

    /// `key`'s build, unless it can't be drawn yet: it isn't built, or it is
    /// one of `barred`.
    fn usable(&self, key: ChunkKey, barred: &HashSet<ChunkKey>) -> Option<&Built<R>> {
        self.built.get(&key).filter(|_| !barred.contains(&key))
    }

    /// Whether every part of `key` holding chunks to draw can be drawn from
    /// this generation's builds, without any of `barred`: from `key` itself,
    /// or from finer chunks.
    fn drawable(&self, key: ChunkKey, barred: &HashSet<ChunkKey>) -> bool {
        let usable = || self.usable(key, barred).is_some();
        match self.place(key) {
            Place::Outside => true,
            Place::Target => usable(),
            Place::Above => usable() || self.children_drawable(key, barred),
        }
    }

    /// Whether all four of `key`'s children can be drawn.
    fn children_drawable(&self, key: ChunkKey, barred: &HashSet<ChunkKey>) -> bool {
        key.children()
            .is_some_and(|children| children.iter().all(|&c| self.drawable(c, barred)))
    }

    /// Adds the chunks to draw for `key` to `next`: the finest that can be
    /// drawn, or the chunks drawn inside it now if it can't be drawn yet.
    /// None of `barred` is added, but what can be drawn inside one is.
    fn choose(
        &self,
        key: ChunkKey,
        barred: &HashSet<ChunkKey>,
        next: &mut BTreeMap<ChunkKey, Built<R>>,
    ) {
        match self.place(key) {
            Place::Outside => {}
            Place::Above if barred.contains(&key) || self.children_drawable(key, barred) => {
                for child in key.children().expect("a chunk above others has children") {
                    self.choose(child, barred, next);
                }
            }
            Place::Target | Place::Above => match self.usable(key, barred) {
                Some(built) => {
                    next.insert(key, built.clone());
                }
                // Keep what is drawn inside it until it can be drawn.
                None => next.extend(
                    self.drawn
                        .range(..)
                        .filter(|(k, _)| k.is_within(key))
                        .map(|(&k, b)| (k, b.clone())),
                ),
            },
        }
    }

    /// The changes that bring the drawn chunks closer to the chunks to
    /// draw. `None` when nothing changes, which it skips working out when
    /// neither the target nor the builds changed since the last call. After
    /// a reset, nothing changes until every top-level chunk can be drawn and
    /// the collision ground there can change with it. From then on, chunks
    /// over collision ground that is still old aren't drawn until it can
    /// change too. Builds no longer wanted or drawn are dropped, whether
    /// anything changes or not.
    pub(crate) fn swap(&mut self) -> Option<Swap<R>> {
        if !std::mem::take(&mut self.stale) {
            return None;
        }
        // No new ground may be drawn over collision ground that must stay
        // old.
        let old = self.waiting_old();
        let barred: HashSet<ChunkKey> = old.iter().flat_map(|&key| holding(key)).collect();
        let fresh = self.drawn_generation != self.generation;
        let ready = !fresh
            || self.roots.iter().all(|&root| self.drawable(root, &barred))
                && !old.iter().any(|&key| self.under_old_drawing(key));
        if !ready {
            self.prune();
            return None;
        }
        let mut next = BTreeMap::new();
        for &root in &self.roots {
            self.choose(root, &barred, &mut next);
        }

        // Chunks gone or drawn from another build go; chunks new or drawn
        // from another build come. After a reset every chunk is new.
        let same = |a: &Built<R>, b: &Built<R>| match (a, b) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        let remove: Vec<ChunkKey> = self
            .drawn
            .iter()
            .filter(|(key, built)| fresh || !next.get(key).is_some_and(|n| same(n, built)))
            .map(|(&key, _)| key)
            .collect();
        let add: Vec<(ChunkKey, Built<R>)> = next
            .iter()
            .filter(|(key, built)| fresh || !self.drawn.get(key).is_some_and(|d| same(d, built)))
            .map(|(&key, built)| (key, built.clone()))
            .collect();
        self.drawn = next;
        self.drawn_generation = self.generation;
        self.held_stale |= fresh;
        self.prune();

        (!remove.is_empty() || !add.is_empty()).then_some(Swap { remove, add })
    }

    /// Drops the builds that are neither wanted, drawn nor still needed as
    /// a stand-in.
    fn prune(&mut self) {
        let needed_roots: HashSet<ChunkKey> = self
            .target
            .iter()
            .filter(|key| !self.built.contains_key(key))
            .map(|&key| self.root_of(key))
            .collect();
        let (target, radius, drawn) = (&self.target, &self.radius, &self.drawn);
        let pinned = &self.pinned;
        // What is drawn from before a reset is kept by `drawn` itself.
        let drawn_now = self.drawn_generation == self.generation;
        let keep = |key: &ChunkKey| {
            target.contains(key)
                || radius.contains(key)
                || pinned.contains(key)
                || drawn_now && drawn.contains_key(key)
                || needed_roots.contains(key)
        };
        self.built.retain(|key, _| keep(key));
    }

    /// The chunks drawn now, each with its build.
    pub(crate) fn drawn(&self) -> impl Iterator<Item = (ChunkKey, &Built<R>)> + '_ {
        self.drawn.iter().map(|(&key, built)| (key, built))
    }

    /// The build drawn for `key`, if `key` is drawn and built.
    pub(crate) fn drawn_of(&self, key: ChunkKey) -> Option<&Arc<R>> {
        self.drawn.get(&key)?.as_ref()
    }

    /// Every chunk built in this generation, drawn or not.
    #[cfg(test)]
    pub(crate) fn built(&self) -> impl Iterator<Item = (ChunkKey, &Arc<R>)> + '_ {
        self.built
            .iter()
            .filter_map(|(&key, built)| Some((key, built.as_ref()?)))
    }

    /// The drawn chunks that touch `key` along a side or at a corner.
    pub(crate) fn touching(&self, key: ChunkKey) -> Vec<ChunkKey> {
        let (lo, hi) = (key.min_corner(), key.max_corner());
        self.drawn
            .keys()
            .copied()
            .filter(|&other| {
                let (a, b) = (other.min_corner(), other.max_corner());
                other != key && a.x <= hi.x && a.y <= hi.y && b.x >= lo.x && b.y >= lo.y
            })
            .collect()
    }
}

impl<R: Ground> LevelStream<R> {
    /// The drawn ground's height under `p`, if a built chunk is drawn
    /// there.
    pub(crate) fn ground_height(&self, p: DVec2) -> Option<f32> {
        let top = self.drawn.keys().map(|k| k.level).max()?;
        (0..=top).find_map(|level| self.drawn_of(ChunkKey::containing(p, level))?.height(p))
    }
}

#[cfg(test)]
mod tests {
    use glam::DVec3;
    use procgena_terrain::ChunkLevels;

    use super::*;

    /// A built chunk whose ground is flat at the height of its level, so a
    /// test can tell which chunk answered.
    struct Flat(ChunkKey);

    impl Ground for Flat {
        fn height(&self, p: DVec2) -> Option<f32> {
            let (lo, hi) = (self.0.min_corner(), self.0.max_corner());
            (p.cmpge(lo).all() && p.cmplt(hi).all()).then_some(f32::from(self.0.level))
        }
    }

    /// Chunk levels switching at 96, 192 and 384 m, drawn to 700 m.
    fn levels() -> ChunkLevels {
        ChunkLevels::new([96.0, 192.0, 384.0], 0.1, 700.0)
    }

    /// The chunks to draw around a viewer at `x`, 2 m above the ground.
    fn select(x: f64) -> ChunkSelection {
        ChunkSelection::around(&levels(), 1.0, &[DVec3::new(x, 2.0, 0.0)], None).unwrap()
    }

    /// A stream wanting the chunks around a viewer at the origin, with
    /// `radii`.
    fn stream(radii: &[f32]) -> LevelStream<Flat> {
        let mut stream = LevelStream::default();
        let radius = BuildRadii {
            radii: radii.to_vec(),
        }
        .around(1.0, &[DVec2::ZERO], &BTreeSet::new());
        stream.retarget(&select(0.0), radius);
        stream
    }

    /// Builds `key` now.
    fn build(stream: &mut LevelStream<Flat>, key: ChunkKey) {
        stream.start(key);
        let generation = stream.generation;
        stream.finish(key, generation, Some(Arc::new(Flat(key))));
    }

    /// Builds every wanted chunk, in order.
    fn build_all(stream: &mut LevelStream<Flat>) {
        for key in stream.wanted(&[DVec2::ZERO]) {
            build(stream, key);
        }
    }

    /// Whether no two drawn chunks overlap.
    fn no_overlaps(stream: &LevelStream<Flat>) -> bool {
        let drawn: Vec<ChunkKey> = stream.drawn().map(|(k, _)| k).collect();
        drawn
            .iter()
            .all(|a| drawn.iter().all(|b| a == b || !a.is_within(*b)))
    }

    #[test]
    fn radii_take_chunks_near_the_viewer_and_keep_them_a_little_past() {
        let radii = BuildRadii {
            radii: vec![100.0, 300.0],
        };
        let near = radii.around(1.0, &[DVec2::ZERO], &BTreeSet::new());
        assert!(near.iter().all(|k| k.level <= 1));
        assert!(
            near.iter()
                .all(|k| k.distance_to(DVec2::ZERO) < radii.radii[usize::from(k.level)].into())
        );
        assert!(near.contains(&ChunkKey::new(0, 0, 0)) && near.contains(&ChunkKey::new(-1, -1, 1)));

        // Half the factor takes fewer chunks.
        let low = radii.around(0.5, &[DVec2::ZERO], &BTreeSet::new());
        assert!(low.len() < near.len() && low.is_subset(&near));

        // Moving 105 m keeps a level-0 chunk now 105–110 m away, but
        // doesn't take one there afresh.
        let moved = DVec2::new(105.0, 0.0);
        let kept = radii.around(1.0, &[moved], &near);
        let fresh = radii.around(1.0, &[moved], &BTreeSet::new());
        let far = ChunkKey::new(-1, 0, 0);
        assert!((100.0..110.0).contains(&far.distance_to(moved)));
        assert!(kept.contains(&far) && !fresh.contains(&far));
    }

    #[test]
    fn a_cold_view_draws_its_top_level_first_and_then_refines() {
        let mut stream = stream(&[]);
        let wanted = stream.wanted(&[DVec2::ZERO]);
        let top = wanted[0].level;
        let roots = wanted.iter().take_while(|k| k.level == top).count();
        assert!(wanted[..roots].iter().all(|k| stream.roots.contains(k)));
        assert_eq!(roots, stream.roots.len());

        // On a first load each top-level chunk is drawn as soon as it is
        // built (after a reset, see below, they wait for each other).
        for (i, &key) in wanted[..roots].iter().enumerate() {
            build(&mut stream, key);
            let swap = stream.swap().unwrap();
            assert!(swap.remove.is_empty());
            assert_eq!(swap.add.len(), 1);
            assert_eq!(stream.drawn().count(), i + 1);
        }
        assert!(stream.drawn().all(|(k, _)| k.level == top));
        assert!(stream.standing_in() > 0);

        // Building a chunk alone changes nothing; its three siblings with it
        // replace their parent.
        let near = *stream.target.iter().find(|k| k.level == 0).unwrap();
        let siblings = near.parent().unwrap().children().unwrap();
        assert!(siblings.iter().all(|k| stream.target.contains(k)));
        let mut drawn_before: Vec<ChunkKey> = stream.drawn().map(|(k, _)| k).collect();
        build(&mut stream, siblings[0]);
        stream.swap();
        assert_eq!(
            stream.drawn().map(|(k, _)| k).collect::<Vec<_>>(),
            drawn_before
        );

        // Build the rest, refining as we go: the drawn chunks never overlap.
        for key in stream.wanted(&[DVec2::ZERO]) {
            build(&mut stream, key);
            stream.swap();
            assert!(no_overlaps(&stream));
            drawn_before = stream.drawn().map(|(k, _)| k).collect();
        }
        assert_eq!(
            drawn_before,
            stream.target.iter().copied().collect::<Vec<_>>()
        );
        assert!(stream.is_settled());
        assert_eq!(stream.standing_in(), 0);
        // Stand-in-only top-level chunks are dropped once settled.
        let built: BTreeSet<ChunkKey> = stream.built().map(|(k, _)| k).collect();
        assert_eq!(built, stream.target);
    }

    #[test]
    fn chunks_within_a_radius_are_built_after_those_drawn() {
        let mut stream = stream(&[100.0, 300.0]);
        let wanted = stream.wanted(&[DVec2::ZERO]);
        let first_radius_only = wanted
            .iter()
            .position(|k| {
                !stream.target.contains(k) && !stream.roots.contains(k) && !stream.above.contains(k)
            })
            .unwrap();
        assert!(
            wanted[first_radius_only..]
                .iter()
                .all(|k| !stream.target.contains(k))
        );
        build_all(&mut stream);
        stream.swap();
        assert!(stream.is_settled());
        // Built but not drawn: level-1 chunks within 300 m under the level-0
        // chunks drawn there.
        let hidden = stream
            .built()
            .filter(|(k, _)| !stream.drawn.contains_key(k))
            .count();
        assert!(hidden > 0);
        assert!(
            stream
                .built()
                .any(|(k, _)| k.level == 1 && !stream.drawn.contains_key(&k))
        );
    }

    #[test]
    fn a_failed_chunk_is_drawn_as_a_hole_and_holds_nothing_up() {
        let mut stream = stream(&[]);
        let wanted = stream.wanted(&[DVec2::ZERO]);
        let failed = *wanted
            .iter()
            .rev()
            .find(|k| stream.target.contains(k))
            .unwrap();
        for &key in &wanted {
            if key == failed {
                stream.start(key);
                let generation = stream.generation;
                stream.finish(key, generation, None);
            } else {
                build(&mut stream, key);
            }
        }
        stream.swap();
        assert!(stream.is_settled());
        assert!(stream.drawn.get(&failed).is_some_and(Option::is_none));
    }

    #[test]
    fn a_reset_keeps_the_old_ground_until_the_new_top_level_is_built() {
        let mut stream = stream(&[]);
        build_all(&mut stream);
        stream.swap();
        let old: Vec<ChunkKey> = stream.drawn().map(|(k, _)| k).collect();

        stream.reset();
        // An old build finishing now is dropped.
        let generation = stream.generation - 1;
        stream.finish(old[0], generation, Some(Arc::new(Flat(old[0]))));
        assert!(stream.built.is_empty());
        let wanted = stream.wanted(&[DVec2::ZERO]);
        let roots = stream.roots.len();
        for &key in &wanted[..roots - 1] {
            build(&mut stream, key);
        }
        assert!(stream.swap().is_none());
        assert_eq!(stream.drawn().map(|(k, _)| k).collect::<Vec<_>>(), old);

        // Then every old chunk goes at once.
        build(&mut stream, wanted[roots - 1]);
        let swap = stream.swap().unwrap();
        assert_eq!(swap.remove, old);
        assert_eq!(swap.add.len(), roots);
    }

    #[test]
    fn moving_on_keeps_drawn_ground_until_the_new_chunks_can_replace_it() {
        let mut stream = stream(&[]);
        build_all(&mut stream);
        stream.swap();
        assert!(stream.is_settled());

        // Move far enough that new top-level chunks come in.
        stream.retarget(&select(600.0), BTreeSet::new());
        let viewer = [DVec2::new(600.0, 0.0)];
        let wanted = stream.wanted(&viewer);
        assert!(!wanted.is_empty());
        stream.swap();
        assert!(no_overlaps(&stream));
        for key in wanted {
            build(&mut stream, key);
            stream.swap();
            assert!(no_overlaps(&stream));
        }
        assert!(stream.is_settled());
    }

    #[test]
    fn a_cancelled_build_is_wanted_again() {
        let mut stream = stream(&[]);
        let wanted = stream.wanted(&[DVec2::ZERO]);
        stream.start(wanted[0]);
        assert_eq!(stream.wanted(&[DVec2::ZERO]), wanted[1..]);
        stream.cancel(wanted[0]);
        assert_eq!(stream.wanted(&[DVec2::ZERO]), wanted);
        assert_eq!(stream.reading(), 0);
    }

    #[test]
    fn the_ground_height_is_the_drawn_chunks() {
        let mut stream = stream(&[100.0]);
        build_all(&mut stream);
        stream.swap();
        // Level 0 is drawn near the viewer, though level 0 and others are
        // built there too.
        assert_eq!(stream.ground_height(DVec2::new(5.0, 5.0)), Some(0.0));
        let far = stream
            .drawn()
            .map(|(k, _)| k)
            .max_by_key(|k| k.level)
            .unwrap();
        let inside = far.min_corner() + DVec2::splat(1.0);
        assert_eq!(stream.ground_height(inside), Some(f32::from(far.level)));
        assert_eq!(stream.ground_height(DVec2::new(1.0e6, 0.0)), None);
    }

    #[test]
    fn pinned_chunks_are_built_by_turns_and_held_whatever_is_drawn() {
        let mut stream = stream(&[]);
        let far = ChunkKey::new(100, 0, 0);
        let near = ChunkKey::new(0, 0, 0);
        let anchors = vec![DVec2::new(6401.0, 1.0), DVec2::ONE];
        let beside = far.offset(-1, 0);
        stream.pin(BTreeSet::from([near, beside, far]), anchors);
        let wanted = stream.wanted(&[DVec2::ZERO]);
        // Every other chunk is one of them, starting with the first, the
        // nearest to its anchor first.
        assert_eq!([wanted[0], wanted[2], wanted[4]], [near, far, beside]);
        assert!(
            [wanted[1], wanted[3]]
                .iter()
                .all(|k| stream.roots.contains(k))
        );
        assert_eq!(wanted.iter().filter(|&&k| k == near).count(), 1);

        // Each is held as soon as it is built, and drawing goes on.
        build(&mut stream, far);
        let held = stream.hold().unwrap();
        assert!(held.removed.is_empty());
        assert_eq!(held.added.iter().map(|a| a.0).collect::<Vec<_>>(), [far]);
        assert!(stream.hold().is_none());
        build_all(&mut stream);
        stream.swap();
        assert!(stream.is_settled());
        assert_eq!(stream.hold().unwrap().added.len(), 2);
        assert!(stream.drawn_of(far).is_none() && stream.drawn_of(near).is_some());

        // Once no longer pinned, a chunk goes, and its build with it.
        stream.pin(BTreeSet::from([near]), vec![DVec2::ONE]);
        assert_eq!(stream.hold().unwrap().removed, [beside, far]);
        stream.swap();
        assert!(!stream.built.contains_key(&far));
        assert!(stream.is_settled());
    }

    #[test]
    fn a_reset_holds_the_old_ground_until_all_the_new_is_built() {
        let mut stream = LevelStream::<Flat>::default();
        let keys = [ChunkKey::new(0, 0, 0), ChunkKey::new(1, 0, 0)];
        stream.pin(BTreeSet::from(keys), vec![DVec2::ZERO]);
        // Nothing is drawn, as on a server: collision needs no viewer.
        build_all(&mut stream);
        stream.swap();
        assert_eq!(stream.hold().unwrap().added.len(), 2);
        assert!(stream.is_settled());

        stream.reset();
        assert!(stream.hold().is_none());
        build(&mut stream, keys[0]);
        assert!(stream.hold().is_none(), "old and new ground never mix");
        // A chunk that can't be built leaves missing ground, and doesn't
        // hold up the rest.
        stream.start(keys[1]);
        let generation = stream.generation;
        stream.finish(keys[1], generation, None);
        let held = stream.hold().unwrap();
        assert_eq!(held.removed, keys);
        assert_eq!(
            held.added.iter().map(|a| a.0).collect::<Vec<_>>(),
            [keys[0]]
        );
    }

    /// Builds the chunk wanted first, as when one build finishes each
    /// frame, and returns it.
    fn build_next(stream: &mut LevelStream<Flat>) -> Option<ChunkKey> {
        let next = *stream.wanted(&[DVec2::ZERO]).first()?;
        build(stream, next);
        Some(next)
    }

    /// The level-0 chunks from `corner`, `n` along each side.
    fn block(corner: ChunkKey, n: i64) -> BTreeSet<ChunkKey> {
        (0..n)
            .flat_map(|z| (0..n).map(move |x| corner.offset(x, z)))
            .collect()
    }

    #[test]
    fn collision_and_drawing_both_make_progress() {
        // A great deal of ground to collide with, far out of view.
        let mut stream = stream(&[]);
        let far = ChunkKey::new(1000, 0, 0);
        stream.pin(block(far, 20), vec![far.min_corner()]);
        let roots = stream.roots.clone();
        for _ in 0..2 * roots.len() {
            build_next(&mut stream);
        }
        assert!(
            roots.iter().all(|key| stream.built.contains_key(key)),
            "the first picture waits for collision"
        );

        // Much is left to draw, and a small anchor still gets its ground
        // soon.
        let small = block(ChunkKey::new(-1000, 0, 0), 2);
        let both = stream.pinned.union(&small).copied().collect();
        let anchor = DVec2::new(-64_000.0 + 64.0, 64.0);
        stream.pin(both, vec![far.min_corner(), anchor]);
        for _ in 0..6 * small.len() {
            build_next(&mut stream);
        }
        assert!(small.iter().all(|key| stream.built.contains_key(key)));
        assert!(!stream.is_settled());
    }

    #[test]
    fn a_fast_anchor_after_new_ground_holds_nothing_up() {
        let mut stream = stream(&[]);
        let still = block(ChunkKey::new(-1000, 0, 0), 3);
        let still_at = DVec2::new(-64_000.0 + 96.0, 96.0);
        let around = |step: i64| ChunkKey::new(1000 + step, 0, 0);
        let pin = |stream: &mut LevelStream<Flat>, step: i64| {
            let mut pinned = still.clone();
            pinned.extend(block(around(step), 3));
            let at = around(step).min_corner() + 96.0;
            stream.pin(pinned, vec![still_at, at]);
        };
        pin(&mut stream, 0);
        build_all(&mut stream);
        stream.swap();
        stream.hold();

        // New ground, with one anchor crossing a chunk for every build.
        stream.reset();
        let old = stream.held.clone();
        let mut fast_held = false;
        for step in 1..60 {
            pin(&mut stream, step);
            build_next(&mut stream);
            stream.swap();
            stream.hold();
            let unneeded = stream
                .built
                .keys()
                .filter(|key| {
                    !stream.target.contains(key)
                        && !stream.roots.contains(key)
                        && !stream.pinned.contains(key)
                })
                .count();
            assert_eq!(unneeded, 0, "builds pile up by step {step}");
            fast_held |= stream
                .held
                .keys()
                .any(|key| key.x > 0 && !old.contains_key(key));
        }
        for key in &still {
            let held = stream.held.get(key).expect("its ground is held");
            assert!(!Arc::ptr_eq(held, &old[key]), "{key} never changed");
        }
        assert!(fast_held, "the fast one never had any new ground");
    }

    #[test]
    fn collision_never_changes_to_new_ground_before_the_drawing_over_it() {
        let mut stream = stream(&[]);
        let near = ChunkKey::new(0, 0, 0);
        stream.pin(BTreeSet::from([near]), vec![DVec2::ONE]);
        build_all(&mut stream);
        stream.swap();
        stream.hold();

        stream.reset();
        build(&mut stream, near);
        assert!(stream.swap().is_none());
        assert!(stream.hold().is_none(), "the old ground is still drawn");
    }

    #[test]
    fn an_anchor_that_moves_during_each_build_holds_nothing_up() {
        // Each chunk the fast anchor asks for is left behind before it is
        // built.
        let mut stream = stream(&[]);
        let still = block(ChunkKey::new(-1000, 0, 0), 3);
        let still_at = DVec2::new(-64_000.0 + 96.0, 96.0);
        let pin = |stream: &mut LevelStream<Flat>, step: i64| {
            let under = ChunkKey::new(1000 + 10 * step, 0, 0);
            let mut pinned = still.clone();
            pinned.insert(under);
            stream.pin(pinned, vec![still_at, under.min_corner() + 32.0]);
        };
        let roots = stream.roots.clone();
        for step in 0..4 * (roots.len() + still.len()) as i64 {
            pin(&mut stream, step);
            let key = stream.wanted(&[DVec2::ZERO])[0];
            stream.start(key);
            pin(&mut stream, step + 1);
            let generation = stream.generation;
            stream.finish(key, generation, Some(Arc::new(Flat(key))));
        }
        let missing = |keys: &BTreeSet<ChunkKey>| {
            let missing = keys.iter().filter(|key| !stream.built.contains_key(key));
            missing.count()
        };
        assert_eq!(missing(&roots), 0, "the drawing waits");
        assert_eq!(missing(&still), 0, "the still anchor waits");
    }

    #[test]
    fn new_ground_is_never_drawn_over_old_collision_as_the_camera_moves() {
        // Two touching chunks well out of view, then new ground.
        let mut stream = stream(&[]);
        let group = [ChunkKey::new(24, 0, 0), ChunkKey::new(25, 0, 0)];
        let at = group[0].max_corner();
        stream.pin(BTreeSet::from(group), vec![at]);
        build_all(&mut stream);
        stream.swap();
        stream.hold();
        stream.reset();

        // All but one of them is built, and the drawing changes meanwhile.
        let build_others = |stream: &mut LevelStream<Flat>, viewer: DVec2| {
            for key in stream.wanted(&[viewer]) {
                if key == group[1] {
                    continue;
                }
                build(stream, key);
                stream.swap();
                stream.hold();
                assert!(no_overlaps(stream));
                for old in group {
                    assert!(stream.held.contains_key(&old));
                    let over = stream.drawn().find(|(key, _)| old.is_within(*key));
                    assert!(over.is_none(), "{old} is under {:?}", over.unwrap().0);
                }
            }
        };
        build_others(&mut stream, DVec2::ZERO);
        assert_eq!(stream.drawn_generation, stream.generation);

        // The camera comes nearer, until it is over them. Everything else
        // around it is drawn.
        for x in (100..=1600).step_by(100).map(f64::from) {
            stream.retarget(&select(x), BTreeSet::new());
            build_others(&mut stream, DVec2::new(x, 0.0));
        }
        let mut left = stream
            .target
            .iter()
            .filter(|k| !stream.drawn.contains_key(k));
        assert!(left.all(|key| group.contains(key)));

        // With the last one built, both change in the same step.
        build(&mut stream, group[1]);
        let swap = stream.swap().unwrap();
        let drawn: Vec<ChunkKey> = swap.add.iter().map(|a| a.0).collect();
        let held = stream.hold().unwrap();
        let held: Vec<ChunkKey> = held.added.iter().map(|a| a.0).collect();
        assert_eq!(
            (drawn.as_slice(), held.as_slice()),
            (&group[..], &group[..])
        );
        assert!(stream.is_settled());
    }

    #[test]
    fn drawing_and_collision_change_to_new_ground_together() {
        // One chunk under the camera, and one where nothing is drawn.
        let mut stream = stream(&[]);
        let (near, far) = (ChunkKey::new(0, 0, 0), ChunkKey::new(1000, 0, 0));
        let anchors = vec![DVec2::ONE, far.min_corner()];
        stream.pin(BTreeSet::from([near, far]), anchors);
        build_all(&mut stream);
        stream.swap();
        stream.hold();

        // Whichever comes first, near changes in the step the drawing does,
        // and far as soon as it is built.
        for near_first in [true, false] {
            stream.reset();
            let mut order = stream.wanted(&[DVec2::ZERO]);
            order.sort_by_key(|key| (*key == near) != near_first);
            let mut swapped = false;
            for key in order {
                build(&mut stream, key);
                let swap = stream.swap().is_some_and(|swap| !swap.remove.is_empty());
                let first = swap && !swapped;
                swapped |= swap;
                let held = stream.hold();
                let added = |key| {
                    held.as_ref()
                        .is_some_and(|held| held.added.iter().any(|a| a.0 == key))
                };
                assert_eq!(added(near), first, "after {key}");
                assert_eq!(added(far), key == far, "after {key}");
            }
            assert!(swapped);
        }
    }

    #[test]
    fn pinned_chunks_survive_the_camera_moving_and_new_ground() {
        let mut stream = stream(&[100.0]);
        let far = ChunkKey::new(-300, 200, 0);
        let at = far.min_corner();
        stream.pin(BTreeSet::from([far]), vec![at]);
        build_all(&mut stream);
        stream.swap();
        let first = stream.hold().unwrap().added.remove(0).1;

        // The camera moves away, twice, and then there is none at all.
        for x in [600.0, -900.0] {
            stream.retarget(&select(x), BTreeSet::new());
            build_all(&mut stream);
            stream.swap();
        }
        stream.retarget(&ChunkSelection::default(), BTreeSet::new());
        stream.swap();
        assert_eq!(stream.built.len(), 1, "only the pinned build is left");
        assert!(stream.hold().is_none());
        assert!(Arc::ptr_eq(&stream.held[&far], &first));

        // New ground: the old is held until the new is built, even while
        // the camera's chunks swap.
        stream.reset();
        stream.retarget(&select(0.0), BTreeSet::new());
        for key in stream.wanted(&[DVec2::ZERO]).into_iter().skip(1) {
            build(&mut stream, key);
            stream.swap();
            assert!(stream.hold().is_none());
            assert!(Arc::ptr_eq(&stream.held[&far], &first));
        }
        build(&mut stream, far);
        let held = stream.hold().unwrap();
        assert_eq!((held.removed, held.added.len()), (vec![far], 1));
        assert!(!Arc::ptr_eq(&stream.held[&far], &first));

        // The anchor moves: its chunks follow it, not the camera.
        let next = far.offset(1, 0);
        stream.pin(BTreeSet::from([next]), vec![next.min_corner()]);
        assert_eq!(stream.wanted(&[DVec2::ZERO])[0], next);
        build(&mut stream, next);
        let held = stream.hold().unwrap();
        assert_eq!((held.removed, held.added[0].0), (vec![far], next));
    }
}
