#!/usr/bin/env bash
set -euo pipefail

# One-line macOS installer for JumpServer (no Gatekeeper quarantine warning)
# Usage:
#   curl -fsSL https://raw.githubusercontent.com/LinhPhan9605/jump-server/main/scripts/install.sh | bash

REPO="LinhPhan9605/jump-server"
ZIP_URL="https://github.com/${REPO}/releases/latest/download/installer-macos-latest.zip"
DEST_APP="/Applications/JumpServer.app"

if [[ "$(uname -s)" != "Darwin" ]]; then
  echo "Lỗi: Trình cài đặt này chỉ dành cho macOS." >&2
  exit 1
fi

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT

echo "=========================================="
echo "  Cài đặt JumpServer cho macOS"
echo "=========================================="
echo "-> Đang tải bản phát hành mới nhất từ GitHub..."
curl -fSL "$ZIP_URL" -o "$TMP_DIR/installer-macos-latest.zip"

echo "-> Đang giải nén..."
ditto -x -k "$TMP_DIR/installer-macos-latest.zip" "$TMP_DIR/extracted"

SRC_APP="$(find "$TMP_DIR/extracted" -maxdepth 3 -name "JumpServer.app" -type d | sed -n '1p')"
if [[ -z "$SRC_APP" || ! -d "$SRC_APP" ]]; then
  echo "Lỗi: Không tìm thấy JumpServer.app trong gói cài đặt." >&2
  exit 1
fi

echo "-> Đang cài đặt vào ${DEST_APP}..."
if [[ -w "/Applications" ]]; then
  rm -rf "$DEST_APP"
  cp -R "$SRC_APP" "$DEST_APP"
  xattr -cr "$DEST_APP" 2>/dev/null || true
else
  sudo rm -rf "$DEST_APP"
  sudo cp -R "$SRC_APP" "$DEST_APP"
  sudo xattr -cr "$DEST_APP" 2>/dev/null || true
fi

# Link CLI binary if possible
CLI_SRC="${DEST_APP}/Contents/MacOS/jump-server-cli"
if [[ -x "$CLI_SRC" ]]; then
  if [[ -w "/opt/homebrew/bin" ]]; then
    ln -sf "$CLI_SRC" /opt/homebrew/bin/jump-server-cli
    echo "-> Đã cài CLI: /opt/homebrew/bin/jump-server-cli"
  elif [[ -w "/usr/local/bin" ]]; then
    ln -sf "$CLI_SRC" /usr/local/bin/jump-server-cli
    echo "-> Đã cài CLI: /usr/local/bin/jump-server-cli"
  fi
fi

echo "-> Cài đặt hoàn tất! Đang mở JumpServer..."
open "$DEST_APP"
