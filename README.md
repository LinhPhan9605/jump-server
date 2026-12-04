<h1 align="center">
  <img src="assets/AppIcon-1024.png" alt="JumpServer Logo" width="128" height="128"><br>
  JumpServer
</h1>

<p align="center">
  <img src="https://img.shields.io/badge/Rust-Edition%202024-orange?logo=rust&logoColor=white" alt="Rust Edition 2024" />
  <img src="https://img.shields.io/badge/Platform-macOS-000000?logo=apple&logoColor=white" alt="Platform: macOS" />
  <img src="https://img.shields.io/badge/Platform-Ubuntu%20%2F%20Linux-E95420?logo=ubuntu&logoColor=white" alt="Platform: Ubuntu / Linux" />
  <img src="https://img.shields.io/badge/Platform-Windows-0078D6?logo=windows&logoColor=white" alt="Platform: Windows" />
  <img src="https://img.shields.io/badge/Vault-ChaCha20--Poly1305-16A34A?logo=letsencrypt&logoColor=white" alt="ChaCha20-Poly1305 Vault" />
  <img src="https://img.shields.io/badge/Safety-forbid(unsafe__code)-0284C7" alt="No Unsafe" />
  <img src="https://img.shields.io/badge/License-MIT%20%2F%20Apache--2.0-blue.svg" alt="License" />
</p>

<p align="center">
  <strong>Quản lý SSH Terminal, Jump Host đa chặng & Port Forwarding viết bằng Rust thuần.</strong><br>
  Cài là dùng. Mã hóa cục bộ. Offline 100%.
</p>

<p align="center">
  <img src="assets/screenshots/hero-port-forwarding.png" alt="JumpServer Port Forwarding Overview" width="100%">
</p>

---

## 📥 Tải về & Cài đặt

### 🍎 macOS (1 dòng — không gặp cảnh báo Gatekeeper)

```bash
curl -fsSL https://raw.githubusercontent.com/LinhPhan9605/jump-server/main/scripts/install.sh | bash
```

### 🐧 Ubuntu / Linux (1 dòng)

```bash
curl -fsSL https://raw.githubusercontent.com/LinhPhan9605/jump-server/main/scripts/install-ubuntu.sh | bash
```

*(Hoặc cài trực tiếp bằng file `.deb`: `sudo apt install ./jump-server-ubuntu-amd64.deb`)*

### 🪟 Windows 10 / 11

Tải **`installer-windows-latest.zip`** bên dưới, giải nén rồi:
- Chạy **`Install-JumpServer.ps1`** (*chuột phải ➔ Run with PowerShell*) để tự tạo shortcut Desktop / Start Menu và thêm `jump-server-cli` vào PATH, **hoặc**
- Nhấn đúp trực tiếp **`jump-server.exe`** để chạy dạng Portable.

### 📦 Bảng tải file cài đặt trực tiếp ([GitHub Releases](https://github.com/LinhPhan9605/jump-server/releases/latest))

