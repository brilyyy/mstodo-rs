//! Offline copy of the store, so the app shows tasks before the first sync (ADR-018).
//! It holds work data: owner-only permissions, written atomically.

use crate::paths::{self, Dir};
use crate::store::Store;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

/// `$XDG_CACHE_HOME/mstodo-rs/snapshot.json`, else `~/.cache/...`.
pub fn default_path() -> Option<PathBuf> {
    Some(
        paths::base(Dir::Cache)?
            .join("mstodo-rs")
            .join("snapshot.json"),
    )
}

pub fn load(path: &Path) -> Option<Store> {
    let text = fs::read_to_string(path).ok()?;
    serde_json::from_str(&text)
        .inspect_err(|e| log::warn!("snapshot unreadable, ignored: {e}"))
        .ok()
}

pub fn save(path: &Path, store: &Store) -> std::io::Result<()> {
    write_private(path, &serde_json::to_vec(store)?)
}

/// Owner-only file in an owner-only directory, replaced atomically (temp file, then rename).
pub(crate) fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        let mut builder = fs::DirBuilder::new();
        builder.recursive(true);
        // shortcut: on Windows the files get the user profile's ACLs, no extra restriction.
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
        builder.create(dir)?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(&tmp)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_owner_only() {
        let dir = std::env::temp_dir().join(format!("mstodo-snapshot-{}", std::process::id()));
        let path = dir.join("sub").join("snapshot.json");
        let mut store = Store::default();
        store.set_folder_tasks("f", vec![]);
        save(&path, &store).unwrap();
        assert!(load(&path).unwrap().tasks.contains_key("f"));
        #[cfg(unix)]
        assert_eq!(
            std::os::unix::fs::PermissionsExt::mode(&fs::metadata(&path).unwrap().permissions())
                & 0o777,
            0o600
        );
        fs::write(&path, "not json").unwrap();
        assert!(load(&path).is_none());
        fs::remove_dir_all(dir).unwrap();
    }
}
