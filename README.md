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
  <strong>SSH Terminal, Multi-Hop Jump Host &amp; Port Forwarding Manager written in pure Rust.</strong><br>
  Zero setup. Locally encrypted. 100% offline.
</p>

<p align="center">
  <img src="assets/screenshots/hero-port-forwarding.png" alt="JumpServer Port Forwarding Overview" width="100%">
</p>

---

## 📥 Download & Installation

### 🍎 macOS (1-line installer — bypasses Gatekeeper warning)

```bash
curl -fsSL https://raw.githubusercontent.com/LinhPhan9605/jump-server/main/scripts/install.sh | bash
```

### 🐧 Ubuntu / Linux (1-line installer)

```bash
curl -fsSL https://raw.githubusercontent.com/LinhPhan9605/jump-server/main/scripts/install-ubuntu.sh | bash
```

*(Or install the `.deb` package directly: `sudo apt install ./jump-server-ubuntu-amd64.deb`)*

### 🪟 Windows 10 / 11

Download **`installer-windows-latest.zip`** below, extract it, and either:
- Run **`Install-JumpServer.ps1`** (*right-click ➔ Run with PowerShell*) to create Desktop / Start Menu shortcuts and add `jump-server-cli` to your `PATH`, **or**
- Double-click **`jump-server.exe`** directly to run in Portable mode.

### 📦 Direct Downloads ([GitHub Releases](https://github.com/LinhPhan9605/jump-server/releases/latest))

