use crate::i18n::Language;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};

/// Typed configuration and profile-management errors supporting localization.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigError {
    EmptyProfileName,
    DuplicateProfileName(String),
    ProfileNotFound,
    CannotDeleteLastProfile,
    SaveFailed(String),
}

impl ConfigError {
    pub fn localized(&self, lang: Language) -> String {
        match self {
            Self::EmptyProfileName => lang.err_empty_profile_name().to_string(),
            Self::DuplicateProfileName(name) => lang.err_duplicate_profile(name),
            Self::ProfileNotFound => lang.err_profile_not_found().to_string(),
            Self::CannotDeleteLastProfile => lang.err_min_one_profile().to_string(),
            Self::SaveFailed(detail) => lang.err_config_save(detail),
        }
    }
}

const APP_DIR_NAME: &str = "rustchat";
const DEFAULT_PROFILE_ID: &str = "default";
const DEFAULT_PROFILE_NAME: &str = "Default";
const DEFAULT_WINDOW_WIDTH: i32 = 1200;
const DEFAULT_WINDOW_HEIGHT: i32 = 800;

/// UI and WebView theme preference.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ThemeMode {
    #[default]
    #[serde(rename = "light")]
    Light,
    #[serde(rename = "dark")]
    Dark,
}

impl ThemeMode {
    /// Toggles between light and dark themes.
    pub fn toggle(self) -> Self {
        match self {
            Self::Light => Self::Dark,
            Self::Dark => Self::Light,
        }
    }

    /// Returns `true` when dark mode is active.
    pub fn is_dark(self) -> bool {
        matches!(self, Self::Dark)
    }
}

/// Represents a single isolated WhatsApp Web account profile.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Profile {
    pub id: String,
    pub name: String,
}

/// Application configuration persisted at `~/.config/rustchat/config.toml`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct AppConfig {
    pub active_profile_id: String,
    pub language: Option<Language>,
    pub theme: ThemeMode,
    pub download_base_dir: Option<PathBuf>,
    pub auto_check_updates: bool,
    pub window_width: i32,
    pub window_height: i32,
    pub profiles: Vec<Profile>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            active_profile_id: DEFAULT_PROFILE_ID.to_string(),
            language: None,
            theme: ThemeMode::Light,
            download_base_dir: None,
            auto_check_updates: true,
            window_width: DEFAULT_WINDOW_WIDTH,
            window_height: DEFAULT_WINDOW_HEIGHT,
            profiles: vec![Profile {
                id: DEFAULT_PROFILE_ID.to_string(),
                name: DEFAULT_PROFILE_NAME.to_string(),
            }],
        }
    }
}

/// Returns the configuration file path (`~/.config/rustchat/config.toml`).
pub fn config_file_path() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| fallback_home().join(".config"))
        .join(APP_DIR_NAME)
        .join("config.toml")
}

/// Returns the persistent data directory for a profile (`~/.local/share/rustchat/profiles/<id>`).
pub fn profile_data_dir(profile_id: &str) -> PathBuf {
    dirs::data_dir()
        .unwrap_or_else(|| fallback_home().join(".local").join("share"))
        .join(APP_DIR_NAME)
        .join("profiles")
        .join(profile_id)
}

/// Returns the cache directory for a profile (`~/.cache/rustchat/profiles/<id>`).
pub fn profile_cache_dir(profile_id: &str) -> PathBuf {
    dirs::cache_dir()
        .unwrap_or_else(|| fallback_home().join(".cache"))
        .join(APP_DIR_NAME)
        .join("profiles")
        .join(profile_id)
}

/// Derives a deterministic RFC 4122 UUID-like 16-byte identifier for a profile's `WKWebsiteDataStore` on macOS 14+.
#[allow(dead_code)]
pub fn profile_data_store_uuid(profile_id: &str) -> [u8; 16] {
    let digest = Sha256::digest(format!("id.rustchat.App:profile:{profile_id}").as_bytes());
    let mut bytes = [0u8; 16];
    bytes.copy_from_slice(&digest[..16]);
    bytes[6] = (bytes[6] & 0x0f) | 0x50;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    bytes
}

