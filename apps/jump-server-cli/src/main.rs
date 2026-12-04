#![forbid(unsafe_code)]

//! `jump-server-cli`: Headless CLI companion for managing saved SSH / `kubectl port-forward`
//! connection profiles and running tunnels from the terminal.

use std::env;
use std::path::PathBuf;
use std::process::ExitCode;
use std::thread;
use std::time::Duration;

use jump_core::{ConnectionProfile, EnvironmentTag, parse_command_line};
use jump_engine::{
    CommandDispatcher, ConfigStore, DeleteConnectionCommand, EventBus, TunnelManager,
    UpsertConnectionCommand, run_ssh_terminal_foreground,
};

fn main() -> ExitCode {
    match run(env::args().skip(1).collect()) {
        Ok(out) => {
            if !out.is_empty() {
                print!("{out}");
            }
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("jump-server-cli error: {err}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: Vec<String>) -> Result<String, String> {
    let mut config_override: Option<PathBuf> = None;
    let mut rest: Vec<String> = Vec::new();

    let mut i = 0;
    while i < args.len() {
        if (args[i] == "--config" || args[i] == "-c") && i + 1 < args.len() {
            config_override = Some(PathBuf::from(&args[i + 1]));
            i += 2;
        } else {
            rest.push(args[i].clone());
            i += 1;
        }
    }

    let Some(subcmd) = rest.first().map(String::as_str) else {
        return Ok(help_text());
    };

    let store = match config_override {
        Some(path) => ConfigStore::new(path),
        None => ConfigStore::new(ConfigStore::default_path()),
    };

    match subcmd {
        "--help" | "-h" | "help" => Ok(help_text()),
        "list" | "ls" => cmd_list(&store),
        "parse" => cmd_parse(&rest[1..]),
        "add" => cmd_add(&store, &rest[1..]),
        "show" => cmd_show(&store, &rest[1..]),
        "remove" | "rm" => cmd_remove(&store, &rest[1..]),
        "export" => cmd_export(&store),
        "run" | "connect" | "ssh" => cmd_run(&store, &rest[1..]),
        other => Err(format!(
            "Lệnh không hợp lệ: '{other}'. Chạy `jump-server-cli --help` để xem hướng dẫn."
        )),
    }
}

fn help_text() -> String {
    "JumpServer CLI — Quản lý & mở port SSH Tunnel / kubectl port-forward\n\n\
     Cách dùng:\n\
       jump-server-cli [--config <file.json>] <command>\n\n\
     Các lệnh:\n\
       list                                   Liệt kê tất cả cấu hình kết nối đã lưu\n\
       show <id-hoac-ten>                     Xem chi tiết và lệnh thực thi\n\
       parse \"<lenh ssh hoac kubectl>\"        Phân tích thử lệnh SSH / kubectl thành cấu hình\n\
       add --name <ten> [--env <env>] --cmd \"<lenh>\"\n\
                                              Phân tích và lưu cấu hình kết nối mới\n\
       remove <id>                            Xoá cấu hình theo ID\n\
       run <id-hoac-ten>                      Mở tunnel hoặc phiên SSH terminal trực tiếp\n\
       ssh <id-hoac-ten>                      Mở phiên SSH terminal trực tiếp tới Host\n\
       export                                 Xuất toàn bộ cấu hình dạng JSON\n"
        .to_string()
}

fn cmd_list(store: &ConfigStore) -> Result<String, String> {
    let state = store.load_or_init_samples().map_err(|e| e.to_string())?;
    let mut out = format!(
        "Config: {} ({} kết nối)\n\n",
        store.path().display(),
        state.connections.len()
    );
    for conn in &state.connections {
        out.push_str(&format!(
            "[{}] {}  ({})  id={}\n    {}\n    $ {}\n\n",
            conn.service.short_badge(),
            conn.name,
            conn.environment.as_str(),
            conn.id,
            conn.subtitle(),
            conn.command_preview()
        ));
    }
    Ok(out)
}

fn cmd_parse(args: &[String]) -> Result<String, String> {
    if args.is_empty() {
        return Err("Cần truyền chuỗi lệnh cần phân tích, vd: jump-server-cli parse \"ssh ...\"".to_string());
    }
    let raw = args.join(" ");
    let parsed = parse_command_line(&raw).map_err(|e| e.to_string())?;
    let mut profile = ConnectionProfile::new_ssh_default("parsed-preview");
    parsed.apply_to_profile(&mut profile, true);

    let mut out = String::new();
    out.push_str(&format!("Tên gợi ý  : {}\n", profile.name));
    out.push_str(&format!("Giao thức  : {}\n", profile.protocol.display_name()));
    out.push_str(&format!("Dịch vụ    : {}\n", profile.service.display_name()));
    out.push_str(&format!("Môi trường : {}\n", profile.environment.as_str()));
    out.push_str(&format!("Tóm tắt    : {}\n", profile.subtitle()));
    out.push_str(&format!("Lệnh chuẩn : {}\n", profile.command_preview()));
    Ok(out)
}

fn cmd_add(store: &ConfigStore, args: &[String]) -> Result<String, String> {
    let mut name: Option<String> = None;
    let mut env_override: Option<EnvironmentTag> = None;
    let mut cmd_str: Option<String> = None;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--name" | "-n" => {
                let val = args
                    .get(i + 1)
                    .ok_or_else(|| "Thiếu giá trị sau --name".to_string())?;
                name = Some(val.clone());
                i += 2;
            }
            "--env" | "-e" => {
                let val = args
                    .get(i + 1)
                    .ok_or_else(|| "Thiếu giá trị sau --env".to_string())?;
                env_override = Some(parse_env_tag(val)?);
                i += 2;
            }
            "--cmd" => {
                let val = args
                    .get(i + 1)
                    .ok_or_else(|| "Thiếu giá trị sau --cmd".to_string())?;
                cmd_str = Some(val.clone());
                i += 2;
            }
            other => {
                return Err(format!("Tham số không hợp lệ cho add: '{other}'"));
            }
        }
    }

    let raw_cmd = cmd_str
        .ok_or_else(|| "Thiếu --cmd \"<lệnh ssh hoặc kubectl port-forward>\"".to_string())?;
    let parsed = parse_command_line(&raw_cmd).map_err(|e| e.to_string())?;

    let mut state = store.load_or_init_samples().map_err(|e| e.to_string())?;
    let final_name = name.unwrap_or_else(|| parsed.suggested_name.clone());
    let id = state.next_connection_id(&final_name);

    let mut profile = ConnectionProfile::new_ssh_default(&id);
    parsed.apply_to_profile(&mut profile, true);
    profile.name = final_name;
    if let Some(env_tag) = env_override {
        profile.environment = env_tag;
    }

    let mut dispatcher = CommandDispatcher::default();
    let mut bus = EventBus::default();
    dispatcher
        .dispatch_and_publish(
            &mut state,
            Box::new(UpsertConnectionCommand::new(profile.clone())),
            &mut bus,
        )
        .map_err(|e| e.to_string())?;
    store.save(&state).map_err(|e| e.to_string())?;

    Ok(format!(
        "Đã lưu kết nối '{}' (id={})\n$ {}\n",
        profile.name,
        profile.id,
        profile.command_preview()
    ))
}

