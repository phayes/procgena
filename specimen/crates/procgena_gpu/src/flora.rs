//! Native growth on the device. Only a fixed-size recipe crosses the bus.
//! Capacities bound allocation; the compute passes own the live draw count.
use super::{Bounds, GpuMesh, Materials, Specimen, Sprigs, Vertex};
use procgena_flora::{FloraOptions, FloraRecipe, GameLevel, Settings, growth_settings};
use procgena_texture::TextureOptions;
use std::{
    collections::HashMap,
    sync::{Mutex, OnceLock},
};
use wgpu::{util::DeviceExt, *};

mod cuts;
mod models;
mod plans;
mod plants;
mod scrub;
mod shrub_flowers;
mod sprigs;
mod tree_ferns;
mod twiglets;
mod woody;

pub(crate) use models::ModelKey;
#[cfg(test)]
pub(crate) use models::{UNREAD, entries as model_entries};
#[cfg(test)]
pub(crate) use sprigs::SHOOT_KINDS;
#[cfg(test)]
pub(crate) use sprigs::forecast;
pub(crate) use sprigs::joins_leaflets;

pub(crate) const SOURCE: &str = include_str!(concat!(env!("OUT_DIR"), "/flora.wgsl"));
pub(crate) const BOTANICAL: &str = include_str!(concat!(env!("OUT_DIR"), "/flora_plants.wgsl"));
pub(crate) const AXIS_BYTES: u64 = 145 * 16 + 13 * 16;

// The table covers grid sizes 0 through 144. One extra entry keeps
// the next setting on a 16-byte boundary.
const GRID_SIZES: u32 = 146;
// Number of 32-bit words before the grid table in a request.
const GRID_WORD: usize = 124;

// Scale the counts around and along a limb using double precision.
// Rounding on the GPU can add or drop a side or segment near a half step.
fn grid_counts(ring_res: f64, curve_res: f64, size: u32) -> [u32; 2] {
    [ring_res, curve_res].map(|resolution| (f64::from(size) * resolution).round() as u32)
}

fn check_maps(o: &FloraOptions, bark: Option<&TextureOptions>, limit: u32) -> Result<(), String> {
    for (name, foliage) in [("bark", false), ("foliage", true)] {
        let n = crate::flora_maps::size(o, bark, foliage);
        if n < 8 || !n.is_power_of_two() || n > limit {
            return Err(format!(
                "Invalid flora {name} map size {n}. Expected a power of two from 8 to {limit}."
            ));
        }
    }
    Ok(())
}

struct Request {
    p: Settings,
    level: GameLevel,
    factor: f64,
    axes: u32,
    stride: u32,
    extra: u32,
    fern: bool,
    plant: bool,
    // Set for a field plant that is drawn as a mesh from its plan. Its cards need none.
    plan: Option<plans::Packed>,
    sprigs: Option<sprigs::Kind>,
    // Lower fern cards sample the same atlas as the full specimen.
    patch_atlas: bool,
    // The new shoots of a plant that is cut, and the most twigs that break out behind the
    // clipped ends of one that is pruned. Their limbs come last, those twigs first.
    regrowth: cuts::Regrowth,
    back_buds: u32,
}
impl Request {
    fn new(o: &FloraOptions, lower: bool) -> Result<Self, String> {
        let level = o.level(lower);
        let mut recipe = o.validated_recipe()?.on_its_day();
        if level != GameLevel::Full {
            recipe.detail = "balanced".into();
        }
        let recipe = recipe.with_modelled_card();
        let plant = plants::supports(&recipe);
        let fern = plant || !recipe.planes.is_empty();
        let mut p = growth_settings(&recipe);
        p.recipe.branches = woody::limbs(&p);
        // Shrubs can flower and fruit while they are bare.
        if p.bush && p.season.as_ref().is_some_and(|season| season.leaves == 0.) {
            p.recipe.density = 0.;
        }
        // Whether the plant has leaves, or flowers or fruits on its day while it is bare.
        let maps = |p| {
            crate::flora_maps::bloom(p).is_some()
                || crate::flora_maps::harvest(p).is_some()
                || crate::flora_maps::shrub_heads(p).is_some()
        };
        let leafy = p.density > 0. || (p.season.is_some() && maps(&p));
        // New shoots after a cut keep their shape while they are bare.
        let kind = recipe.uses_sprigs().then(|| sprigs::Kind::of(&p));
        if fern {
            p.recipe = recipe;
        }
        let extra = (p.shoots as f64 * p.buds).ceil() as u32;
        let stride = if fern { 0 } else { woody::stride(&p, extra) };
        // A measured plant has no cards, so it is a mesh at every level of detail.
        let plan = plant.then(|| plans::pack(&p)).flatten();
        let plan = plan.filter(|plan| p.close || plan.measured);
        let (regrowth, back_buds) = if fern || plant {
            Default::default()
        } else {
            (
                cuts::Regrowth::of(&p, kind),
                cuts::back_buds(&p, kind, stride, extra),
            )
        };
        let axes = if let Some(plan) = &plan {
            plan.limbs
        } else if plant {
            plants::axes(&p)
        } else if fern {
            let abundance = match p.variant.as_str() {
                "lush" => 1.32,
                "sparse" => 0.55,
                _ => 1.,
            };
            if p.close {
                ((p.density * 21. * abundance + 1e-5).round() as u32).max(1)
            } else {
                4
            }
        } else {
            // Everything around the stems of a tree fern but its living fronds comes last.
            let parts = tree_ferns::Parts::of(&p).map_or(0, tree_ferns::Parts::axes);
            10 + woody::basal(&p)
                + p.branches as u32 * stride
                + tree_ferns::stems(&p) * parts
                + back_buds
                + regrowth.axes()
        };
        let factor = match level {
            GameLevel::Full => 1.,
            GameLevel::Game => 0.12,
            GameLevel::Mobile => 0.028,
        };
        let mut request = Self {
            p,
            level,
            factor,
            axes,
            stride,
            extra,
            fern,
            plant,
            plan,
            sprigs: None,
            patch_atlas: fern && o.recipe.detail == "closeup",
            regrowth,
            back_buds,
        };

        // Some plants have room for leaves while they are bare, such as the dead fronds of a
        // tree fern. Sprigs would have nothing to model on the others.
        request.sprigs = kind.filter(|_| leafy || request.cards() > 0);
        Ok(request)
    }

