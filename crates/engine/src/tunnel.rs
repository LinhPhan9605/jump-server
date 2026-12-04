use std::collections::{BTreeMap, VecDeque};
use std::fs;
use std::io::{BufRead, BufReader};
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::{Child, Command as ProcessCommand, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(unix)]
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use jump_core::{
    CommandSpec, ConnectionProfile, ConnectionProtocol, CoreResult, JumpError, TunnelStatus,
};

const MAX_LOG_LINES: usize = 250;
const MAX_CONSECUTIVE_RECONNECTS: u32 = 10;
const HEALTHY_UPTIME_FOR_RESET: Duration = Duration::from_secs(5);
const DEFAULT_RECONNECT_BASE_DELAY: Duration = Duration::from_secs(1);
#[cfg(unix)]
static ASKPASS_COUNTER: AtomicU64 = AtomicU64::new(1);

/// Immutable snapshot of a tunnel entry for UI/CLI rendering.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TunnelSnapshot {
    pub connection_id: String,
    pub connection_name: String,
    pub status: TunnelStatus,
    pub local_port: u16,
    pub remote_endpoint: String,
    pub command_preview: String,
    pub started_unix_secs: Option<u64>,
    pub log_lines: Vec<String>,
}

struct ReconnectState {
    profile: ConnectionProfile,
    spec: CommandSpec,
    attempts: u32,
    next_retry_at: Option<Instant>,
    ever_established: bool,
    last_spawned_at: Instant,
    base_delay: Duration,
}

struct ManagedTunnel {
    connection_name: String,
    child: Option<Child>,
    status: TunnelStatus,
    local_port: u16,
    remote_endpoint: String,
    command_preview: String,
    started_unix_secs: Option<u64>,
    logs: Arc<Mutex<VecDeque<String>>>,
    temp_files: Vec<PathBuf>,
    child_established: Arc<AtomicBool>,
    reconnect: Option<ReconnectState>,
}

impl ManagedTunnel {
    fn cleanup_temp_files(&mut self) {
        for path in self.temp_files.drain(..) {
            let _ = fs::remove_file(path);
        }
    }
}

/// Manages OS child processes for SSH tunnels and `kubectl port-forward` sessions.
pub struct TunnelManager {
    tunnels: BTreeMap<String, ManagedTunnel>,
    reconnect_base_delay: Duration,
}

impl Default for TunnelManager {
    fn default() -> Self {
        Self::new()
    }
}

impl TunnelManager {
    pub fn new() -> Self {
        Self {
            tunnels: BTreeMap::new(),
            reconnect_base_delay: DEFAULT_RECONNECT_BASE_DELAY,
        }
    }

    #[cfg(all(test, unix))]
    pub(crate) fn set_reconnect_base_delay(&mut self, delay: Duration) {
        self.reconnect_base_delay = delay;
    }

    /// Starts a port-forwarding tunnel for `profile`.
    pub fn start_tunnel(&mut self, profile: &ConnectionProfile) -> CoreResult<TunnelSnapshot> {
        if profile.protocol.is_terminal() {
            return Err(JumpError::InvalidInput(
                "Kết nối SSH Terminal sử dụng 'Mở Terminal' thay vì background tunnel".to_string(),
            ));
        }
        profile.validate()?;

        if let Some(existing) = self.tunnels.get_mut(&profile.id) {
            poll_single_tunnel(existing);
            if existing.status.is_active() {
                return Ok(snapshot_from(&profile.id, existing));
            }
        }

        let bind_addr = bind_display(profile);
        let configured_port = profile.configured_local_port();
        let resolved_port = resolve_and_check_local_port(bind_addr, configured_port)?;
        let spec = profile.build_command_spec(Some(resolved_port))?;

        self.spawn_with_spec(profile, spec)
    }

