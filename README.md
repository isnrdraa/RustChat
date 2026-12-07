# RustChat

RustChat is a lightweight WhatsApp Web desktop client for Linux (targeting Debian and Ubuntu) written in Rust using GTK3 and WebKit2GTK 4.1.

## Features

- **Isolated multi-profile accounts**: each profile keeps its own `WebsiteDataManager`, `cookies.sqlite`, and cache so multiple WhatsApp accounts stay signed in simultaneously.
- **Per-profile download folders**: files downloaded in a profile are saved to `~/Downloads/RustChat/<ProfileName>/` with automatic filename deduplication.
- **Dark and light mode**: icon-only toggle button in the HeaderBar that updates both the GTK chrome and the WhatsApp Web view.
- **Privacy blur mode**: icon-only toggle button or `Ctrl+Shift+B` blurs chat content on demand while screen sharing or in public.
- **Bilingual UI (English / Bahasa Indonesia)**: live switcher in the menu, `--lang <en|id>` flag, or automatic detection from system locale.
- **System tray and clickable notifications**: close-to-tray keeps WhatsApp running in the background; clicking a desktop notification restores the window and focuses the matching profile.
- **Single-instance**: launching `rustchat` again brings the existing window (including from the tray) to the front.

## Requirements (Debian / Ubuntu)

Build dependencies:

```bash
sudo apt update
sudo apt install -y build-essential pkg-config libgtk-3-dev libwebkit2gtk-4.1-dev
```

Recommended runtime media plugins (voice notes and video playback):

```bash
sudo apt install -y gstreamer1.0-plugins-good gstreamer1.0-plugins-bad gstreamer1.0-libav xdg-utils
```

Compatible with Debian 12 (Bookworm), Debian 13 (Trixie), Ubuntu 22.04 LTS, and Ubuntu 24.04 LTS.

## Install Prebuilt `.deb` Package

Download the latest `.deb` package from [GitHub Releases](https://github.com/isnrdraa/RustChat/releases), then install it with `apt`:

```bash
sudo apt install ./rustchat_*.deb
```

## Build and Run from Source

```bash
cargo build --release
cargo run
```

Run tests and linter:

```bash
cargo test
cargo clippy --all-targets -- -D warnings
```

## Build Debian/Ubuntu `.deb` Package Locally

```bash
./packaging/build-deb.sh
sudo apt install ./target/rustchat_*.deb
```

This installs `/usr/bin/rustchat`, `/usr/share/applications/rustchat.desktop`, and `/usr/share/icons/hicolor/scalable/apps/rustchat.svg`.

## CLI Options

| Flag | Description |
| --- | --- |
| `--profile <NAME\|ID>` | Open a specific profile on startup |
| `--lang <en\|id>` | Set UI language (`en` or `id`) |
| `--no-tray` | Disable system tray icon and close-to-tray |
| `--disable-dmabuf` | Disable WebKitGTK DMABUF renderer for GPU/Wayland compatibility |
| `--devtools` | Enable WebKit Inspector |
| `-h`, `--help` | Show CLI help |
| `-V`, `--version` | Print application version |

## Keyboard Shortcuts

| Shortcut | Action |
| --- | --- |
| `Ctrl+1` .. `Ctrl+9` | Switch to profile 1-9 |
| `Ctrl+Shift+B` | Toggle privacy blur mode |
| `Ctrl+R` / `F5` | Reload active profile |
| `Ctrl++` / `Ctrl+-` | Zoom in / zoom out |
| `Ctrl+0` | Reset zoom to 100% |
| `Ctrl+Q` | Quit application |

## Configuration and Storage

- Config file: `~/.config/rustchat/config.toml`
- Profile session data: `~/.local/share/rustchat/profiles/<id>/`
- Profile cache: `~/.cache/rustchat/profiles/<id>/`
- Default downloads: `~/Downloads/RustChat/<ProfileName>/`

To override the base downloads folder, set `download_base_dir` in `~/.config/rustchat/config.toml`.
