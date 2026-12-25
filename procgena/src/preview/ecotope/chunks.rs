//! Finds the point instances a Biome scene includes from each 128 m world chunk.
//!
//! A chunk owns an instance if its placement cell starts there. The instance can extend
//! beyond that chunk, and a survey can show only some of the instances it owns.
use super::{Scene, lod};
use crate::preview::tiles;
use glam::Vec3;
use procgena_terrain::ChunkKey;
use std::ops::Range;

type Matrix = [f32; 16];

/// Relative allowance for rounding errors in instance positions and sizes.
const ROUNDING: f32 = 1e-5;

/// An axis-aligned box in scene coordinates, in metres. The x and z offsets are relative
/// to the region's centre. The y offset is relative to the region's origin elevation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub min: Vec3,
    pub max: Vec3,
}

impl Bounds {
    /// Returns the smallest axis-aligned box enclosing both boxes.
    fn union(self, other: Self) -> Self {
        Self {
            min: self.min.min(other.min),
            max: self.max.max(other.max),
        }
    }
}

/// A consecutive range of instances belonging to one chunk in a single specimen group.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Run {
    /// Zero-based scene group index. Add one to get the picking ID.
    pub group: u32,
    /// Index of the first instance among the group's transforms.
    pub first: u32,
    /// Number of instances in the range, at least one of which stands inside the survey.
    pub count: u32,
    /// Number of these instances inside the survey.
    shown: u32,
    /// Box enclosing the placement points (roots) of the instances inside.
    roots: Bounds,
    /// Upper bound on the scale factor in any direction across the instances inside.
    stretch: f32,
}

impl Run {
    /// Returns the group's instance indices for this run, excluding the end index.
    pub fn instances(&self) -> Range<usize> {
        self.first as usize..(self.first + self.count) as usize
    }
}

/// The part of a world chunk's point placement included in a scene.
#[derive(Clone, Copy, Debug)]
pub struct Chunk<'a> {
    /// World grid address of the owning chunk at terrain level 1.
    pub key: ChunkKey,
    /// Nonempty list of instance ranges in ascending scene group order.
    pub runs: &'a [Run],
    /// Number of instances from this chunk included in the scene.
    pub submitted: u32,
    /// Total number of instances this chunk owns, including those outside the survey.
    pub owned: u32,
}

impl Chunk<'_> {
    /// Returns whether the scene includes every instance this chunk owns. A window can cut
    /// through a chunk and still include all its roots.
    pub fn is_complete(&self) -> bool {
        self.submitted == self.owned
    }

    /// Returns a box enclosing this chunk's submitted instances, including any parts that
    /// extend beyond its edges. Returns `None` if any group's reach is unknown.
    ///
    /// For each scene group index, `reach` must return a radius in metres that encloses
    /// the specimen around its root at scale 1, or `None` if unknown. Include any offset
    /// into the ground and every level of detail the scene can draw.
    pub fn bounds(&self, reach: impl Fn(u32) -> Option<f32>) -> Option<Bounds> {
        let mut all: Option<Bounds> = None;
        for run in self.runs {
            // Allow for rounding in both the scaled radius and the root coordinates.
            let far = run.roots.min.abs().max(run.roots.max.abs()).max_element();
            let longest = reach(run.group)? * run.stretch;
            let margin = Vec3::splat(longest * (1. + ROUNDING) + far * ROUNDING + 0.001);
            let drawn = Bounds {
                min: run.roots.min - margin,
                max: run.roots.max + margin,
            };
            all = Some(all.map_or(drawn, |b| b.union(drawn)));
        }
        all
    }
}

struct Entry {
    key: ChunkKey,
    /// Range of indices for this chunk in [`ChunkIndex::runs`].
    runs: Range<u32>,
    submitted: u32,
    owned: u32,
}

/// Lookup by owning chunk for the point instances included in a scene. Excludes cover.
#[derive(Default)]
pub struct ChunkIndex {
    /// Chunks with submitted instances, sorted by key.
    chunks: Vec<Entry>,
    /// Consecutive ranges for each chunk, sorted within the chunk by group index.
    runs: Vec<Run>,
}

/// Returns an upper bound on the factor by which `m` scales any direction. For a rotation
/// applied after scaling, this is the largest absolute scale factor.
fn stretch(m: &Matrix) -> f32 {
    let [x, y, z] = [0, 4, 8].map(|i| Vec3::from_slice(&m[i..i + 3]));
    let (xy, xz, yz) = (x.dot(y).abs(), x.dot(z).abs(), y.dot(z).abs());
    (x.length_squared() + xy + xz)
        .max(y.length_squared() + xy + yz)
        .max(z.length_squared() + xz + yz)
        .sqrt()
}