    /// Low-level helper to spawn a validated [`CommandSpec`] (also used in tests).
    pub fn spawn_with_spec(
        &mut self,
        profile: &ConnectionProfile,
        spec: CommandSpec,
    ) -> CoreResult<TunnelSnapshot> {
        // Clean up any previous temp files for this connection ID.
        if let Some(prev) = self.tunnels.get_mut(&profile.id) {
            prev.cleanup_temp_files();
        }

        let logs = Arc::new(Mutex::new(VecDeque::with_capacity(64)));
        let preview = spec.to_shell_string();
        push_log(&logs, format!("[jump-server] Thực thi: {preview}"));

        let prepared = prepare_process_invocation(profile, &spec, &logs)?;
        let augmented_path = build_augmented_path();
        let resolved_program = resolve_executable(&prepared.program, &augmented_path);

        let mut cmd = ProcessCommand::new(&resolved_program);
        cmd.args(&prepared.args)
            .env("PATH", &augmented_path)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        if let Some(dir) = &spec.working_dir {
            cmd.current_dir(dir);
        }
        for (k, v) in prepared.env_vars {
            cmd.env(k, v);
        }

        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                for path in prepared.temp_files {
                    let _ = fs::remove_file(path);
                }
                let msg = format!("Không thể khởi chạy '{}': {e}", prepared.program);
                push_log(&logs, format!("[error] {msg}"));
                return Err(JumpError::ProcessError(msg));
            }
        };

        let pid = child.id();
        push_log(
            &logs,
            format!(
                "[jump-server] Đã khởi chạy PID={pid} | Local {}:{} -> {}",
                bind_display(profile),
                spec.resolved_local_port,
                spec.remote_endpoint
            ),
        );

        let child_established = Arc::new(AtomicBool::new(false));
        if let Some(stdout) = child.stdout.take() {
            spawn_log_reader(
                stdout,
                Arc::clone(&logs),
                "stdout",
                Some(Arc::clone(&child_established)),
            );
        }
        if let Some(stderr) = child.stderr.take() {
            spawn_log_reader(stderr, Arc::clone(&logs), "stderr", None);
        }

        let now_secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .ok();

        let reconnect = if profile.protocol == ConnectionProtocol::KubectlPortForward {
            Some(ReconnectState {
                profile: profile.clone(),
                spec: spec.clone(),
                attempts: 0,
                next_retry_at: None,
                ever_established: false,
                last_spawned_at: Instant::now(),
                base_delay: self.reconnect_base_delay,
            })
        } else {
            None
        };

        let managed = ManagedTunnel {
            connection_name: profile.name.clone(),
            child: Some(child),
            status: TunnelStatus::Running {
                pid,
                local_port: spec.resolved_local_port,
            },
            local_port: spec.resolved_local_port,
            remote_endpoint: spec.remote_endpoint,
            command_preview: preview,
            started_unix_secs: now_secs,
            logs,
            temp_files: prepared.temp_files,
            child_established,
            reconnect,
        };

        let snap = snapshot_from(&profile.id, &managed);
        self.tunnels.insert(profile.id.clone(), managed);
        Ok(snap)
    }

    /// Stops a running tunnel cleanly by connection ID.
    pub fn stop_tunnel(&mut self, connection_id: &str) -> CoreResult<bool> {
        let Some(entry) = self.tunnels.get_mut(connection_id) else {
            return Ok(false);
        };

        let was_active = entry.status.is_active();
        entry.reconnect = None;

        let mut stopped = false;
        if let Some(mut child) = entry.child.take() {
            let _ = child.kill();
            let _ = child.wait();
            stopped = true;
        }
        if stopped || was_active {
            stopped = true;
            push_log(
                &entry.logs,
                "[jump-server] Đã ngắt kết nối tunnel.".to_string(),
            );
        }
        entry.cleanup_temp_files();
        entry.status = TunnelStatus::Stopped;
        Ok(stopped)
    }

    /// Stops all active tunnels cleanly.
    pub fn stop_all(&mut self) -> usize {
        let mut count = 0usize;
        for entry in self.tunnels.values_mut() {
            let was_active = entry.status.is_active();
            entry.reconnect = None;
            let mut had_child = false;
            if let Some(mut child) = entry.child.take() {
                let _ = child.kill();
                let _ = child.wait();
                had_child = true;
            }
            if had_child || was_active {
                push_log(
                    &entry.logs,
                    "[jump-server] Đã dừng tunnel (stop_all).".to_string(),
                );
                count += 1;
            }
            entry.cleanup_temp_files();
            entry.status = TunnelStatus::Stopped;
        }
        count
    }

    /// Polls all tracked child processes without blocking to detect unexpected exits.
    pub fn poll_statuses(&mut self) {
        for entry in self.tunnels.values_mut() {
            poll_single_tunnel(entry);
        }
    }

    pub fn status(&self, connection_id: &str) -> TunnelStatus {
        self.tunnels
            .get(connection_id)
            .map(|t| t.status.clone())
            .unwrap_or(TunnelStatus::Stopped)
    }

    pub fn logs(&self, connection_id: &str) -> Vec<String> {
        self.tunnels
            .get(connection_id)
            .map(|t| read_logs(&t.logs))
            .unwrap_or_default()
    }

    pub fn snapshot(&self, connection_id: &str) -> Option<TunnelSnapshot> {
        self.tunnels
            .get(connection_id)
            .map(|entry| snapshot_from(connection_id, entry))
    }

    pub fn all_snapshots(&self) -> Vec<TunnelSnapshot> {
        self.tunnels
            .iter()
            .map(|(id, entry)| snapshot_from(id, entry))
            .collect()
    }

    pub fn active_count(&self) -> usize {
        self.tunnels
            .values()
            .filter(|t| t.status.is_active())
            .count()
    }

    pub fn clear_logs(&mut self, connection_id: &str) {
        if let Some(entry) = self.tunnels.get_mut(connection_id)
            && let Ok(mut guard) = entry.logs.lock()
        {
            guard.clear();
        }
    }
}

