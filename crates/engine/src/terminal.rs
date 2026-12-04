//! Launches interactive SSH terminal sessions (Termius-style) on macOS, Ubuntu/Linux, and Windows,
//! using a per-hop temporary OpenSSH config (`ssh -F`) so Jump Host 1, Jump Host 2, and Target each
//! receive their exact `IdentityFile`, `IdentitiesOnly`, legacy RSA compatibility, and `ConnectTimeout`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command as ProcessCommand;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use jump_core::{ConnectionProfile, ConnectionProtocol, CoreResult, JumpError, JumpHostConfig};

#[cfg(target_os = "macos")]
use jump_core::TerminalApp;

#[cfg(unix)]
use crate::tunnel::create_unix_askpass_script;

static LAUNCHER_COUNTER: AtomicU64 = AtomicU64::new(1);

/// Expands a leading `~/` or `~\` to `$HOME` (Unix) or `%USERPROFILE%` (Windows).
pub fn expand_tilde(path: &str) -> String {
    let trimmed = path.trim();
    if let Some(rest) = trimmed
        .strip_prefix("~/")
        .or_else(|| trimmed.strip_prefix("~\\"))
    {
        let home = std::env::var("HOME")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .or_else(|| {
                std::env::var("USERPROFILE")
                    .ok()
                    .filter(|s| !s.trim().is_empty())
            });
        if let Some(h) = home {
            return PathBuf::from(h).join(rest).to_string_lossy().into_owned();
        }
    }
    trimmed.to_string()
}

/// Validates an SSH private key path, checks against accidental `.pub` selection,
/// reformats single-line PEM/OpenSSH copies, and ensures safe `0600` permissions on Unix.
pub fn prepare_ssh_private_key(
    raw_path: &str,
    working_dir: Option<&str>,
) -> CoreResult<(String, Option<PathBuf>)> {
    let expanded = expand_tilde(raw_path);
    if expanded.is_empty() {
        return Ok((String::new(), None));
    }
    if expanded.ends_with(".pub") {
        return Err(JumpError::InvalidInput(format!(
            "Đang chọn Public Key (.pub): '{expanded}'. Vui lòng chọn file Private Key (không có đuôi .pub)"
        )));
    }

    let resolved = if Path::new(&expanded).is_absolute() {
        PathBuf::from(&expanded)
    } else if let Some(wd) = working_dir.filter(|s| !s.trim().is_empty()) {
        PathBuf::from(expand_tilde(wd)).join(&expanded)
    } else {
        PathBuf::from(&expanded)
    };

    if !resolved.exists() {
        return Err(JumpError::NotFound(format!(
            "file Private Key '{}'",
            resolved.display()
        )));
    }

    let bytes = fs::read(&resolved).map_err(|e| {
        JumpError::IoError(format!(
            "không thể đọc Private Key '{}': {e}",
            resolved.display()
        ))
    })?;

    if bytes.is_empty() {
        return Err(JumpError::InvalidInput(format!(
            "File Private Key '{}' đang rỗng (0 bytes). Hãy kiểm tra lại nội dung key.",
            resolved.display()
        )));
    }

    let content = String::from_utf8_lossy(&bytes);
    let trimmed_content = content.trim();
    if trimmed_content.starts_with("ssh-rsa ")
        || trimmed_content.starts_with("ssh-ed25519 ")
        || trimmed_content.starts_with("ecdsa-sha2-")
    {
        return Err(JumpError::InvalidInput(format!(
            "Nội dung file '{}' là Public Key, không phải Private Key (phải bắt đầu bằng -----BEGIN ... PRIVATE KEY-----).",
            resolved.display()
        )));
    }
    if trimmed_content.starts_with("PuTTY-User-Key-File-") {
        return Err(JumpError::InvalidInput(format!(
            "File '{}' đang ở định dạng PuTTY (.ppk). Hãy chuyển sang OpenSSH trước.",
            resolved.display()
        )));
    }

    let reformatted = normalize_pem_private_key(trimmed_content)?;

    #[cfg(unix)]
    let too_open = {
        use std::os::unix::fs::PermissionsExt;
        fs::metadata(&resolved)
            .map(|m| (m.permissions().mode() & 0o077) != 0)
            .unwrap_or(false)
    };
    #[cfg(not(unix))]
    let too_open = false;

    let needs_temp = reformatted.as_bytes() != bytes.as_slice() || too_open;

    if needs_temp {
        let seq = LAUNCHER_COUNTER.fetch_add(1, Ordering::Relaxed);
        let pid = std::process::id();
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let temp_key = std::env::temp_dir().join(format!("jump-server-key-{pid}-{seq}-{nanos}"));
        fs::write(&temp_key, reformatted.as_bytes()).map_err(|e| {
            JumpError::IoError(format!("không thể chuẩn hóa Private Key tạm: {e}"))
        })?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&temp_key, fs::Permissions::from_mode(0o600)).map_err(|e| {
                let _ = fs::remove_file(&temp_key);
                JumpError::IoError(format!("không thể đặt quyền 0600 cho Private Key tạm: {e}"))
            })?;
        }
        return Ok((temp_key.to_string_lossy().into_owned(), Some(temp_key)));
    }

    Ok((resolved.to_string_lossy().into_owned(), None))
}