impl ChunkIndex {
    /// Builds an index of point instances by owning chunk.
    ///
    /// Pass `groups` in scene order. Pair each group's instance matrices with their ranges,
    /// using one nonempty range per owning chunk. Pass an empty range list for unowned groups.
    /// `owned` must return each chunk's total instance count before clipping to the survey.
    /// Set the last element of a matrix to 0 if its instance lies outside the survey, and keep
    /// at least one inside in each range.
    ///
    /// # Panics
    ///
    /// Panics if a range extends beyond its group's matrices.
    pub fn new<'a>(
        groups: impl IntoIterator<Item = (&'a [tiles::Run], &'a [Matrix])>,
        owned: impl Fn(ChunkKey) -> u32,
    ) -> Self {
        // Record the box around each run's roots and the largest scale it may need.
        let mut keyed = Vec::new();
        for (group, (runs, matrices)) in groups.into_iter().enumerate() {
            for owner in runs {
                let mut run = Run {
                    group: group as u32,
                    first: owner.first,
                    count: owner.count,
                    shown: 0,
                    roots: Bounds {
                        min: Vec3::INFINITY,
                        max: Vec3::NEG_INFINITY,
                    },
                    stretch: 0.,
                };
                for m in matrices[run.instances()].iter().filter(|m| m[15] != 0.) {
                    run.shown += 1;
                    let root = Vec3::from_slice(&m[12..15]);
                    run.roots = run.roots.union(Bounds {
                        min: root,
                        max: root,
                    });
                    run.stretch = run.stretch.max(stretch(m));
                }
                keyed.push((owner.key, run));
            }
        }

        // A stable sort keeps each chunk's runs in scene group order.
        keyed.sort_by_key(|(key, _)| *key);
        let mut index = Self::default();
        for (key, run) in keyed {
            let at = index.runs.len() as u32;
            match index.chunks.last_mut() {
                Some(entry) if entry.key == key => {
                    entry.runs.end = at + 1;
                    entry.submitted += run.shown;
                }
                _ => index.chunks.push(Entry {
                    key,
                    runs: at..at + 1,
                    submitted: run.shown,
                    owned: owned(key),
                }),
            }
            index.runs.push(run);
        }
        index
    }

    /// Returns the chunk for `key`, or `None` if the scene includes no instances from it.
    pub fn get(&self, key: ChunkKey) -> Option<Chunk<'_>> {
        let i = self.chunks.binary_search_by_key(&key, |e| e.key).ok()?;
        Some(self.chunk(&self.chunks[i]))
    }

    /// Lists chunks in ascending key order, skipping those with no instances in the scene.
    pub fn iter(&self) -> impl Iterator<Item = Chunk<'_>> {
        self.chunks.iter().map(|entry| self.chunk(entry))
    }

    fn chunk(&self, entry: &Entry) -> Chunk<'_> {
        Chunk {
            key: entry.key,
            runs: &self.runs[entry.runs.start as usize..entry.runs.end as usize],
            submitted: entry.submitted,
            owned: entry.owned,
        }
    }
}

impl Scene {
    /// Indexes the scene's point instances by owning chunk, which works out all their
    /// transforms again. The index is empty for flat Ecotope previews, thumbnails and Biome
    /// previews still waiting for placement.
    pub fn chunks(&self) -> ChunkIndex {
        let (Some(tiles), Some(survey)) = (&self.tiles, self.survey()) else {
            return ChunkIndex::default();
        };
        let matrices = tiles.seated(&self.seating, survey);
        let runs = self.seating.owned();

        // Give each group the rows it draws, and the runs among them counted from its first.
        let groups: Vec<(Vec<tiles::Run>, &[Matrix])> = self
            .groups
            .iter()
            .map(|group| {
                let Some(rows) = &group.rows else {
                    return Default::default();
                };
                let own = runs.iter().filter(|run| rows.contains(&run.first));
                let own = own.map(|run| tiles::Run {
                    first: run.first - rows.start,
                    ..*run
                });
                (
                    own.collect(),
                    &matrices[rows.start as usize..rows.end as usize],
                )
            })
            .collect();
        let groups = groups.iter().map(|(runs, rows)| (&runs[..], *rows));
        ChunkIndex::new(groups, |key| tiles.owned(key) as u32)
    }