/// Returns the default base directory for downloads (`~/Downloads/RustChat`).
pub fn default_download_base_dir() -> PathBuf {
    dirs::download_dir()
        .unwrap_or_else(|| fallback_home().join("Downloads"))
        .join("RustChat")
}

fn fallback_home() -> PathBuf {
    dirs::home_dir().unwrap_or_else(|| PathBuf::from("."))
}

/// Generates a unique ASCII-lowercase slug ID from a profile name.
pub fn slugify_profile_id(name: &str, existing_ids: &[String]) -> String {
    let mut slug = String::new();
    let mut last_dash = false;

    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
            last_dash = false;
        } else if !last_dash && !slug.is_empty() {
            slug.push('-');
            last_dash = true;
        }
    }

    while slug.ends_with('-') {
        slug.pop();
    }

    let base = if slug.is_empty() {
        "profile".to_string()
    } else {
        slug
    };

    if !existing_ids.iter().any(|id| id == &base) {
        return base;
    }

    let mut suffix = 2usize;
    loop {
        let candidate = format!("{base}-{suffix}");
        if !existing_ids.iter().any(|id| id == &candidate) {
            return candidate;
        }
        suffix += 1;
    }
}

/// Sanitizes a profile name for safe use as a single directory name on Linux/POSIX.
pub fn sanitize_folder_name(name: &str) -> String {
    sanitize_component(name, "Default")
}

/// Returns a non-colliding file path inside `dir` for a downloaded file.
pub fn unique_download_path(dir: &Path, suggested_filename: &str) -> PathBuf {
    let raw_name = Path::new(suggested_filename)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    let safe_name = sanitize_component(raw_name, "download");

    let first_candidate = dir.join(&safe_name);
    if !first_candidate.exists() {
        return first_candidate;
    }

    let path_obj = Path::new(&safe_name);
    let stem = path_obj
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(&safe_name);
    let ext = path_obj.extension().and_then(|s| s.to_str());

    let mut index = 1usize;
    loop {
        let numbered = match ext {
            Some(e) if !e.is_empty() => format!("{stem} ({index}).{e}"),
            _ => format!("{stem} ({index})"),
        };
        let candidate = dir.join(numbered);
        if !candidate.exists() {
            return candidate;
        }
        index += 1;
    }
}

fn sanitize_component(input: &str, fallback: &str) -> String {
    let mut cleaned = String::with_capacity(input.len());
    for ch in input.chars() {
        if ch.is_control() || matches!(ch, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
            cleaned.push('_');
        } else {
            cleaned.push(ch);
        }
    }

    let trimmed = cleaned.trim_matches(|c: char| c.is_whitespace() || c == '.');
    if trimmed.is_empty() || trimmed == "." || trimmed == ".." {
        fallback.to_string()
    } else {
        trimmed.to_string()
    }
}

impl AppConfig {
    /// Loads configuration from disk, normalizing defaults if missing or invalid.
    pub fn load() -> Self {
        let path = config_file_path();
        let mut config = match fs::read_to_string(&path) {
            Ok(contents) => match toml::from_str::<AppConfig>(&contents) {
                Ok(parsed) => parsed,
                Err(err) => {
                    eprintln!("Gagal membaca config di {}: {err}", path.display());
                    Self::default()
                }
            },
            Err(_) => Self::default(),
        };

        config.normalize();
        config
    }

    /// Returns the configured UI language, or falls back to the system locale.
    pub fn resolved_language(&self) -> Language {
        self.language.unwrap_or_else(Language::detect_system)
    }