impl Drop for TunnelManager {
    fn drop(&mut self) {
        let _ = self.stop_all();
    }
}

struct PreparedInvocation {
    program: String,
    args: Vec<String>,
    env_vars: Vec<(String, String)>,
    temp_files: Vec<PathBuf>,
}

fn bind_display(profile: &ConnectionProfile) -> &str {
    match profile.protocol {
        ConnectionProtocol::SshTunnel => {
            if profile.ssh.local_bind_address.trim().is_empty() {
                "127.0.0.1"
            } else {
                profile.ssh.local_bind_address.trim()
            }
        }
        ConnectionProtocol::KubectlPortForward => {
            if profile.kubectl.address.trim().is_empty() {
                "127.0.0.1"
            } else {
                profile.kubectl.address.trim()
            }
        }
        ConnectionProtocol::SshTerminal => "127.0.0.1",
    }
}

fn prepare_process_invocation(
    profile: &ConnectionProfile,
    spec: &CommandSpec,
    logs: &Arc<Mutex<VecDeque<String>>>,
) -> CoreResult<PreparedInvocation> {
    let mut env_vars = Vec::new();
    let mut args = spec.args.clone();
    let mut temp_files: Vec<PathBuf> = Vec::new();

    if profile.protocol == ConnectionProtocol::KubectlPortForward && spec.program == "kubectl" {
        let mut idx = 0;
        while idx < args.len() {
            if args[idx] == "--kubeconfig"
                && let Some(val) = args.get_mut(idx + 1)
            {
                *val = crate::terminal::expand_tilde(val);
                idx += 2;
                continue;
            }
            idx += 1;
        }
    }

    if profile.protocol == ConnectionProtocol::SshTunnel && spec.program == "ssh" {
        let jump_pw = if profile.ssh.jump_host.enabled {
            profile.ssh.jump_host.password.as_str()
        } else {
            ""
        };
        let jump2_pw = if profile.ssh.jump_host.enabled && profile.ssh.jump_host_2.enabled {
            profile.ssh.jump_host_2.password.as_str()
        } else {
            ""
        };
        let target_pw = profile.ssh.effective_target_password();
        let needs_askpass = !jump_pw.is_empty() || !jump2_pw.is_empty() || !target_pw.is_empty();

        {
            let hops = profile.ssh.active_jump_hops();
            let wd = if profile.ssh.working_dir.trim().is_empty() {
                None
            } else {
                Some(profile.ssh.working_dir.trim())
            };
            let (cfg_path, temp_keys) = crate::terminal::write_per_hop_ssh_config(
                &hops,
                &profile.ssh.target_host,
                profile.ssh.target_port,
                &profile.ssh.target_username,
                &profile.ssh.private_key_path,
                wd,
                needs_askpass,
            )?;
            temp_files.push(cfg_path.clone());
            temp_files.extend(temp_keys);

            let mut rebuilt: Vec<String> = vec![
                "-F".to_string(),
                cfg_path.to_string_lossy().into_owned(),
                "-o".to_string(),
                "ExitOnForwardFailure=yes".to_string(),
            ];
            if profile.ssh.enabled {
                rebuilt.push("-L".to_string());
                let bind = profile.ssh.local_bind_address.trim();
                let fwd = if bind.is_empty() || bind == "127.0.0.1" {
                    format!(
                        "{}:{}:{}",
                        spec.resolved_local_port,
                        profile.ssh.remote_host.trim(),
                        profile.ssh.remote_port
                    )
                } else {
                    format!(
                        "{}:{}:{}:{}",
                        bind,
                        spec.resolved_local_port,
                        profile.ssh.remote_host.trim(),
                        profile.ssh.remote_port
                    )
                };
                rebuilt.push(fwd);
            }
            if profile.ssh.no_remote_command {
                rebuilt.push("-N".to_string());
            }
            for extra in &profile.ssh.extra_args {
                let t = extra.trim();
                if !t.is_empty() {
                    rebuilt.push(t.to_string());
                }
            }
            rebuilt.push("jump_target".to_string());
            args = rebuilt;
        }

        if needs_askpass {
            #[cfg(unix)]
            let askpass_opt = Some(create_unix_askpass_script()?);
            #[cfg(target_os = "windows")]
            let askpass_opt = Some(crate::terminal::create_windows_askpass_script()?);
            #[cfg(not(any(unix, target_os = "windows")))]
            let askpass_opt: Option<PathBuf> = None;

            if let Some(script_path) = askpass_opt {
                env_vars.push((
                    "SSH_ASKPASS".to_string(),
                    script_path.to_string_lossy().into_owned(),
                ));
                env_vars.push(("SSH_ASKPASS_REQUIRE".to_string(), "force".to_string()));
                env_vars.push(("DISPLAY".to_string(), ":0".to_string()));
                env_vars.push(("JUMP_SSH_PASS_JUMP".to_string(), jump_pw.to_string()));
                env_vars.push(("JUMP_SSH_PASS_JUMP2".to_string(), jump2_pw.to_string()));
                env_vars.push(("JUMP_SSH_PASS_TARGET".to_string(), target_pw.to_string()));
                let jump_host_match = if profile.ssh.jump_host.enabled {
                    profile.ssh.jump_host.host.trim().to_string()
                } else {
                    String::new()
                };
                let jump2_host_match =
                    if profile.ssh.jump_host.enabled && profile.ssh.jump_host_2.enabled {
                        profile.ssh.jump_host_2.host.trim().to_string()
                    } else {
                        String::new()
                    };
                env_vars.push(("JUMP_SSH_JUMP_HOST".to_string(), jump_host_match));
                env_vars.push(("JUMP_SSH_JUMP2_HOST".to_string(), jump2_host_match));

                temp_files.push(script_path);
                push_log(
                    logs,
                    "[jump-server] Sử dụng SSH_ASKPASS nội bộ (hỗ trợ Jump 1, Jump 2 & Target)."
                        .to_string(),
                );
            }
        }
    }

    Ok(PreparedInvocation {
        program: spec.program.clone(),
        args,
        env_vars,
        temp_files,
    })
}

