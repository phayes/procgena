//! Stream to a hidden sibling. Readers of a recipe, export or cached
//! texture see the previous file until the complete replacement is ready.
use std::fs::{self, File};
use std::io::{self, BufWriter, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

pub fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    write_with(path, |out| out.write_all(bytes))
}

pub fn write_with(
    path: &Path,
    encode: impl FnOnce(&mut BufWriter<File>) -> io::Result<()>,
) -> io::Result<()> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(dir)?;
    let (part, file) = loop {
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let part = dir.join(format!(".procgena-{}-{id}.part", std::process::id()));
        match File::create_new(&part) {
            Ok(file) => break (part, file),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    };
    let mut out = BufWriter::new(file);
    let result = encode(&mut out).and_then(|_| out.flush());
    drop(out);
    let result = result.and_then(|_| fs::rename(&part, path));
    if result.is_err() {
        let _ = fs::remove_file(&part);
    }
    result
}