/// Validates and normalizes an OpenSSH/PEM private key (fixes single-line clipboard copies and CRLF).
pub fn normalize_pem_private_key(raw: &str) -> CoreResult<String> {
    let cleaned = raw.replace("\r\n", "\n").replace('\r', "\n");
    let trimmed = cleaned.trim();

    let Some(begin_pos) = trimmed.find("-----BEGIN ") else {
        return Err(JumpError::InvalidInput(
            "File Private Key sai định dạng (không thấy dòng '-----BEGIN ... PRIVATE KEY-----'). Hãy kiểm tra lại nội dung file key!"
                .to_string(),
        ));
    };
    let after_begin = &trimmed[begin_pos..];
    let Some(begin_end_rel) = after_begin[11..].find("-----") else {
        return Err(JumpError::InvalidInput(
            "Dòng tiêu đề -----BEGIN của Private Key bị cắt cụt".to_string(),
        ));
    };
    let header_len = 11 + begin_end_rel + 5;
    let header = &after_begin[..header_len];
    if !header.contains("PRIVATE KEY") {
        return Err(JumpError::InvalidInput(format!(
            "Tiêu đề '{header}' không phải là Private Key"
        )));
    }

    let rest = &after_begin[header_len..];
    let Some(end_pos) = rest.find("-----END ") else {
        return Err(JumpError::InvalidInput(
            "File Private Key thiếu dòng kết thúc '-----END ... PRIVATE KEY-----' (có thể bị copy thiếu phần cuối)."
                .to_string(),
        ));
    };
    let body_raw = &rest[..end_pos];
    let after_end = &rest[end_pos..];
    let Some(end_close_rel) = after_end[9..].find("-----") else {
        return Err(JumpError::InvalidInput(
            "Dòng kết thúc -----END của Private Key bị cắt cụt".to_string(),
        ));
    };
    let footer = &after_end[..9 + end_close_rel + 5];

    if body_raw.contains("Proc-Type:") || body_raw.contains("DEK-Info:") {
        let mut out = format!("{header}\n{}\n{footer}\n", body_raw.trim());
        out = out.replace("\r\n", "\n");
        return Ok(out);
    }

    let b64: String = body_raw
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    if b64.is_empty() {
        return Err(JumpError::InvalidInput(
            "Phần nội dung mã hóa của Private Key đang trống".to_string(),
        ));
    }

    let mut out = String::with_capacity(header.len() + b64.len() + footer.len() + 64);
    out.push_str(header);
    out.push('\n');
    for chunk in b64.as_bytes().chunks(70) {
        if let Ok(s) = std::str::from_utf8(chunk) {
            out.push_str(s);
            out.push('\n');
        }
    }
    out.push_str(footer);
    out.push('\n');
    Ok(out)
}

