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
