#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

VERSION="$(awk -F'"' '/^version = / { print $2; exit }' Cargo.toml)"
DEB_VERSION="${VERSION//-/\~}"
ARCH="$(dpkg --print-architecture)"
PKG_NAME="rustchat_${DEB_VERSION}_${ARCH}"
STAGE_DIR="$ROOT_DIR/target/deb/$PKG_NAME"
OUT_DEB="$ROOT_DIR/target/${PKG_NAME}.deb"

echo "Building release binary..."
cargo build --release

rm -rf "$STAGE_DIR"
mkdir -p \
    "$STAGE_DIR/DEBIAN" \
    "$STAGE_DIR/usr/bin" \
    "$STAGE_DIR/usr/share/applications" \
    "$STAGE_DIR/usr/share/icons/hicolor/scalable/apps"

install -m 0755 "$ROOT_DIR/target/release/rustchat" "$STAGE_DIR/usr/bin/rustchat"
install -m 0644 "$ROOT_DIR/assets/rustchat.desktop" "$STAGE_DIR/usr/share/applications/rustchat.desktop"
install -m 0644 "$ROOT_DIR/assets/icons/rustchat.svg" "$STAGE_DIR/usr/share/icons/hicolor/scalable/apps/rustchat.svg"

cat > "$STAGE_DIR/DEBIAN/control" <<EOF
Package: rustchat
Version: ${DEB_VERSION}
Section: net
Priority: optional
Architecture: ${ARCH}
Depends: libgtk-3-0t64 | libgtk-3-0, libwebkit2gtk-4.1-0, xdg-utils
Recommends: gstreamer1.0-plugins-good, gstreamer1.0-plugins-bad, gstreamer1.0-libav
Maintainer: RustChat Contributors <noreply@rustchat.local>
Description: Lightweight WhatsApp Web desktop client in Rust
 Pure-Rust GTK3 and WebKit2GTK wrapper for WhatsApp Web on Linux with
 isolated multi-profile sessions, per-profile download directories,
 dark/light mode toggle, bilingual UI (EN/ID), and system tray support.
EOF

cat > "$STAGE_DIR/DEBIAN/postinst" <<'EOF'
#!/bin/sh
set -e
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor || true
fi
if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database -q /usr/share/applications || true
fi
EOF
chmod 0755 "$STAGE_DIR/DEBIAN/postinst"

cat > "$STAGE_DIR/DEBIAN/postrm" <<'EOF'
#!/bin/sh
set -e
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor || true
fi
if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database -q /usr/share/applications || true
fi
EOF
chmod 0755 "$STAGE_DIR/DEBIAN/postrm"

dpkg-deb --build --root-owner-group "$STAGE_DIR" "$OUT_DEB"
echo "Created package: $OUT_DEB"