/// Generates a temporary OpenSSH `-F` config file defining each hop (`jump_hop_1`,
/// `jump_hop_2`, `jump_target`) with its own `IdentityFile`, `IdentitiesOnly`, `ProxyJump`,
/// `ConnectTimeout`, and legacy RSA compatibility. Cross-platform (macOS, Linux, Windows).
#[allow(clippy::too_many_arguments)]
pub fn write_per_hop_ssh_config(
    jump_hops: &[&JumpHostConfig],
    target_host: &str,
    target_port: u16,
    target_username: &str,
    target_key_raw: &str,
    working_dir: Option<&str>,
    include_password_prompt_limit: bool,
) -> CoreResult<(PathBuf, Vec<PathBuf>)> {
    let mut temp_keys: Vec<PathBuf> = Vec::new();
    let mut cfg = String::new();

    let (target_key_eff, target_temp) = prepare_ssh_private_key(target_key_raw, working_dir)?;
    if let Some(tk) = target_temp {
        temp_keys.push(tk);
    }

    let mut prev_alias: Option<String> = None;

    for (idx, hop) in jump_hops.iter().enumerate() {
        let alias = format!("jump_hop_{}", idx + 1);
        let raw_hop_key = if !hop.private_key_path.trim().is_empty() {
            hop.private_key_path.trim()
        } else if hop.password.is_empty() && !target_key_raw.trim().is_empty() {
            target_key_raw.trim()
        } else {
            ""
        };

        let hop_key_eff = if raw_hop_key == target_key_raw.trim() && !target_key_eff.is_empty() {
            target_key_eff.clone()
        } else if !raw_hop_key.is_empty() {
            match prepare_ssh_private_key(raw_hop_key, working_dir) {
                Ok((eff, tk)) => {
                    if let Some(t) = tk {
                        temp_keys.push(t);
                    }
                    eff
                }
                Err(err) => {
                    for f in &temp_keys {
                        let _ = fs::remove_file(f);
                    }
                    return Err(err);
                }
            }
        } else {
            String::new()
        };

        append_ssh_host_block(
            &mut cfg,
            &alias,
            hop.host.trim(),
            hop.port,
            hop.username.trim(),
            &hop_key_eff,
            prev_alias.as_deref(),
            include_password_prompt_limit && !hop.password.is_empty(),
        );
        prev_alias = Some(alias);
    }

    append_ssh_host_block(
        &mut cfg,
        "jump_target",
        target_host.trim(),
        target_port,
        target_username.trim(),
        &target_key_eff,
        prev_alias.as_deref(),
        include_password_prompt_limit,
    );

    let seq = LAUNCHER_COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let cfg_path = std::env::temp_dir().join(format!("jump-server-sshcfg-{pid}-{seq}-{nanos}"));

    fs::write(&cfg_path, cfg.as_bytes()).map_err(|e| {
        for f in &temp_keys {
            let _ = fs::remove_file(f);
        }
        JumpError::IoError(format!("không thể ghi file ssh config tạm: {e}"))
    })?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&cfg_path, fs::Permissions::from_mode(0o600)).map_err(|e| {
            let _ = fs::remove_file(&cfg_path);
            for f in &temp_keys {
                let _ = fs::remove_file(f);
            }
            JumpError::IoError(format!("không thể đặt quyền 0600 cho ssh config tạm: {e}"))
        })?;
    }

    Ok((cfg_path, temp_keys))
}