    /// Returns a box enclosing the submitted instances of `chunk` at every level of detail,
    /// including the full mesh, simplified mesh and card. Pass a chunk from this
    /// scene's [`Scene::chunks`]. A different scene can give incorrect bounds.
    ///
    /// Returns `None` while a required measurement is pending or if it failed, for example
    /// because a mesh was empty.
    ///
    /// # Panics
    ///
    /// Panics if a group index in `chunk` is outside this scene's group list.
    pub fn chunk_bounds(&self, chunk: &Chunk<'_>) -> Option<Bounds> {
        chunk.bounds(|group| {
            let variant = &self.groups[group as usize].variant;
            let geometry: lod::Geometry = variant.geometry.get().copied().flatten()?;
            let lower: f32 = variant.lower_size.get().copied().flatten()?.reach;
            Some(geometry.reach.max(lower))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::{EulerRot, Mat4, Quat};

    fn owner(key: ChunkKey, first: u32, count: u32) -> tiles::Run {
        tiles::Run { key, first, count }
    }

    fn at(x: f32) -> Matrix {
        Mat4::from_translation(Vec3::new(x, 0., 0.)).to_cols_array()
    }

    #[test]
    fn a_chunk_lists_its_share_of_every_group() {
        let (west, east) = (ChunkKey::new(-1, 0, 1), ChunkKey::new(0, -1, 1));
        // Both chunks use group 0. Group 1 has no owner, and only the eastern chunk uses group 2.
        let shared = (
            [owner(west, 0, 2), owner(east, 2, 1)],
            [at(1.), at(2.), at(3.)],
        );
        let unowned: ([tiles::Run; 0], _) = ([], [at(9.)]);
        let eastern = ([owner(east, 0, 3)], [at(4.), at(5.), at(6.)]);
        let index = ChunkIndex::new(
            [
                (&shared.0[..], &shared.1[..]),
                (&unowned.0[..], &unowned.1[..]),
                (&eastern.0[..], &eastern.1[..]),
            ],
            |key| if key == west { 2 } else { 7 },
        );
        let shares = |chunk: Chunk<'_>| -> Vec<_> {
            let runs = chunk.runs.iter();
            runs.map(|run| (run.group, run.first, run.count)).collect()
        };

        assert_eq!(
            index.iter().map(|c| c.key).collect::<Vec<_>>(),
            [west, east]
        );
        let chunk = index.get(west).unwrap();
        assert_eq!(shares(chunk), [(0, 0, 2)]);
        assert_eq!((chunk.submitted, chunk.owned), (2, 2));
        assert!(chunk.is_complete());
        let chunk = index.get(east).unwrap();
        assert_eq!(shares(chunk), [(0, 2, 1), (2, 0, 3)]);
        assert_eq!((chunk.submitted, chunk.owned), (4, 7));
        assert!(!chunk.is_complete());
        assert_eq!(chunk.runs[0].instances(), 2..3);
        assert!(index.get(ChunkKey::new(0, 0, 1)).is_none());
    }

    #[test]
    fn bounds_reach_a_scaled_specimen_s_length_around_the_roots() {
        let key = ChunkKey::new(2, -3, 1);
        let twice = Mat4::from_scale_rotation_translation(
            Vec3::splat(2.),
            Quat::IDENTITY,
            Vec3::new(10., 20., 30.),
        );
        let matrices = [
            twice.to_cols_array(),
            Mat4::from_translation(Vec3::new(-10., 21., 34.)).to_cols_array(),
        ];
        let runs = [owner(key, 0, 2)];
        let index = ChunkIndex::new([(&runs[..], &matrices[..])], |_| 2);
        let chunk = index.get(key).unwrap();

        // Doubling a 3 m radius adds 6 m on each side of the roots' box. Allow less than
        // 1 cm of extra padding for rounding.
        let bounds = chunk.bounds(|_| Some(3.)).unwrap();
        let below = Vec3::new(-16., 14., 24.) - bounds.min;
        let above = bounds.max - Vec3::new(16., 27., 40.);
        assert!(below.min(above).min_element() >= 0., "{bounds:?}");
        assert!(below.max(above).max_element() < 0.01, "{bounds:?}");
        assert_eq!(chunk.bounds(|_| None), None);
    }

    #[test]
    fn bounds_reach_below_a_copy_lowered_into_the_ground() {
        // The mesh reaches 2 m below its root before placement lowers it another 0.5 m.
        let measured = procgena_gpu::Measured {
            min: [-0.1, -2., -0.1],
            max: [0.1, 0., 0.1],
            embed: 0.5,
            triangles: 12,
        };
        let key = ChunkKey::new(0, 0, 1);
        let matrices = [Mat4::from_translation(Vec3::new(0., 10., 0.)).to_cols_array()];
        let runs = [owner(key, 0, 1)];
        let index = ChunkIndex::new([(&runs[..], &matrices[..])], |_| 1);
        let reach = lod::Geometry::new(measured).reach;
        let bounds = index.get(key).unwrap().bounds(|_| Some(reach)).unwrap();

        // Include the bottom of the upright card, which extends below the mesh.
        let (centre, side) = lod::card(&measured);
        let lowest = 10. + centre.y - 0.5 * side - measured.embed;
        assert!(lowest < 7.5);
        assert!(
            bounds.min.y <= lowest && bounds.min.y > lowest - 1.2,
            "{bounds:?} against {lowest}"
        );
    }

    #[test]
    fn bounds_hold_every_corner_a_chunk_draws() {
        // Offset the mesh along both horizontal axes and lower it by 0.25 m.
        let measured = procgena_gpu::Measured {
            min: [4., 0., 4.],
            max: [5., 1., 5.],
            embed: 0.25,
            triangles: 12,
        };
        let reach = lod::Geometry::new(measured).reach;
        // Vary rotation and scale. The first root lies 2 m west of its owner's edge at x = -128 m.
        let key = ChunkKey::new(-1, 0, 1);
        let tilt = Quat::from_euler(EulerRot::XYZ, 0.3, 2., -0.4);
        let matrices = [
            (
                Vec3::splat(1.5),
                Quat::from_rotation_y(0.7),
                Vec3::new(-130., 12., 5.),
            ),
            (Vec3::new(0.5, 2., 1.), tilt, Vec3::new(-10., 30., 120.)),
            (Vec3::ONE, Quat::IDENTITY, Vec3::new(-64., 20., 64.)),
        ]
        .map(|(scale, turn, root)| {
            Mat4::from_scale_rotation_translation(scale, turn, root).to_cols_array()
        });
        let runs = [owner(key, 0, 3)];
        let index = ChunkIndex::new([(&runs[..], &matrices[..])], |_| 3);
        let bounds = index.get(key).unwrap().bounds(|_| Some(reach)).unwrap();

        let check = |p: Vec3| {
            assert!(
                p.cmpge(bounds.min).all() && p.cmple(bounds.max).all(),
                "{p} is outside {bounds:?}"
            );
        };
        let (min, max) = (Vec3::from(measured.min), Vec3::from(measured.max));
        let (centre, side) = lod::card(&measured);
        for m in matrices.map(|m| Mat4::from_cols_array(&m)) {
            // Apply the instance transform, then lower along the world y axis.
            let place = |p: Vec3| {
                m.transform_point3(p) - Vec3::Y * measured.embed * m.y_axis.truncate().length()
            };

            // Check all eight corners of the mesh's box.
            for corner in 0..8 {
                let high = Vec3::new(
                    (corner & 1) as f32,
                    (corner >> 1 & 1) as f32,
                    (corner >> 2 & 1) as f32,
                );
                check(place(min + (max - min) * high));
            }

            // Check the card's corners, half a diagonal from its centre, as it turns to
            // face cameras all around it.
            let reach = side * m.x_axis.truncate().length() * std::f32::consts::FRAC_1_SQRT_2;
            for i in 0..400 {
                let y = 1. - (i as f32 + 0.5) / 200.;
                let (sin, cos) = (i as f32 * 2.399_963).sin_cos();
                let direction = Vec3::new(cos, 0., sin) * (1. - y * y).sqrt() + Vec3::Y * y;
                check(place(centre) + reach * direction);
            }
        }
        assert!(bounds.min.x < -130.);
    }

    #[test]
    fn stretch_is_never_less_than_a_matrix_lengthens_a_vector() {
        // Rotation preserves the largest scale factor of 3.
        let turn = Quat::from_euler(EulerRot::XYZ, 1.1, -0.4, 2.3);
        let scaled = Mat4::from_scale_rotation_translation(Vec3::new(1., 3., 2.), turn, Vec3::ONE);
        assert!((stretch(&scaled.to_cols_array()) - 3.).abs() < 1e-5);

        // Shear can stretch a diagonal more than any axis. Sample directions across the
        // unit sphere to check the bound.
        let sheared = [
            1., 0.5, 0., 0., 0.8, 1., 0.3, 0., 0., -0.6, 1.2, 0., 0., 0., 0., 1.,
        ];
        let bound = stretch(&sheared);
        let matrix = Mat4::from_cols_array(&sheared);
        let mut longest = 0f32;
        for i in 0..400 {
            let y = 1. - (i as f32 + 0.5) / 200.;
            let (sin, cos) = (i as f32 * 2.399_963).sin_cos();
            let direction = Vec3::new(cos, 0., sin) * (1. - y * y).sqrt() + Vec3::Y * y;
            longest = longest.max(matrix.transform_vector3(direction).length());
        }
        assert!(
            longest > 1.5 && longest <= bound,
            "{longest} against {bound}"
        );
        assert!(bound < 1.9);
    }
}
