#!/usr/bin/env bash
set -euo pipefail

# Build JumpServer Ubuntu/Linux packages:
#   - dist/installer-ubuntu-latest.tar.gz
#   - dist/jump-server-ubuntu-amd64.deb
ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
DIST_DIR="$ROOT_DIR/dist"
STAGE_DIR="$DIST_DIR/ubuntu-stage"
RAW_VERSION="${JUMP_SERVER_VERSION:-0.2.8}"
DEB_VERSION="${RAW_VERSION#v}"
ARCH="$(dpkg --print-architecture 2>/dev/null || echo amd64)"

echo "==> [1/3] Building release binaries (jump-server & jump-server-cli)..."
cargo build --manifest-path "$ROOT_DIR/Cargo.toml" --release -p jump-server -p jump-server-cli

echo "==> [2/3] Packaging installer-ubuntu-latest.tar.gz..."
rm -rf "$STAGE_DIR" "$DIST_DIR/installer-ubuntu-latest.tar.gz" "$DIST_DIR/jump-server-ubuntu-${ARCH}.deb"
mkdir -p "$STAGE_DIR/JumpServer-Ubuntu-Installer"

cp "$ROOT_DIR/target/release/jump-server" "$STAGE_DIR/JumpServer-Ubuntu-Installer/jump-server"
cp "$ROOT_DIR/target/release/jump-server-cli" "$STAGE_DIR/JumpServer-Ubuntu-Installer/jump-server-cli"
cp "$ROOT_DIR/assets/AppIcon-1024.png" "$STAGE_DIR/JumpServer-Ubuntu-Installer/jump-server.png"
chmod +x "$STAGE_DIR/JumpServer-Ubuntu-Installer/jump-server" "$STAGE_DIR/JumpServer-Ubuntu-Installer/jump-server-cli"

cat > "$STAGE_DIR/JumpServer-Ubuntu-Installer/install.sh" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
BIN_DIR="$HOME/.local/bin"
APP_DIR="$HOME/.local/share/applications"
ICON_DIR="$HOME/.local/share/icons/hicolor/512x512/apps"

mkdir -p "$BIN_DIR" "$APP_DIR" "$ICON_DIR"
cp "$SCRIPT_DIR/jump-server" "$BIN_DIR/jump-server"
cp "$SCRIPT_DIR/jump-server-cli" "$BIN_DIR/jump-server-cli"
chmod +x "$BIN_DIR/jump-server" "$BIN_DIR/jump-server-cli"
cp "$SCRIPT_DIR/jump-server.png" "$ICON_DIR/jump-server.png"

cat > "$APP_DIR/jump-server.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=JumpServer
Comment=SSH Hosts, 2-Hop Jump & Port Forwarding Manager
Exec=$BIN_DIR/jump-server
Icon=$ICON_DIR/jump-server.png
Terminal=false
Categories=Development;Network;Utility;
DESKTOP

echo "Cai dat thanh cong! Chay: $BIN_DIR/jump-server (hoac mo JumpServer tu menu Ung dung)"
EOF
chmod +x "$STAGE_DIR/JumpServer-Ubuntu-Installer/install.sh"

tar -czf "$DIST_DIR/installer-ubuntu-latest.tar.gz" -C "$STAGE_DIR" "JumpServer-Ubuntu-Installer"

echo "==> [3/3] Building Debian/Ubuntu package (.deb)..."
if command -v dpkg-deb >/dev/null 2>&1; then
  DEB_ROOT="$STAGE_DIR/deb"
  mkdir -p "$DEB_ROOT/DEBIAN" "$DEB_ROOT/usr/bin" "$DEB_ROOT/usr/share/applications" "$DEB_ROOT/usr/share/icons/hicolor/512x512/apps"
  cp "$ROOT_DIR/target/release/jump-server" "$DEB_ROOT/usr/bin/jump-server"
  cp "$ROOT_DIR/target/release/jump-server-cli" "$DEB_ROOT/usr/bin/jump-server-cli"
  chmod 755 "$DEB_ROOT/usr/bin/jump-server" "$DEB_ROOT/usr/bin/jump-server-cli"
  cp "$ROOT_DIR/assets/AppIcon-1024.png" "$DEB_ROOT/usr/share/icons/hicolor/512x512/apps/jump-server.png"

  cat > "$DEB_ROOT/usr/share/applications/jump-server.desktop" <<'DESKTOP'
[Desktop Entry]
Type=Application
Name=JumpServer
Comment=SSH Hosts, 2-Hop Jump & Port Forwarding Manager
Exec=/usr/bin/jump-server
Icon=jump-server
Terminal=false
Categories=Development;Network;Utility;
DESKTOP

  cat > "$DEB_ROOT/DEBIAN/control" <<CONTROL
Package: jump-server
Version: ${DEB_VERSION}
Section: net
Priority: optional
Architecture: ${ARCH}
Maintainer: JumpServer Team <https://github.com/LinhPhan9605/jump-server>
Depends: openssh-client
Description: Pure-Rust SSH Hosts, 2-Hop Jump & Port Forwarding Manager
 Manage SSH terminal hosts (Termius style) and SSH/Kubernetes port-forwarding
 tunnels (TablePlus style) with local ChaCha20-Poly1305 encrypted vault storage.
CONTROL

  dpkg-deb --build "$DEB_ROOT" "$DIST_DIR/jump-server-ubuntu-${ARCH}.deb"
fi

rm -rf "$STAGE_DIR"
ls -lh "$DIST_DIR"