/// Creates a `0700` temporary POSIX shell script for OpenSSH `SSH_ASKPASS`.
/// Secrets are NEVER written into the script file; they are read strictly from child process env vars.
#[cfg(unix)]
pub fn create_unix_askpass_script() -> CoreResult<PathBuf> {
    use std::os::unix::fs::PermissionsExt;

    let seq = ASKPASS_COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let path = std::env::temp_dir().join(format!("jump-server-askpass-{pid}-{seq}-{nanos}.sh"));

    let script = "#!/bin/sh\n\
prompt=\"$1\"\n\
if [ -n \"$JUMP_SSH_JUMP2_HOST\" ] && [ -n \"$JUMP_SSH_PASS_JUMP2\" ]; then\n\
  case \"$prompt\" in\n\
    *\"$JUMP_SSH_JUMP2_HOST\"*)\n\
      printf '%s\\n' \"$JUMP_SSH_PASS_JUMP2\"\n\
      exit 0\n\
      ;;\n\
  esac\n\
fi\n\
if [ -n \"$JUMP_SSH_JUMP_HOST\" ] && [ -n \"$JUMP_SSH_PASS_JUMP\" ]; then\n\
  case \"$prompt\" in\n\
    *\"$JUMP_SSH_JUMP_HOST\"*)\n\
      printf '%s\\n' \"$JUMP_SSH_PASS_JUMP\"\n\
      exit 0\n\
      ;;\n\
  esac\n\
fi\n\
if [ -n \"$JUMP_SSH_PASS_TARGET\" ]; then\n\
  printf '%s\\n' \"$JUMP_SSH_PASS_TARGET\"\n\
  exit 0\n\
fi\n\
if [ -n \"$JUMP_SSH_PASS_JUMP2\" ]; then\n\
  printf '%s\\n' \"$JUMP_SSH_PASS_JUMP2\"\n\
  exit 0\n\
fi\n\
if [ -n \"$JUMP_SSH_PASS_JUMP\" ]; then\n\
  printf '%s\\n' \"$JUMP_SSH_PASS_JUMP\"\n\
  exit 0\n\
fi\n\
exit 1\n";

    fs::write(&path, script.as_bytes()).map_err(|e| {
        JumpError::IoError(format!(
            "không thể tạo SSH_ASKPASS helper {}: {e}",
            path.display()
        ))
    })?;
    fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).map_err(|e| {
        let _ = fs::remove_file(&path);
        JumpError::IoError(format!(
            "không thể cấp quyền thực thi cho SSH_ASKPASS helper: {e}"
        ))
    })?;
    Ok(path)
}