#[allow(clippy::too_many_arguments)]
fn append_ssh_host_block(
    out: &mut String,
    alias: &str,
    host: &str,
    port: u16,
    user: &str,
    identity_file: &str,
    proxy_jump: Option<&str>,
    limit_password_prompts: bool,
) {
    out.push_str(&format!("Host {alias}\n"));
    out.push_str(&format!("    HostName {host}\n"));
    out.push_str(&format!("    Port {port}\n"));
    if !user.is_empty() {
        out.push_str(&format!("    User {user}\n"));
    }
    if let Some(pj) = proxy_jump {
        out.push_str(&format!("    ProxyJump {pj}\n"));
    }
    if !identity_file.is_empty() {
        out.push_str(&format!(
            "    IdentityFile \"{}\"\n",
            identity_file.replace('"', "\\\"")
        ));
        out.push_str("    IdentitiesOnly yes\n");
    }
    out.push_str("    StrictHostKeyChecking accept-new\n");
    out.push_str("    PubkeyAcceptedAlgorithms +ssh-rsa\n");
    out.push_str("    HostKeyAlgorithms +ssh-rsa\n");
    out.push_str("    ConnectTimeout 15\n");
    out.push_str("    ServerAliveInterval 30\n");
    out.push_str("    ServerAliveCountMax 3\n");
    if limit_password_prompts {
        out.push_str("    NumberOfPasswordPrompts 1\n");
    }
    out.push('\n');
}

/// Launches an interactive SSH session in the configured native terminal emulator.
pub fn launch_ssh_terminal(profile: &ConnectionProfile) -> CoreResult<String> {
    if profile.protocol != ConnectionProtocol::SshTerminal {
        return Err(JumpError::InvalidInput(
            "Chỉ hỗ trợ mở Terminal trực tiếp cho kết nối loại SSH Terminal".to_string(),
        ));
    }
    profile.validate()?;
    let spec = profile.build_command_spec(None)?;

    #[cfg(unix)]
    {
        let script_path = build_unix_terminal_launcher_script(profile, &spec.args)?;
        open_in_unix_terminal(&script_path, profile)?;
        Ok(format!(
            "Đã mở {} tới {} ({})",
            profile.terminal.terminal_app.display_name(),
            profile.name,
            spec.remote_endpoint
        ))
    }

    #[cfg(target_os = "windows")]
    {
        let script_path = build_windows_terminal_launcher_script(profile)?;
        open_in_windows_terminal(&script_path, &profile.name)?;
        Ok(format!(
            "Đã mở Windows Terminal tới {} ({})",
            profile.name, spec.remote_endpoint
        ))
    }
}

/// Runs an interactive SSH session attached directly to the current CLI terminal.
pub fn run_ssh_terminal_foreground(profile: &ConnectionProfile) -> CoreResult<()> {
    if profile.protocol != ConnectionProtocol::SshTerminal {
        return Err(JumpError::InvalidInput(
            "Kết nối này không phải SSH Terminal".to_string(),
        ));
    }
    profile.validate()?;
    let spec = profile.build_command_spec(None)?;

    #[cfg(unix)]
    {
        let script_path = build_unix_terminal_launcher_script(profile, &spec.args)?;
        let status = ProcessCommand::new("/bin/sh")
            .arg(&script_path)
            .status()
            .map_err(|e| JumpError::ProcessError(format!("Không thể chạy SSH terminal: {e}")))?;
        let _ = fs::remove_file(&script_path);
        if !status.success() {
            return Err(JumpError::ProcessError(format!(
                "Phiên SSH kết thúc với mã: {status}"
            )));
        }
        Ok(())
    }

    #[cfg(target_os = "windows")]
    {
        let _ = spec;
        let script_path = build_windows_terminal_launcher_script(profile)?;
        let status = ProcessCommand::new("cmd.exe")
            .args(["/C"])
            .arg(&script_path)
            .status()
            .map_err(|e| JumpError::ProcessError(format!("Không thể chạy SSH terminal: {e}")))?;
        let _ = fs::remove_file(&script_path);
        if !status.success() {
            return Err(JumpError::ProcessError(format!(
                "Phiên SSH kết thúc với mã: {status}"
            )));
        }
        Ok(())
    }
}

