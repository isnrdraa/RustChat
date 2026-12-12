use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;
use url::Url;

const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
const LATEST_RELEASE_API: &str = "https://api.github.com/repos/isnrdraa/RustChat/releases/latest";
const MAX_INSTALLER_BYTES: u64 = 128 * 1024 * 1024;
const HTTP_TIMEOUT_SECS: u64 = 15;
const DOWNLOAD_TIMEOUT_SECS: u64 = 180;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateAsset {
    pub name: String,
    pub download_url: String,
    pub sha256sums_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateInfo {
    pub version: String,
    pub html_url: String,
    pub asset: Option<UpdateAsset>,
}

#[derive(Debug, Clone)]
pub enum UpdateCheckOutcome {
    Available(UpdateInfo),
    UpToDate { current: String },
    Failed(String),
}

#[derive(Debug, Clone)]
pub enum UpdateInstallOutcome {
    #[cfg(target_os = "linux")]
    LinuxPackageInstalled { version: String },
    #[cfg(target_os = "linux")]
    LinuxManualInstall { file_path: PathBuf },
    #[cfg(target_os = "windows")]
    WindowsInstallerLaunched,
    #[cfg(target_os = "macos")]
    MacOsDmgOpened { file_path: PathBuf },
    OpenReleasePage(String),
    Failed(String),
}

#[derive(Debug, Deserialize)]
struct GitHubRelease {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    assets: Vec<GitHubAsset>,
}

#[derive(Debug, Deserialize)]
struct GitHubAsset {
    name: String,
    browser_download_url: String,
}

/// Checks GitHub Releases for a newer RustChat version without modifying local state.
pub fn check_for_update() -> UpdateCheckOutcome {
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(HTTP_TIMEOUT_SECS))
        .build();

    let resp = match agent
        .get(LATEST_RELEASE_API)
        .set("User-Agent", &format!("RustChat/{CURRENT_VERSION}"))
        .set("Accept", "application/vnd.github+json")
        .call()
    {
        Ok(r) => r,
        Err(err) => return UpdateCheckOutcome::Failed(err.to_string()),
    };

    let body = match resp.into_string() {
        Ok(b) => b,
        Err(err) => return UpdateCheckOutcome::Failed(err.to_string()),
    };

    let release: GitHubRelease = match serde_json::from_str(&body) {
        Ok(r) => r,
        Err(err) => return UpdateCheckOutcome::Failed(err.to_string()),
    };

    let latest_version = normalize_version(&release.tag_name).to_string();
    if is_newer_version(CURRENT_VERSION, &latest_version) {
        let asset = select_asset_for_target(
            &release.assets,
            std::env::consts::OS,
            std::env::consts::ARCH,
        );
        UpdateCheckOutcome::Available(UpdateInfo {
            version: latest_version,
            html_url: release.html_url,
            asset,
        })
    } else {
        UpdateCheckOutcome::UpToDate {
            current: CURRENT_VERSION.to_string(),
        }
    }
}

