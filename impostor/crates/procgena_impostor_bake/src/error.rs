use std::fmt;

/// Why a bake or a measurement can't go ahead, or failed.
#[derive(Clone, Debug, PartialEq)]
pub enum BakeError {
    /// The [`BakeConfig`](crate::BakeConfig) can't be baked on any device.
    Config(String),
    /// The configuration or the mesh needs more than this device allows.
    OverLimit {
        /// What is over the limit.
        what: &'static str,
        /// How much is needed.
        needed: u64,
        /// The device's limit.
        limit: u64,
    },
    /// A texture handed to [`Finisher::encode`](crate::Finisher::encode)
    /// doesn't match the descriptor the configuration gives for it.
    Texture {
        /// Which texture.
        which: &'static str,
        /// What is wrong with it.
        reason: String,
    },
    /// The mesh to measure, or how it was described, can't be measured.
    Mesh(String),
    /// The measured sphere has no size, or isn't finite: the mesh had no
    /// live vertices, or a position or bound that isn't finite.
    Sphere([f32; 4]),
    /// Reading the sphere back from the GPU failed.
    Readback(String),
}

impl fmt::Display for BakeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Config(reason) => write!(f, "impostor bake configuration: {reason}"),
            Self::OverLimit {
                what,
                needed,
                limit,
            } => write!(
                f,
                "{what} needs {needed}, over the device's limit of {limit}"
            ),
            Self::Texture { which, reason } => write!(f, "{which} texture: {reason}"),
            Self::Mesh(reason) => write!(f, "mesh to measure: {reason}"),
            Self::Sphere(values) => write!(
                f,
                "measured sphere {values:?} is empty or not finite: the mesh has no live \
                 vertices, or a position or bound that isn't finite"
            ),
            Self::Readback(reason) => write!(f, "reading the sphere back: {reason}"),
        }
    }
}

impl std::error::Error for BakeError {}

/// `Ok` if `needed` is within `limit`, otherwise an
/// [`OverLimit`](BakeError::OverLimit) error naming `what`.
pub(crate) fn within(what: &'static str, needed: u64, limit: u64) -> Result<(), BakeError> {
    if needed <= limit {
        Ok(())
    } else {
        Err(BakeError::OverLimit {
            what,
            needed,
            limit,
        })
    }
}
