//! The [`Mushroom`] type: a checked set of options, ready to be meshed, and
//! the single mushrooms ([`MushroomBody`]) it is made of.

use glam::Vec3;
use procgena_core::PoolId;
use procgena_core::chain::{Lod, Step};

use crate::cluster::{ClusterOptions, MushroomInstance};
use crate::detail::MushroomDetail;
use crate::gpu;
use crate::mesh::MushroomMesh;
use crate::options::{MushroomOptions, OptionsError};
use crate::recipes::MushroomRecipe;
use crate::shape::Shape;

/// A generated mushroom, or a cluster of them, that can be meshed at any
/// detail.
///
/// Creating one checks the options, works out the shape and, when
/// [`ClusterOptions::stems`](crate::ClusterOptions::stems) is above 1,
/// places the members of the cluster. Meshing is then quick, and every
/// detail level follows the same shape, so the mushroom doesn't change form
/// as it switches levels.
///
/// A cluster is made of a few different [`bodies`](Self::bodies), each a
/// single mushroom, drawn at the places given by
/// [`members`](Self::members). Renderers that can draw many copies of one
/// mesh should mesh each body once and draw every member from it. The
/// methods on `Mushroom` itself return all members combined into one mesh.
///
/// The mushroom stands on the ground at the origin, growing up the +Y axis,
/// in metres. A closed stem bottom reaches below the ground.
///
/// ```
/// use procgena_core::library::{Library, assets_dir};
/// use procgena_mushroom::{Mushroom, MushroomDetail, MushroomRecipe};
///
/// let mut library = Library::new();
/// library.register::<MushroomRecipe>();
/// library.load_assets(&assets_dir())?;
/// let recipe = library.resolve::<MushroomRecipe>("fly_agaric")?;
/// let mushroom = Mushroom::from_recipe(&recipe)?;
/// let close = mushroom.mesh();
/// let far = mushroom.mesh_with_detail(&MushroomDetail::LOW)?;
/// assert!(far.triangle_count() < close.triangle_count());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone)]
pub struct Mushroom {
    options: MushroomOptions,
    bodies: Vec<MushroomBody>,
    members: Vec<MushroomInstance>,
}

/// One single mushroom, without any cluster: the shape that the members of
/// a [`Mushroom`] are copies of.
///
/// Its options are the [`Mushroom`]'s, with this body's own seed, small
/// differences in height, and a single stem. It stands on the ground at the
/// origin, growing up the +Y axis, in metres.
///
/// Bodies with the same [`id`](Self::id) are identical.
#[derive(Debug, Clone)]
pub struct MushroomBody {
    pub(crate) options: MushroomOptions,
    pub(crate) id: BodyId,
    pub(crate) shape: Shape,
    pub(crate) gpu: gpu::Compute,
    pub(crate) record: std::sync::Arc<[[f32; 4]]>,
}

/// Names one [`MushroomBody`]: bodies with equal ids are identical, so a
/// renderer can mesh each id once and share it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BodyId {
    /// The pool of the options the body was grown from; see
    /// [`MushroomOptions::pool`].
    pub pool: PoolId,
    /// The seed the whole mushroom or cluster was grown with: the options'
    /// [`default_seed`](MushroomOptions::default_seed) for a [`Mushroom`],
    /// or an Ecotope entry’s specimen seed.
    pub seed: u32,
    /// The body's index among the bodies grown with that seed.
    pub index: u32,
}

impl Mushroom {
    /// Creates a mushroom, or a cluster, from `options`, after checking
    /// them. Its shape comes from [`MushroomOptions::default_seed`].
    ///
    /// # Errors
    ///
    /// Returns the first setting that is out of range.
    pub fn new(options: MushroomOptions) -> Result<Self, OptionsError> {
        options.validate()?;
        let gpu = gpu::Compute::headless().map_err(OptionsError::Gpu)?;
        Self::with_compute(&gpu, options)
    }

    /// Grow on an existing renderer or worker device.
    ///
    /// # Errors
    /// Reports invalid options or GPU submission and transfer failures.
    pub fn with_compute(
        gpu: &gpu::Compute,
        options: MushroomOptions,
    ) -> Result<Self, OptionsError> {
        options.validate()?;
        let seed = options.default_seed;
        let (bodies, members) = gpu::grow(gpu, &options, seed, None)?;
        Ok(Self {
            options,
            bodies,
            members,
        })
    }

