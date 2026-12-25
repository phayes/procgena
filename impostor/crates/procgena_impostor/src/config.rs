use wgpu::{Extent3d, Limits, TextureDescriptor, TextureDimension, TextureFormat, TextureUsages};

use crate::error::{BakeError, within};
use crate::shader_constants::{BINS, LINE};

/// The format of an impostor's colour textures: sRGB colour, with coverage
/// in alpha. Colour is not multiplied by coverage.
pub const COLOUR_FORMAT: TextureFormat = TextureFormat::Rgba8UnormSrgb;

/// The format of an impostor's normal and depth textures: the normal packed
/// into 0–1 (`n * 0.5 + 0.5`) in RGB, and depth in alpha.
pub const DETAIL_FORMAT: TextureFormat = TextureFormat::Rgba8Unorm;

/// The format of an impostor's material textures: roughness, reflectance,
/// metallic and occlusion, one per channel, each 0 to 1.
pub const MATERIAL_FORMAT: TextureFormat = TextureFormat::Rgba8Unorm;

/// How an impostor is laid out and finished.
///
/// The atlas holds `views_per_side × views_per_side` square views of
/// `texels_per_view` texels along each side. Check it with
/// [`validate`](Self::validate), or let [`Finisher::new`](crate::Finisher::new)
/// do so.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BakeConfig {
    /// Views along each side of the atlas. At least 1.
    pub views_per_side: u32,
    /// Texels along each side of one view. At least 1.
    pub texels_per_view: u32,
    /// The smallest view, in texels along a side, that a smaller level may
    /// have. At least 1.
    pub smallest_view: u32,
    /// Samples per texel when the first level is drawn: 1 or 4.
    pub samples: u32,
    /// How coverage is carried into the smaller levels.
    pub coverage: Coverage,
    /// Whether bakes also finish a material texture, with
    /// [`Finisher::encode_with_material`](crate::Finisher::encode_with_material).
    /// Needs views that can be halved at least once (see
    /// [`material_levels`](Self::material_levels)).
    pub material: bool,
    /// How normals are stored where several are averaged into one.
    pub normals: Normals,
}

/// How an impostor stores a normal averaged from several: from the samples
/// of one texel when the first level is drawn with several, and from the
/// texels each texel of a smaller level replaces. With one sample per
/// texel, the full-size level keeps its normals as drawn either way.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Normals {
    /// Unit length, as a normal is usually stored.
    #[default]
    Unit,
    /// As long as the average, weighted by coverage: shorter where the
    /// normals averaged point different ways, which a shader can read as a
    /// rougher surface.
    Averaged,
}

/// How coverage (the colour's alpha) is carried into an impostor's smaller
/// levels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Coverage {
    /// Each smaller texel takes the mean coverage of the four it replaces,
    /// for soft edges. Thin parts fade out with distance.
    Averaged,
    /// Each smaller view's coverage is scaled so that its share of texels at
    /// or above `cutoff` stays as close as it can to the full-size view's.
    /// Suits impostors drawn with alpha cut out at `cutoff`, whose thin
    /// parts would otherwise vanish with distance. `cutoff` is above 0 and
    /// at most 1.
    Kept {
        /// The coverage at or above which the drawing shader keeps a texel.
        cutoff: f32,
    },
}

impl BakeConfig {
    /// Texels along each side of the full-size atlas. Saturates if the
    /// configuration is too large to bake.
    pub fn atlas_size(&self) -> u32 {
        self.views_per_side.saturating_mul(self.texels_per_view)
    }

    /// How many levels the destination textures have, the full-size level
    /// included.
    ///
    /// Each smaller level halves every view while the view's width is even
    /// and the halved width is at least [`smallest_view`](Self::smallest_view).
    pub fn levels(&self) -> u32 {
        let mut view = self.texels_per_view;
        let mut levels = 1;
        while view > 0 && view.is_multiple_of(2) && view / 2 >= self.smallest_view.max(1) {
            view /= 2;
            levels += 1;
        }
        levels
    }

    /// Texels along each side of one view at level `level`, where 0 is the
    /// full-size level.
    pub fn view_size(&self, level: u32) -> u32 {
        self.texels_per_view >> level
    }

    /// Texels along each side of the atlas at level `level`, where 0 is the
    /// full-size level.
    pub fn level_size(&self, level: u32) -> u32 {
        self.atlas_size() >> level
    }