/// Downloads the release asset, verifies its SHA-256 against `SHA256SUMS.txt`, and launches installation.
pub fn download_and_install_update(info: &UpdateInfo) -> UpdateInstallOutcome {
    let Some(ref asset) = info.asset else {
        return UpdateInstallOutcome::OpenReleasePage(info.html_url.clone());
    };

    if !is_trusted_github_url(&asset.download_url) {
        return UpdateInstallOutcome::Failed("Untrusted update download URL.".to_string());
    }

    let Some(ref sums_url) = asset.sha256sums_url else {
        return UpdateInstallOutcome::Failed("Release checksum file (SHA256SUMS.txt) is missing.".to_string());
    };
    if !is_trusted_github_url(sums_url) {
        return UpdateInstallOutcome::Failed("Untrusted checksum URL.".to_string());
    }

    let sums_agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(HTTP_TIMEOUT_SECS))
        .build();
    let sums_resp = match sums_agent
        .get(sums_url)
        .set("User-Agent", &format!("RustChat/{CURRENT_VERSION}"))
        .call()
    {
        Ok(r) => r,
        Err(err) => return UpdateInstallOutcome::Failed(err.to_string()),
    };
    let sums_text = match sums_resp.into_string() {
        Ok(text) => text,
        Err(err) => return UpdateInstallOutcome::Failed(err.to_string()),
    };

    let Some(expected_sha256) = parse_sha256_for_file(&sums_text, &asset.name) else {
        return UpdateInstallOutcome::Failed(format!(
            "SHA-256 entry not found for {}.",
            asset.name
        ));
    };

    let dest_dir = std::env::temp_dir().join("rustchat-update");
    if let Err(err) = fs::create_dir_all(&dest_dir) {
        return UpdateInstallOutcome::Failed(err.to_string());
    }

    let safe_name = sanitize_asset_filename(&asset.name);
    let part_path = dest_dir.join(format!("{safe_name}.part"));
    let final_path = dest_dir.join(&safe_name);
    let _ = fs::remove_file(&part_path);

    let dl_agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(DOWNLOAD_TIMEOUT_SECS))
        .build();
    let dl_resp = match dl_agent
        .get(&asset.download_url)
        .set("User-Agent", &format!("RustChat/{CURRENT_VERSION}"))
        .call()
    {
        Ok(r) => r,
        Err(err) => return UpdateInstallOutcome::Failed(err.to_string()),
    };

    let mut reader = dl_resp.into_reader();
    let mut file = match File::create(&part_path) {
        Ok(f) => f,
        Err(err) => return UpdateInstallOutcome::Failed(err.to_string()),
    };

    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    let mut total_bytes: u64 = 0;

    loop {
        let n = match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(err) => {
                let _ = fs::remove_file(&part_path);
                return UpdateInstallOutcome::Failed(err.to_string());
            }
        };
        total_bytes = total_bytes.saturating_add(n as u64);
        if total_bytes > MAX_INSTALLER_BYTES {
            let _ = fs::remove_file(&part_path);
            return UpdateInstallOutcome::Failed("Update package exceeds 128 MB size limit.".to_string());
        }
        hasher.update(&buf[..n]);
        if let Err(err) = file.write_all(&buf[..n]) {
            let _ = fs::remove_file(&part_path);
            return UpdateInstallOutcome::Failed(err.to_string());
        }
    }

    drop(file);
    let actual_sha256 = hex_encode(&hasher.finalize());
    if actual_sha256 != expected_sha256 {
        let _ = fs::remove_file(&part_path);
        return UpdateInstallOutcome::Failed("SHA-256 verification failed.".to_string());
    }

    if let Err(err) = fs::rename(&part_path, &final_path) {
        let _ = fs::remove_file(&part_path);
        return UpdateInstallOutcome::Failed(err.to_string());
    }

    install_verified_package(info, final_path)
}

#[cfg(target_os = "linux")]
fn install_verified_package(info: &UpdateInfo, dest_path: PathBuf) -> UpdateInstallOutcome {
    if let (Some(pkexec), Some(apt_get)) = (find_executable("pkexec"), find_executable("apt-get")) {
        match Command::new(pkexec)
            .arg(apt_get)
            .args(["install", "-y"])
            .arg(&dest_path)
            .status()
        {
            Ok(status) if status.success() => UpdateInstallOutcome::LinuxPackageInstalled {
                version: info.version.clone(),
            },
            _ => UpdateInstallOutcome::Failed(
                "Package installation cancelled or failed.".to_string(),
            ),
        }
    } else {
        UpdateInstallOutcome::LinuxManualInstall {
            file_path: dest_path,
        }
    }
}

#[cfg(target_os = "windows")]
fn install_verified_package(_info: &UpdateInfo, dest_path: PathBuf) -> UpdateInstallOutcome {
    match Command::new(&dest_path).spawn() {
        Ok(_) => UpdateInstallOutcome::WindowsInstallerLaunched,
        Err(err) => UpdateInstallOutcome::Failed(err.to_string()),
    }
}

#[cfg(target_os = "macos")]
fn install_verified_package(_info: &UpdateInfo, dest_path: PathBuf) -> UpdateInstallOutcome {
    match Command::new("open").arg(&dest_path).spawn() {
        Ok(_) => UpdateInstallOutcome::MacOsDmgOpened {
            file_path: dest_path,
        },
        Err(err) => UpdateInstallOutcome::Failed(err.to_string()),
    }
}

#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
fn install_verified_package(info: &UpdateInfo, _dest_path: PathBuf) -> UpdateInstallOutcome {
    UpdateInstallOutcome::OpenReleasePage(info.html_url.clone())
}

#[cfg(target_os = "linux")]
fn find_executable(name: &str) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        let candidate = dir.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn sanitize_asset_filename(name: &str) -> String {
    let base = std::path::Path::new(name)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("rustchat-update.bin");
    let cleaned: String = base
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.is_empty() {
        "rustchat-update.bin".to_string()
    } else {
        cleaned
    }
}