    /// Creates a mushroom, or a cluster, from a recipe's settings. To adjust
    /// settings first, clone [`MushroomRecipe::mushroom`], edit it, and pass
    /// it to [`Self::new`] instead.
    ///
    /// # Errors
    ///
    /// Returns the first setting that is out of range. Built-in recipes
    /// always pass; a recipe read from a file was checked when it was read.
    pub fn from_recipe(recipe: &MushroomRecipe) -> Result<Self, OptionsError> {
        Self::new(recipe.mushroom.clone())
    }

    /// Returns the options this mushroom was made from.
    pub fn options(&self) -> &MushroomOptions {
        &self.options
    }

    /// Returns the different single mushrooms the members are copies of.
    /// A mushroom with one stem has exactly one body.
    pub fn bodies(&self) -> &[MushroomBody] {
        &self.bodies
    }

    /// Returns the placed mushrooms, largest first. A mushroom with one stem
    /// has one member, at the origin and unscaled.
    pub fn members(&self) -> &[MushroomInstance] {
        &self.members
    }

    /// Builds the mesh of every member at the game level
    /// ([`MushroomOptions::game_level`]): the mushroom's real shape.
    pub fn mesh(&self) -> MushroomMesh {
        self.combined(&self.options.game_level)
    }

    /// Builds the mesh of every member at `detail`, such as
    /// [`MushroomDetail::LOW`] for a cheaper version.
    ///
    /// # Errors
    ///
    /// Returns an error if a count in `detail` is out of range.
    pub fn mesh_with_detail(&self, detail: &MushroomDetail) -> Result<MushroomMesh, OptionsError> {
        detail.validate()?;
        gpu::placed(&self.bodies, &self.members, detail, None)
    }

    /// The game-level detail and the lower detail derived from it.
    pub fn lod(&self) -> Lod<MushroomDetail> {
        self.options.game_level.lod()
    }

    /// Builds the mesh of every member at the game level and at the lower
    /// detail, game level first, each with the step that draws it.
    pub fn lod_meshes(&self) -> [(Step, MushroomMesh); 2] {
        self.try_lod_meshes().expect("mushroom mesh generation")
    }

    /// Build the two placed meshes and report any GPU errors.
    ///
    /// # Errors
    /// Reports invalid detail, GPU limits and transfer errors.
    pub fn try_lod_meshes(&self) -> Result<[(Step, MushroomMesh); 2], OptionsError> {
        let lod = self.lod();
        let [(a, game), (b, lower)] = lod.meshes();
        Ok([
            (a, self.mesh_with_detail(game)?),
            (b, self.mesh_with_detail(lower)?),
        ])
    }

    /// The diameter in metres of a sphere around every member: the
    /// diagonal of [`bounds`](Self::bounds). Renderers measure the
    /// mushroom's size on screen with it, to choose which mesh or impostor
    /// to draw.
    pub fn bounding_diameter(&self) -> f32 {
        let (min, max) = self.bounds();
        min.distance(max)
    }

    /// Returns the smallest and largest corners of a box that roughly holds
    /// every member, in metres: each member's stem from its lowest point to
    /// the top of its cap, widened by its cap radius.
    pub fn bounds(&self) -> (Vec3, Vec3) {
        let mut min = Vec3::splat(f32::MAX);
        let mut max = Vec3::splat(f32::MIN);
        for member in &self.members {
            let body = &self.bodies[member.variant as usize];
            let at = member.transform();
            let reach = Vec3::splat(body.cap_radius() * member.scale);
            for point in [body.bottom(), body.cap_centre(), body.apex()] {
                let p = at.transform_point3(point);
                min = min.min(p - reach);
                max = max.max(p + reach);
            }
        }
        (min, max)
    }

    /// Build the placed members of each body for per-material impostor bakes.
    ///
    /// # Errors
    /// Reports invalid detail, GPU limits and transfer errors.
    pub fn placed_variants(
        &self,
        detail: &MushroomDetail,
    ) -> Result<Vec<MushroomMesh>, OptionsError> {
        (0..self.bodies.len())
            .map(|index| gpu::placed(&self.bodies, &self.members, detail, Some(index as u32)))
            .collect()
    }

    fn combined(&self, detail: &MushroomDetail) -> MushroomMesh {
        self.mesh_with_detail(detail)
            .expect("mushroom mesh generation")
    }
}