    // Match Settings in flora_common.wesl. Vectors begin at a 16-byte boundary.
    fn words(&self) -> Vec<u32> {
        let p = &self.p;
        let arrangement = match p.arrangement.as_str() {
            "alternate" => 1,
            "opposite" => 2,
            "whorled" => 3,
            "spiral" => 4,
            _ => 0,
        };
        let mut data = vec![
            p.seed,
            p.branches as u32,
            p.forks as u32,
            p.shoots as u32,
            self.axes,
            self.stride,
            self.level as u32,
            (p.close || self.patch_atlas) as u32,
            p.bush as u32,
            p.fir as u32,
            p.conifer() as u32,
            p.native_fir() as u32,
            p.narrow as u32,
            (p.habit == "windswept") as u32,
            (p.shape == "bloom") as u32,
            (p.organ == "native") as u32,
            (p.organ == "none") as u32,
            (p.variant == "sparse") as u32,
            arrangement,
            p.whorl_size as u32,
            (p.bark_type == "ringed") as u32,
            matches!(p.bark_type.as_str(), "paper" | "ringed") as u32,
            self.fern as u32 + self.plant as u32,
            self.extra,
        ];
        let bits = |v: f64| (v as f32).to_bits();
        data.extend(
            [
                p.height,
                p.radius,
                // Cards are as wide as the plants on them.
                if self.plant && self.plan.is_none() {
                    p.spread * procgena_flora::plan::reach(&p.species)
                } else {
                    p.spread
                },
                p.lean,
                p.flare,
                p.bend,
                p.twist,
                p.lift,
                p.trunk_noise,
                p.trunk_noise_scale,
                p.trunk_smooth,
                p.tip_radius,
                p.droop,
                p.start,
                p.irregularity,
                p.density,
                p.width(),
                p.leaf_spacing,
                p.leaf_size,
                p.spacing,
                p.shoot_length,
                p.variation,
                p.leaf_fold,
                p.leaf_cup,
                p.leaf_twist,
                p.leaf_curl,
                p.lateral,
                p.buds,
            ]
            .map(bits),
        );
        data.extend(
            [
                p.bark_scale,
                p.twig_smooth,
                p.bark_transition,
                p.weathering,
                self.factor,
            ]
            .map(bits),
        );
        data.extend(self.sprigs.map_or([0; 3], |kind| {
            let detail = sprigs::Detail::of(self, kind);
            [kind as u32, detail.pinnule_rows, detail.organs]
        }));
        for colour in [p.leaf_colour, p.tip_colour, p.young] {
            data.extend(colour.extend(0.).to_array().map(bits));
        }
        // The scalar after young occupies the fourth lane of that vector.
        data.pop();
        data.extend(
            [
                p.surface_roots,
                p.groove_scale,
                p.groove_depth,
                p.grain_lean,
                p.scars,
            ]
            .map(bits),
        );
        data.extend([
            (p.bark_type == "scaly") as u32,
            bits(p.frond_width),
            bits(p.frond_arch),
            bits(p.unfurl),
            match p.variant.as_str() {
                "sparse" => 1,
                "lush" => 2,
                "dry" => 3,
                "unfurling" => 4,
                _ => 0,
            },
            u32::from(p.tip_radius > 0.027),
            u32::from(p.grounded()),
            match p.planes.as_str() {
                "hash" => 4,
                "flat" => 1,
                "cross" => 2,
                _ => 3,
            },
        ]);
        // A one-ulp change at a half-integer spray count would advance all
        // subsequent draws. Supply both halves of the three density scales.
        let base = self.density();
        for value in [
            base,
            base * if p.variant == "sparse" {
                0.43 * 1.26
            } else {
                1.26
            },
            base * 0.97,
        ] {
            let hi = value as f32;
            data.extend([hi.to_bits(), bits(value - f64::from(hi))]);
        }
        // The plant block starts on a vec4 boundary.
        data.resize(92, 0);
        data.extend(if self.plant {
            plants::words(p)
        } else {
            [0; 32]
        });
        debug_assert_eq!(data.len(), GRID_WORD);
        data.extend((0..GRID_SIZES).flat_map(|n| grid_counts(p.ring_res, p.curve_res, n)));
        woody::pack(p, &mut data);
        data.push(
            self.sprigs
                .map_or(0, |kind| sprigs::Detail::of(self, kind).twiglet_rows),
        );
        data.push(bits(
            crate::flora_maps::bloom(p).map_or(0., |bloom| bloom.leafless()),
        ));
        data.push(bits(
            self.sprigs
                .map_or(1., |kind| sprigs::Detail::of(self, kind).leaves),
        ));
        data.extend(cuts::words(self));
        data.resize(data.len().next_multiple_of(4), 0);
        data
    }

    fn density(&self) -> f64 {
        let p = &self.p;
        if self.fern {
            return 0.;
        }
        woody::density(p)
    }