| Operating System | Package | Notes |
| :--- | :--- | :--- |
| **macOS** | **[`installer-macos-latest.zip`](https://github.com/LinhPhan9605/jump-server/releases/latest/download/installer-macos-latest.zip)** · **[`JumpServer.dmg`](https://github.com/LinhPhan9605/jump-server/releases/latest/download/JumpServer.dmg)** | Extract and run `Install JumpServer.command`, or drag-and-drop from `.dmg` |
| **Ubuntu / Linux** | **[`jump-server-ubuntu-amd64.deb`](https://github.com/LinhPhan9605/jump-server/releases/latest/download/jump-server-ubuntu-amd64.deb)** · **[`installer-ubuntu-latest.tar.gz`](https://github.com/LinhPhan9605/jump-server/releases/latest/download/installer-ubuntu-latest.tar.gz)** | Install `.deb` or extract and run `./install.sh` |
| **Windows 10/11** | **[`installer-windows-latest.zip`](https://github.com/LinhPhan9605/jump-server/releases/latest/download/installer-windows-latest.zip)** | Extract and run `Install-JumpServer.ps1` or `jump-server.exe` |

<details>
<summary><b>⚠️ First-launch note on macOS (Gatekeeper / Quarantine)</b></summary>

Because community releases are ad-hoc signed (not notarized with an Apple Developer ID), macOS may show a warning on first launch:
1. If you use **`Install JumpServer.command`**, the script automatically removes the quarantine attribute for you.
2. If you drag-and-drop from the `.dmg`, run this single command in Terminal and launch the app again:
   ```bash
   xattr -dr com.apple.quarantine /Applications/JumpServer.app
   ```

</details>

### 📦 Build the macOS Installer from Source

Requires **Rust >= 1.88** (Edition 2024):

```bash
./scripts/build-macos-installer.sh
```

The script compiles a `--release` build, generates Retina icons (`AppIcon.icns`), ad-hoc signs the app bundle, and outputs:
- `dist/JumpServer.app`
- `dist/installer-macos-latest.zip`
- `dist/JumpServer.dmg`

### ⚡ Quick Run with Cargo (Development)

```bash
# Launch the Desktop GUI
cargo run -p jump-server

# Or use the headless CLI directly in your terminal
cargo run -p jump-server-cli -- list
```

---

## ✨ Features

### 🔥 Highlights

- 🖥️ **Unified Termius-Style Workspace (Hosts, Port Forwarding & Active Tunnels)** — Manage SSH servers, port-forwarding tunnels, and running sessions in a consistent 2–3 column card grid with a right-hand **Details Inspector**, **Quick Connect** (`ssh user@host`), and 1-click / double-click launch into **macOS Terminal / iTerm2 / Warp / Ghostty**.
- 🌐 **Bilingual UI (Vietnamese / English)** — Switch seamlessly between **Tiếng Việt** and **English** directly from the sidebar, persisted automatically in your encrypted vault.
- 🔀 **1-Hop & 2-Hop Jump Hosts (`Local ➔ Jump 1 ➔ Jump 2 ➔ Target`)** — Automatically generates per-hop temporary `ssh -F` configs so each hop can use its own Private Key or password, with a **"Pick from saved Hosts..."** dropdown to reuse existing server profiles.
- 🔌 **SSH & Kubernetes Port Forwarding** — Start and stop **SSH Tunnels (`-L`/`-J`)** and **`kubectl port-forward`** sessions (auto-discovers `kubectl` on macOS/Ubuntu/Windows, supports **Auto-Reconnect** when pods restart or drop), checks port conflicts, supports ephemeral port allocation (`Local Port = 0`), and streams live stdout/stderr logs with PID in the bottom drawer.
- 🔄 **Built-In Auto-Update** — Checks GitHub Releases in the background on startup, downloads the latest installer, verifies its **SHA-256** checksum, and installs & relaunches in 1 click.
- 🪄 **Paste-to-Parse Auto-Fill** — Paste any `ssh ...` or `kubectl port-forward ...` command and click **Parse Command** to populate the entire connection form automatically.
- 🔐 **AEAD ChaCha20-Poly1305 Encrypted Vault** — All hosts, usernames, passwords, and settings are encrypted with **RFC 8439** before writing to `~/.config/jump-server/connections.json` (`0600` permissions), with the 256-bit master key stored securely in **macOS Keychain**.
- 🔑 **Multi-Hop Password Auth Without `sshpass`** — Built-in `SSH_ASKPASS` helper, automatic Private Key normalization (fixes single-line keys, CRLF, `~/`), and modern OpenSSH compatibility (`ssh-rsa`, `IdentitiesOnly=yes`).

---

## 🖼️ Screenshots

### 1. SSH Hosts & 1-Click Terminal Launch (Termius Mode)

<p align="center">
  <img src="assets/screenshots/hosts-termius.png" alt="JumpServer SSH Hosts Termius Mode" width="100%">
</p>

### 2. Connection Editor Modal — Command Auto-Parse & 2-Hop Jump Chain

<p align="center">
  <img src="assets/screenshots/modal-jump-editor.png" alt="JumpServer Connection Editor Modal" width="90%">
</p>

---

### 📋 Supported Workflows

| Scenario | Protocol | Description |
| :--- | :--- | :--- |
| **Direct SSH Terminal** | `SSH Terminal` | Open Terminal / iTerm2 / Warp / Ghostty to a server using a Private Key or Password |
| **SSH Terminal via 1–2 Jump Hosts** | `SSH Terminal (-J)` | Traverse `Local ➔ Jump 1 ➔ [Jump 2] ➔ Target` with independent keys/passwords per hop |
| **Database Tunnel via SSH** | `SSH Tunnel (-L / -J)` | Forward `127.0.0.1:<local> ➔ <remote_host>:<remote_port>` for MySQL, Postgres, Redis, MongoDB |
| **Kubernetes Port-Forward** | `kubectl port-forward` | Forward local ports to `pod/...` or `svc/...` with custom `namespace`, `context`, and `kubeconfig` |
| **Auto-Parse CLI Commands** | `Auto-Parse` | Paste any `ssh` or `kubectl port-forward` command to extract all parameters into the editor form |

### 🛡️ Privacy & Security Guarantees

- 🚫 **Zero Cloud Sync** — 100% of your data stays locally on your machine.
- 🚫 **No Plaintext on Disk** — Everything is encrypted with **ChaCha20-Poly1305** (RFC 8439) + **macOS Keychain**.
- 🚫 **No `unsafe`, No Ads, No Telemetry** — Every crate in the workspace enforces `#![forbid(unsafe_code)]` and is fully open source.

---

## ⌨️ CLI Usage (`jump-server-cli`)

```bash
# List saved connection profiles
jump-server-cli list

# Test parsing SSH (1-hop, 2-hop) or kubectl commands
jump-server-cli parse "ssh -i ./example-key -J jump1@203.0.113.10,jump2@198.51.100.20 app@10.0.1.30 -L 3307:127.0.0.1:3306 -N"
jump-server-cli parse "kubectl port-forward -n my-app-dev pod/postgres-0 5433:5432"

# Quickly add a new connection profile from an existing command
jump-server-cli add --name "Staging DB" --env staging --cmd "kubectl port-forward -n my-app-dev pod/postgres-0 5433:5432"

# Launch an interactive SSH Terminal session or start a Port-Forwarding tunnel
jump-server-cli ssh "Demo Ubuntu VPS"
jump-server-cli run "Staging DB"
```

---

## 🏗️ Architecture & Development

Pure Rust Cargo Workspace architecture (modeled after `velox`):

```text
jump-server/
├── Cargo.toml                  # Workspace manifest (Rust edition 2024, resolver = 3)
├── AGENTS.md                   # Engineering rules (#![forbid(unsafe_code)], zero-panic)
├── assets/                     # AppIcon assets (.png / .icns / .rgba) & README screenshots
├── scripts/
│   ├── generate-icon.swift     # Generates 1024x1024 Retina AppIcon via CoreGraphics
│   └── build-macos-installer.sh# Packages JumpServer.app, .dmg & installer-macos-latest.zip
├── apps/
│   ├── jump-server/            # Native Desktop GUI (eframe/egui, vector icons, VI/EN i18n)
│   └── jump-server-cli/        # Headless CLI for managing & running tunnels / SSH
└── crates/
    ├── core/                   # Domain models, 2-hop SSH & kubectl parser/builder, JumpError
    ├── engine/                 # ChaCha20-Poly1305 Vault, CommandDispatcher (Undo/Redo), Tunnel & Terminal Launcher
    └── ui/                     # Headless UI View-Model, Modal Form & Text Snapshot Renderer
```

### Testing & Validation Gate

```bash
cargo check --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

---

## 📄 License

Dual-licensed under **[MIT OR Apache-2.0](Cargo.toml)**.
