//! Update check: the latest GitHub release, whether it is newer, and the download for this OS.

use serde::Deserialize;

const LATEST: &str = "https://api.github.com/repos/brilyyy/mstodo-rs/releases/latest";

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Asset {
    pub name: String,
    pub browser_download_url: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Release {
    pub tag_name: String,
    pub html_url: String,
    #[serde(default)]
    pub assets: Vec<Asset>,
}

impl Release {
    /// The file to download on this machine, else the release page (Linux: the package depends
    /// on the distro).
    pub fn download_url(&self) -> &str {
        pick(&self.assets, std::env::consts::OS, std::env::consts::ARCH).unwrap_or(&self.html_url)
    }
}

/// Blocking; run it off the UI thread. None: nothing released yet.
pub fn latest() -> Result<Option<Release>, String> {
    let agent = concat!("mstodo-rs/", env!("CARGO_PKG_VERSION"));
    let mut response = match ureq::get(LATEST)
        .header("User-Agent", agent)
        .header("Accept", "application/vnd.github+json")
        .call()
    {
        Err(ureq::Error::StatusCode(404)) => return Ok(None),
        result => result.map_err(|e| e.to_string())?,
    };
    let text = response
        .body_mut()
        .read_to_string()
        .map_err(|e| e.to_string())?;
    serde_json::from_str(&text)
        .map(Some)
        .map_err(|e| e.to_string())
}

fn version(text: &str) -> Option<(u32, u32, u32)> {
    let mut parts = text.trim().trim_start_matches('v').split('.');
    let mut next = || parts.next()?.parse().ok();
    Some((next()?, next()?, next()?))
}

/// True when `tag` (`v1.2.3`) is a later version than `current` (`1.2.2`).
pub fn newer(current: &str, tag: &str) -> bool {
    matches!((version(current), version(tag)), (Some(a), Some(b)) if b > a)
}

/// The release file named by `packaging/dist-*` for this OS and architecture.
fn pick<'a>(assets: &'a [Asset], os: &str, arch: &str) -> Option<&'a str> {
    let suffix = match os {
        "macos" => format!("-macos-{arch}.dmg"),
        "windows" => format!("-windows-{arch}.zip"),
        _ => return None,
    };
    assets
        .iter()
        .find(|a| a.name.ends_with(&suffix))
        .map(|a| a.browser_download_url.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newer_compares_numbers_not_text() {
        assert!(newer("0.3.4", "v0.3.5"));
        assert!(newer("0.3.9", "v0.3.10"));
        assert!(newer("0.9.0", "1.0.0"));
        assert!(!newer("0.3.4", "v0.3.4"));
        assert!(!newer("0.3.5", "v0.3.4"));
        assert!(!newer("0.3.4", "nightly"));
    }

    #[test]
    fn pick_matches_os_and_arch() {
        let asset = |name: &str| Asset {
            name: name.into(),
            browser_download_url: format!("https://x/{name}"),
        };
        let assets = [
            asset("mstodo-0.3.5-macos-aarch64.dmg"),
            asset("mstodo-0.3.5-macos-x86_64.dmg"),
            asset("mstodo-0.3.5-windows-x86_64.zip"),
            asset("mstodo-0.3.5-linux-x86_64.deb"),
        ];
        assert_eq!(
            pick(&assets, "macos", "aarch64"),
            Some("https://x/mstodo-0.3.5-macos-aarch64.dmg")
        );
        assert_eq!(
            pick(&assets, "windows", "x86_64"),
            Some("https://x/mstodo-0.3.5-windows-x86_64.zip")
        );
        assert_eq!(pick(&assets, "linux", "x86_64"), None);
        assert_eq!(pick(&assets, "windows", "aarch64"), None);
    }
}
