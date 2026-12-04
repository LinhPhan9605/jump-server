#!/usr/bin/env bash
set -euo pipefail

# Build JumpServer macOS .app bundle, .dmg, and installer-macos-latest.zip
ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
DIST_DIR="$ROOT_DIR/dist"
STAGE_DIR="$DIST_DIR/stage"
APP_NAME="JumpServer"
APP_BUNDLE="$DIST_DIR/${APP_NAME}.app"
VERSION="${JUMP_SERVER_VERSION:-0.2.5}"

echo "==> [1/5] Generating macOS AppIcon assets..."
if [[ ! -f "$ROOT_DIR/assets/AppIcon-1024.png" || ! -f "$ROOT_DIR/assets/app_icon_128.rgba" || ! -f "$ROOT_DIR/assets/app_icon_256.rgba" ]]; then
  swift "$ROOT_DIR/scripts/generate-icon.swift" "$ROOT_DIR/assets"
fi

if [[ ! -f "$ROOT_DIR/assets/AppIcon.icns" ]]; then
  ICONSET="$(mktemp -d)/JumpServer.iconset"
  mkdir -p "$ICONSET"
  sips -z 16 16     "$ROOT_DIR/assets/AppIcon-1024.png" --out "$ICONSET/icon_16x16.png" >/dev/null
  sips -z 32 32     "$ROOT_DIR/assets/AppIcon-1024.png" --out "$ICONSET/icon_16x16@2x.png" >/dev/null
  sips -z 32 32     "$ROOT_DIR/assets/AppIcon-1024.png" --out "$ICONSET/icon_32x32.png" >/dev/null
  sips -z 64 64     "$ROOT_DIR/assets/AppIcon-1024.png" --out "$ICONSET/icon_32x32@2x.png" >/dev/null
  sips -z 128 128   "$ROOT_DIR/assets/AppIcon-1024.png" --out "$ICONSET/icon_128x128.png" >/dev/null
  sips -z 256 256   "$ROOT_DIR/assets/AppIcon-1024.png" --out "$ICONSET/icon_128x128@2x.png" >/dev/null
  sips -z 256 256   "$ROOT_DIR/assets/AppIcon-1024.png" --out "$ICONSET/icon_256x256.png" >/dev/null
  sips -z 512 512   "$ROOT_DIR/assets/AppIcon-1024.png" --out "$ICONSET/icon_256x256@2x.png" >/dev/null
  sips -z 512 512   "$ROOT_DIR/assets/AppIcon-1024.png" --out "$ICONSET/icon_512x512.png" >/dev/null
  cp "$ROOT_DIR/assets/AppIcon-1024.png" "$ICONSET/icon_512x512@2x.png"
  iconutil -c icns "$ICONSET" -o "$ROOT_DIR/assets/AppIcon.icns"
  rm -rf "$(dirname "$ICONSET")"
fi

echo "==> [2/5] Building release binaries (jump-server & jump-server-cli)..."
if [[ "${JUMP_SERVER_OFFLINE:-0}" == "1" ]]; then
  cargo build --manifest-path "$ROOT_DIR/Cargo.toml" --release --offline -p jump-server -p jump-server-cli
else
  cargo build --manifest-path "$ROOT_DIR/Cargo.toml" --release -p jump-server -p jump-server-cli
fi

echo "==> [3/5] Assembling ${APP_NAME}.app bundle..."
rm -rf "$APP_BUNDLE" "$STAGE_DIR" "$DIST_DIR/JumpServer.dmg" "$DIST_DIR/installer-macos-latest.zip"
mkdir -p "$APP_BUNDLE/Contents/MacOS" "$APP_BUNDLE/Contents/Resources"

cp "$ROOT_DIR/target/release/jump-server" "$APP_BUNDLE/Contents/MacOS/jump-server"
cp "$ROOT_DIR/target/release/jump-server-cli" "$APP_BUNDLE/Contents/MacOS/jump-server-cli"
cp "$ROOT_DIR/assets/AppIcon.icns" "$APP_BUNDLE/Contents/Resources/AppIcon.icns"
chmod +x "$APP_BUNDLE/Contents/MacOS/jump-server" "$APP_BUNDLE/Contents/MacOS/jump-server-cli"

