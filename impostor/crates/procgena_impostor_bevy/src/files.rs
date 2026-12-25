//! What asset files hold, for impostor keys.
//!
//! An impostor drawn with image files, such as leaf cards, must change its
//! key when those files change, but not when the same files are found in
//! another folder. [`FileFingerprints`] reads each set of files once, in
//! the background, and hashes what they hold.

use std::collections::HashMap;

use bevy::asset::{AssetPath, CowArc};
use bevy::prelude::*;
use bevy::tasks::{IoTaskPool, Task, block_on, poll_once};
use procgena_core::ContentHasher;

/// What a set of asset files holds, as [`FileFingerprints`] read it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileFingerprint {
    /// A hash of the bytes of every file, in the order given.
    Read([u8; 8]),
    /// One of the files could not be read; the error was logged.
    Unreadable,
}

impl FileFingerprint {
    /// `fingerprint` as a part of an impostor key's `extra`: the hash when
    /// the files were read, and fixed markers when one couldn't be read or
    /// there are no files (`None`), so none of the three share a key.
    #[must_use]
    pub fn key_part(fingerprint: Option<Self>) -> [u8; 8] {
        match fingerprint {
            None => *b"no files",
            Some(Self::Read(bytes)) => bytes,
            Some(Self::Unreadable) => *b"unread  ",
        }
    }
}

/// The fingerprints of sets of asset files, each read once in the
/// background through the app's asset sources. The [`ImpostorPlugin`]
/// adds it.
///
/// [`ImpostorPlugin`]: crate::ImpostorPlugin
#[derive(Resource, Default)]
pub struct FileFingerprints {
    known: HashMap<Vec<String>, FileFingerprint>,
    reading: HashMap<Vec<String>, Task<FileFingerprint>>,
}

impl FileFingerprints {
    /// The fingerprint of the asset files `paths`, such as
    /// `textures/leaves/oak-color-bc7.ktx2`, or `None` while they are read.
    /// Starts reading them through `asset_server` the first time they are
    /// asked for. Call [`poll`](Self::poll) each frame for the answer to
    /// arrive.
    pub fn get(&mut self, paths: &[String], asset_server: &AssetServer) -> Option<FileFingerprint> {
        if let Some(known) = self.known.get(paths) {
            return Some(*known);
        }
        if !self.reading.contains_key(paths) {
            let task = IoTaskPool::get().spawn(read_files(asset_server.clone(), paths.to_vec()));
            self.reading.insert(paths.to_vec(), task);
        }
        None
    }

    /// Keeps the fingerprints of the files that have been read.
    pub fn poll(&mut self) {
        let finished: Vec<(Vec<String>, FileFingerprint)> = self
            .reading
            .iter_mut()
            .filter_map(|(paths, task)| {
                block_on(poll_once(task)).map(|fingerprint| (paths.clone(), fingerprint))
            })
            .collect();
        for (paths, fingerprint) in finished {
            self.reading.remove(&paths);
            self.known.insert(paths, fingerprint);
        }
    }
}

/// Reads `paths` through `asset_server`'s asset sources, as they are
/// stored, and hashes their bytes. Logs an error and returns
/// [`FileFingerprint::Unreadable`] if one can't be read.
pub(crate) async fn read_files(asset_server: AssetServer, paths: Vec<String>) -> FileFingerprint {
    let mut hasher = ContentHasher::new();
    for path in &paths {
        let asset_path = AssetPath::parse(path);
        let read = async {
            let source = asset_server
                .get_source(asset_path.source())
                .map_err(|e| e.to_string())?;
            let mut reader = source
                .reader()
                .read(CowArc::Borrowed(asset_path.path()))
                .await
                .map_err(|e| e.to_string())?;
            let mut bytes = Vec::new();
            reader
                .read_to_end(&mut bytes)
                .await
                .map_err(|e| e.to_string())?;
            Ok::<_, String>(bytes)
        };
        match read.await {
            Ok(bytes) => hasher.write_bytes(&bytes),
            Err(error) => {
                error!("cannot read {path} for an impostor key: {error}");
                return FileFingerprint::Unreadable;
            }
        }
    }
    FileFingerprint::Read(hasher.finish().to_le_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fingerprints_follow_what_files_hold_not_where_they_are() {
        // The same bytes under two folders, and other bytes under a third.
        let assets =
            std::env::temp_dir().join(format!("procgena_impostor_files_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&assets);
        let paths = |root: &str| vec![format!("{root}/one.bin"), format!("{root}/two.bin")];
        for (root, bytes) in [("a", b"cards"), ("b", b"cards"), ("c", b"other")] {
            for path in paths(root) {
                let path = assets.join(path);
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::write(path, bytes).unwrap();
            }
        }
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            AssetPlugin {
                file_path: assets.to_string_lossy().into_owned(),
                ..default()
            },
        ));
        let server = app.world().resource::<AssetServer>().clone();
        let read = |root: &str| block_on(read_files(server.clone(), paths(root)));

        let [a, b, c, missing] = ["a", "b", "c", "missing"].map(read);
        assert!(matches!(a, FileFingerprint::Read(_)));
        assert_eq!(a, b);
        assert_ne!(a, c);
        assert_eq!(missing, FileFingerprint::Unreadable);
        let parts = [Some(a), Some(missing), None].map(FileFingerprint::key_part);
        assert!(parts[0] != parts[1] && parts[1] != parts[2] && parts[0] != parts[2]);
        let _ = std::fs::remove_dir_all(&assets);
    }
}
