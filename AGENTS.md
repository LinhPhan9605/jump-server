# JumpServer: Engineering Guidelines & Golden Rules

Bộ quy tắc kỹ thuật chuẩn hóa cho toàn bộ workspace Rust `jump-server/` (tham chiếu trực tiếp kiến trúc workspace của `velox/`).

---

## 1. Golden Rules (Luật Vàng)

### Never Crash (Tuyệt đối không để ứng dụng sụp đổ)
- **Non-test code never panics:** Cấm sử dụng `unwrap()`, `expect()`, `panic!`, `unimplemented!`, `todo!` trong toàn bộ production code (chỉ được phép trong `#[cfg(test)]`).
- Mọi lỗi phải được trả về qua `Result<T, JumpError>` và lan truyền an toàn bằng `?`.
- Chuỗi lệnh SSH / `kubectl` người dùng dán vào, file cấu hình JSON, và output stdout/stderr của tiến trình con luôn được coi là không tin cậy: validate port, kiểm tra bounds, giới hạn kích thước log buffer và không bao giờ panic.

### No Unsafe
- Toàn bộ crate và app trong workspace kích hoạt `#![forbid(unsafe_code)]`.

### Everything is a Command
- Mọi hành vi thay đổi danh sách kết nối / nhóm (`UpsertConnection`, `DeleteConnection`, `DuplicateConnection`, `CreateGroup`, `DeleteGroup`) đều là một `Command` đi qua `CommandDispatcher` có hỗ trợ Undo/Redo và phát sự kiện qua `EventBus` để dùng chung giữa Desktop GUI và CLI.

### Clean Separation & Offline Testability
- Tách bạch `jump-core` (models + parser + command builder), `jump-engine` (Command Bus + JSON store + process tunnel manager), `jump-ui` (view-model & headless snapshot) và `apps/` (Native GUI `eframe/egui` + CLI).
- Toàn bộ unit test và headless UI test chạy nhanh, hoàn toàn offline.

---

## 2. Workspace Layout

```text
jump-server/
├── Cargo.toml                  # Workspace manifest (Rust edition 2024, resolver = 3)
├── AGENTS.md                   # Luật vàng kỹ thuật Rust
├── README.md                   # Hướng dẫn build và sử dụng
├── apps/
│   ├── jump-server/            # Native Desktop GUI (eframe/egui, phong cách TablePlus)
│   └── jump-server-cli/        # Headless CLI quản lý cấu hình & chạy tunnel
└── crates/
    ├── core/                   # Domain models, SSH & kubectl parser/builder, JumpError, Events
    ├── engine/                 # CommandDispatcher (Undo/Redo), EventBus, ConfigStore, TunnelManager
    └── ui/                     # Headless UI State, Modal Editor Form, Filtering & Snapshot Renderer
```