    fn vertices(&self) -> [u32; 2] {
        let p = &self.p;
        if let Some(plan) = &self.plan {
            // A plant of density 0 has no vertices, but still a buffer for them.
            return [
                0,
                u32::try_from(plan.space.vertices)
                    .unwrap_or(u32::MAX)
                    .max(3),
            ];
        }
        if self.plant {
            return [0, plants::vertices(p, self.level, self.axes)];
        }
        if self.fern {
            return [
                0,
                if p.close {
                    // One stem, a curled tip, and at most 33 pinna pairs.
                    self.axes
                        .saturating_mul((28 * 5 + 38 * 6 + 66 * 10 * 2) * 6)
                } else {
                    4 * 6
                },
            ];
        }
        let (wood, cards, _) = self.wood_and_cards();
        // Exclude leaves from the main mesh when the sprig buffers already hold them.
        let leaves = if self.sprigs.is_some() { 0 } else { cards };
        let branches = p.branches as u64;
        let pleated = p.host["settings"]["shape"] == "pleated" && p.shape == "pleated";
        let foliage = if pleated && self.sprigs.is_none() {
            let (ribs, rows) = match (self.level, p.close) {
                (GameLevel::Full, true) => (96, 8),
                (GameLevel::Full, false) => (48, 5),
                (GameLevel::Game, _) => (16, 3),
                (GameLevel::Mobile, _) => (8, 2),
            };
            branches * ribs * rows * 6
        } else if self.level == GameLevel::Full {
            leaves
                * if p.uses_card() {
                    6
                } else if p.close {
                    24
                } else {
                    12
                }
        } else {
            ((leaves as f64 * 1.3 * self.factor.powf(0.65)).ceil() as u64 + 32) * 6
        };
        [wood, foliage].map(|v| u32::try_from(v).unwrap_or(u32::MAX))
    }

    // Whether any leaves, flowers or fruit are flat pictures instead of shaped parts.
    fn shows_cards(&self) -> bool {
        if self.plant {
            self.plan.is_none() && plants::on_cards(&self.p)
        } else if self.fern {
            !self.p.close
        } else {
            self.sprigs.is_none() && self.cards() > 0
        }
    }

    // The most leaf, flower and fruit cards that a tree or shrub can grow at full
    // detail. Not for ferns and other small plants.
    fn cards(&self) -> u64 {
        self.wood_and_cards().1
    }

    // The `cards` of the same plant if it were not pruned, but for the few on the leader of a
    // pointed tree.
    fn unpruned_cards(&self) -> u64 {
        self.wood_and_cards().2
    }