| Hệ điều hành | Gói cài đặt | Ghi chú |
| :--- | :--- | :--- |
| **macOS** | **[`installer-macos-latest.zip`](https://github.com/LinhPhan9605/jump-server/releases/latest/download/installer-macos-latest.zip)** · **[`JumpServer.dmg`](https://github.com/LinhPhan9605/jump-server/releases/latest/download/JumpServer.dmg)** | Giải nén chạy `Install JumpServer.command` hoặc kéo thả từ `.dmg` |
| **Ubuntu / Linux** | **[`jump-server-ubuntu-amd64.deb`](https://github.com/LinhPhan9605/jump-server/releases/latest/download/jump-server-ubuntu-amd64.deb)** · **[`installer-ubuntu-latest.tar.gz`](https://github.com/LinhPhan9605/jump-server/releases/latest/download/installer-ubuntu-latest.tar.gz)** | Cài `.deb` hoặc giải nén chạy `./install.sh` |
| **Windows 10/11** | **[`installer-windows-latest.zip`](https://github.com/LinhPhan9605/jump-server/releases/latest/download/installer-windows-latest.zip)** | Giải nén chạy `Install-JumpServer.ps1` hoặc `jump-server.exe` |

<details>
<summary><b>⚠️ Lưu ý lần mở đầu tiên trên macOS (Gatekeeper / Quarantine)</b></summary>

Vì bản phát hành cộng đồng sử dụng chữ ký ad-hoc (chưa công chứng Apple Developer ID), nếu macOS hiện cảnh báo khi mở ứng dụng:
1. Nếu dùng **`Install JumpServer.command`**, script đã tự gỡ quarantine giúp bạn.
2. Nếu kéo thả từ `.dmg`, chạy 1 lệnh sau trên Terminal rồi mở lại ứng dụng:
   ```bash
   xattr -dr com.apple.quarantine /Applications/JumpServer.app
   ```

</details>

### 📦 Tự đóng gói bản cài đặt macOS từ mã nguồn

Yêu cầu **Rust >= 1.88** (Edition 2024):

```bash
./scripts/build-macos-installer.sh
```

Script tự động biên dịch bản `--release`, tạo biểu tượng Retina (`AppIcon.icns`), ký ad-hoc và xuất ra:
- `dist/JumpServer.app`
- `dist/installer-macos-latest.zip`
- `dist/JumpServer.dmg`

### ⚡ Chạy nhanh bằng Cargo (Development)

```bash
# Mở ứng dụng Desktop GUI
cargo run -p jump-server

# Hoặc dùng bản CLI trực tiếp trên terminal
cargo run -p jump-server-cli -- list
```

---

## ✨ Tính năng

### 🔥 Highlight

- 🖥️ **SSH Terminal Hosts (phong cách Termius)** — Quản lý danh sách server dạng thẻ lưới 2–3 cột, bảng phải **Host Details**, thanh **Quick Connect** (`ssh user@host`) và mở thẳng cửa sổ **macOS Terminal / iTerm2 / Warp / Ghostty** chỉ bằng 1 click hoặc nhấn đúp.
- 🔀 **Jump Host 1 cấp & 2 cấp (`Local ➔ Jump 1 ➔ Jump 2 ➔ Target`)** — Tự sinh file cấu hình tạm `ssh -F` cho từng chặng để mỗi server dùng đúng Private Key / mật khẩu riêng, có dropdown **"Chọn từ Host có sẵn..."** không cần nhập lại IP/key.
- 🔌 **Port Forwarding (phong cách TablePlus)** — Bật/tắt nhanh **SSH Tunnel (`-L`/`-J`)** và **`kubectl port-forward`** (tự tìm `kubectl` trên macOS/Ubuntu/Windows, tự động **Auto-Reconnect** khi pod reset/rớt kết nối), tự kiểm tra trùng cổng, cấp phát cổng tự động (`Local Port = 0`), xem log stdout/stderr và PID trực tiếp ở ngăn kéo dưới.
- 🔄 **Tự động kiểm tra & tải bản mới (Auto-Update)** — Tự chạy ngầm khi mở ứng dụng, tải sẵn gói cài đặt mới nhất từ GitHub Releases, xác minh checksum **SHA-256** và cài đặt + khởi động lại chỉ với 1 click.
- 🪄 **Dán lệnh để tự động điền** — Dán nguyên chuỗi `ssh ...` hoặc `kubectl port-forward ...` và bấm **Phân tích lệnh** để tự động điền toàn bộ form.
- 🔐 **Vault mã hóa AEAD ChaCha20-Poly1305** — Toàn bộ IP, username, mật khẩu và cấu hình được mã hóa chuẩn **RFC 8439** trước khi ghi ra `~/.config/jump-server/connections.json` (quyền `0600`), khóa chủ 256-bit lưu an toàn trong **macOS Keychain**.
- 🔑 **Xác thực mật khẩu đa chặng không cần `sshpass`** — Tích hợp sẵn `SSH_ASKPASS` nội bộ, tự chuẩn hóa file Private Key (xử lý key dính 1 dòng, CRLF, `~/`), bật tương thích `ssh-rsa` và `IdentitiesOnly=yes` trên OpenSSH mới.

---

## 🖼️ Ảnh mô tả giao diện

### 1. Quản lý SSH Hosts & Mở Terminal 1-Click (Termius Mode)

<p align="center">
  <img src="assets/screenshots/hosts-termius.png" alt="JumpServer SSH Hosts Termius Mode" width="100%">
</p>

### 2. Modal Chỉnh sửa kết nối — Phân tích lệnh & Jump qua 2 Server

<p align="center">
  <img src="assets/screenshots/modal-jump-editor.png" alt="JumpServer Connection Editor Modal" width="90%">
</p>

---

### 📋 Đầy đủ kịch bản hỗ trợ

| Kịch bản | Giao thức | Mô tả |
| :--- | :--- | :--- |
| **SSH Terminal trực tiếp** | `SSH Terminal` | Mở Terminal / iTerm2 / Warp / Ghostty vào server bằng Private Key hoặc Mật khẩu |
| **SSH Terminal qua 1–2 Jump Host** | `SSH Terminal (-J)` | Chuỗi `Local ➔ Jump 1 ➔ [Jump 2] ➔ Máy đích` với cấu hình key/mật khẩu riêng từng chặng |
| **Mở port DB qua SSH Tunnel** | `SSH Tunnel (-L / -J)` | Chuyển tiếp cổng `127.0.0.1:<local> ➔ <remote_host>:<remote_port>` cho MySQL, Postgres, Redis, MongoDB |
| **Mở port Kubernetes** | `kubectl port-forward` | Chuyển tiếp cổng tới `pod/...` hoặc `svc/...` theo `namespace`, `context`, `kubeconfig` |
| **Tự động phân tích lệnh** | `Auto-Parse` | Dán lệnh `ssh` hoặc `kubectl port-forward` bất kỳ để tự tách tham số vào form |

### 🛡️ Cam kết "Ba Không" & Bảo mật

- 🚫 **Không gửi dữ liệu lên Cloud** — 100% dữ liệu lưu cục bộ trên máy bạn.
- 🚫 **Không lưu plaintext trên ổ đĩa** — Mã hóa toàn bộ bằng **ChaCha20-Poly1305** (RFC 8439) + **macOS Keychain**.
- 🚫 **Không `unsafe`, không quảng cáo, không theo dõi** — Toàn bộ workspace bật `#![forbid(unsafe_code)]`, mã nguồn mở hoàn toàn.

---

## ⌨️ Sử dụng CLI (`jump-server-cli`)

```bash
# Liệt kê danh sách kết nối đã lưu
jump-server-cli list

# Phân tích thử lệnh SSH (1-hop, 2-hop) hoặc kubectl
jump-server-cli parse "ssh -i ./example-key -J jump1@203.0.113.10,jump2@198.51.100.20 app@10.0.1.30 -L 3307:127.0.0.1:3306 -N"
jump-server-cli parse "kubectl port-forward -n my-app-dev pod/postgres-0 5433:5432"

# Thêm nhanh một cấu hình mới từ lệnh có sẵn
jump-server-cli add --name "Staging DB" --env staging --cmd "kubectl port-forward -n my-app-dev pod/postgres-0 5433:5432"

# Mở phiên SSH Terminal trực tiếp hoặc chạy Port-Forwarding tunnel
jump-server-cli ssh "Demo Ubuntu VPS"
jump-server-cli run "Staging DB"
```

---

## 🏗️ Kiến trúc hệ thống & Phát triển

Cấu trúc Cargo Workspace thuần Rust (tham khảo kiến trúc module của `velox`):

```text
jump-server/
├── Cargo.toml                  # Workspace manifest (Rust edition 2024, resolver = 3)
├── AGENTS.md                   # Quy chuẩn kỹ thuật (#![forbid(unsafe_code)], zero-panic)
├── assets/                     # Biểu tượng AppIcon (.png / .icns / .rgba) & ảnh README
├── scripts/
│   ├── generate-icon.swift     # Sinh AppIcon Retina 1024x1024 bằng CoreGraphics
│   └── build-macos-installer.sh# Đóng gói JumpServer.app, .dmg & installer-macos-latest.zip
├── apps/
│   ├── jump-server/            # Ứng dụng Desktop Native (eframe/egui, vector icons)
│   └── jump-server-cli/        # Headless CLI quản lý & chạy tunnel / SSH
└── crates/
    ├── core/                   # Domain models, 2-hop SSH & kubectl parser/builder, JumpError
    ├── engine/                 # ChaCha20-Poly1305 Vault, CommandDispatcher (Undo/Redo), Tunnel & Terminal Launcher
    └── ui/                     # Headless UI View-Model, Modal Form & Text Snapshot Renderer
```

### Kiểm thử & Validation Gate

```bash
cargo check --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

---

## 📄 Giấy phép

Phát hành theo giấy phép kép **[MIT OR Apache-2.0](Cargo.toml)**.
