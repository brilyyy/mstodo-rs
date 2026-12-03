//! Where per-user files live: `XDG_*` then `$HOME` on Unix, `%APPDATA%` and `%LOCALAPPDATA%` on Windows.

use std::path::PathBuf;

#[derive(Clone, Copy)]
pub enum Dir {
    /// Settings and themes.
    Config,
    /// Machine state, such as the window size.
    State,
    /// What can be fetched again.
    Cache,
}

/// The base directory of `dir`, without the app's own folder; none when the home is unknown.
pub fn base(dir: Dir) -> Option<PathBuf> {
    #[cfg(windows)]
    {
        let var = match dir {
            Dir::Config => "APPDATA",
            Dir::State | Dir::Cache => "LOCALAPPDATA",
        };
        std::env::var_os(var)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    }
    #[cfg(not(windows))]
    {
        let (var, fallback) = match dir {
            Dir::Config => ("XDG_CONFIG_HOME", ".config"),
            Dir::State => ("XDG_STATE_HOME", ".local/state"),
            Dir::Cache => ("XDG_CACHE_HOME", ".cache"),
        };
        std::env::var_os(var)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(fallback)))
    }
}

/// The single-instance socket, shared by `mstodo` and `mstodo-mcp`.
#[cfg(unix)]
pub fn instance_socket() -> PathBuf {
    match std::env::var_os("XDG_RUNTIME_DIR").filter(|v| !v.is_empty()) {
        Some(dir) => PathBuf::from(dir).join("mstodo.sock"),
        // macOS has no XDG_RUNTIME_DIR; the path must be the same in every process of this user.
        None => base(Dir::State)
            .unwrap_or_else(std::env::temp_dir)
            .join("mstodo-rs/mstodo.sock"),
    }
}

#[cfg(all(test, unix))]
mod tests {
    #[test]
    fn socket_path_is_not_per_process() {
        let path = super::instance_socket().display().to_string();
        assert!(!path.contains(&std::process::id().to_string()), "{path}");
    }
}