/// Creates a `.cmd` SSH_ASKPASS helper on Windows (reads passwords strictly from env vars).
#[cfg(target_os = "windows")]
pub fn create_windows_askpass_script() -> CoreResult<PathBuf> {
    let seq = LAUNCHER_COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let path = std::env::temp_dir().join(format!("jump-server-askpass-{pid}-{seq}-{nanos}.cmd"));

    let script = "@echo off\r\n\
setlocal EnableDelayedExpansion\r\n\
set \"PROMPT=%~1\"\r\n\
if defined JUMP_SSH_JUMP2_HOST if defined JUMP_SSH_PASS_JUMP2 (\r\n\
  echo !PROMPT! | findstr /I /C:\"%JUMP_SSH_JUMP2_HOST%\" >nul && (echo !JUMP_SSH_PASS_JUMP2! & exit /b 0)\r\n\
)\r\n\
if defined JUMP_SSH_JUMP_HOST if defined JUMP_SSH_PASS_JUMP (\r\n\
  echo !PROMPT! | findstr /I /C:\"%JUMP_SSH_JUMP_HOST%\" >nul && (echo !JUMP_SSH_PASS_JUMP! & exit /b 0)\r\n\
)\r\n\
if defined JUMP_SSH_PASS_TARGET (echo !JUMP_SSH_PASS_TARGET! & exit /b 0)\r\n\
if defined JUMP_SSH_PASS_JUMP2 (echo !JUMP_SSH_PASS_JUMP2! & exit /b 0)\r\n\
if defined JUMP_SSH_PASS_JUMP (echo !JUMP_SSH_PASS_JUMP! & exit /b 0)\r\n\
exit /b 1\r\n";

    fs::write(&path, script.as_bytes()).map_err(|e| {
        JumpError::IoError(format!(
            "không thể tạo SSH_ASKPASS helper {}: {e}",
            path.display()
        ))
    })?;
    Ok(path)
}

#[cfg(target_os = "windows")]
pub fn build_windows_terminal_launcher_script(profile: &ConnectionProfile) -> CoreResult<PathBuf> {
    let seq = LAUNCHER_COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let launcher_path =
        std::env::temp_dir().join(format!("jump-server-term-{pid}-{seq}-{nanos}.cmd"));

    let term = &profile.terminal;
    let working_dir_opt = if term.working_dir.trim().is_empty() {
        None
    } else {
        Some(term.working_dir.trim())
    };

    let jump_pw = if term.jump_host.enabled {
        term.jump_host.password.as_str()
    } else {
        ""
    };
    let jump2_pw = if term.jump_host.enabled && term.jump_host_2.enabled {
        term.jump_host_2.password.as_str()
    } else {
        ""
    };
    let target_pw = term.effective_password();
    let needs_askpass = !jump_pw.is_empty() || !jump2_pw.is_empty() || !target_pw.is_empty();

    let hops = term.active_jump_hops();
    let (ssh_cfg_path, temp_keys) = write_per_hop_ssh_config(
        &hops,
        &term.host,
        term.port,
        &term.username,
        &term.private_key_path,
        working_dir_opt,
        needs_askpass,
    )?;

    let mut temp_files: Vec<PathBuf> = vec![ssh_cfg_path.clone()];
    temp_files.extend(temp_keys);

    let askpass_path = if needs_askpass {
        let ap = create_windows_askpass_script()?;
        temp_files.push(ap.clone());
        Some(ap)
    } else {
        None
    };

    let mut script = String::new();
    script.push_str("@echo off\r\n");
    script.push_str("chcp 65001 >nul\r\n");
    script.push_str(&format!("title JumpServer - {}\r\n", profile.name.replace('&', "^&")));
    script.push_str(&format!(
        "echo ==^> Dang ket noi SSH toi {} ({}:{})...\r\n",
        profile.name.replace('&', "^&"),
        term.host.trim(),
        term.port
    ));

    if let Some(wd) = working_dir_opt {
        script.push_str(&format!("cd /d \"{}\"\r\n", expand_tilde(wd)));
    }

    if let Some(ap) = &askpass_path {
        script.push_str(&format!("set \"SSH_ASKPASS={}\"\r\n", ap.display()));
        script.push_str("set \"SSH_ASKPASS_REQUIRE=force\"\r\n");
        let jump_match = if term.jump_host.enabled {
            term.jump_host.host.trim()
        } else {
            ""
        };
        let jump2_match = if term.jump_host.enabled && term.jump_host_2.enabled {
            term.jump_host_2.host.trim()
        } else {
            ""
        };
        script.push_str(&format!("set \"JUMP_SSH_JUMP_HOST={jump_match}\"\r\n"));
        script.push_str(&format!("set \"JUMP_SSH_JUMP2_HOST={jump2_match}\"\r\n"));
        script.push_str(&format!("set \"JUMP_SSH_PASS_JUMP={jump_pw}\"\r\n"));
        script.push_str(&format!("set \"JUMP_SSH_PASS_JUMP2={jump2_pw}\"\r\n"));
        script.push_str(&format!("set \"JUMP_SSH_PASS_TARGET={target_pw}\"\r\n"));
    }

    script.push_str(&format!("ssh -F \"{}\"", ssh_cfg_path.display()));
    for extra in &term.extra_args {
        let t = extra.trim();
        if !t.is_empty() {
            script.push(' ');
            script.push_str(t);
        }
    }
    if !term.startup_command.trim().is_empty() {
        script.push_str(" -t");
    }
    script.push_str(" jump_target");
    if !term.startup_command.trim().is_empty() {
        let cmd = format!("{}; exec $SHELL -l", term.startup_command.trim());
        script.push_str(&format!(" \"{}\"", cmd.replace('"', "\\\"")));
    }
    script.push_str("\r\n");
    script.push_str("set SSH_EXIT=%ERRORLEVEL%\r\n");
    for f in &temp_files {
        script.push_str(&format!("del /f /q \"{}\" >nul 2>&1\r\n", f.display()));
    }
    script.push_str("if not \"%SSH_EXIT%\"==\"0\" (\r\n");
    script.push_str("  echo.\r\n");
    script.push_str("  echo [JumpServer] SSH ket thuc voi ma loi %SSH_EXIT%.\r\n");
    script.push_str("  pause\r\n");
    script.push_str(")\r\n");
    script.push_str("(goto) 2>nul & del /f /q \"%~f0\" >nul 2>&1\r\n");

    fs::write(&launcher_path, script.as_bytes()).map_err(|e| {
        for f in &temp_files {
            let _ = fs::remove_file(f);
        }
        JumpError::IoError(format!(
            "không thể tạo script mở terminal {}: {e}",
            launcher_path.display()
        ))
    })?;

    Ok(launcher_path)
}

