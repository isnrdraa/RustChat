# RustChat

RustChat is a lightweight WhatsApp Web desktop client written in Rust. It uses GTK3 + WebKit2GTK 4.1 on Linux (Debian and Ubuntu), WebView2 (`tao` + `wry`) on Windows 10/11, and WKWebView (`tao` + `wry`) on macOS.

## Features

- **Isolated multi-profile accounts**: each profile keeps its own WebView storage (`WebsiteDataManager` / `cookies.sqlite` on Linux, separate WebView2 `user_data_folder` on Windows, deterministic `WKWebsiteDataStore` identifier on macOS 14+) so multiple WhatsApp accounts stay signed in simultaneously.
- **Per-profile download folders**: files downloaded in a profile are saved to `~/Downloads/RustChat/<ProfileName>/` (Linux/macOS) or `%USERPROFILE%\Downloads\RustChat\<ProfileName>\` (Windows) with automatic filename deduplication.
- **Dark and light mode**: icon-only toggle button in the topbar that updates both the native window chrome and the WhatsApp Web view.
- **Privacy blur mode**: icon-only toggle button or `Ctrl+Shift+B` (`Cmd+Shift+B` on macOS) blurs sensitive chat content with GPU-composited layers and hover-to-reveal on individual items.
- **Background efficiency**: pauses WebView CSS animations and muted/looping inline videos while minimized to tray, and lets you unload inactive profiles (`Unload Inactive Profiles` in Settings) to reclaim RAM.
- **Bilingual UI (English / Bahasa Indonesia)**: live switcher in Settings, `--lang <en|id>` flag, or automatic detection from system locale.
- **Tabbed Settings & About window**: gear icon opens a 4-tab Settings window (**General**, **Profile**, **Updates**, **About**) for language, download folder, autostart, page zoom, profile actions, updates, and project links.
- **System tray and clickable notifications**: close-to-tray keeps WhatsApp running in the background; clicking a desktop notification restores the window and focuses the matching profile.
- **Optional autostart on login**: toggleable in Settings (`Start on Login`) to launch minimized in the system tray via `--start-minimized`.
- **In-app auto-update**: optional startup update check and manual `Check for Updates` action in Settings that downloads the matching GitHub Release asset (`.deb` on Linux, NSIS setup on Windows, `.dmg` on macOS), verifies it against `SHA256SUMS.txt`, and installs via `pkexec apt-get` on Linux, launches setup on Windows, or opens the `.dmg` on macOS.
- **Single-instance**: launching `rustchat` again brings the existing window (including from the tray) to the front.

## Prebuilt Installers (Linux, Windows & macOS)

Download the latest release assets from [GitHub Releases](https://github.com/isnrdraa/RustChat/releases):

- **Debian / Ubuntu (`amd64` and `arm64` — `arm64` untested)** (`rustchat_*_<arch>.deb`):

  ```bash
  sudo apt install ./rustchat_*.deb
  ```

- **Windows 10 / 11 (`x64`)** (`rustchat_*_x64-setup.exe`):
  Run the installer and follow the setup wizard. It installs per-user under `%LOCALAPPDATA%\Programs\RustChat` without requiring administrator privileges. Windows 10/11 includes WebView2 Runtime on up-to-date systems; if missing, install the Microsoft Edge WebView2 Evergreen Runtime.

- **macOS Universal (`Apple Silicon + Intel`, ad-hoc signed — untested)** (`rustchat_*_universal.dmg`):
  Open the `.dmg` and drag `RustChat.app` into `Applications`. Multi-profile session isolation (`WKWebsiteDataStore` per profile) requires **macOS 14 (Sonoma) or newer**. Because the bundle uses ad-hoc signing (`codesign --sign -`), macOS Gatekeeper may block first launch; clear quarantine or allow it via System Settings:

  ```bash
  xattr -cr /Applications/RustChat.app
  ```

## Build from Source

### Linux (Debian / Ubuntu)

Compatible with Debian 12 (Bookworm), Debian 13 (Trixie), Ubuntu 22.04 LTS, and Ubuntu 24.04 LTS on `amd64` and `arm64`.

Build dependencies:

```bash
sudo apt update
sudo apt install -y build-essential pkg-config libgtk-3-dev libwebkit2gtk-4.1-dev
```

Recommended runtime media plugins (voice notes and video playback):

```bash
sudo apt install -y gstreamer1.0-plugins-good gstreamer1.0-plugins-bad gstreamer1.0-libav xdg-utils
```

Build, test, and package locally:

```bash
cargo test
cargo clippy --all-targets -- -D warnings
cargo build --release
./packaging/build-deb.sh
```

`./packaging/build-deb.sh` produces `target/rustchat_<version>_<arch>.deb` containing `/usr/bin/rustchat`, `/usr/share/applications/rustchat.desktop`, and `/usr/share/icons/hicolor/scalable/apps/rustchat.svg`.

### Windows (10 / 11)

Requirements: Rust (MSVC toolchain), Visual Studio Build Tools (C++ workload), and [NSIS](https://nsis.sourceforge.io/) if building the setup installer.

Build, test, and package locally (PowerShell):

```powershell
cargo test
cargo clippy --all-targets -- -D warnings
cargo build --release
pwsh ./packaging/windows/build-installer.ps1
```

`build-installer.ps1` produces `target\rustchat_<version>_x64-setup.exe`.

### macOS (Universal: Apple Silicon + Intel)

Requirements: Xcode Command Line Tools (`xcode-select --install`), Rust with both `aarch64-apple-darwin` and `x86_64-apple-darwin` targets, and Python 3.

Build, test, and package locally:

```bash
rustup target add aarch64-apple-darwin x86_64-apple-darwin
cargo test
cargo clippy --all-targets -- -D warnings
./packaging/macos/build-dmg.sh
```

`./packaging/macos/build-dmg.sh` produces `target/rustchat_<version>_universal.dmg` containing an ad-hoc signed `RustChat.app` bundle.

## CLI Options

| Flag | Description |
| --- | --- |
| `--profile <NAME\|ID>` | Open a specific profile on startup |
| `--lang <en\|id>` | Set UI language (`en` or `id`) |
| `--no-tray` | Disable system tray icon and close-to-tray |
| `--start-minimized` | Start hidden in the system tray |
| `--disable-dmabuf` | Disable WebKitGTK DMABUF renderer on Linux (GPU/Wayland workaround) |
| `--devtools` | Enable WebView inspector / DevTools |
| `-h`, `--help` | Show CLI help |
| `-V`, `--version` | Print application version |

## Keyboard Shortcuts

| Shortcut | Action |
| --- | --- |
| `Ctrl+1` .. `Ctrl+9` (`Cmd+1` .. `Cmd+9` on macOS) | Switch to profile 1-9 |
| `Ctrl+Shift+B` (`Cmd+Shift+B` on macOS) | Toggle privacy blur mode |
| `Ctrl+R` / `F5` (`Cmd+R` on macOS) | Reload active profile |
| `Ctrl++` / `Ctrl+-` (`Cmd++` / `Cmd+-` on macOS) | Zoom in / zoom out |
| `Ctrl+0` (`Cmd+0` on macOS) | Reset zoom to 100% |
| `Ctrl+Q` (`Cmd+Q` on macOS) | Quit application |

## Configuration and Storage

### Linux

- Config file: `~/.config/rustchat/config.toml`
- Profile session data: `~/.local/share/rustchat/profiles/<id>/`
- Profile cache: `~/.cache/rustchat/profiles/<id>/`
- Default downloads: `~/Downloads/RustChat/<ProfileName>/`

### Windows

- Config file: `%APPDATA%\rustchat\config.toml`
- Profile session data: `%LOCALAPPDATA%\rustchat\profiles\<id>\`
- Default downloads: `%USERPROFILE%\Downloads\RustChat\<ProfileName>\`

### macOS

- Config file: `~/Library/Application Support/rustchat/config.toml`
- Profile session data: `WKWebsiteDataStore` container per profile (`~/Library/WebKit/id.rustchat.App/`, isolated per profile ID on macOS 14+)
- Default downloads: `~/Downloads/RustChat/<ProfileName>/`

To override the base downloads folder on any OS, set `download_base_dir` in `config.toml`.
