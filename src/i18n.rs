use serde::{Deserialize, Serialize};
use std::path::Path;

/// Supported UI and CLI languages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Language {
    #[serde(rename = "en")]
    En,
    #[serde(rename = "id")]
    Id,
}

impl Language {
    /// Parses a language code or name (e.g. `"en"`, `"id"`, `"id_ID"`, `"english"`, `"indo"`).
    pub fn from_str_code(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "en" | "en-us" | "en_us" | "en-gb" | "en_gb" | "english" => Some(Self::En),
            "id" | "id-id" | "id_id" | "indonesian" | "indo" | "bahasa" => Some(Self::Id),
            _ => None,
        }
    }

    /// Detects the default language from POSIX locale environment variables (`LC_ALL`, `LC_MESSAGES`, `LANG`).
    pub fn detect_system() -> Self {
        for var in ["LC_ALL", "LC_MESSAGES", "LANG"] {
            if let Ok(val) = std::env::var(var) {
                let trimmed = val.trim();
                if !trimmed.is_empty() {
                    if trimmed.to_ascii_lowercase().starts_with("id") {
                        return Self::Id;
                    }
                    return Self::En;
                }
            }
        }
        Self::En
    }

    /// Switches between English and Indonesian.
    pub fn toggle(self) -> Self {
        match self {
            Self::En => Self::Id,
            Self::Id => Self::En,
        }
    }

    pub fn tooltip_add_profile(self) -> &'static str {
        match self {
            Self::En => "Add New Profile",
            Self::Id => "Tambah Profil Baru",
        }
    }

    pub fn tooltip_reload(self) -> &'static str {
        #[cfg(target_os = "macos")]
        {
            match self {
                Self::En => "Reload (Cmd+R)",
                Self::Id => "Muat Ulang (Cmd+R)",
            }
        }
        #[cfg(not(target_os = "macos"))]
        {
            match self {
                Self::En => "Reload (Ctrl+R)",
                Self::Id => "Muat Ulang (Ctrl+R)",
            }
        }
    }

    pub fn tooltip_open_downloads(self) -> &'static str {
        match self {
            Self::En => "Open Profile Downloads Folder",
            Self::Id => "Buka Folder Download Profil",
        }
    }

    pub fn tooltip_settings(self) -> &'static str {
        match self {
            Self::En => "Settings",
            Self::Id => "Pengaturan",
        }
    }

    pub fn tooltip_switch_to_dark(self) -> &'static str {
        match self {
            Self::En => "Switch to Dark Mode",
            Self::Id => "Ganti ke Mode Gelap",
        }
    }

    pub fn tooltip_switch_to_light(self) -> &'static str {
        match self {
            Self::En => "Switch to Light Mode",
            Self::Id => "Ganti ke Mode Terang",
        }
    }

    pub fn tooltip_enable_privacy_blur(self) -> &'static str {
        #[cfg(target_os = "macos")]
        {
            match self {
                Self::En => "Enable Privacy Blur (Cmd+Shift+B)",
                Self::Id => "Aktifkan Mode Privasi Blur (Cmd+Shift+B)",
            }
        }
        #[cfg(not(target_os = "macos"))]
        {
            match self {
                Self::En => "Enable Privacy Blur (Ctrl+Shift+B)",
                Self::Id => "Aktifkan Mode Privasi Blur (Ctrl+Shift+B)",
            }
        }
    }

    pub fn tooltip_disable_privacy_blur(self) -> &'static str {
        #[cfg(target_os = "macos")]
        {
            match self {
                Self::En => "Disable Privacy Blur (Cmd+Shift+B)",
                Self::Id => "Nonaktifkan Mode Privasi Blur (Cmd+Shift+B)",
            }
        }
        #[cfg(not(target_os = "macos"))]
        {
            match self {
                Self::En => "Disable Privacy Blur (Ctrl+Shift+B)",
                Self::Id => "Nonaktifkan Mode Privasi Blur (Ctrl+Shift+B)",
            }
        }
    }

    pub fn menu_rename_profile(self) -> &'static str {
        match self {
            Self::En => "Rename Profile...",
            Self::Id => "Ganti Nama Profil...",
        }
    }

    pub fn menu_remove_profile(self) -> &'static str {
        match self {
            Self::En => "Delete Profile...",
            Self::Id => "Hapus Profil...",
        }
    }

    pub fn menu_move_profile_left(self) -> &'static str {
        match self {
            Self::En => "Move Profile Left",
            Self::Id => "Geser Profil ke Kiri",
        }
    }

    pub fn menu_move_profile_right(self) -> &'static str {
        match self {
            Self::En => "Move Profile Right",
            Self::Id => "Geser Profil ke Kanan",
        }
    }

    pub fn menu_clear_cache(self) -> &'static str {
        match self {
            Self::En => "Clear Profile Cache",
            Self::Id => "Bersihkan Cache Profil",
        }
    }

    pub fn menu_unload_inactive_profiles(self) -> &'static str {
        match self {
            Self::En => "Unload Inactive Profiles",
            Self::Id => "Hibernasi Profil Tidak Aktif",
        }
    }

    pub fn menu_change_downloads(self) -> &'static str {
        match self {
            Self::En => "Change...",
            Self::Id => "Ubah...",
        }
    }

    pub fn menu_check_updates(self) -> &'static str {
        match self {
            Self::En => "Check for Updates",
            Self::Id => "Periksa Pembaruan",
        }
    }

    pub fn settings_title(self) -> &'static str {
        match self {
            Self::En => "Settings",
            Self::Id => "Pengaturan",
        }
    }

    pub fn settings_close(self) -> &'static str {
        match self {
            Self::En => "Close",
            Self::Id => "Tutup",
        }
    }

    pub fn settings_tab_general(self) -> &'static str {
        match self {
            Self::En => "General",
            Self::Id => "Umum",
        }
    }

    pub fn settings_tab_profile(self) -> &'static str {
        match self {
            Self::En => "Profile",
            Self::Id => "Profil",
        }
    }

    pub fn settings_tab_updates(self) -> &'static str {
        match self {
            Self::En => "Updates",
            Self::Id => "Pembaruan",
        }
    }

    pub fn settings_tab_about(self) -> &'static str {
        match self {
            Self::En => "About",
            Self::Id => "Tentang",
        }
    }

    pub fn settings_language_label(self) -> &'static str {
        match self {
            Self::En => "Language",
            Self::Id => "Bahasa",
        }
    }

    pub fn settings_downloads_label(self) -> &'static str {
        match self {
            Self::En => "Downloads Base Folder",
            Self::Id => "Folder Dasar Download",
        }
    }

    pub fn settings_autostart_label(self) -> &'static str {
        match self {
            Self::En => "Start on Login (minimized in tray)",
            Self::Id => "Mulai Saat Login (tersembunyi di tray)",
        }
    }

    pub fn settings_zoom_label(self) -> &'static str {
        match self {
            Self::En => "Page Zoom",
            Self::Id => "Zoom Halaman",
        }
    }

    pub fn settings_zoom_reset(self) -> &'static str {
        match self {
            Self::En => "Reset",
            Self::Id => "Reset",
        }
    }

    pub fn settings_active_profile_label(self, name: &str) -> String {
        match self {
            Self::En => format!("Active Profile: {name}"),
            Self::Id => format!("Profil Aktif: {name}"),
        }
    }

    pub fn settings_version_label(self, version: &str) -> String {
        match self {
            Self::En => format!("Installed Version: v{version}"),
            Self::Id => format!("Versi Terpasang: v{version}"),
        }
    }

    pub fn settings_auto_updates_label(self) -> &'static str {
        match self {
            Self::En => "Check for Updates Automatically",
            Self::Id => "Periksa Pembaruan Otomatis",
        }
    }

    pub fn about_tagline(self) -> &'static str {
        match self {
            Self::En => "Lightweight pure-Rust WhatsApp Web desktop client",
            Self::Id => "Klien desktop WhatsApp Web ringan berbasis Rust murni",
        }
    }

    pub fn about_created_by(self) -> &'static str {
        match self {
            Self::En => "Created by",
            Self::Id => "Dibuat oleh",
        }
    }

    pub fn about_license_label(self) -> &'static str {
        match self {
            Self::En => "License: MIT License",
            Self::Id => "Lisensi: MIT License",
        }
    }

    pub fn about_repo_btn(self) -> &'static str {
        match self {
            Self::En => "GitHub Repository",
            Self::Id => "Repositori GitHub",
        }
    }

    pub fn about_issues_btn(self) -> &'static str {
        match self {
            Self::En => "Report Issue",
            Self::Id => "Laporkan Masalah",
        }
    }

    pub fn btn_open_folder(self) -> &'static str {
        match self {
            Self::En => "Open Folder",
            Self::Id => "Buka Folder",
        }
    }

    pub fn btn_update_now(self) -> &'static str {
        match self {
            Self::En => "Update",
            Self::Id => "Perbarui",
        }
    }

    pub fn banner_language_switched(self) -> &'static str {
        match self {
            Self::En => "Language switched to English.",
            Self::Id => "Bahasa diubah ke Bahasa Indonesia.",
        }
    }

    pub fn banner_downloads_updated(self, dir: &Path) -> String {
        match self {
            Self::En => format!("Downloads folder: {}/<ProfileName>", dir.display()),
            Self::Id => format!("Folder download: {}/<NamaProfil>", dir.display()),
        }
    }

    pub fn banner_cache_cleared(self, profile_name: &str) -> String {
        match self {
            Self::En => format!("Cache cleared for '{profile_name}'."),
            Self::Id => format!("Cache profil '{profile_name}' dibersihkan."),
        }
    }

    pub fn banner_unloaded_inactive_profiles(self, count: usize) -> String {
        match self {
            Self::En => format!("Unloaded {count} inactive profile(s) to free memory."),
            Self::Id => format!("{count} profil tidak aktif dihibernasi untuk menghemat RAM."),
        }
    }

    pub fn banner_no_inactive_profiles(self) -> &'static str {
        match self {
            Self::En => "No inactive profiles are loaded in memory.",
            Self::Id => "Tidak ada profil tidak aktif yang dimuat di memori.",
        }
    }

    pub fn banner_autostart_enabled(self) -> &'static str {
        match self {
            Self::En => "Autostart on login enabled (starts minimized in tray).",
            Self::Id => "Mulai otomatis saat login diaktifkan (mulai di tray).",
        }
    }

    pub fn banner_autostart_disabled(self) -> &'static str {
        match self {
            Self::En => "Autostart on login disabled.",
            Self::Id => "Mulai otomatis saat login dinonaktifkan.",
        }
    }

    pub fn banner_update_available(self, version: &str) -> String {
        match self {
            Self::En => format!("RustChat v{version} is available."),
            Self::Id => format!("RustChat v{version} tersedia."),
        }
    }

    pub fn banner_up_to_date(self, version: &str) -> String {
        match self {
            Self::En => format!("RustChat v{version} is up to date."),
            Self::Id => format!("RustChat v{version} sudah versi terbaru."),
        }
    }

    pub fn banner_checking_updates(self) -> &'static str {
        match self {
            Self::En => "Checking for updates...",
            Self::Id => "Memeriksa pembaruan...",
        }
    }

    pub fn banner_downloading_update(self, version: &str) -> String {
        match self {
            Self::En => format!("Downloading and verifying RustChat v{version}..."),
            Self::Id => format!("Mengunduh dan memverifikasi RustChat v{version}..."),
        }
    }

    #[cfg(target_os = "linux")]
    pub fn banner_update_installed_restart(self, version: &str) -> String {
        match self {
            Self::En => format!("RustChat v{version} installed. Restart RustChat to apply."),
            Self::Id => {
                format!("RustChat v{version} terpasang. Mulai ulang RustChat untuk menerapkan.")
            }
        }
    }

    #[cfg(target_os = "linux")]
    pub fn banner_update_downloaded_manual(self, path: &Path) -> String {
        match self {
            Self::En => format!("Update verified and saved to {}", path.display()),
            Self::Id => format!("Pembaruan terverifikasi dan tersimpan di {}", path.display()),
        }
    }

    #[cfg(target_os = "macos")]
    pub fn banner_update_dmg_opened(self, path: &Path) -> String {
        match self {
            Self::En => format!(
                "Update image opened: {} — drag RustChat to Applications to finish updating.",
                path.display()
            ),
            Self::Id => format!(
                "Installer dibuka: {} — seret RustChat ke Applications untuk menyelesaikan pembaruan.",
                path.display()
            ),
        }
    }

    pub fn banner_update_failed(self, detail: &str) -> String {
        match self {
            Self::En => format!("Update failed: {detail}"),
            Self::Id => format!("Pembaruan gagal: {detail}"),
        }
    }

    pub fn banner_auto_check_updates_enabled(self) -> &'static str {
        match self {
            Self::En => "Automatic update checks enabled.",
            Self::Id => "Cek pembaruan otomatis diaktifkan.",
        }
    }

    pub fn banner_auto_check_updates_disabled(self) -> &'static str {
        match self {
            Self::En => "Automatic update checks disabled.",
            Self::Id => "Cek pembaruan otomatis dinonaktifkan.",
        }
    }

    pub fn dialog_select_downloads_title(self) -> &'static str {
        match self {
            Self::En => "Select Downloads Base Folder",
            Self::Id => "Pilih Folder Dasar Download",
        }
    }

    pub fn dialog_select_downloads_confirm(self) -> &'static str {
        match self {
            Self::En => "Select",
            Self::Id => "Pilih",
        }
    }

    pub fn dialog_reset_default(self) -> &'static str {
        match self {
            Self::En => "Reset to Default",
            Self::Id => "Kembalikan Default",
        }
    }

    pub fn dialog_cancel(self) -> &'static str {
        match self {
            Self::En => "Cancel",
            Self::Id => "Batal",
        }
    }

    pub fn dialog_add_title(self) -> &'static str {
        match self {
            Self::En => "Add New Profile",
            Self::Id => "Tambah Profil Baru",
        }
    }

    pub fn dialog_add_prompt(self) -> &'static str {
        match self {
            Self::En => "Profile name (e.g. Work, Personal, Business):",
            Self::Id => "Nama profil (misal: Kerja, Pribadi, Bisnis):",
        }
    }

    pub fn dialog_add_confirm(self) -> &'static str {
        match self {
            Self::En => "Add",
            Self::Id => "Tambah",
        }
    }

    pub fn dialog_rename_title(self) -> &'static str {
        match self {
            Self::En => "Rename Profile",
            Self::Id => "Ganti Nama Profil",
        }
    }

    pub fn dialog_rename_prompt(self) -> &'static str {
        match self {
            Self::En => "Enter a new name for this profile:",
            Self::Id => "Masukkan nama baru untuk profil ini:",
        }
    }

    pub fn dialog_rename_confirm(self) -> &'static str {
        match self {
            Self::En => "Save",
            Self::Id => "Simpan",
        }
    }

    pub fn dialog_remove_title(self, name: &str) -> String {
        match self {
            Self::En => format!("Delete profile \"{name}\"?"),
            Self::Id => format!("Hapus profil \"{name}\"?"),
        }
    }

    pub fn dialog_remove_body(self, dl_dir: &Path) -> String {
        match self {
            Self::En => format!(
                "WhatsApp login session and cache for this profile will be deleted.\nDownloaded files in {} will remain safe and untouched.",
                dl_dir.display()
            ),
            Self::Id => format!(
                "Sesi login WhatsApp dan cache untuk profil ini akan dihapus.\nFile yang sudah didownload di {} tetap aman dan tidak ikut dihapus.",
                dl_dir.display()
            ),
        }
    }

    pub fn dialog_remove_confirm(self) -> &'static str {
        match self {
            Self::En => "Delete Profile",
            Self::Id => "Hapus Profil",
        }
    }

    pub fn err_empty_profile_name(self) -> &'static str {
        match self {
            Self::En => "Profile name cannot be empty.",
            Self::Id => "Nama profil tidak boleh kosong.",
        }
    }

    pub fn err_duplicate_profile(self, name: &str) -> String {
        match self {
            Self::En => format!("A profile named '{name}' already exists."),
            Self::Id => format!("Profil dengan nama '{name}' sudah ada."),
        }
    }

    pub fn err_profile_not_found(self) -> &'static str {
        match self {
            Self::En => "Profile not found.",
            Self::Id => "Profil tidak ditemukan.",
        }
    }

    pub fn err_min_one_profile(self) -> &'static str {
        match self {
            Self::En => "At least 1 profile must remain.",
            Self::Id => "Minimal harus ada 1 profil aktif.",
        }
    }

    pub fn err_config_save(self, detail: &str) -> String {
        match self {
            Self::En => format!("Failed to save configuration: {detail}"),
            Self::Id => format!("Gagal menyimpan konfigurasi: {detail}"),
        }
    }

    pub fn notif_new_message(self) -> &'static str {
        match self {
            Self::En => "New Message",
            Self::Id => "Pesan Baru",
        }
    }

    pub fn notif_open_action(self) -> &'static str {
        match self {
            Self::En => "Open",
            Self::Id => "Buka",
        }
    }

    pub fn tray_show(self) -> &'static str {
        match self {
            Self::En => "Show RustChat",
            Self::Id => "Tampilkan RustChat",
        }
    }

    pub fn tray_hide(self) -> &'static str {
        match self {
            Self::En => "Hide RustChat",
            Self::Id => "Sembunyikan RustChat",
        }
    }

    pub fn tray_quit(self) -> &'static str {
        match self {
            Self::En => "Quit",
            Self::Id => "Keluar",
        }
    }

    pub fn tray_tooltip(self, unread: u32) -> String {
        if unread == 0 {
            return "RustChat".to_string();
        }
        match self {
            Self::En => format!("RustChat ({unread} unread)"),
            Self::Id => format!("RustChat ({unread} belum dibaca)"),
        }
    }

    pub fn download_saved(self, path: &Path) -> String {
        match self {
            Self::En => format!("Saved: {}", path.display()),
            Self::Id => format!("Tersimpan: {}", path.display()),
        }
    }

    pub fn download_finished_in(self, dir: &Path) -> String {
        match self {
            Self::En => format!("Download finished in {}", dir.display()),
            Self::Id => format!("Download selesai di {}", dir.display()),
        }
    }

    pub fn download_failed(self, err: &str) -> String {
        match self {
            Self::En => format!("Download failed: {err}"),
            Self::Id => format!("Download gagal: {err}"),
        }
    }

    #[cfg(target_os = "linux")]
    pub fn banner_drop_too_large(self, max_mb: usize) -> String {
        match self {
            Self::En => format!(
                "Dropped files exceed the {max_mb} MB drag-and-drop limit. Use the attach (+) button instead."
            ),
            Self::Id => format!(
                "Ukuran file melebihi batas drag-and-drop {max_mb} MB. Gunakan tombol lampirkan (+) saja."
            ),
        }
    }

    #[cfg(target_os = "linux")]
    pub fn banner_drop_read_failed(self) -> &'static str {
        match self {
            Self::En => "Failed to read dropped file.",
            Self::Id => "Gagal membaca file yang di-drop.",
        }
    }

    pub fn cli_help(self, version: &str, config_path: &Path, download_base: &Path) -> String {
        match self {
            Self::En => format!(
                "RustChat v{version} - Lightweight Rust WhatsApp Web client (GTK3 + WebKit2GTK)

USAGE:
    rustchat [OPTIONS]

OPTIONS:
    --profile <NAME|ID>   Launch directly into the specified profile
    --lang <en|id>        Set UI language (English or Bahasa Indonesia)
    --no-tray             Disable system tray icon and close-to-tray behavior
    --start-minimized     Start hidden in the system tray
    --disable-dmabuf      Disable WebKitGTK DMABUF renderer (for GPU/Wayland issues)
    --devtools            Enable WebKit Inspector / DevTools
    -h, --help            Show this help message
    -V, --version         Show application version

DIRECTORIES:
    Config       : {}
    Profile data : ~/.local/share/rustchat/profiles/<id>/
    Profile cache: ~/.cache/rustchat/profiles/<id>/
    Downloads    : {}/<ProfileName>/",
                config_path.display(),
                download_base.display()
            ),
            Self::Id => format!(
                "RustChat v{version} - Klien WhatsApp Web ringan berbasis Rust (GTK3 + WebKit2GTK)

PENGGUNAAN:
    rustchat [OPSI]

OPSI:
    --profile <NAMA|ID>   Buka langsung profil tertentu saat startup
    --lang <en|id>        Atur bahasa antarmuka (English atau Bahasa Indonesia)
    --no-tray             Nonaktifkan ikon system tray dan close-to-tray
    --start-minimized     Mulai tersembunyi di system tray
    --disable-dmabuf      Nonaktifkan DMABUF renderer WebKitGTK (untuk masalah GPU/Wayland)
    --devtools            Aktifkan WebKit Inspector / DevTools
    -h, --help            Tampilkan pesan bantuan ini
    -V, --version         Tampilkan versi aplikasi

DIREKTORI:
    Konfigurasi : {}
    Data profil : ~/.local/share/rustchat/profiles/<id>/
    Cache profil: ~/.cache/rustchat/profiles/<id>/
    Download    : {}/<NamaProfil>/",
                config_path.display(),
                download_base.display()
            ),
        }
    }

    pub fn cli_missing_value(self, flag: &str) -> String {
        match self {
            Self::En => format!("Option {flag} requires a value."),
            Self::Id => format!("Opsi {flag} membutuhkan nilai."),
        }
    }

    pub fn cli_invalid_lang(self, val: &str) -> String {
        match self {
            Self::En => format!("Unsupported language '{val}'. Use 'en' or 'id'."),
            Self::Id => format!("Bahasa '{val}' tidak didukung. Gunakan 'en' atau 'id'."),
        }
    }

    pub fn cli_unknown_option(self, arg: &str) -> String {
        match self {
            Self::En => format!("Unknown option: {arg}\nRun 'rustchat --help' for usage."),
            Self::Id => {
                format!("Opsi tidak dikenal: {arg}\nJalankan 'rustchat --help' untuk bantuan.")
            }
        }
    }

    pub fn warn_profile_not_found(self, query: &str) -> String {
        match self {
            Self::En => format!("Profile '{query}' not found; using saved active profile."),
            Self::Id => {
                format!("Profil '{query}' tidak ditemukan; memakai profil aktif tersimpan.")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_language_parsing() {
        assert_eq!(Language::from_str_code("en"), Some(Language::En));
        assert_eq!(Language::from_str_code("EN_US"), Some(Language::En));
        assert_eq!(Language::from_str_code("english"), Some(Language::En));
        assert_eq!(Language::from_str_code("id"), Some(Language::Id));
        assert_eq!(Language::from_str_code("id_ID"), Some(Language::Id));
        assert_eq!(Language::from_str_code("indo"), Some(Language::Id));
        assert_eq!(Language::from_str_code("fr"), None);
        assert_eq!(Language::from_str_code(""), None);
    }

    #[test]
    fn test_language_toggle() {
        assert_eq!(Language::En.toggle(), Language::Id);
        assert_eq!(Language::Id.toggle(), Language::En);
    }

    #[test]
    fn test_bilingual_strings_differ_and_non_empty() {
        let en = Language::En;
        let id = Language::Id;

        assert!(!en.tooltip_add_profile().is_empty());
        assert!(!id.tooltip_add_profile().is_empty());
        assert_ne!(en.tooltip_add_profile(), id.tooltip_add_profile());
        assert!(!en.tooltip_switch_to_dark().is_empty());
        assert!(!id.tooltip_switch_to_dark().is_empty());
        assert_ne!(en.tooltip_switch_to_dark(), id.tooltip_switch_to_dark());
        assert!(!en.tooltip_switch_to_light().is_empty());
        assert!(!id.tooltip_switch_to_light().is_empty());
        assert_ne!(en.tooltip_switch_to_light(), id.tooltip_switch_to_light());
        assert_ne!(en.tooltip_settings(), id.tooltip_settings());
        assert_ne!(en.banner_language_switched(), id.banner_language_switched());
        assert_ne!(en.err_min_one_profile(), id.err_min_one_profile());
        assert_ne!(
            en.download_saved(Path::new("/tmp/a.png")),
            id.download_saved(Path::new("/tmp/a.png"))
        );
        assert_ne!(en.tray_show(), id.tray_show());
        assert_ne!(en.tray_hide(), id.tray_hide());
        assert_ne!(en.tray_quit(), id.tray_quit());
        assert_eq!(en.tray_tooltip(0), "RustChat");
        assert_eq!(id.tray_tooltip(0), "RustChat");
        assert_ne!(en.tray_tooltip(3), id.tray_tooltip(3));
        assert!(!en.notif_open_action().is_empty());
        assert!(!id.notif_open_action().is_empty());
        assert_ne!(en.notif_open_action(), id.notif_open_action());
        assert!(!en.tooltip_enable_privacy_blur().is_empty());
        assert!(!id.tooltip_enable_privacy_blur().is_empty());
        assert_ne!(
            en.tooltip_enable_privacy_blur(),
            id.tooltip_enable_privacy_blur()
        );
        assert!(!en.tooltip_disable_privacy_blur().is_empty());
        assert!(!id.tooltip_disable_privacy_blur().is_empty());
        assert_ne!(
            en.tooltip_disable_privacy_blur(),
            id.tooltip_disable_privacy_blur()
        );
        assert_ne!(en.menu_move_profile_left(), id.menu_move_profile_left());
        assert_ne!(en.menu_move_profile_right(), id.menu_move_profile_right());
        assert_ne!(en.menu_clear_cache(), id.menu_clear_cache());
        assert_ne!(en.menu_change_downloads(), id.menu_change_downloads());
        assert_ne!(
            en.dialog_select_downloads_title(),
            id.dialog_select_downloads_title()
        );
        assert_ne!(
            en.dialog_select_downloads_confirm(),
            id.dialog_select_downloads_confirm()
        );
        assert_ne!(en.dialog_reset_default(), id.dialog_reset_default());
        assert_ne!(
            en.banner_downloads_updated(Path::new("/tmp/dl")),
            id.banner_downloads_updated(Path::new("/tmp/dl"))
        );
        assert_ne!(
            en.banner_cache_cleared("Work"),
            id.banner_cache_cleared("Work")
        );
        assert_ne!(
            en.banner_autostart_enabled(),
            id.banner_autostart_enabled()
        );
        assert_ne!(
            en.banner_autostart_disabled(),
            id.banner_autostart_disabled()
        );
        #[cfg(target_os = "linux")]
        {
            assert!(!en.banner_drop_too_large(64).is_empty());
            assert!(!id.banner_drop_too_large(64).is_empty());
            assert_ne!(en.banner_drop_too_large(64), id.banner_drop_too_large(64));
            assert!(!en.banner_drop_read_failed().is_empty());
            assert!(!id.banner_drop_read_failed().is_empty());
            assert_ne!(en.banner_drop_read_failed(), id.banner_drop_read_failed());
            assert_ne!(
                en.banner_update_installed_restart("1.2.0"),
                id.banner_update_installed_restart("1.2.0")
            );
            assert_ne!(
                en.banner_update_downloaded_manual(Path::new("/tmp/rustchat.deb")),
                id.banner_update_downloaded_manual(Path::new("/tmp/rustchat.deb"))
            );
        }
        assert_ne!(en.menu_check_updates(), id.menu_check_updates());
        assert_ne!(en.btn_update_now(), id.btn_update_now());
        assert_ne!(en.settings_title(), id.settings_title());
        assert_ne!(en.settings_close(), id.settings_close());
        assert_ne!(en.settings_tab_general(), id.settings_tab_general());
        assert_ne!(en.settings_tab_profile(), id.settings_tab_profile());
        assert_ne!(en.settings_tab_updates(), id.settings_tab_updates());
        assert_ne!(en.settings_tab_about(), id.settings_tab_about());
        assert_ne!(en.settings_language_label(), id.settings_language_label());
        assert_ne!(en.settings_downloads_label(), id.settings_downloads_label());
        assert_ne!(en.settings_autostart_label(), id.settings_autostart_label());
        assert_ne!(en.settings_zoom_label(), id.settings_zoom_label());
        assert!(!en.settings_zoom_reset().is_empty());
        assert!(!id.settings_zoom_reset().is_empty());
        assert_ne!(
            en.settings_active_profile_label("Work"),
            id.settings_active_profile_label("Work")
        );
        assert_ne!(
            en.settings_version_label("1.2.1"),
            id.settings_version_label("1.2.1")
        );
        assert_ne!(
            en.settings_auto_updates_label(),
            id.settings_auto_updates_label()
        );
        assert_ne!(en.about_tagline(), id.about_tagline());
        assert_ne!(en.about_created_by(), id.about_created_by());
        assert_ne!(en.about_license_label(), id.about_license_label());
        assert_ne!(en.about_repo_btn(), id.about_repo_btn());
        assert_ne!(en.about_issues_btn(), id.about_issues_btn());
        assert_ne!(
            en.banner_update_available("1.2.0"),
            id.banner_update_available("1.2.0")
        );
        assert_ne!(en.banner_up_to_date("1.1.1"), id.banner_up_to_date("1.1.1"));
        assert_ne!(en.banner_checking_updates(), id.banner_checking_updates());
        assert_ne!(
            en.banner_downloading_update("1.2.0"),
            id.banner_downloading_update("1.2.0")
        );
        assert_ne!(
            en.banner_update_failed("network"),
            id.banner_update_failed("network")
        );
        assert_ne!(
            en.banner_auto_check_updates_enabled(),
            id.banner_auto_check_updates_enabled()
        );
        assert_ne!(
            en.banner_auto_check_updates_disabled(),
            id.banner_auto_check_updates_disabled()
        );
        assert_ne!(
            en.menu_unload_inactive_profiles(),
            id.menu_unload_inactive_profiles()
        );
        assert_ne!(
            en.banner_unloaded_inactive_profiles(2),
            id.banner_unloaded_inactive_profiles(2)
        );
        assert_ne!(
            en.banner_no_inactive_profiles(),
            id.banner_no_inactive_profiles()
        );
        #[cfg(target_os = "macos")]
        {
            assert_ne!(
                en.banner_update_dmg_opened(Path::new("/tmp/rustchat.dmg")),
                id.banner_update_dmg_opened(Path::new("/tmp/rustchat.dmg"))
            );
        }
    }
}