#[cfg(target_os = "windows")]
fn open_in_windows_terminal(script_path: &Path, title: &str) -> CoreResult<()> {
    // Prefer modern Windows Terminal (`wt.exe`) if installed.
    if let Ok(status) = ProcessCommand::new("wt.exe")
        .args(["new-tab", "--title", title, "cmd.exe", "/C"])
        .arg(script_path)
        .status()
        && status.success()
    {
        return Ok(());
    }

    // Fallback to classic Windows Command Prompt window.
    let status = ProcessCommand::new("cmd.exe")
        .args(["/C", "start", title, "cmd.exe", "/C"])
        .arg(script_path)
        .status()
        .map_err(|e| JumpError::ProcessError(format!("Không thể mở cửa sổ Terminal: {e}")))?;

    if status.success() {
        Ok(())
    } else {
        Err(JumpError::ProcessError(
            "Không thể khởi chạy cửa sổ Command Prompt / Windows Terminal".to_string(),
        ))
    }
}

#[cfg(unix)]
pub fn build_unix_terminal_launcher_script(
    profile: &ConnectionProfile,
    _ssh_args: &[String],
) -> CoreResult<PathBuf> {
    use std::os::unix::fs::PermissionsExt;

    let seq = LAUNCHER_COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let launcher_path =
        std::env::temp_dir().join(format!("jump-server-term-{pid}-{seq}-{nanos}.command"));

    let term = &profile.terminal;
    let working_dir_opt = if term.working_dir.trim().is_empty() {
        None
    } else {
        Some(term.working_dir.trim())
    };

    let jump_pw = if term.jump_host.enabled {
        term.jump_host.password.as_str()
    } else {
        ""
    };
    let jump2_pw = if term.jump_host.enabled && term.jump_host_2.enabled {
        term.jump_host_2.password.as_str()
    } else {
        ""
    };
    let target_pw = term.effective_password();
    let needs_askpass = !jump_pw.is_empty() || !jump2_pw.is_empty() || !target_pw.is_empty();

    let hops = term.active_jump_hops();
    let (ssh_cfg_path, temp_keys) = write_per_hop_ssh_config(
        &hops,
        &term.host,
        term.port,
        &term.username,
        &term.private_key_path,
        working_dir_opt,
        needs_askpass,
    )?;

    let mut temp_files_to_clean: Vec<PathBuf> = vec![launcher_path.clone(), ssh_cfg_path.clone()];
    temp_files_to_clean.extend(temp_keys);

    let askpass_path = if needs_askpass {
        let ap = create_unix_askpass_script()?;
        temp_files_to_clean.push(ap.clone());
        Some(ap)
    } else {
        None
    };

    let mut script = String::new();
    script.push_str("#!/bin/sh\n");

    let cleanup_list: Vec<String> = temp_files_to_clean
        .iter()
        .map(|p| sh_quote(&p.to_string_lossy()))
        .collect();
    script.push_str(&format!(
        "trap 'rm -f {}' EXIT INT TERM\n",
        cleanup_list.join(" ")
    ));

    let title = format!("JumpServer — {}", profile.name);
    let route = if hops.is_empty() {
        format!("{}:{}", term.host.trim(), term.port)
    } else {
        let hop_str: Vec<String> = hops
            .iter()
            .map(|h| format!("{}@{}:{}", h.username.trim(), h.host.trim(), h.port))
            .collect();
        format!(
            "{} -> {}@{}:{}",
            hop_str.join(" -> "),
            term.username.trim(),
            term.host.trim(),
            term.port
        )
    };
    script.push_str(&format!("printf '\\033]0;%s\\007' {}\n", sh_quote(&title)));
    script.push_str(&format!(
        "printf '==> Dang ket noi SSH toi %s (%s)...\\n' {} {}\n",
        sh_quote(&profile.name),
        sh_quote(&route)
    ));

    if let Some(wd) = working_dir_opt {
        script.push_str(&format!("cd {} || true\n", sh_quote(&expand_tilde(wd))));
    }

    if let Some(ap) = &askpass_path {
        script.push_str(&format!(
            "export SSH_ASKPASS={}\n",
            sh_quote(&ap.to_string_lossy())
        ));
        script.push_str("export SSH_ASKPASS_REQUIRE=force\n");
        script.push_str("export DISPLAY=:0\n");
        let jump_match = if term.jump_host.enabled {
            term.jump_host.host.trim()
        } else {
            ""
        };
        let jump2_match = if term.jump_host.enabled && term.jump_host_2.enabled {
            term.jump_host_2.host.trim()
        } else {
            ""
        };
        script.push_str(&format!(
            "export JUMP_SSH_JUMP_HOST={}\n",
            sh_quote(jump_match)
        ));
        script.push_str(&format!(
            "export JUMP_SSH_JUMP2_HOST={}\n",
            sh_quote(jump2_match)
        ));
        script.push_str(&format!(
            "export JUMP_SSH_PASS_JUMP={}\n",
            sh_quote(jump_pw)
        ));
        script.push_str(&format!(
            "export JUMP_SSH_PASS_JUMP2={}\n",
            sh_quote(jump2_pw)
        ));
        script.push_str(&format!(
            "export JUMP_SSH_PASS_TARGET={}\n",
            sh_quote(target_pw)
        ));
    }

    script.push_str("ssh -F ");
    script.push_str(&sh_quote(&ssh_cfg_path.to_string_lossy()));
    for extra in &term.extra_args {
        let t = extra.trim();
        if !t.is_empty() {
            script.push(' ');
            script.push_str(&sh_quote(t));
        }
    }
    if !term.startup_command.trim().is_empty() {
        script.push_str(" -t");
    }
    script.push_str(" jump_target");
    if !term.startup_command.trim().is_empty() {
        let cmd = format!("{}; exec $SHELL -l", term.startup_command.trim());
        script.push(' ');
        script.push_str(&sh_quote(&cmd));
    }
    script.push('\n');
    script.push_str("SSH_EXIT=$?\n");
    script.push_str("if [ \"$SSH_EXIT\" -ne 0 ]; then\n");
    script.push_str(
        "  printf '\\n[JumpServer] SSH ket thuc voi ma loi %d. Nhan Enter de dong cua so...\\n' \"$SSH_EXIT\"\n",
    );
    script.push_str("  read _dummy\n");
    script.push_str("fi\n");

    fs::write(&launcher_path, script.as_bytes()).map_err(|e| {
        for f in &temp_files_to_clean {
            let _ = fs::remove_file(f);
        }
        JumpError::IoError(format!(
            "không thể tạo script mở terminal {}: {e}",
            launcher_path.display()
        ))
    })?;
    fs::set_permissions(&launcher_path, fs::Permissions::from_mode(0o700)).map_err(|e| {
        for f in &temp_files_to_clean {
            let _ = fs::remove_file(f);
        }
        JumpError::IoError(format!(
            "không thể cấp quyền thực thi cho launcher terminal: {e}"
        ))
    })?;

    Ok(launcher_path)
}