/// Builds an augmented `PATH` so GUI bundles launched from macOS Finder/Dock (which only inherit
/// `/usr/bin:/bin:/usr/sbin:/sbin`), Ubuntu desktop launchers, and Windows can always locate
/// `kubectl`, `ssh`, Homebrew binaries, Docker/OrbStack/Rancher Desktop, and cloud auth plugins.
pub fn build_augmented_path() -> String {
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).collect())
        .unwrap_or_default();

    let mut extra: Vec<PathBuf> = Vec::new();

    #[cfg(target_os = "macos")]
    {
        extra.push(PathBuf::from("/opt/homebrew/bin"));
        extra.push(PathBuf::from("/opt/homebrew/sbin"));
        extra.push(PathBuf::from("/usr/local/bin"));
        extra.push(PathBuf::from("/usr/local/sbin"));
        extra.push(PathBuf::from("/opt/homebrew/share/google-cloud-sdk/bin"));
        extra.push(PathBuf::from("/Applications/Docker.app/Contents/Resources/bin"));
        if let Ok(home) = std::env::var("HOME") {
            let h = PathBuf::from(home);
            extra.push(h.join(".rd/bin"));
            extra.push(h.join(".orbstack/bin"));
            extra.push(h.join(".local/bin"));
            extra.push(h.join("bin"));
            extra.push(h.join("google-cloud-sdk/bin"));
            extra.push(h.join(".krew/bin"));
        }
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        extra.push(PathBuf::from("/usr/local/bin"));
        extra.push(PathBuf::from("/snap/bin"));
        if let Ok(home) = std::env::var("HOME") {
            let h = PathBuf::from(home);
            extra.push(h.join(".local/bin"));
            extra.push(h.join("bin"));
            extra.push(h.join(".krew/bin"));
            extra.push(h.join("google-cloud-sdk/bin"));
        }
    }

    #[cfg(target_os = "windows")]
    {
        if let Ok(pf) = std::env::var("ProgramFiles") {
            extra.push(PathBuf::from(&pf).join("Docker\\Docker\\resources\\bin"));
            extra.push(PathBuf::from(&pf).join("OpenSSH"));
        }
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            extra.push(PathBuf::from(local).join("Microsoft\\WinGet\\Links"));
        }
        if let Ok(profile) = std::env::var("USERPROFILE") {
            let h = PathBuf::from(profile);
            extra.push(h.join("scoop\\shims"));
            extra.push(h.join(".kube"));
        }
    }

    for candidate in extra {
        if !dirs.iter().any(|d| d == &candidate) {
            dirs.push(candidate);
        }
    }

    std::env::join_paths(dirs)
        .map(|os| os.to_string_lossy().into_owned())
        .unwrap_or_else(|_| std::env::var("PATH").unwrap_or_default())
}