    // The most vertices that the wood of a tree or shrub needs, its `cards` and its
    // `unpruned_cards`.
    fn wood_and_cards(&self) -> (u64, u64, u64) {
        let p = &self.p;
        let grid = |level: usize, rows: u64, cols: u64, extra: u64| {
            // A leafy shoot's sprig brings its own twig.
            let modelled = self.sprigs == Some(sprigs::Kind::Shoots);
            if level == 3 && (self.level == GameLevel::Mobile || modelled) {
                return 0;
            }
            let step = self.factor.sqrt();
            let rows = ((rows as f64 * p.curve_res).round() as u64).max(2) + extra;
            let cols = ((cols as f64 * p.ring_res).round() as u64).max(3);
            let h = ((rows as f64 * step).round() as u64)
                .max([9, 3, 1, 1][level])
                .min(rows);
            let w = ((cols as f64 * step).round() as u64)
                .max([8, 5, 3, 3][level])
                .min(cols);
            let capped = p.tip_radius > 0.027 || cuts::is_cut(p);
            h * w * 6 + if capped { 3 * w } else { 0 }
        };
        let (rows, cols) = match (p.bush, p.close) {
            (true, true) => (16, 28),
            (true, false) => (8, 16),
            (false, true) => (144, 104),
            (false, false) => (72, 64),
        };
        // Thick main limbs and branches have at least this many sides.
        let least_sides = if p.close { [32, 16] } else { [16, 0] };
        // Surface roots use fixed grids, independent of ring and path resolution.
        let roots = if !p.grounded() {
            // One root is at most this many sides thick, see `least_sides` in the shader.
            let anchors = if woody::cane(p) {
                0
            } else if p.palm {
                5
            } else {
                9
            };
            anchors * grid(1, 8, least_sides[0].max(10), 0)
        } else if p.surface_roots > 0. {
            let (h, w) = match (self.level, p.close) {
                (GameLevel::Full, true) => (24, 16),
                (GameLevel::Full, false) => (16, 12),
                _ => (6, 4),
            };
            (9 * h * w + 5 * 8 * 8) * 6
        } else {
            9 * if p.close { 12 } else { 8 } * 10 * 6
        };
        let branches = p.branches as u64;
        let forks = p.forks as u64;
        let sprays = p.shoots as u64 + u64::from(self.extra);
        let blades = |multiplier: f64| (1.25 * self.density() * multiplier + 0.0001).round() as u64;
        let shoots = |rows, cols| grid(3, rows, cols, 0);
        let branch = |rows, cols: u64| grid(2, rows, cols.max(least_sides[1]), 0);
        let main = |rows, cols: u64| grid(1, rows, cols.max(least_sides[0]), 5);
        let rosette = u64::from(woody::rosette(p));
        let fracture = main(8, 10) + 4 * branch(3, 4);
        // Each alternative covers one main limb, including all of its
        // possible shoots. Sparse axes and unopened buds reserve no draws.
        let (per_limb, blades_per_limb) = if p.palm {
            (main(22, 7), 2 * u64::from(woody::frond_pairs(p)).max(1))
        } else if p.bush || woody::cane(p) {
            let count = if woody::cane(p) {
                7
            } else {
                u64::from(woody::shrub_shoots(p))
            };
            let flowers = woody::flowers_per_fork(p);
            let kids = if woody::cane(p) {
                branch(6, 6) + count * shoots(4, 4)
            } else {
                // The shoots of a sparse shrub are longer, and drawn as branches.
                let shoot = if woody::sparse_canes(p) {
                    branch(6, 3)
                } else {
                    shoots(3, 3)
                };
                let twigs = u64::from(woody::green_twigs(p)) * shoots(3, 3);
                branch(6, 5) + count * (shoot + twigs) + u64::from(woody::spurs(p)) * shoots(2, 3)
            };
            let side = u64::from(woody::side_shoots(p));
            let joints = u64::from(woody::joints(p)) * shoots(2, 7);
            (
                main(4, 5) + main(10, 8) + side * branch(5, 3) + joints + forks * kids,
                if woody::cane(p) {
                    (forks * (1 + count) + 1) * (2 + (p.density * 13.).round() as u64).max(16)
                } else {
                    side * blades(1.6) + forks * (count * blades(1.26) + blades(0.97) + flowers)
                },
            )
        } else if p.habit == "pollarded" {
            (
                main(9, 12) + 6 * (branch(7, 6) + 4 * shoots(4, 4)),
                6 * (blades(2.44) + 4 * blades(0.93)),
            )
        } else if let Some(crown) = woody::drawn(p) {
            match crown {
                woody::Drawn::Ferox => (0, rosette),
                woody::Drawn::Kanuka => (
                    main(9, 8) + (forks + 1) * (branch(4, 4) + 4 * shoots(2, 3)),
                    (forks + 1) * 4 * blades(woody::spray(p)),
                ),
                // Up to four heads.
                woody::Drawn::Neinei => (main(10, 14) + 6 * branch(10, 14), 4 * rosette),
            }
        } else {
            match p.species.as_str() {
                "Cabbage Tree" | "Joshua Tree" => {
                    (main(9, 9) + forks * branch(6, 7), (forks + 1) * rosette)
                }
                _ if woody::tuft(p) > 0 => {
                    (main(9, 9) + forks * branch(6, 7), (forks + 1) * rosette)
                }
                "Quiver Tree" => (15 * main(5, 7), 8 * rosette),
                _ if woody::forked_rosettes(p) => {
                    (main(9, 10) + 4 * forks * branch(4, 6), 2 * forks * rosette)
                }
                "Monkey Puzzle" => (
                    main(21, 8) + forks * branch(8, 5),
                    ((21 + 8 * forks) as f64 * 8. * p.density * p.spacing).ceil() as u64
                        + 1
                        + forks,
                ),
                "Norfolk Island Pine" => (
                    main(15, 8) + 2 * forks * branch(5, 4),
                    2 * forks * blades(1.15),
                ),
                "Paraná Pine" => (
                    main(15, 8) + 2 * forks * (branch(5, 4) + 3 * shoots(3, 3)),
                    6 * forks * blades(1.).max((18. * p.density * p.spacing).ceil() as u64),
                ),
                "Monterey Cypress" => (
                    main(16, 26) + forks * (branch(8, 8) + 9 * shoots(4, 3)),
                    9 * forks * blades(1.14),
                ),
                _ => {
                    let rows = if woody::hanging(p) || p.species == "Silver Birch" {
                        8
                    } else if p.crook > 0. {
                        // `SHOOT_JOINTS` in `flora_boughs.wesl`.
                        6
                    } else {
                        3
                    };
                    let branches = main(12, if p.close { 24 } else { 16 })
                        + forks
                            * (branch(6, 7)
                                + sprays * shoots(rows, 3)
                                + u64::from(woody::spines(p)) * shoots(2, 4));
                    let aerial = match p.species.as_str() {
                        "Indian Banyan" => 4 * main(10, 10) + 3 * main(10, 7) + 3 * branch(5, 6),
                        _ => 0,
                    };
                    let tips = u64::from(woody::side_shoots(p));
                    // The last two forks of a spired tree may carry leaves of their own.
                    let dressed = if woody::leader_shoots(p) > 0 { 2 } else { 0 };
                    let flowers = u64::from(woody::tree_flowers(p));
                    let organs = match woody::organ(p) {
                        4 => {
                            let blooms = |stations: u64| {
                                (p.density * stations as f64 * 1.43).round() as u64 * 6
                            };
                            blooms(13)
                                + forks
                                    * (blooms(7) + sprays * blooms(if rows > 3 { 9 } else { 4 }))
                        }
                        5 => forks * (1 + sprays.div_ceil(2)) * flowers,
                        10 => 0,
                        _ => forks * sprays * flowers,
                    };
                    let blades_per_shoot = if woody::parasol(p) > 0 {
                        (f64::from(woody::parasol(p)) * p.density * p.spacing).ceil() as u64
                    } else {
                        blades(woody::spray(p))
                    };
                    (
                        branches + aerial + tips * shoots(3, 4),
                        forks * sprays * blades_per_shoot
                            + tips * blades(1.3)
                            + dressed * blades(0.9)
                            + organs,
                    )
                }
            }
        };
        // Additional stems use an independent 24 by 16 grid and the
        // trunk's minimum detail, without a second surface cache.
        let stems = woody::trunks(p) - 1;
        let leader = woody::leader_shoots(p);
        let others = u64::from(woody::basal(p) - stems - leader);
        let pencil_roots = matches!(p.species.as_str(), "Grey Mangrove" | "Black Mangrove")
            && p.habit != "uprooted";
        let basal = u64::from(stems) * grid(0, 24, 16, 0)
            + u64::from(leader) * shoots(7, 4)
            + if pencil_roots {
                // Besides the slender stems, all other auxiliary axes are short pencil roots.
                others * branch(4, 5) + u64::from(woody::suckers(p) - 1) * main(15, 12)
            } else {
                others * main(24, 16)
            };
        // The dead fronds, midribs, stubs and croziers around the stems of a tree fern.
        let (parts, dead_blades) = tree_ferns::Parts::of(p).map_or((0, 0), |parts| {
            let each = u64::from(parts.dead) * branch(10, 4)
                + u64::from(parts.ribs) * branch(9, 4)
                + u64::from(parts.stubs) * branch(2, 6)
                + u64::from(parts.croziers) * main(46, 9);
            let blades = 2 * u64::from(parts.dead * tree_ferns::pairs(p)[1]);
            let stems = u64::from(tree_ferns::stems(p));
            (stems * each, stems * blades)
        });
        let wood = grid(0, rows, cols, 0)
            + woody::peel_vertices(p)
            + roots
            + basal
            + parts
            + branches * per_limb.max(fracture);
        let leaves = branches * blades_per_limb
            + dead_blades
            + u64::from(leader) * blades(1.3)
            + if (matches!(p.species.as_str(), "Joshua Tree" | "Cabbage Tree")
                || woody::tuft(p) > 0)
                && p.habit != "pollarded"
            {
                // One head at the top of each stem.
                u64::from(p.stems.max(1)) * rosette
            } else {
                0
            };

        // Twigs that broke out after the plant was cut or pruned.
        let new = &self.regrowth;
        let twigs = u64::from(new.pieces + new.twigs);
        let sprouts = u64::from(new.shoots) * (branch(10, 7) + twigs * shoots(4, 4))
            + u64::from(self.back_buds) * shoots(3, 3);
        let regrown = u64::from(new.shoots) * (1 + twigs) * cuts::leaves_per_twig(p, blades(1.26));
        let unpruned = leaves + regrown;
        let cards = if cuts::is_pruned(p) {
            (leaves as f64 * cuts::CROWDED).ceil() as u64
                + regrown
                + u64::from(self.back_buds) * cuts::leaves_per_twig(p, blades(0.48))
        } else {
            unpruned
        };
        (wood + sprouts, cards, unpruned)
    }
}

