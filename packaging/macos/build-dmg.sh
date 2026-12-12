#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT_DIR"

VERSION="$(awk -F'"' '/^version = / { print $2; exit }' Cargo.toml)"
STAGE_DIR="$ROOT_DIR/target/macos"
APP_NAME="RustChat.app"
APP_DIR="$STAGE_DIR/$APP_NAME"
DMG_STAGE="$STAGE_DIR/dmg-root"
OUT_DMG="$ROOT_DIR/target/rustchat_${VERSION}_universal.dmg"

echo "Building macOS universal release binaries (v${VERSION})..."
cargo build --release --target aarch64-apple-darwin
cargo build --release --target x86_64-apple-darwin

rm -rf "$STAGE_DIR"
mkdir -p \
    "$APP_DIR/Contents/MacOS" \
    "$APP_DIR/Contents/Resources" \
    "$DMG_STAGE"

echo "Creating universal Mach-O binary..."
lipo -create \
    "$ROOT_DIR/target/aarch64-apple-darwin/release/rustchat" \
    "$ROOT_DIR/target/x86_64-apple-darwin/release/rustchat" \
    -output "$APP_DIR/Contents/MacOS/rustchat"
chmod 0755 "$APP_DIR/Contents/MacOS/rustchat"
lipo -info "$APP_DIR/Contents/MacOS/rustchat"

echo "Generating AppIcon.icns..."
ICONSET_DIR="$STAGE_DIR/AppIcon.iconset"
BASE_PNG="$STAGE_DIR/icon_1024.png"
mkdir -p "$ICONSET_DIR"

python3 - "$BASE_PNG" <<'PYEOF'
import math
import struct
import sys
import zlib

out_path = sys.argv[1]
SIZE = 1024
S = SIZE / 64.0  # Scale factor from 64x64 SVG viewBox

BG_GREEN = b"\x00\xa8\x84\xff"
WHITE = b"\xff\xff\xff\xff"
TRANSP = b"\x00\x00\x00\x00"


def in_round_rect(px, py, x0, y0, w, h, r):
    if px < x0 or px >= x0 + w or py < y0 or py >= y0 + h:
        return False
    cx = px
    cy = py
    if px < x0 + r:
        cx = x0 + r
    elif px > x0 + w - r:
        cx = x0 + w - r
    else:
        cx = None
    if py < y0 + r:
        cy = y0 + r
    elif py > y0 + h - r:
        cy = y0 + h - r
    else:
        cy = None
    if cx is None or cy is None:
        return True
    dx = px - cx
    dy = py - cy
    return dx * dx + dy * dy <= r * r


def in_bubble(px, py):
    # Bubble body: x in [18, 46], y in [16, 42], r=4
    if in_round_rect(px, py, 18.0, 16.0, 28.0, 26.0, 4.0):
        return True
    # Tail triangle roughly matching assets/icons/rustchat.svg
    if 18.3 <= px <= 29.0 and 42.0 <= py <= 48.5:
        t = (py - 42.0) / 6.5
        if px <= 29.0 - t * 9.0:
            return True
    return False


raw = bytearray(SIZE * (1 + SIZE * 4))
row_stride = 1 + SIZE * 4

# Precompute pixel values mapped directly from 64x64 SVG coordinates
for y in range(SIZE):
    row_start = y * row_stride
    raw[row_start] = 0  # PNG filter type 0
    sy = (y + 0.5) / S
    if sy < 4.0 or sy >= 60.0:
        continue
    row_off = row_start + 1
    for x in range(SIZE):
        sx = (x + 0.5) / S
        if not in_round_rect(sx, sy, 4.0, 4.0, 56.0, 56.0, 14.0):
            continue
        if in_bubble(sx, sy):
            if in_round_rect(sx, sy, 24.0, 25.0, 16.0, 3.0, 1.5) or in_round_rect(
                sx, sy, 24.0, 31.0, 11.0, 3.0, 1.5
            ):
                pixel = BG_GREEN
            else:
                pixel = WHITE
        else:
            pixel = BG_GREEN
        pos = row_off + x * 4
        raw[pos : pos + 4] = pixel


def png_chunk(chunk_type, data):
    chunk = chunk_type + data
    return (
        struct.pack(">I", len(data))
        + chunk
        + struct.pack(">I", zlib.crc32(chunk) & 0xFFFFFFFF)
    )


ihdr = struct.pack(">IIBBBBB", SIZE, SIZE, 8, 6, 0, 0, 0)
idat = zlib.compress(bytes(raw), level=6)
png_bytes = (
    b"\x89PNG\r\n\x1a\n"
    + png_chunk(b"IHDR", ihdr)
    + png_chunk(b"IDAT", idat)
    + png_chunk(b"IEND", b"")
)
with open(out_path, "wb") as f:
    f.write(png_bytes)
PYEOF

for spec in \
    "16 icon_16x16.png" \
    "32 icon_16x16@2x.png" \
    "32 icon_32x32.png" \
    "64 icon_32x32@2x.png" \
    "128 icon_128x128.png" \
    "256 icon_128x128@2x.png" \
    "256 icon_256x256.png" \
    "512 icon_256x256@2x.png" \
    "512 icon_512x512.png" \
    "1024 icon_512x512@2x.png"
do
    px="${spec%% *}"
    name="${spec#* }"
    sips -z "$px" "$px" "$BASE_PNG" --out "$ICONSET_DIR/$name" >/dev/null
done

iconutil -c icns "$ICONSET_DIR" -o "$APP_DIR/Contents/Resources/AppIcon.icns"

cat > "$APP_DIR/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key>
  <string>RustChat</string>
  <key>CFBundleDisplayName</key>
  <string>RustChat</string>
  <key>CFBundleIdentifier</key>
  <string>id.rustchat.App</string>
  <key>CFBundleVersion</key>
  <string>${VERSION}</string>
  <key>CFBundleShortVersionString</key>
  <string>${VERSION}</string>
  <key>CFBundleExecutable</key>
  <string>rustchat</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>CFBundleIconFile</key>
  <string>AppIcon</string>
  <key>LSMinimumSystemVersion</key>
  <string>12.0</string>
  <key>NSHighResolutionCapable</key>
  <true/>
  <key>NSCameraUsageDescription</key>
  <string>RustChat uses the camera for WhatsApp Web video calls and media capture.</string>
  <key>NSMicrophoneUsageDescription</key>
  <string>RustChat uses the microphone for WhatsApp Web voice notes and calls.</string>
</dict>
</plist>
EOF

echo "Applying ad-hoc code signature..."
codesign --force --deep --sign - "$APP_DIR"
codesign --verify --deep --strict "$APP_DIR"

echo "Packaging compressed DMG..."
cp -R "$APP_DIR" "$DMG_STAGE/$APP_NAME"
ln -s /Applications "$DMG_STAGE/Applications"
rm -f "$OUT_DMG"
hdiutil create \
    -volname "RustChat ${VERSION}" \
    -srcfolder "$DMG_STAGE" \
    -ov \
    -format UDZO \
    "$OUT_DMG"

echo "Created package: $OUT_DMG"