fn cmd_show(store: &ConfigStore, args: &[String]) -> Result<String, String> {
    let query = args
        .first()
        .ok_or_else(|| "Cần truyền ID hoặc tên kết nối".to_string())?;
    let state = store.load_or_init_samples().map_err(|e| e.to_string())?;
    let conn = find_by_id_or_name(&state.connections, query)
        .ok_or_else(|| format!("Không tìm thấy kết nối '{query}'"))?;

    let json = serde_json::to_string_pretty(conn).map_err(|e| e.to_string())?;
    Ok(format!(
        "{}\n\n# Lệnh thực thi:\n{}\n",
        json,
        conn.command_preview()
    ))
}

fn cmd_remove(store: &ConfigStore, args: &[String]) -> Result<String, String> {
    let id = args
        .first()
        .ok_or_else(|| "Cần truyền ID kết nối cần xoá".to_string())?;
    let mut state = store.load_or_init_samples().map_err(|e| e.to_string())?;
    let mut dispatcher = CommandDispatcher::default();
    let mut bus = EventBus::default();
    dispatcher
        .dispatch_and_publish(
            &mut state,
            Box::new(DeleteConnectionCommand::new(id)),
            &mut bus,
        )
        .map_err(|e| e.to_string())?;
    store.save(&state).map_err(|e| e.to_string())?;
    Ok(format!("Đã xoá kết nối '{id}'.\n"))
}