impl MushroomBody {
    /// The seeded profiles, stem frames and wart locations before tessellation.
    pub fn shape(&self) -> &Shape {
        &self.shape
    }

    /// Makes the one body of a single-stem mushroom grown from `options`
    /// with `seed`: exactly the mushroom the options describe, with `seed`
    /// in place of theirs. The cluster settings are not used.
    pub(crate) fn single(
        gpu: &gpu::Compute,
        options: &MushroomOptions,
        seed: u32,
    ) -> Result<Self, OptionsError> {
        let id = BodyId {
            pool: options.pool(),
            seed,
            index: 0,
        };
        let options = MushroomOptions {
            default_seed: seed,
            cluster: ClusterOptions::default(),
            ..options.clone()
        };
        let (mut bodies, _) = gpu::grow(gpu, &options, seed, None)?;
        let mut body = bodies.remove(0);
        body.id = id;
        Ok(body)
    }

    /// Returns this body's id. Bodies with equal ids are identical.
    pub fn id(&self) -> BodyId {
        self.id
    }

    /// Returns this body's options. Its
    /// [`cluster`](MushroomOptions::cluster) settings are the defaults,
    /// with a single stem, so bodies from different clusters compare equal
    /// when they look the same.
    pub fn options(&self) -> &MushroomOptions {
        &self.options
    }

    /// Builds the mesh at `detail`, such as [`MushroomDetail::LOW`].
    ///
    /// # Errors
    ///
    /// Returns an error if a count in `detail` is out of range.
    pub fn mesh_with_detail(&self, detail: &MushroomDetail) -> Result<MushroomMesh, OptionsError> {
        detail.validate()?;
        gpu::mesh(&self.gpu, &self.options, detail)
    }

    /// Builds the mesh at each of `lod`'s two details, game level first,
    /// each with the step that draws it. Pass the body's own
    /// [`lod`](MushroomDetail::lod), or one with changes of your own, such
    /// as [`paint_warts`](MushroomDetail::paint_warts) turned off.
    ///
    /// # Errors
    ///
    /// Returns an error if a count in either detail is out of range.
    pub fn lod_meshes(
        &self,
        lod: &Lod<MushroomDetail>,
    ) -> Result<[(Step, MushroomMesh); 2], OptionsError> {
        lod.game.validate()?;
        lod.lower.validate()?;
        let [(a, game), (b, lower)] = lod.meshes();
        Ok([
            (a, self.mesh_with_detail(game)?),
            (b, self.mesh_with_detail(lower)?),
        ])
    }

    /// The diameter in metres of a sphere around the body: the diagonal of
    /// a box from the bottom of its stem to the top of its cap, widened by
    /// its cap radius, as for [`Mushroom::bounds`]. Renderers measure a
    /// copy's size on screen with it, times the copy's scale.
    pub fn bounding_diameter(&self) -> f32 {
        let reach = Vec3::splat(self.cap_radius());
        let points = [self.bottom(), self.cap_centre(), self.apex()];
        let min = points.iter().fold(Vec3::MAX, |m, p| m.min(*p)) - reach;
        let max = points.iter().fold(Vec3::MIN, |m, p| m.max(*p)) + reach;
        min.distance(max)
    }

    /// Returns the cap radius in metres.
    pub fn cap_radius(&self) -> f32 {
        self.shape.radius
    }

    /// Returns the position of the top centre of the cap.
    pub fn apex(&self) -> Vec3 {
        self.shape.cap_apex
    }

    /// Returns the unit direction the cap faces (its axis).
    pub fn cap_axis(&self) -> Vec3 {
        self.shape.cap_rotation * Vec3::Y
    }

    /// Returns the top of the stem, where the cap sits.
    pub fn cap_centre(&self) -> Vec3 {
        self.shape.stem_centre(1.0)
    }

    /// Returns the stem's radius at the ground in metres, including any
    /// bulb.
    pub fn base_radius(&self) -> f32 {
        self.shape.stem_radius(0.0)
    }

    /// Returns the lowest point of the stem's centre line: the bottom of a
    /// closed stem, below the ground, or the origin for an open one.
    pub fn bottom(&self) -> Vec3 {
        let ground = self.shape.stem_centre(0.0);
        self.shape.bottom_depth.map_or(ground, |depth| {
            ground - self.shape.stem_tangent(0.0) * depth
        })
    }
}
