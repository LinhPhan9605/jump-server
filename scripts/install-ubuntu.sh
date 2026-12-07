#!/usr/bin/env bash
set -euo pipefail

# One-line Ubuntu / Linux installer for JumpServer
# Usage:
#   curl -fsSL https://raw.githubusercontent.com/LinhPhan9605/jump-server/main/scripts/install-ubuntu.sh | bash

REPO="LinhPhan9605/jump-server"
TAR_URL="https://github.com/${REPO}/releases/latest/download/installer-ubuntu-latest.tar.gz"

if [[ "$(uname -s)" != "Linux" ]]; then
  echo "Lỗi: Script này chỉ dành cho Ubuntu / Linux." >&2
  exit 1
fi

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT

echo "=========================================="
echo "  Cài đặt JumpServer cho Ubuntu / Linux"
echo "=========================================="
echo "-> Đang tải bản phát hành mới nhất từ GitHub..."
curl -fSL "$TAR_URL" -o "$TMP_DIR/installer-ubuntu-latest.tar.gz"

echo "-> Đang giải nén và cài đặt..."
tar -xzf "$TMP_DIR/installer-ubuntu-latest.tar.gz" -C "$TMP_DIR"
if [[ -f "$TMP_DIR/JumpServer-Ubuntu-Installer/install.sh" ]]; then
  bash "$TMP_DIR/JumpServer-Ubuntu-Installer/install.sh"
else
  bash "$TMP_DIR/jump-server-ubuntu/install.sh"
fi