/// Upper vertex capacities for bark and foliage and a conservative local
/// sphere for instancing before device-generated bounds are available.
pub fn flora_limits(o: &FloraOptions, lower: bool) -> ([u32; 2], [f32; 3], f32) {
    let Ok(req) = Request::new(o, lower) else {
        return ([0, 0], [0.; 3], 0.);
    };
    let h = req.p.height as f32;
    (
        req.vertices(),
        [0., h * 0.5, 0.],
        h * (1.5 + req.p.lean.abs() as f32 + req.p.spread as f32),
    )
}

const ENTRIES: [&str; 17] = [
    "start_tree",
    "grow_crown",
    "count_sprays",
    "rings",
    "unfold",
    "integrate",
    "grow_fern",
    "shade_canopy",
    "trunk_cache",
    "trim_stems",
    "finish_plants",
    "place_plan",
    "draw_plan",
    "finish_plan",
    "measure_plan",
    "scale_plan",
    "order_pieces",
];
// Index of `place_plan` in `ENTRIES`. A plant with a plan runs it, then `draw_plan` twice with
// `order_pieces` in between, and then `finish_plan`. A measured plant also runs `measure_plan`
// and `scale_plan` after `place_plan`.
const PLACE_PLAN: usize = 11;
// Index of `order_pieces` in `ENTRIES`, which runs between the two passes that draw the mesh of a
// field plant.
const ORDER_PIECES: usize = 16;
// How many numbers come before the places of a field plant's pieces: `STARTS` in
// `flora_order.wesl`.
const STARTS: u64 = 8;
// Pieces that one workgroup of `draw_plan` draws.
const PIECES_PER_GROUP: u64 = 64;
// Index of `finish_plants` in `ENTRIES`, the last pass for a field plant without a plan. This
// entry and those after it belong to the shader module for field plants.
const FINISH_PLANTS: usize = 10;
pub struct Flora {
    layout: BindGroupLayout,
    pipeline_layout: PipelineLayout,
    modules: [OnceLock<ShaderModule>; 2],
    kernels: [OnceLock<ComputePipeline>; ENTRIES.len()],
    // The first pass for a field plant, by the name of its entry point. Each layout kind of a
    // plan has one, which takes the place of `PLACE_PLAN`, and so has each family of plants
    // without plans.
    growers: Mutex<HashMap<String, ComputePipeline>>,
    sprigs: OnceLock<sprigs::Kernels>,
}
impl Flora {
    pub fn new(d: &Device) -> Self {
        let label = Some("Flora growth");
        let entries: [_; 8] = std::array::from_fn(|i| BindGroupLayoutEntry {
            binding: i as u32,
            visibility: ShaderStages::COMPUTE,
            ty: BindingType::Buffer {
                ty: BufferBindingType::Storage {
                    read_only: i == 0 || i == 6,
                },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        });
        let layout = d.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label,
            entries: &entries,
        });
        let pipeline_layout = d.create_pipeline_layout(&PipelineLayoutDescriptor {
            label,
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        Self {
            layout,
            pipeline_layout,
            modules: Default::default(),
            kernels: std::array::from_fn(|_| OnceLock::new()),
            growers: Default::default(),
            sprigs: OnceLock::new(),
        }
    }

    fn module(&self, d: &Device, plants: bool) -> &ShaderModule {
        self.modules[plants as usize].get_or_init(|| {
            let source = if plants { BOTANICAL } else { SOURCE };
            d.create_shader_module(ShaderModuleDescriptor {
                label: Some("Flora growth"),
                source: ShaderSource::Wgsl(source.into()),
            })
        })
    }

    fn pipeline(&self, d: &Device, i: usize) -> &ComputePipeline {
        self.kernels[i].get_or_init(|| self.compile(d, i >= FINISH_PLANTS, ENTRIES[i]))
    }

    fn compile(&self, d: &Device, plants: bool, entry: &str) -> ComputePipeline {
        d.create_compute_pipeline(&ComputePipelineDescriptor {
            label: Some(entry),
            module: self.module(d, plants),
            entry_point: Some(entry),
            layout: Some(&self.pipeline_layout),
            compilation_options: Default::default(),
            cache: None,
        })
    }

    /// The first pass for a field plant, whose entry point is `entry`.
    fn grower(&self, d: &Device, entry: String) -> ComputePipeline {
        let mut growers = self.growers.lock().unwrap();
        growers
            .entry(entry)
            .or_insert_with_key(|entry| self.compile(d, true, entry))
            .clone()
    }

    /// Records the commands that grow the plant in `spec`, at its lower
    /// level when `lower` is set. `bark` is the texture that the plant's
    /// `bark_texture` names, which shapes the trunk's relief and sets the
    /// bark map's size; with `None` the species bark does. Shares the models
    /// of `last` if they suit this plant too. Those must be complete by the
    /// time that these commands run.
    pub fn encode(
        &self,
        d: &Device,
        e: &mut CommandEncoder,
        spec: &Specimen,
        bark: Option<&TextureOptions>,
        lower: bool,
        last: Option<&Sprigs>,
    ) -> Result<GpuMesh, String> {
        let o = spec.options::<FloraRecipe>()?;
        let r = Request::new(&o, lower)?;
        check_maps(&o, bark, d.limits().max_texture_dimension_2d)?;
        let [wood, leaves] = r.vertices();
        let count = wood.saturating_add(leaves);
        let bytes = u64::from(count) * size_of::<Vertex>() as u64;
        let axis_bytes = if let Some(plan) = &r.plan {
            plan.space.pieces.max(1) * plans::PIECE_BYTES
        } else if r.fern {
            AXIS_BYTES
        } else {
            AXIS_BYTES * u64::from(r.axes)
        };
        let samples = if let Some(plan) = &r.plan {
            // The number of pieces comes before the stems.
            16 + u64::from(plan.stems.max(1)) * plans::STEM_BYTES
        } else if r.fern {
            64
        } else {
            // The foot of a buttressed trunk is stored twice, see `chart_foot` in the shader.
            let rows = (144. * r.p.curve_res).ceil().max(2.);
            64 * (1 + (104. * r.p.ring_res).ceil().max(3.) as u64)
                * (3 + rows as u64 + (0.31 * rows).ceil() as u64)
        };
        let pieces = r
            .plan
            .as_ref()
            .map_or(0, |plan| plan.space.pieces.div_ceil(PIECES_PER_GROUP));
        let l = d.limits();
        if r.axes > 65530
            || pieces > u64::from(l.max_compute_workgroups_per_dimension)
            || count == 0
            || bytes.max(axis_bytes).max(samples)
                > l.max_storage_buffer_binding_size.min(l.max_buffer_size)
            || count.div_ceil(64).max(r.axes) > l.max_compute_workgroups_per_dimension
        {
            return Err(format!(
                "Flora needs {count} vertices. Reduce the mesh detail or density."
            ));
        }
        use BufferUsages as U;
        let buffer = |size, usage| {
            d.create_buffer(&BufferDescriptor {
                label: Some("Flora"),
                size,
                usage,
                mapped_at_creation: false,
            })
        };
        let settings = |label, words: &[u32]| {
            d.create_buffer_init(&util::BufferInitDescriptor {
                label: Some(label),
                contents: bytemuck::cast_slice(words),
                usage: U::STORAGE,
            })
        };
        let growth = r.words();
        let params = settings("Growth recipe", &growth);
        let axes = buffer(axis_bytes, U::STORAGE | U::COPY_SRC);
        // Field plants keep the place of each piece in the mesh here instead.
        let density = if r.plant {
            let pieces = r.plan.as_ref().map_or(0, |plan| plan.space.pieces);
            STARTS + pieces.max(r.axes.into())
        } else {
            48 * 48 * 48
        };
        let density = buffer(density * 4, U::STORAGE);
        let vertices = buffer(bytes, U::STORAGE | U::VERTEX | U::COPY_SRC);
        let bounds = Bounds::default().buffer(d);
        // The draw command and the specimen's rig share a storage binding.
        let slots = 1
            + r.axes
            + if !r.fern && r.p.grounded() && r.p.surface_roots > 0. {
                5
            } else {
                0
            };
        let args = buffer(
            16 + u64::from(slots) * 64,
            U::STORAGE | U::INDIRECT | U::COPY_SRC,
        );
        let paint = match &r.plan {
            Some(plan) => settings("Flora plan", &plan.words),
            None => {
                let words = crate::flora_maps::settings(&o, bark, false);
                settings("Flora bark settings", &words)
            }
        };
        let trunk = buffer(samples, U::STORAGE);
        let resources = [
            &params, &axes, &vertices, &bounds, &args, &density, &paint, &trunk,
        ];
        let entries: [_; 8] = std::array::from_fn(|i| BindGroupEntry {
            binding: i as u32,
            resource: resources[i].as_entire_binding(),
        });
        let group = d.create_bind_group(&BindGroupDescriptor {
            label: Some("Flora growth"),
            layout: &self.layout,
            entries: &entries,
        });
        // Use the same outline for each modelled leaf and its painted image.
        let outline = r
            .sprigs
            .map(|_| crate::flora_maps::settings(&o, None, true))
            .unwrap_or_default();
        let sprigs = r
            .sprigs
            .map(|kind| sprigs::buffers(d, &r, kind, [&growth, &outline], last))
            .transpose()?;
        let leaf = sprigs
            .is_some()
            .then(|| settings("Flora leaf settings", &outline));
        let grow_sprigs = |pass: &mut ComputePass<'_>, step| {
            let (sprigs, scratch) = sprigs.as_ref().expect("a plant with sprigs");
            let tree = sprigs::Tree {
                params: &params,
                axes: &axes,
                bounds: &bounds,
                density: &density,
                paint: leaf.as_ref().expect("a plant with sprigs"),
            };
            let kernels = self.sprigs.get_or_init(Default::default);
            kernels.run(d, self.module(d, false), pass, &tree, sprigs, scratch, step);
        };

        // Build the models, unless `last` has them. Both keep the draw commands from before
        // anything is placed.
        if let Some((sprigs, scratch)) = &sprigs {
            let bytes = sprigs.draws.size();
            if scratch.shared {
                e.copy_buffer_to_buffer(&sprigs.unplaced, 0, &sprigs.draws, 0, bytes);
            } else {
                let mut pass = e.begin_compute_pass(&Default::default());
                for step in scratch.models() {
                    grow_sprigs(&mut pass, step);
                }
                drop(pass);
                e.copy_buffer_to_buffer(&sprigs.draws, 0, &sprigs.unplaced, 0, bytes);
            }
        }
        {
            let mut pass = e.begin_compute_pass(&Default::default());
            let run = |pass: &mut ComputePass<'_>, i: usize, n: u32| {
                pass.set_pipeline(self.pipeline(d, i));
                pass.set_bind_group(0, &group, &[]);
                pass.dispatch_workgroups(n, 1, 1);
            };
            let grow = |pass: &mut ComputePass<'_>, entry: String, n: u32| {
                pass.set_pipeline(&self.grower(d, entry));
                pass.set_bind_group(0, &group, &[]);
                pass.dispatch_workgroups(n, 1, 1);
            };
            if let Some(plan) = &r.plan {
                if let Some(kind) = plan.layout {
                    grow(&mut pass, format!("place_{kind}"), 1);
                } else {
                    run(&mut pass, PLACE_PLAN, 1);
                }
                if plan.measured {
                    run(&mut pass, PLACE_PLAN + 3, pieces as u32);
                    run(&mut pass, PLACE_PLAN + 4, 1);
                }

                // Count the vertices of each piece, give it a place in the mesh, and draw it.
                run(&mut pass, PLACE_PLAN + 1, pieces as u32);
                run(&mut pass, ORDER_PIECES, 1);
                run(&mut pass, PLACE_PLAN + 1, pieces as u32);
                run(&mut pass, PLACE_PLAN + 2, 1);
            } else if r.plant {
                let entry = format!("grow_{}", plants::entry(&r.p));
                // Cards all have the same size, so their places are known.
                if !plants::on_cards(&r.p) {
                    grow(&mut pass, entry.clone(), r.axes);
                    run(&mut pass, ORDER_PIECES, 1);
                }
                grow(&mut pass, entry, r.axes);
            } else if r.fern {
                run(&mut pass, 6, r.axes);
            } else {
                run(&mut pass, 0, 1);
                run(&mut pass, 1, r.p.branches as u32);
                run(&mut pass, 8, 1);
                if cuts::is_cut(&r.p) || cuts::is_pruned(&r.p) || cuts::is_thinned(&r.p) {
                    run(&mut pass, 9, 1);
                }
                run(&mut pass, 2, 1);
                run(&mut pass, 3, r.axes);
                if let (Some((_, scratch)), Some(leaf)) = (&sprigs, &leaf) {
                    if scratch.arranges_shoots() {
                        grow_sprigs(&mut pass, sprigs::Pass::Arrange);
                    }

                    // List where the cards would go, instead of drawing them.
                    if let Some(cards) = &scratch.cards {
                        let mut entries = entries.clone();
                        entries[2].resource = cards.as_entire_binding();
                        entries[6].resource = leaf.as_entire_binding();
                        let group = d.create_bind_group(&BindGroupDescriptor {
                            label: Some("Flora cards"),
                            layout: &self.layout,
                            entries: &entries,
                        });
                        pass.set_pipeline(self.pipeline(d, 4));
                        pass.set_bind_group(0, &group, &[]);
                        pass.dispatch_workgroups(r.axes.div_ceil(32), 1, 1);
                        grow_sprigs(&mut pass, sprigs::Pass::Gather);
                    }
                    for step in scratch.trimmings() {
                        grow_sprigs(&mut pass, step);
                    }
                    run(&mut pass, 5, 1);
                    grow_sprigs(&mut pass, sprigs::Pass::Settle);
                } else {
                    run(&mut pass, 4, r.axes.div_ceil(32));
                    run(&mut pass, 5, 1);
                }
            }
            if r.plan.is_none() {
                let finish = if r.plant { FINISH_PLANTS } else { 7 };
                run(&mut pass, finish, count.div_ceil(64));
            }
        }
        #[cfg(test)]
        let sprigs = sprigs.map(|(mut sprigs, scratch)| {
            sprigs.branches = Some(axes);
            (sprigs, scratch)
        });

        let key = serde_json::to_string(&o).map_err(|e| e.to_string())?;
        // Cards and sprigs have different pictures.
        let leaf_key = if r.sprigs.is_some() {
            key.clone()
        } else {
            serde_json::to_string(&o.without_sprigs()).map_err(|e| e.to_string())?
        };
        let materials = Materials {
            roughness: Some(r.p.roughness as f32),
            leaf_roughness: Some(r.p.leaf_roughness as f32),
            translucency: r.p.transmission as f32,
            // Negative projection scale marks tangent-space flora maps.
            projection: [-1., 0.],
            surface: (wood > 0).then(|| {
                if o.bark_texture.is_empty() {
                    format!("flora/bark/{key}")
                } else {
                    format!("texture/{}", o.bark_texture)
                }
            }),
            leaf: (leaves > 0 || r.sprigs.is_some()).then(|| {
                if r.p.uses_card() && r.sprigs.is_none() {
                    format!("tree/leaves/{}-color-bc7.ktx2", r.p.leaf_card)
                } else {
                    format!("flora/leaf/{leaf_key}")
                }
            }),
            // The wood of cut ends.
            secondary: (wood > 0 && !r.fern && !r.plant && cuts::is_cut(&r.p))
                .then(|| format!("flora/cut/{key}")),
            // The triangles follow the leaf edges, so the texture need not hide any pixels.
            cutoff: if r.sprigs.is_some() {
                0.
            } else if r.p.uses_card() {
                0.5
            } else {
                0.43
            },
            cards: r.shows_cards(),
            ..Default::default()
        };
        Ok(GpuMesh {
            vertices,
            vertex_count: count,
            indirect: Some(args),
            bounds,
            materials,
            sprigs: sprigs.map(|(sprigs, _)| sprigs),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_rounding_matches_reference_across_half_steps() {
        let oak = crate::test_library::flora("tg_english_oak_full");
        let mut request = Request::new(&oak.flora, false).unwrap();
        // For each grid size used by plants, test resolutions just below, at
        // and just above each point where the rounded count changes.
        for n in (2..=16_u32).chain([18, 21, 22, 24, 26, 28, 64, 72, 104, 144]) {
            for k in 0..2 * n {
                let tie = (f64::from(k) + 0.5) / f64::from(n);
                for value in [tie.next_down(), tie, tie.next_up()] {
                    // Use different resolutions to catch swapped side and segment counts.
                    let curve = 2. - value;
                    request.p.recipe.ring_res = value;
                    request.p.recipe.curve_res = curve;
                    let words = request.words();
                    let table = words[GRID_WORD..].as_chunks::<2>().0;
                    for base in 1..=144_u32 {
                        assert_eq!(
                            table[base as usize],
                            [value, curve].map(|v| (f64::from(base) * v).round() as u32),
                            "base {base}, resolutions {value} and {curve}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn only_plants_with_flat_pictures_show_cards() {
        let shows = |key: &str, change: fn(&mut procgena_flora::Recipe)| {
            let mut options = crate::test_library::flora(key).flora.clone();
            options.game_level = GameLevel::Full;
            change(&mut options.recipe);
            Request::new(&options, false).unwrap().shows_cards()
        };

        // Trees and shrubs have cards unless sprigs replace them or they are bare.
        for key in ["tg_english_oak_full", "tg_scots_pine", "tg_salal"] {
            assert!(!shows(key, |r| r.detail = "sprigs".into()), "{key}");
            assert!(shows(key, |r| r.detail = "balanced".into()), "{key}");
            assert!(shows(key, |r| r.detail = "closeup".into()), "{key}");
            let bare: fn(&mut procgena_flora::Recipe) = |r| {
                r.detail = "balanced".into();
                r.density = 0.;
            };
            assert!(!shows(key, bare), "{key}");
        }

        // Ferns and flowers are only modelled up close.
        for key in ["tg_western_sword_fern", "tg_california_poppy"] {
            assert!(!shows(key, |r| r.detail = "closeup".into()), "{key}");
            assert!(shows(key, |r| r.detail = "balanced".into()), "{key}");
        }
    }

    #[test]
    fn no_plant_at_full_detail_shows_cards_unless_it_is_asked_to() {
        let shows = |name: &str, options: &FloraOptions| {
            let mut options = options.clone();
            options.game_level = GameLevel::Full;
            let request = Request::new(&options, false);
            request
                .unwrap_or_else(|e| panic!("{name}: {e}"))
                .shows_cards()
        };

        // Every built-in recipe, and every species with the settings that TreeGen gives it.
        let mut cards = vec![];
        for entry in crate::test_library::library().entries("flora") {
            let recipe = crate::test_library::flora(&entry.key);
            if shows(&entry.key, &recipe.flora) {
                cards.push(entry.key.to_string());
            }
        }
        for species in procgena_flora::species() {
            let input = serde_json::json!({ "species": species }).to_string();
            let options = procgena_flora::import_treegen(&input).unwrap().options;
            if shows(species, &options) {
                cards.push(species.to_string());
            }
        }
        assert!(cards.is_empty(), "{cards:?} show cards");

        // Trees that lie on their side, and those with the leaves of something else.
        let mut settings = vec![
            ("habit", serde_json::json!("uprooted")),
            ("leafSource", serde_json::json!("Ginkgo")),
            ("leafForm", serde_json::json!("bilobed")),
            ("basalNotch", serde_json::json!(0.3)),
            ("splitTip", serde_json::json!(0.46)),
        ];
        settings.extend(procgena_flora::LEAF_KINDS.map(|card| ("leafCard", card.into())));
        for (key, value) in settings {
            for species in ["English Oak", "Scots Pine", "Coconut Palm"] {
                let input = serde_json::json!({ "species": species, key: value });
                let options = procgena_flora::import_treegen(&input.to_string());
                let options = options.unwrap_or_else(|e| panic!("{input}: {e}")).options;
                assert!(!shows(&input.to_string(), &options), "{input}");
            }
        }
    }

    #[test]
    fn pruned_conifers_know_the_branches_of_the_whole_plant() {
        for key in ["tg_english_yew", "tg_northern_white_cedar", "tg_scots_pine"] {
            let mut recipe = (*crate::test_library::flora(key)).clone();
            let r = &mut recipe.flora.recipe;
            (r.detail, r.organ) = ("sprigs".into(), "none".into());
            let whole = sprigs::forecast(&recipe.flora, false).unwrap().triangles;
            let request = Request::new(&recipe.flora, false).unwrap();
            assert_eq!(sprigs::unpruned_branch(&request), 0, "{key}");

            recipe.flora.recipe.height_cap = 3.;
            let pruned = Request::new(&recipe.flora, false).unwrap();
            let each = u64::from(sprigs::unpruned_branch(&pruned));
            // Pointed trees also have a leader with a few branches, which pruning takes.
            let expected = whole / request.cards();
            assert!(
                each.abs_diff(expected) * 20 <= expected,
                "{key}: {each} for {expected}"
            );
            assert!(pruned.cards() > request.cards(), "{key}");
        }
    }

    #[test]
    fn map_limits_apply_to_both_materials() {
        let mut o = crate::test_library::flora("tg_english_oak_full")
            .flora
            .clone();
        o.recipe.resolution = 512;
        o.recipe.bark_resolution = 1024;
        assert!(check_maps(&o, None, 1024).is_ok());
        assert!(check_maps(&o, None, 512).unwrap_err().contains("bark"));
        o.recipe.resolution = 2048;
        assert!(check_maps(&o, None, 1024).unwrap_err().contains("foliage"));
    }
}