    /// Saves the configuration to `~/.config/rustchat/config.toml`.
    pub fn save(&self) -> Result<(), ConfigError> {
        let path = config_file_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| ConfigError::SaveFailed(e.to_string()))?;
        }

        let content = toml::to_string_pretty(self)
            .map_err(|e| ConfigError::SaveFailed(e.to_string()))?;
        fs::write(&path, content).map_err(|e| ConfigError::SaveFailed(e.to_string()))
    }

    /// Returns the base downloads directory (custom override or `~/Downloads/RustChat`).
    pub fn resolved_download_base_dir(&self) -> PathBuf {
        self.download_base_dir
            .clone()
            .unwrap_or_else(default_download_base_dir)
    }

    /// Updates the custom base downloads directory (`None` resets to default) and persists config.
    pub fn set_download_base_dir(&mut self, dir: Option<PathBuf>) -> Result<(), ConfigError> {
        self.download_base_dir = dir;
        self.save()
    }

    /// Returns the resolved download directory for the given profile:
    /// `~/Downloads/RustChat/<ProfileName>/` (or custom `download_base_dir`).
    pub fn profile_download_dir(&self, profile_id: &str) -> PathBuf {
        let base = self.resolved_download_base_dir();
        let folder_name = self
            .profiles
            .iter()
            .find(|p| p.id == profile_id)
            .map(|p| sanitize_folder_name(&p.name))
            .unwrap_or_else(|| sanitize_folder_name(profile_id));
        base.join(folder_name)
    }

    /// Finds a profile by exact ID or case-insensitive name.
    pub fn find_profile(&self, query: &str) -> Option<&Profile> {
        let trimmed = query.trim();
        self.profiles
            .iter()
            .find(|p| p.id == trimmed)
            .or_else(|| {
                self.profiles
                    .iter()
                    .find(|p| p.name.eq_ignore_ascii_case(trimmed))
            })
    }

    /// Adds a new profile, activates it, and persists the configuration.
    pub fn add_profile(&mut self, name: &str) -> Result<Profile, ConfigError> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(ConfigError::EmptyProfileName);
        }

        if self
            .profiles
            .iter()
            .any(|p| p.name.eq_ignore_ascii_case(trimmed))
        {
            return Err(ConfigError::DuplicateProfileName(trimmed.to_string()));
        }

        let existing_ids: Vec<String> = self.profiles.iter().map(|p| p.id.clone()).collect();
        let id = slugify_profile_id(trimmed, &existing_ids);
        let profile = Profile {
            id: id.clone(),
            name: trimmed.to_string(),
        };

        self.profiles.push(profile.clone());
        self.active_profile_id = id;
        self.save()?;
        Ok(profile)
    }

    /// Renames an existing profile and persists the configuration.
    pub fn rename_profile(&mut self, id: &str, new_name: &str) -> Result<(), ConfigError> {
        let trimmed = new_name.trim();
        if trimmed.is_empty() {
            return Err(ConfigError::EmptyProfileName);
        }

        if self
            .profiles
            .iter()
            .any(|p| p.id != id && p.name.eq_ignore_ascii_case(trimmed))
        {
            return Err(ConfigError::DuplicateProfileName(trimmed.to_string()));
        }

        let profile = self
            .profiles
            .iter_mut()
            .find(|p| p.id == id)
            .ok_or(ConfigError::ProfileNotFound)?;
        profile.name = trimmed.to_string();
        self.save()
    }

    /// Removes a profile (if at least one remains) and persists the configuration.
    pub fn remove_profile(&mut self, id: &str) -> Result<Profile, ConfigError> {
        if self.profiles.len() <= 1 {
            return Err(ConfigError::CannotDeleteLastProfile);
        }

        let pos = self
            .profiles
            .iter()
            .position(|p| p.id == id)
            .ok_or(ConfigError::ProfileNotFound)?;
        let removed = self.profiles.remove(pos);

        if self.active_profile_id == id {
            if let Some(first) = self.profiles.first() {
                self.active_profile_id = first.id.clone();
            }
        }

        self.save()?;
        Ok(removed)
    }

    /// Moves a profile left (`delta = -1`) or right (`delta = 1`) in the tab list and persists.
    /// Returns `Ok(true)` if the position changed, or `Ok(false)` if already at the edge.
    pub fn move_profile(&mut self, id: &str, delta: isize) -> Result<bool, ConfigError> {
        if !reorder_profiles_in_memory(&mut self.profiles, id, delta)? {
            return Ok(false);
        }
        self.save()?;
        Ok(true)
    }

    /// Clears cached HTTP/media files for a profile while keeping login cookies and IndexedDB intact.
    pub fn clear_profile_cache_files(profile_id: &str) {
        let cache_dir = profile_cache_dir(profile_id);
        if cache_dir.exists() {
            if let Err(err) = fs::remove_dir_all(&cache_dir) {
                eprintln!(
                    "Failed to clear cache directory {}: {err}",
                    cache_dir.display()
                );
            }
        }
        let _ = fs::create_dir_all(&cache_dir);

        let webview2_default = profile_data_dir(profile_id)
            .join("EBWebView")
            .join("Default");
        for sub in ["Cache", "Code Cache", "GPUCache"] {
            let sub_dir = webview2_default.join(sub);
            if sub_dir.exists() {
                if let Err(err) = fs::remove_dir_all(&sub_dir) {
                    eprintln!(
                        "Failed to clear WebView2 cache directory {}: {err}",
                        sub_dir.display()
                    );
                }
            }
        }
    }

    /// Removes WebKit data and cache directories for a deleted profile.
    /// Downloaded files in `~/Downloads/RustChat/<name>/` are intentionally preserved.
    pub fn delete_profile_storage(profile_id: &str) {
        for dir in [profile_data_dir(profile_id), profile_cache_dir(profile_id)] {
            if dir.exists() {
                if let Err(err) = fs::remove_dir_all(&dir) {
                    eprintln!("Gagal menghapus direktori {}: {err}", dir.display());
                }
            }
        }
    }

    fn normalize(&mut self) {
        if self.window_width < 400 {
            self.window_width = DEFAULT_WINDOW_WIDTH;
        }
        if self.window_height < 300 {
            self.window_height = DEFAULT_WINDOW_HEIGHT;
        }
        if self.profiles.is_empty() {
            self.profiles.push(Profile {
                id: DEFAULT_PROFILE_ID.to_string(),
                name: DEFAULT_PROFILE_NAME.to_string(),
            });
        }
        if !self.profiles.iter().any(|p| p.id == self.active_profile_id) {
            self.active_profile_id = self.profiles[0].id.clone();
        }
    }
}