/// Resolves a bare binary name (like `kubectl` or `ssh`) against `augmented_path`.
pub fn resolve_executable(program: &str, augmented_path: &str) -> String {
    if program.contains('/') || program.contains('\\') {
        return program.to_string();
    }
    for dir in std::env::split_paths(augmented_path) {
        let candidate = dir.join(program);
        if candidate.is_file() {
            return candidate.to_string_lossy().into_owned();
        }
        #[cfg(target_os = "windows")]
        {
            let with_exe = dir.join(format!("{program}.exe"));
            if with_exe.is_file() {
                return with_exe.to_string_lossy().into_owned();
            }
        }
    }
    program.to_string()
}

/// Checks if a local port is available, or allocates an ephemeral free port when `requested_port == 0`.
pub fn resolve_and_check_local_port(bind_addr: &str, requested_port: u16) -> CoreResult<u16> {
    let host = if bind_addr.trim().is_empty() {
        "127.0.0.1"
    } else {
        bind_addr.trim()
    };
    let listener = TcpListener::bind((host, requested_port)).map_err(|e| {
        JumpError::PortUnavailable {
            port: requested_port,
            reason: format!("địa chỉ {host}:{requested_port} đang được sử dụng ({e})"),
        }
    })?;
    let local_addr = listener.local_addr().map_err(|e| {
        JumpError::IoError(format!("không thể đọc địa chỉ socket local: {e}"))
    })?;
    let port = local_addr.port();
    drop(listener);
    Ok(port)
}

fn poll_single_tunnel(entry: &mut ManagedTunnel) {
    if let Some(child) = entry.child.as_mut() {
        let established_now = entry.child_established.load(Ordering::Relaxed);
        if let Some(rec) = entry.reconnect.as_mut() {
            let uptime = rec.last_spawned_at.elapsed();
            if established_now || uptime >= HEALTHY_UPTIME_FOR_RESET {
                rec.ever_established = true;
            }
            if uptime >= HEALTHY_UPTIME_FOR_RESET && rec.attempts > 0 {
                rec.attempts = 0;
            }
        }

        match child.try_wait() {
            Ok(Some(exit_status)) => {
                entry.child = None;
                entry.cleanup_temp_files();

                if let Some(rec) = entry.reconnect.as_mut()
                    && should_auto_reconnect(rec, established_now, &entry.logs)
                {
                    rec.attempts = rec.attempts.saturating_add(1);
                    let delay = reconnect_backoff_delay(rec.base_delay, rec.attempts);
                    rec.next_retry_at = Some(Instant::now() + delay);
                    entry.status = TunnelStatus::Starting;
                    push_log(
                        &entry.logs,
                        format!(
                            "[warn] Mất kết nối tới pod ({exit_status}) — tự động kết nối lại sau {}s (lần {}/{})...",
                            delay.as_secs().max(1),
                            rec.attempts,
                            MAX_CONSECUTIVE_RECONNECTS
                        ),
                    );
                    return;
                }

                if exit_status.success() {
                    push_log(
                        &entry.logs,
                        "[jump-server] Tiến trình tunnel đã kết thúc (exit 0).".to_string(),
                    );
                    entry.status = TunnelStatus::Stopped;
                } else {
                    let last_err = last_error_hint(&entry.logs).unwrap_or_else(|| {
                        format!("Tiến trình thoát với mã lỗi: {exit_status}")
                    });
                    push_log(
                        &entry.logs,
                        format!("[error] Tiến trình kết thúc bất thường ({exit_status})"),
                    );
                    entry.status = TunnelStatus::Error { message: last_err };
                }
            }
            Ok(None) => {}
            Err(e) => {
                entry.child = None;
                entry.cleanup_temp_files();
                let msg = format!("Lỗi kiểm tra tiến trình: {e}");
                push_log(&entry.logs, format!("[error] {msg}"));
                entry.status = TunnelStatus::Error { message: msg };
            }
        }
        return;
    }

    // No active child: check if a scheduled kubectl auto-reconnect is due.
    let should_respawn = entry
        .reconnect
        .as_ref()
        .and_then(|rec| rec.next_retry_at)
        .is_some_and(|retry_at| Instant::now() >= retry_at);

    if should_respawn {
        attempt_reconnect(entry);
    }
}