fn is_trusted_github_url(raw: &str) -> bool {
    let Ok(parsed) = Url::parse(raw) else {
        return false;
    };
    if parsed.scheme() != "https" {
        return false;
    }
    matches!(
        parsed.host_str(),
        Some(
            "github.com"
                | "api.github.com"
                | "objects.githubusercontent.com"
                | "release-assets.githubusercontent.com"
        )
    )
}

fn normalize_version(raw: &str) -> &str {
    raw.trim().trim_start_matches(['v', 'V'])
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ParsedVersion {
    core: (u64, u64, u64),
    pre: Vec<PreId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum PreId {
    Num(u64),
    Text(String),
}

impl Ord for PreId {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        match (self, other) {
            (Self::Num(a), Self::Num(b)) => a.cmp(b),
            (Self::Num(_), Self::Text(_)) => std::cmp::Ordering::Less,
            (Self::Text(_), Self::Num(_)) => std::cmp::Ordering::Greater,
            (Self::Text(a), Self::Text(b)) => a.cmp(b),
        }
    }
}

impl PartialOrd for PreId {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for ParsedVersion {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        match self.core.cmp(&other.core) {
            std::cmp::Ordering::Equal => match (self.pre.is_empty(), other.pre.is_empty()) {
                (true, true) => std::cmp::Ordering::Equal,
                // Normal release has higher precedence than pre-release of the same X.Y.Z
                (true, false) => std::cmp::Ordering::Greater,
                (false, true) => std::cmp::Ordering::Less,
                (false, false) => self.pre.cmp(&other.pre),
            },
            ord => ord,
        }
    }
}

impl PartialOrd for ParsedVersion {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

fn parse_version(raw: &str) -> Option<ParsedVersion> {
    let clean = normalize_version(raw).split('+').next()?;
    let (core_str, pre_str) = match clean.split_once('-') {
        Some((c, p)) => (c, Some(p)),
        None => (clean, None),
    };
    let mut parts = core_str.split('.');
    let major: u64 = parts.next()?.parse().ok()?;
    let minor: u64 = parts.next()?.parse().ok()?;
    let patch: u64 = parts.next().unwrap_or("0").parse().ok()?;
    if parts.next().is_some() {
        return None;
    }

    let pre = match pre_str {
        Some(p) if !p.is_empty() => p
            .split('.')
            .map(|seg| match seg.parse::<u64>() {
                Ok(n) => PreId::Num(n),
                Err(_) => PreId::Text(seg.to_string()),
            })
            .collect(),
        _ => Vec::new(),
    };

    Some(ParsedVersion {
        core: (major, minor, patch),
        pre,
    })
}

fn is_newer_version(current: &str, latest: &str) -> bool {
    match (parse_version(current), parse_version(latest)) {
        (Some(cur), Some(lat)) => lat > cur,
        _ => false,
    }
}

fn select_asset_for_target(
    assets: &[GitHubAsset],
    target_os: &str,
    target_arch: &str,
) -> Option<UpdateAsset> {
    let suffix = match (target_os, target_arch) {
        ("linux", "x86_64") => "_amd64.deb",
        ("linux", "aarch64") => "_arm64.deb",
        ("windows", "x86_64") => "_x64-setup.exe",
        ("macos", "aarch64") | ("macos", "x86_64") => "_universal.dmg",
        _ => return None,
    };

    let matched = assets
        .iter()
        .find(|a| a.name.starts_with("rustchat_") && a.name.ends_with(suffix))?;

    let sha256sums_url = assets
        .iter()
        .find(|a| a.name == "SHA256SUMS.txt")
        .map(|a| a.browser_download_url.clone());

    Some(UpdateAsset {
        name: matched.name.clone(),
        download_url: matched.browser_download_url.clone(),
        sha256sums_url,
    })
}

fn parse_sha256_for_file(sums_text: &str, filename: &str) -> Option<String> {
    for line in sums_text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut parts = trimmed.splitn(2, char::is_whitespace);
        let hash = parts.next()?.trim();
        let rest = parts.next()?.trim();
        let entry_name = rest
            .trim_start_matches('*')
            .trim_start_matches("./");
        if entry_name == filename
            && hash.len() == 64
            && hash.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_semver_comparison() {
        assert!(is_newer_version("1.1.0-rc.1", "1.1.0"));
        assert!(is_newer_version("1.1.0", "1.1.1"));
        assert!(is_newer_version("1.1.1", "v1.2.0"));
        assert!(is_newer_version("1.1.1", "V2.0.0"));
        assert!(!is_newer_version("1.1.1", "v1.1.1"));
        assert!(!is_newer_version("1.2.0", "v1.1.1"));
        assert!(!is_newer_version("1.2.0", "1.2.0-rc.1"));
    }

    #[test]
    fn test_select_asset_for_target() {
        let assets = vec![
            GitHubAsset {
                name: "rustchat_1.2.0_amd64.deb".to_string(),
                browser_download_url: "https://github.com/isnrdraa/RustChat/releases/download/v1.2.0/rustchat_1.2.0_amd64.deb".to_string(),
            },
            GitHubAsset {
                name: "rustchat_1.2.0_arm64.deb".to_string(),
                browser_download_url: "https://github.com/isnrdraa/RustChat/releases/download/v1.2.0/rustchat_1.2.0_arm64.deb".to_string(),
            },
            GitHubAsset {
                name: "rustchat_1.2.0_x64-setup.exe".to_string(),
                browser_download_url: "https://github.com/isnrdraa/RustChat/releases/download/v1.2.0/rustchat_1.2.0_x64-setup.exe".to_string(),
            },
            GitHubAsset {
                name: "rustchat_1.2.0_universal.dmg".to_string(),
                browser_download_url: "https://github.com/isnrdraa/RustChat/releases/download/v1.2.0/rustchat_1.2.0_universal.dmg".to_string(),
            },
            GitHubAsset {
                name: "SHA256SUMS.txt".to_string(),
                browser_download_url: "https://github.com/isnrdraa/RustChat/releases/download/v1.2.0/SHA256SUMS.txt".to_string(),
            },
        ];

        let linux_x64 = select_asset_for_target(&assets, "linux", "x86_64").expect("linux amd64");
        assert_eq!(linux_x64.name, "rustchat_1.2.0_amd64.deb");
        assert!(linux_x64.sha256sums_url.is_some());

        let linux_arm = select_asset_for_target(&assets, "linux", "aarch64").expect("linux arm64");
        assert_eq!(linux_arm.name, "rustchat_1.2.0_arm64.deb");

        let win_x64 = select_asset_for_target(&assets, "windows", "x86_64").expect("win x64");
        assert_eq!(win_x64.name, "rustchat_1.2.0_x64-setup.exe");

        let mac_arm = select_asset_for_target(&assets, "macos", "aarch64").expect("macos arm64");
        assert_eq!(mac_arm.name, "rustchat_1.2.0_universal.dmg");

        let mac_x64 = select_asset_for_target(&assets, "macos", "x86_64").expect("macos x64");
        assert_eq!(mac_x64.name, "rustchat_1.2.0_universal.dmg");

        assert!(select_asset_for_target(&assets, "freebsd", "x86_64").is_none());
    }

    #[test]
    fn test_parse_sha256_for_file() {
        let valid_hash_a = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
        let valid_hash_b = "ABCDEF0123456789ABCDEF0123456789ABCDEF0123456789ABCDEF0123456789";
        let sums = format!(
            "{valid_hash_a}  rustchat_1.2.0_amd64.deb\n{valid_hash_b} *./rustchat_1.2.0_x64-setup.exe\ndeadbeef  bad_hash.deb\n"
        );

        assert_eq!(
            parse_sha256_for_file(&sums, "rustchat_1.2.0_amd64.deb").as_deref(),
            Some(valid_hash_a)
        );
        assert_eq!(
            parse_sha256_for_file(&sums, "rustchat_1.2.0_x64-setup.exe").as_deref(),
            Some(valid_hash_b.to_ascii_lowercase().as_str())
        );
        assert!(parse_sha256_for_file(&sums, "bad_hash.deb").is_none());
        assert!(parse_sha256_for_file(&sums, "missing.deb").is_none());
    }

    #[test]
    fn test_is_trusted_github_url() {
        assert!(is_trusted_github_url(
            "https://github.com/isnrdraa/RustChat/releases/download/v1.2.0/rustchat_1.2.0_amd64.deb"
        ));
        assert!(is_trusted_github_url(
            "https://objects.githubusercontent.com/github-production-release-asset-2e65be/example"
        ));
        assert!(is_trusted_github_url(
            "https://release-assets.githubusercontent.com/github-production-release-asset/example"
        ));
        assert!(!is_trusted_github_url("http://github.com/file.deb"));
        assert!(!is_trusted_github_url("https://evil.example.com/file.deb"));
    }
}