/// Reorders `profiles` in memory by shifting `id` by `delta` (`-1` or `1`).
pub fn reorder_profiles_in_memory(
    profiles: &mut [Profile],
    id: &str,
    delta: isize,
) -> Result<bool, ConfigError> {
    let pos = profiles
        .iter()
        .position(|p| p.id == id)
        .ok_or(ConfigError::ProfileNotFound)?;
    let target = (pos as isize).checked_add(delta).unwrap_or(-1);
    if target < 0 || (target as usize) >= profiles.len() || (target as usize) == pos {
        return Ok(false);
    }
    profiles.swap(pos, target as usize);
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn make_temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock error")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("rustchat-test-{label}-{nanos}"));
        fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    #[test]
    fn test_slugify_profile_id() {
        assert_eq!(slugify_profile_id("Kerja", &[]), "kerja");
        assert_eq!(slugify_profile_id("Akun Bisnis 1!", &[]), "akun-bisnis-1");
        assert_eq!(slugify_profile_id("   ---   ", &[]), "profile");

        let existing = vec!["kerja".to_string(), "kerja-2".to_string()];
        assert_eq!(slugify_profile_id("Kerja", &existing), "kerja-3");
    }

    #[test]
    fn test_sanitize_folder_name() {
        assert_eq!(sanitize_folder_name("Akun Kerja"), "Akun Kerja");
        assert_eq!(sanitize_folder_name("Kerja/Pribadi:1"), "Kerja_Pribadi_1");
        assert_eq!(sanitize_folder_name(".."), "Default");
        assert_eq!(sanitize_folder_name("  ...  "), "Default");
        assert_eq!(sanitize_folder_name(".hidden."), "hidden");
    }

    #[test]
    fn test_unique_download_path() {
        let dir = make_temp_dir("dl");
        let p1 = unique_download_path(&dir, "report.pdf");
        assert_eq!(p1, dir.join("report.pdf"));
        fs::write(&p1, b"first").expect("write p1");

        let p2 = unique_download_path(&dir, "report.pdf");
        assert_eq!(p2, dir.join("report (1).pdf"));
        fs::write(&p2, b"second").expect("write p2");

        let p3 = unique_download_path(&dir, "/tmp/nested/report.pdf");
        assert_eq!(p3, dir.join("report (2).pdf"));

        let no_ext = unique_download_path(&dir, "README");
        assert_eq!(no_ext, dir.join("README"));
        fs::write(&no_ext, b"readme").expect("write readme");
        let no_ext_2 = unique_download_path(&dir, "README");
        assert_eq!(no_ext_2, dir.join("README (1)"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_profile_download_dir_uses_sanitized_name() {
        let cfg = AppConfig {
            download_base_dir: Some(PathBuf::from("/home/user/Downloads/RustChat")),
            profiles: vec![
                Profile {
                    id: "default".to_string(),
                    name: "Default".to_string(),
                },
                Profile {
                    id: "kerja".to_string(),
                    name: "Akun Kerja/Utama".to_string(),
                },
            ],
            ..Default::default()
        };

        assert_eq!(
            cfg.profile_download_dir("default"),
            PathBuf::from("/home/user/Downloads/RustChat/Default")
        );
        assert_eq!(
            cfg.profile_download_dir("kerja"),
            PathBuf::from("/home/user/Downloads/RustChat/Akun Kerja_Utama")
        );
    }

    #[test]
    fn test_find_profile_and_normalize() {
        let mut cfg = AppConfig {
            active_profile_id: "nonexistent".to_string(),
            language: None,
            theme: ThemeMode::Light,
            window_width: 10,
            window_height: 10,
            profiles: vec![],
            download_base_dir: None,
            auto_check_updates: true,
        };
        cfg.normalize();

        assert_eq!(cfg.window_width, DEFAULT_WINDOW_WIDTH);
        assert_eq!(cfg.window_height, DEFAULT_WINDOW_HEIGHT);
        assert_eq!(cfg.profiles.len(), 1);
        assert_eq!(cfg.active_profile_id, "default");
        assert!(cfg.find_profile("DEFAULT").is_some());
        assert!(cfg.find_profile("default").is_some());
        assert!(cfg.find_profile("missing").is_none());
    }

    #[test]
    fn test_theme_mode_toggle_and_toml_roundtrip() {
        assert!(!ThemeMode::Light.is_dark());
        assert!(ThemeMode::Dark.is_dark());
        assert_eq!(ThemeMode::Light.toggle(), ThemeMode::Dark);
        assert_eq!(ThemeMode::Dark.toggle(), ThemeMode::Light);

        let cfg_dark = AppConfig {
            theme: ThemeMode::Dark,
            ..Default::default()
        };
        let toml_dark = toml::to_string_pretty(&cfg_dark).expect("serialize dark");
        assert!(toml_dark.contains("theme = \"dark\""));
        let parsed_dark: AppConfig = toml::from_str(&toml_dark).expect("deserialize dark");
        assert_eq!(parsed_dark.theme, ThemeMode::Dark);

        let cfg_light = AppConfig {
            theme: ThemeMode::Light,
            ..Default::default()
        };
        let toml_light = toml::to_string_pretty(&cfg_light).expect("serialize light");
        assert!(toml_light.contains("theme = \"light\""));
        let parsed_light: AppConfig = toml::from_str(&toml_light).expect("deserialize light");
        assert_eq!(parsed_light.theme, ThemeMode::Light);

        let omitted_theme_toml = r#"
active_profile_id = "default"
window_width = 1200
window_height = 800
[[profiles]]
id = "default"
name = "Default"
"#;
        let parsed_default: AppConfig =
            toml::from_str(omitted_theme_toml).expect("deserialize omitted theme");
        assert_eq!(parsed_default.theme, ThemeMode::Light);
    }

    #[test]
    fn test_language_toml_roundtrip_and_localized_errors() {
        let cfg_id = AppConfig {
            language: Some(Language::Id),
            ..Default::default()
        };
        let toml_id = toml::to_string_pretty(&cfg_id).expect("serialize id");
        assert!(toml_id.contains("language = \"id\""));
        let parsed_id: AppConfig = toml::from_str(&toml_id).expect("deserialize id");
        assert_eq!(parsed_id.language, Some(Language::Id));

        let cfg_en = AppConfig {
            language: Some(Language::En),
            ..Default::default()
        };
        let toml_en = toml::to_string_pretty(&cfg_en).expect("serialize en");
        assert!(toml_en.contains("language = \"en\""));
        let parsed_en: AppConfig = toml::from_str(&toml_en).expect("deserialize en");
        assert_eq!(parsed_en.language, Some(Language::En));

        let legacy_toml = r#"
active_profile_id = "default"
window_width = 1200
window_height = 800
[[profiles]]
id = "default"
name = "Default"
"#;
        let parsed_legacy: AppConfig = toml::from_str(legacy_toml).expect("deserialize legacy");
        assert_eq!(parsed_legacy.language, None);

        let err = ConfigError::DuplicateProfileName("Work".to_string());
        assert_ne!(err.localized(Language::En), err.localized(Language::Id));
        assert!(err.localized(Language::En).contains("Work"));
        assert!(err.localized(Language::Id).contains("Work"));
    }

    #[test]
    fn test_move_profile_reordering_and_bounds() {
        let mut profiles = vec![
            Profile {
                id: "a".to_string(),
                name: "A".to_string(),
            },
            Profile {
                id: "b".to_string(),
                name: "B".to_string(),
            },
            Profile {
                id: "c".to_string(),
                name: "C".to_string(),
            },
        ];

        assert_eq!(reorder_profiles_in_memory(&mut profiles, "a", -1), Ok(false));
        assert_eq!(reorder_profiles_in_memory(&mut profiles, "c", 1), Ok(false));
        assert_eq!(
            reorder_profiles_in_memory(&mut profiles, "missing", 1),
            Err(ConfigError::ProfileNotFound)
        );

        assert_eq!(reorder_profiles_in_memory(&mut profiles, "b", -1), Ok(true));
        let ids: Vec<&str> = profiles.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, vec!["b", "a", "c"]);

        assert_eq!(reorder_profiles_in_memory(&mut profiles, "b", 1), Ok(true));
        let ids_back: Vec<&str> = profiles.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids_back, vec!["a", "b", "c"]);
    }

    #[test]
    fn test_resolved_download_base_dir() {
        let default_cfg = AppConfig::default();
        assert_eq!(
            default_cfg.resolved_download_base_dir(),
            default_download_base_dir()
        );

        let custom = PathBuf::from("/tmp/custom-rustchat-dl");
        let custom_cfg = AppConfig {
            download_base_dir: Some(custom.clone()),
            ..Default::default()
        };
        assert_eq!(custom_cfg.resolved_download_base_dir(), custom);
    }

    #[test]
    fn test_auto_check_updates_default_and_toml_roundtrip() {
        let minimal_toml = r#"
active_profile_id = "default"
[[profiles]]
id = "default"
name = "Default"
"#;
        let parsed_default: AppConfig = toml::from_str(minimal_toml).expect("deserialize minimal");
        assert!(parsed_default.auto_check_updates);

        let disabled_cfg = AppConfig {
            auto_check_updates: false,
            ..Default::default()
        };
        let toml_str = toml::to_string_pretty(&disabled_cfg).expect("serialize");
        assert!(toml_str.contains("auto_check_updates = false"));
        let parsed_disabled: AppConfig = toml::from_str(&toml_str).expect("deserialize");
        assert!(!parsed_disabled.auto_check_updates);
    }

    #[test]
    fn test_profile_data_store_uuid_deterministic_and_unique() {
        let a1 = profile_data_store_uuid("default");
        let a2 = profile_data_store_uuid("default");
        let b = profile_data_store_uuid("kerja");
        assert_eq!(a1, a2);
        assert_ne!(a1, b);
        assert_eq!(a1[6] >> 4, 5);
        assert_eq!(a1[8] >> 6, 0b10);
    }
}
