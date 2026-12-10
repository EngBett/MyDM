//! "Update yt-dlp": download the latest release into the app-data dir, verify its
//! SHA-256 against the release's `SHA2-256SUMS`, then atomically swap it in.
//! Never writes into the install directory.

use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use super::tools::{exe_name, updated_bin_dir};
use crate::error::{Error, Result};

const BASE: &str = "https://github.com/yt-dlp/yt-dlp/releases/latest/download";

/// Release asset name for this platform.
pub fn asset_name() -> Option<&'static str> {
    if cfg!(target_os = "windows") {
        Some(if cfg!(target_arch = "aarch64") { "yt-dlp_arm64.exe" } else { "yt-dlp.exe" })
    } else if cfg!(target_os = "macos") {
        Some("yt-dlp_macos")
    } else if cfg!(target_os = "linux") {
        Some(if cfg!(target_arch = "aarch64") { "yt-dlp_linux_aarch64" } else { "yt-dlp_linux" })
    } else {
        None
    }
}

pub fn parse_sums(sums: &str, asset: &str) -> Option<String> {
    sums.lines().find_map(|l| {
        let mut it = l.split_whitespace();
        let hash = it.next()?;
        let name = it.next()?.trim_start_matches('*');
        (name == asset && hash.len() == 64).then(|| hash.to_ascii_lowercase())
    })
}

pub async fn update_ytdlp(client: &reqwest::Client, app_data: &Path) -> Result<PathBuf> {
    let asset = asset_name().ok_or_else(|| Error::Media("unsupported platform".into()))?;
    let sums = client.get(format!("{BASE}/SHA2-256SUMS")).send().await?.error_for_status()?.text().await?;
    let expected = parse_sums(&sums, asset).ok_or_else(|| Error::Media("checksum for asset not found".into()))?;
    let bytes = client.get(format!("{BASE}/{asset}")).send().await?.error_for_status()?.bytes().await?;
    let actual = hex::encode(Sha256::digest(&bytes));
    if actual != expected {
        return Err(Error::Media("downloaded yt-dlp failed checksum verification".into()));
    }
    let dir = updated_bin_dir(app_data);
    tokio::fs::create_dir_all(&dir).await?;
    let target = dir.join(exe_name("yt-dlp"));
    let tmp = dir.join(format!("{}.new", exe_name("yt-dlp")));
    tokio::fs::write(&tmp, &bytes).await?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        tokio::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755)).await?;
    }
    tokio::fs::rename(&tmp, &target).await?;
    Ok(target)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_checksums() {
        let sums = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa  yt-dlp\n\
                    BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB  yt-dlp_macos\n";
        assert_eq!(parse_sums(sums, "yt-dlp_macos").unwrap(), "b".repeat(64));
        assert!(parse_sums(sums, "yt-dlp.exe").is_none());
    }
}
