use std::fs::{self, File};
use std::io::Write;
use std::path::Path;

pub fn commit_config_atomic(dest_path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    // Atomic replacement is intentional: fsync the temp file, then rename it into place.
    let tmp_path = dest_path.with_extension("tmp");
    let mut tmp = File::create(&tmp_path)?;
    tmp.write_all(bytes)?;
    tmp.sync_all()?;
    drop(tmp);
    fs::rename(&tmp_path, &dest_path)?;
    if let Some(parent) = dest_path.parent() {
        File::open(parent)?.sync_all()?;
    }
    Ok(())
}
