// JSON files under ~/.config/mstodo-rs/ (ADR-004).
use serde::Serialize;
use std::path::Path;
use std::{fs, io};

/// Write via a temp file + rename, so a crash mid-write never leaves a half file.
pub fn write_json(path: &Path, value: &impl Serialize) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, serde_json::to_string_pretty(value)?)?;
    fs::rename(tmp, path)
}

#[cfg(test)]
pub fn temp_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("mstodo-rs-test-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    dir
}