fn attempt_reconnect(entry: &mut ManagedTunnel) {
    let Some(rec) = entry.reconnect.as_mut() else {
        return;
    };
    rec.next_retry_at = None;

    let prepared = match prepare_process_invocation(&rec.profile, &rec.spec, &entry.logs) {
        Ok(p) => p,
        Err(err) => {
            let msg = format!("Không thể chuẩn bị kết nối lại: {err}");
            push_log(&entry.logs, format!("[error] {msg}"));
            entry.status = TunnelStatus::Error { message: msg };
            return;
        }
    };

    let augmented_path = build_augmented_path();
    let resolved_program = resolve_executable(&prepared.program, &augmented_path);

    let mut cmd = ProcessCommand::new(&resolved_program);
    cmd.args(&prepared.args)
        .env("PATH", &augmented_path)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    if let Some(dir) = &rec.spec.working_dir {
        cmd.current_dir(dir);
    }
    for (k, v) in prepared.env_vars {
        cmd.env(k, v);
    }

    match cmd.spawn() {
        Ok(mut child) => {
            let pid = child.id();
            let child_established = Arc::new(AtomicBool::new(false));
            if let Some(stdout) = child.stdout.take() {
                spawn_log_reader(
                    stdout,
                    Arc::clone(&entry.logs),
                    "stdout",
                    Some(Arc::clone(&child_established)),
                );
            }
            if let Some(stderr) = child.stderr.take() {
                spawn_log_reader(stderr, Arc::clone(&entry.logs), "stderr", None);
            }

            let local_port = rec.spec.resolved_local_port;
            let bind = bind_display(&rec.profile).to_string();
            let remote = rec.spec.remote_endpoint.clone();
            rec.last_spawned_at = Instant::now();

            entry.child = Some(child);
            entry.child_established = child_established;
            entry.temp_files = prepared.temp_files;
            entry.status = TunnelStatus::Running { pid, local_port };
            push_log(
                &entry.logs,
                format!(
                    "[jump-server] Đã kết nối lại PID={pid} | Local {bind}:{local_port} -> {remote}"
                ),
            );
        }
        Err(e) => {
            for path in prepared.temp_files {
                let _ = fs::remove_file(path);
            }
            if rec.attempts < MAX_CONSECUTIVE_RECONNECTS {
                rec.attempts = rec.attempts.saturating_add(1);
                let delay = reconnect_backoff_delay(rec.base_delay, rec.attempts);
                rec.next_retry_at = Some(Instant::now() + delay);
                entry.status = TunnelStatus::Starting;
                push_log(
                    &entry.logs,
                    format!(
                        "[warn] Không thể khởi chạy lại '{}': {e} — thử lại sau {}s (lần {}/{})...",
                        prepared.program,
                        delay.as_secs().max(1),
                        rec.attempts,
                        MAX_CONSECUTIVE_RECONNECTS
                    ),
                );
            } else {
                let msg = format!("Không thể khởi chạy lại '{}': {e}", prepared.program);
                push_log(&entry.logs, format!("[error] {msg}"));
                entry.status = TunnelStatus::Error { message: msg };
            }
        }
    }
}

fn reconnect_backoff_delay(base: Duration, attempt: u32) -> Duration {
    let multiplier = attempt.clamp(1, 5);
    base.saturating_mul(multiplier)
}