    /// Checks that this configuration can be baked on a device with
    /// `limits`.
    ///
    /// # Errors
    ///
    /// [`BakeError::Config`] if a setting is out of range, and
    /// [`BakeError::OverLimit`] if the textures, scratch buffers or
    /// dispatches would exceed `limits`.
    pub fn validate(&self, limits: &Limits) -> Result<(), BakeError> {
        // Settings that no device can bake.
        let config = |reason: &str| Err(BakeError::Config(reason.into()));
        if self.views_per_side == 0 || self.texels_per_view == 0 || self.smallest_view == 0 {
            return config(
                "views per side, texels per view and the smallest view must be at least 1",
            );
        }
        if self.texels_per_view > u32::from(u16::MAX) {
            return config("texels per view must be at most 65535");
        }
        if !matches!(self.samples, 1 | 4) {
            return config("samples per texel must be 1 or 4");
        }
        if let Coverage::Kept { cutoff } = self.coverage
            && !(cutoff > 0.0 && cutoff <= 1.0)
        {
            return config("the coverage cut-off must be above 0 and at most 1");
        }
        let Some(size) = self.views_per_side.checked_mul(self.texels_per_view) else {
            return config("the atlas is too large");
        };
        if self.material && self.material_levels() == 0 {
            return config("a material texture needs views that can be halved at least once");
        }

        // Textures.
        within(
            "atlas size in texels",
            size.into(),
            limits.max_texture_dimension_2d.into(),
        )?;

        // Scratch buffers. The largest holds one word per full-size texel.
        let texels = u64::from(size) * u64::from(size);
        let largest = texels * 4;
        within(
            "the filling's scratch buffer, in bytes",
            largest,
            limits.max_storage_buffer_binding_size,
        )?;
        within(
            "the filling's scratch buffer, in bytes",
            largest,
            limits.max_buffer_size,
        )?;

        // Dispatches and workgroups.
        let max_groups = u64::from(limits.max_compute_workgroups_per_dimension);
        within(
            "the row pass, in workgroups",
            (u64::from(self.views_per_side) * u64::from(size)).div_ceil(LINE.into()),
            max_groups,
        )?;
        within(
            "the column and coverage passes, in workgroups per side",
            self.views_per_side.into(),
            max_groups,
        )?;
        within(
            "the coverage pass, in invocations per workgroup",
            BINS.into(),
            limits
                .max_compute_invocations_per_workgroup
                .min(limits.max_compute_workgroup_size_x)
                .into(),
        )?;
        within(
            "storage buffers per shader stage",
            3,
            limits.max_storage_buffers_per_shader_stage.into(),
        )?;
        Ok(())
    }

    /// Descriptors for the first level the caller draws: the colour texture
    /// (with [`COLOUR_FORMAT`]) and the normal and depth texture (with
    /// [`DETAIL_FORMAT`]), each one level of [`atlas_size`](Self::atlas_size)
    /// texels square, with [`samples`](Self::samples) samples per texel.
    ///
    /// The caller clears both to zero, draws covered texels with alpha
    /// above 0, and may add usages.
    pub fn first_level_descriptors(&self) -> [TextureDescriptor<'static>; 2] {
        let usage = TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING;
        [
            self.descriptor(
                "Impostor first level colour",
                COLOUR_FORMAT,
                1,
                self.samples,
                usage,
            ),
            self.descriptor(
                "Impostor first level normal and depth",
                DETAIL_FORMAT,
                1,
                self.samples,
                usage,
            ),
        ]
    }

    /// Descriptors for the finished textures: colour (with [`COLOUR_FORMAT`])
    /// and normal and depth (with [`DETAIL_FORMAT`]), each
    /// [`atlas_size`](Self::atlas_size) texels square with
    /// [`levels`](Self::levels) mip levels and one sample per texel.
    ///
    /// They can be copied from, to read them back; the caller may add
    /// usages.
    pub fn destination_descriptors(&self) -> [TextureDescriptor<'static>; 2] {
        let usage = TextureUsages::RENDER_ATTACHMENT
            | TextureUsages::TEXTURE_BINDING
            | TextureUsages::COPY_SRC;
        let levels = self.levels();
        [
            self.descriptor("Impostor colour", COLOUR_FORMAT, levels, 1, usage),
            self.descriptor("Impostor normal and depth", DETAIL_FORMAT, levels, 1, usage),
        ]
    }

    /// How many levels a finished material texture has: one fewer than
    /// [`levels`](Self::levels), since its first level is already half
    /// size. Material level `m` lines up with colour level `m + 1`, view for
    /// view and texel for texel. Zero when the views can't be halved at all,
    /// and then there can be no material texture.
    pub fn material_levels(&self) -> u32 {
        self.levels() - 1
    }

    /// Descriptors for an impostor's material, or `None` without
    /// [`material`](Self::material) or when its views can't be halved (see
    /// [`material_levels`](Self::material_levels)).
    ///
    /// The first is the first level the caller draws, like those of
    /// [`first_level_descriptors`](Self::first_level_descriptors): full
    /// size, with [`samples`](Self::samples) samples per texel. The second
    /// is the finished texture, half of [`atlas_size`](Self::atlas_size)
    /// texels square with [`material_levels`](Self::material_levels) mip
    /// levels, as [`destination_descriptors`](Self::destination_descriptors)
    /// are otherwise. Both have [`MATERIAL_FORMAT`].
    pub fn material_descriptors(&self) -> Option<[TextureDescriptor<'static>; 2]> {
        let levels = self.material_levels();
        if !self.material || levels == 0 {
            return None;
        }
        let first = self.descriptor(
            "Impostor first level material",
            MATERIAL_FORMAT,
            1,
            self.samples,
            TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
        );
        let mut finished = self.descriptor(
            "Impostor material",
            MATERIAL_FORMAT,
            levels,
            1,
            TextureUsages::RENDER_ATTACHMENT
                | TextureUsages::TEXTURE_BINDING
                | TextureUsages::COPY_SRC,
        );
        let half = self.level_size(1);
        finished.size.width = half;
        finished.size.height = half;
        Some([first, finished])
    }

    /// A square 2D descriptor the size of the atlas.
    fn descriptor(
        &self,
        label: &'static str,
        format: TextureFormat,
        mip_level_count: u32,
        sample_count: u32,
        usage: TextureUsages,
    ) -> TextureDescriptor<'static> {
        let size = self.atlas_size();
        TextureDescriptor {
            label: Some(label),
            size: Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: 1,
            },
            mip_level_count,
            sample_count,
            dimension: TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
            texture_binding_view_dimension: None,
        }
    }
}