cat > "$APP_BUNDLE/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key>
    <string>${APP_NAME}</string>
    <key>CFBundleDisplayName</key>
    <string>${APP_NAME}</string>
    <key>CFBundleIdentifier</key>
    <string>com.jump-server.app</string>
    <key>CFBundleVersion</key>
    <string>${VERSION}</string>
    <key>CFBundleShortVersionString</key>
    <string>${VERSION}</string>
    <key>CFBundleExecutable</key>
    <string>jump-server</string>
    <key>CFBundleIconFile</key>
    <string>AppIcon</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>LSApplicationCategoryType</key>
    <string>public.app-category.developer-tools</string>
    <key>LSMinimumSystemVersion</key>
    <string>13.0</string>
    <key>NSHighResolutionCapable</key>
    <true/>
    <key>NSSupportsAutomaticGraphicsSwitching</key>
    <true/>
</dict>
</plist>
EOF

echo "==> [4/5] Ad-hoc signing ${APP_NAME}.app..."
codesign --force --deep --sign - "$APP_BUNDLE"

echo "==> [5/5] Packaging installer-macos-latest.zip and JumpServer.dmg..."
mkdir -p "$STAGE_DIR/JumpServer-macOS-Installer"
cp -R "$APP_BUNDLE" "$STAGE_DIR/JumpServer-macOS-Installer/${APP_NAME}.app"

cat > "$STAGE_DIR/JumpServer-macOS-Installer/Install JumpServer.command" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
SRC_APP="$SCRIPT_DIR/JumpServer.app"
DEST_APP="/Applications/JumpServer.app"

echo "=========================================="
echo "  Cai dat JumpServer len macOS"
echo "=========================================="

if [[ ! -d "$SRC_APP" ]]; then
  echo "Loi: Khong tim thay JumpServer.app canh file cai dat."
  exit 1
fi

echo "-> Sao chep JumpServer.app vao /Applications ..."
rm -rf "$DEST_APP"
cp -R "$SRC_APP" "$DEST_APP"
xattr -dr com.apple.quarantine "$DEST_APP" 2>/dev/null || true

if [[ -w "/usr/local/bin" ]]; then
  ln -sf "$DEST_APP/Contents/MacOS/jump-server-cli" /usr/local/bin/jump-server-cli
  echo "-> Da cai CLI tai /usr/local/bin/jump-server-cli"
elif [[ -w "/opt/homebrew/bin" ]]; then
  ln -sf "$DEST_APP/Contents/MacOS/jump-server-cli" /opt/homebrew/bin/jump-server-cli
  echo "-> Da cai CLI tai /opt/homebrew/bin/jump-server-cli"
else
  echo "-> (Tuy chon) De dung CLI toan cuc, chay:"
  echo "   sudo ln -sf /Applications/JumpServer.app/Contents/MacOS/jump-server-cli /usr/local/bin/jump-server-cli"
fi

echo "-> Hoan tat! Dang mo JumpServer..."
open "$DEST_APP"
EOF
chmod +x "$STAGE_DIR/JumpServer-macOS-Installer/Install JumpServer.command"

cat > "$STAGE_DIR/JumpServer-macOS-Installer/README-INSTALL.txt" <<EOF
JumpServer v${VERSION} — Huong dan cai dat tren macOS
=====================================================

Cach 1 (Nhanh nhat - 1 click):
  Nhan dup vao file "Install JumpServer.command".
  Script se tu dong chep JumpServer.app vao /Applications, cai CLI va mo ung dung.

Cach 2 (Thu cong):
  Keo tha JumpServer.app vao thu muc /Applications roi mo tu Spotlight / Launchpad.
EOF

# Build installer-macos-latest.zip using macOS ditto to preserve bundle metadata cleanly
(cd "$STAGE_DIR" && ditto -c -k --sequesterRsrc --keepParent "JumpServer-macOS-Installer" "$DIST_DIR/installer-macos-latest.zip")

# Build drag-and-drop JumpServer.dmg
DMG_STAGE="$STAGE_DIR/dmg"
mkdir -p "$DMG_STAGE"
cp -R "$APP_BUNDLE" "$DMG_STAGE/${APP_NAME}.app"
ln -s /Applications "$DMG_STAGE/Applications"
hdiutil create -volname "$APP_NAME" -srcfolder "$DMG_STAGE" -ov -format UDZO "$DIST_DIR/JumpServer.dmg" >/dev/null

rm -rf "$STAGE_DIR"

echo ""
echo "Build thanh cong!"
ls -lh "$DIST_DIR/installer-macos-latest.zip" "$DIST_DIR/JumpServer.dmg"
