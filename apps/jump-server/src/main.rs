#![forbid(unsafe_code)]

//! `jump-server`: Native Desktop Port-Forwarding & Tunnel Manager (`eframe`/`egui`),
//! styled after TablePlus with SSH Jump Host (-J/-L) and `kubectl port-forward` support.

mod font;
mod gui;
mod i18n;
mod icons;
mod modal;
mod theme;

use std::env;
use std::path::PathBuf;
use std::process::ExitCode;

use jump_ui::JumpAppShell;

fn main() -> ExitCode {
    match run(env::args().skip(1).collect()) {
        Ok(output) => {
            if !output.is_empty() {
                print!("{output}");
            }
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("jump-server error: {err}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: Vec<String>) -> Result<String, String> {
    let mut config_path: Option<PathBuf> = None;
    let mut headless = false;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--config" | "-c" => {
                if let Some(val) = args.get(i + 1) {
                    config_path = Some(PathBuf::from(val));
                    i += 2;
                    continue;
                }
                return Err("Thiếu đường dẫn sau cờ --config".to_string());
            }
            "--headless" => {
                headless = true;
                i += 1;
            }
            "--help" | "-h" => {
                return Ok(
                    "JumpServer — Quản lý cấu hình kết nối mở port (SSH Tunnel & kubectl port-forward)\n\
                     Cách dùng: jump-server [--config <file.json>] [--headless]\n"
                        .to_string(),
                );
            }
            other => {
                return Err(format!("Tham số không hợp lệ: '{other}'"));
            }
        }
    }

    let shell = match config_path {
        Some(path) => JumpAppShell::open(path).map_err(|e| e.to_string())?,
        None => JumpAppShell::open_default().map_err(|e| e.to_string())?,
    };

    if headless {
        Ok(shell.render_text_frame())
    } else {
        gui::launch_native_window(shell)?;
        Ok(String::new())
    }
}