#[cfg(target_os = "macos")]
fn open_in_unix_terminal(script_path: &PathBuf, profile: &ConnectionProfile) -> CoreResult<()> {
    let app = profile.terminal.terminal_app;
    let output = match app {
        TerminalApp::Ghostty => ProcessCommand::new("open")
            .args(["-na", "Ghostty", "--args", "-e", "/bin/sh"])
            .arg(script_path)
            .output(),
        TerminalApp::MacTerminal => ProcessCommand::new("open")
            .args(["-a", "Terminal"])
            .arg(script_path)
            .output(),
        TerminalApp::ITerm2 => ProcessCommand::new("open")
            .args(["-a", "iTerm"])
            .arg(script_path)
            .output(),
        TerminalApp::Warp => ProcessCommand::new("open")
            .args(["-a", "Warp"])
            .arg(script_path)
            .output(),
    }
    .map_err(|e| JumpError::ProcessError(format!("Không thể mở {}: {e}", app.display_name())))?;

    if output.status.success() {
        return Ok(());
    }

    if app != TerminalApp::MacTerminal {
        let fallback = ProcessCommand::new("open")
            .args(["-a", "Terminal"])
            .arg(script_path)
            .output()
            .map_err(|e| JumpError::ProcessError(format!("Không thể mở Terminal.app: {e}")))?;
        if fallback.status.success() {
            return Ok(());
        }
    }

    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    Err(JumpError::ProcessError(format!(
        "Không thể mở {}: {}",
        app.display_name(),
        if stderr.is_empty() {
            "ứng dụng chưa được cài đặt hoặc bị chặn".to_string()
        } else {
            stderr
        }
    )))
}

#[cfg(all(unix, not(target_os = "macos")))]
fn open_in_unix_terminal(script_path: &PathBuf, _profile: &ConnectionProfile) -> CoreResult<()> {
    let candidates: &[(&str, &[&str])] = &[
        ("x-terminal-emulator", &["-e"]),
        ("gnome-terminal", &["--"]),
        ("konsole", &["-e"]),
        ("xfce4-terminal", &["-x"]),
        ("alacritty", &["-e"]),
        ("kitty", &["--"]),
        ("xterm", &["-e"]),
    ];
    for (bin, flags) in candidates {
        if let Ok(mut child) = ProcessCommand::new(bin)
            .args(*flags)
            .arg(script_path)
            .spawn()
        {
            // Detach cleanly; check it didn't immediately fail to launch
            let _ = child.try_wait();
            return Ok(());
        }
    }
    Err(JumpError::ProcessError(
        "Không tìm thấy trình giả lập terminal (gnome-terminal, konsole, xterm...)".to_string(),
    ))
}

#[cfg(unix)]
fn sh_quote(s: &str) -> String {
    let escaped = s.replace('\'', "'\\''");
    format!("'{escaped}'")
}