fn should_auto_reconnect(
    rec: &ReconnectState,
    child_established: bool,
    logs: &Arc<Mutex<VecDeque<String>>>,
) -> bool {
    if rec.profile.protocol != ConnectionProtocol::KubectlPortForward {
        return false;
    }
    if rec.attempts >= MAX_CONSECUTIVE_RECONNECTS {
        return false;
    }
    if child_established || rec.ever_established {
        return true;
    }

    let Ok(guard) = logs.lock() else {
        return false;
    };
    let mut saw_transient = false;
    for line in guard.iter().rev().take(12) {
        let lower = line.to_ascii_lowercase();
        if lower.contains("not found")
            || lower.contains("notfound")
            || lower.contains("forbidden")
            || lower.contains("unauthorized")
            || lower.contains("you must be logged in")
            || lower.contains("unknown flag")
            || lower.contains("unknown command")
            || lower.contains("no such file or directory")
        {
            return false;
        }
        if lower.contains("forwarding from") || is_transient_kubectl_message(&lower) {
            saw_transient = true;
        }
    }
    saw_transient
}

fn is_transient_kubectl_message(lower: &str) -> bool {
    lower.contains("lost connection to pod")
        || lower.contains("connection reset by peer")
        || lower.contains("error forwarding port")
        || lower.contains("broken pipe")
        || lower.contains("unexpected eof")
        || lower.contains("i/o timeout")
        || lower.contains("unable to upgrade connection")
}

fn spawn_log_reader<R: std::io::Read + Send + 'static>(
    reader: R,
    logs: Arc<Mutex<VecDeque<String>>>,
    stream_name: &'static str,
    established_flag: Option<Arc<AtomicBool>>,
) {
    let _ = thread::Builder::new()
        .name(format!("jump-log-{stream_name}"))
        .spawn(move || {
            let mut buf = BufReader::new(reader);
            let mut line = String::new();
            loop {
                line.clear();
                match buf.read_line(&mut line) {
                    Ok(0) => break,
                    Ok(_) => {
                        let trimmed = line.trim_end_matches(['\r', '\n']);
                        if !trimmed.is_empty() {
                            if let Some(flag) = &established_flag
                                && trimmed.contains("Forwarding from")
                            {
                                flag.store(true, Ordering::Relaxed);
                            }
                            push_log(&logs, format!("[{stream_name}] {trimmed}"));
                        }
                    }
                    Err(_) => break,
                }
            }
        });
}

fn push_log(logs: &Arc<Mutex<VecDeque<String>>>, line: String) {
    if let Ok(mut guard) = logs.lock() {
        if guard.len() >= MAX_LOG_LINES {
            guard.pop_front();
        }
        guard.push_back(line);
    }
}

fn read_logs(logs: &Arc<Mutex<VecDeque<String>>>) -> Vec<String> {
    logs.lock()
        .map(|g| g.iter().cloned().collect())
        .unwrap_or_default()
}

/// Returns the most relevant fatal error line, skipping benign OpenSSH informational banners.
fn last_error_hint(logs: &Arc<Mutex<VecDeque<String>>>) -> Option<String> {
    let guard = logs.lock().ok()?;
    guard
        .iter()
        .rev()
        .find(|line| {
            let is_err_stream = line.starts_with("[stderr]") || line.starts_with("[error]");
            let is_benign_ssh_banner = line.contains("** WARNING:")
                || line.contains("** This session")
                || line.contains("** The server")
                || line.contains("** See https://")
                || line.contains("Warning: Permanently added");
            is_err_stream && !is_benign_ssh_banner
        })
        .cloned()
}

fn snapshot_from(connection_id: &str, entry: &ManagedTunnel) -> TunnelSnapshot {
    TunnelSnapshot {
        connection_id: connection_id.to_string(),
        connection_name: entry.connection_name.clone(),
        status: entry.status.clone(),
        local_port: entry.local_port,
        remote_endpoint: entry.remote_endpoint.clone(),
        command_preview: entry.command_preview.clone(),
        started_unix_secs: entry.started_unix_secs,
        log_lines: read_logs(&entry.logs),
    }
}