fn cmd_export(store: &ConfigStore) -> Result<String, String> {
    let state = store.load_or_init_samples().map_err(|e| e.to_string())?;
    let json = ConfigStore::export_pretty_json(&state).map_err(|e| e.to_string())?;
    Ok(format!("{json}\n"))
}

fn cmd_run(store: &ConfigStore, args: &[String]) -> Result<String, String> {
    let query = args
        .first()
        .ok_or_else(|| "Cần truyền ID hoặc tên kết nối cần mở port".to_string())?;
    let state = store.load_or_init_samples().map_err(|e| e.to_string())?;
    let conn = find_by_id_or_name(&state.connections, query)
        .cloned()
        .ok_or_else(|| format!("Không tìm thấy kết nối '{query}'"))?;

    if conn.protocol.is_terminal() {
        run_ssh_terminal_foreground(&conn).map_err(|e| e.to_string())?;
        return Ok(String::new());
    }

    let mut manager = TunnelManager::new();
    let snap = manager.start_tunnel(&conn).map_err(|e| e.to_string())?;
    println!(
        "Đang chạy tunnel '{}' (local 127.0.0.1:{} -> {})",
        conn.name, snap.local_port, snap.remote_endpoint
    );
    println!("$ {}", snap.command_preview);

    let mut printed = 0usize;
    loop {
        manager.poll_statuses();
        let logs = manager.logs(&conn.id);
        for line in logs.iter().skip(printed) {
            println!("{line}");
        }
        printed = logs.len();

        if !manager.status(&conn.id).is_active() {
            break;
        }
        thread::sleep(Duration::from_millis(250));
    }

    Ok(String::new())
}

fn find_by_id_or_name<'a>(
    connections: &'a [ConnectionProfile],
    query: &str,
) -> Option<&'a ConnectionProfile> {
    connections
        .iter()
        .find(|c| c.id == query || c.name.eq_ignore_ascii_case(query))
}

fn parse_env_tag(raw: &str) -> Result<EnvironmentTag, String> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "local" => Ok(EnvironmentTag::Local),
        "dev" | "development" => Ok(EnvironmentTag::Development),
        "stag" | "staging" => Ok(EnvironmentTag::Staging),
        "prod" | "production" => Ok(EnvironmentTag::Production),
        other => Err(format!(
            "Môi trường không hợp lệ '{other}'. Dùng: local | development | staging | production"
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_parse_handles_ssh_and_kubectl() {
        let out_ssh = run(vec![
            "parse".to_string(),
            "ssh -i ./example-key -J jump_user@203.0.113.10 app_user@10.0.1.20 -L 3307:127.0.0.1:3306 -N".to_string(),
        ])
        .expect("parse ssh");
        assert!(out_ssh.contains("3307:127.0.0.1:3306"));

        let out_k8s = run(vec![
            "parse".to_string(),
            "kubectl port-forward -n my-app-dev pod/postgres-0 5433:5432".to_string(),
        ])
        .expect("parse k8s");
        assert!(out_k8s.contains("my-app-dev"));
        assert!(out_k8s.contains("5433:5432"));
    }
}
