#![forbid(unsafe_code)]

//! `jump-engine`: Command Bus (Undo/Redo), EventBus, atomic JSON ConfigStore,
//! and live process TunnelManager for SSH & `kubectl port-forward`.

pub mod commands;
pub mod crypto;
pub mod event_bus;
pub mod store;
pub mod terminal;
pub mod tunnel;
pub mod updater;

pub use commands::{
    CreateGroupCommand, DeleteConnectionCommand, DeleteGroupCommand, DuplicateConnectionCommand,
    UpsertConnectionCommand,
};
pub use event_bus::{EventBus, SubscriberId};
pub use store::ConfigStore;
pub use terminal::{launch_ssh_terminal, run_ssh_terminal_foreground};
pub use tunnel::{TunnelManager, TunnelSnapshot, resolve_and_check_local_port};
pub use updater::{ReleaseInfo, UpdateManager, UpdateState};

use jump_core::{CoreResult, JumpWorkspaceState, WorkspaceEvent};

/// Every state-mutating action in JumpServer is represented as a Command (mirrors `velox-engine`).
pub trait Command {
    fn id(&self) -> &'static str;
    fn execute(&mut self, state: &mut JumpWorkspaceState) -> CoreResult<()>;
    fn undo(&mut self, state: &mut JumpWorkspaceState) -> CoreResult<()>;

    fn emitted_event(&self) -> Option<WorkspaceEvent> {
        None
    }
}

/// Dispatches commands against [`JumpWorkspaceState`] with bounded Undo/Redo history.
pub struct CommandDispatcher {
    undo_stack: Vec<Box<dyn Command>>,
    redo_stack: Vec<Box<dyn Command>>,
    max_history: usize,
}

impl Default for CommandDispatcher {
    fn default() -> Self {
        Self::new(128)
    }
}

impl CommandDispatcher {
    pub fn new(max_history: usize) -> Self {
        Self {
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_history: max_history.max(1),
        }
    }

    pub fn dispatch(
        &mut self,
        state: &mut JumpWorkspaceState,
        mut command: Box<dyn Command>,
    ) -> CoreResult<()> {
        command.execute(state)?;
        self.redo_stack.clear();
        if self.undo_stack.len() >= self.max_history {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(command);
        Ok(())
    }

    pub fn dispatch_and_publish(
        &mut self,
        state: &mut JumpWorkspaceState,
        mut command: Box<dyn Command>,
        bus: &mut EventBus,
    ) -> CoreResult<()> {
        command.execute(state)?;
        if let Some(event) = command.emitted_event() {
            bus.publish(event);
        }
        self.redo_stack.clear();
        if self.undo_stack.len() >= self.max_history {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(command);
        Ok(())
    }

    pub fn undo(&mut self, state: &mut JumpWorkspaceState) -> CoreResult<bool> {
        let Some(mut command) = self.undo_stack.pop() else {
            return Ok(false);
        };
        command.undo(state)?;
        self.redo_stack.push(command);
        Ok(true)
    }

    pub fn redo(&mut self, state: &mut JumpWorkspaceState) -> CoreResult<bool> {
        let Some(mut command) = self.redo_stack.pop() else {
            return Ok(false);
        };
        command.execute(state)?;
        self.undo_stack.push(command);
        Ok(true)
    }

    pub fn undo_len(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_len(&self) -> usize {
        self.redo_stack.len()
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[cfg(unix)]
    use jump_core::CommandSpec;
    use jump_core::ConnectionProfile;

    use super::*;

    fn temp_config_path(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        std::env::temp_dir().join(format!("jump-server-test-{tag}-{nanos}.json"))
    }

    #[test]
    fn command_dispatcher_supports_upsert_duplicate_delete_and_undo_redo() {
        let mut state = JumpWorkspaceState::with_samples();
        let mut dispatcher = CommandDispatcher::default();
        let mut bus = EventBus::default();
        let initial_len = state.connections.len();

        dispatcher
            .dispatch_and_publish(
                &mut state,
                Box::new(DuplicateConnectionCommand::new("conn-demo-mysql-ssh")),
                &mut bus,
            )
            .expect("duplicate");
        assert_eq!(state.connections.len(), initial_len + 1);
        assert_eq!(bus.history().len(), 1);

        let dup_id = state.connections[1].id.clone();
        dispatcher
            .dispatch_and_publish(
                &mut state,
                Box::new(DeleteConnectionCommand::new(&dup_id)),
                &mut bus,
            )
            .expect("delete");
        assert_eq!(state.connections.len(), initial_len);

        assert!(dispatcher.undo(&mut state).expect("undo delete"));
        assert_eq!(state.connections.len(), initial_len + 1);
        assert!(dispatcher.undo(&mut state).expect("undo duplicate"));
        assert_eq!(state.connections.len(), initial_len);
        assert!(dispatcher.redo(&mut state).expect("redo duplicate"));
        assert_eq!(state.connections.len(), initial_len + 1);
    }

    #[test]
    fn config_store_encrypts_on_disk_and_persists_across_restarts() {
        let path = temp_config_path("store-enc");
        let store = ConfigStore::new(&path);

        let mut state = JumpWorkspaceState::with_samples();
        state.connections[0].ssh.jump_host.password = "super-secret-jump-pw".to_string();
        state.connections[0].ssh.target_password = "super-secret-target-pw".to_string();
        store.save(&state).expect("save encrypted");

        // Verify raw file on disk is encrypted and contains zero plaintext secrets or hostnames.
        let raw_on_disk = std::fs::read_to_string(&path).expect("read raw vault");
        assert!(raw_on_disk.contains("jump-server-vault"));
        assert!(raw_on_disk.contains("chacha20-poly1305"));
        assert!(!raw_on_disk.contains("super-secret-jump-pw"));
        assert!(!raw_on_disk.contains("super-secret-target-pw"));
        assert!(!raw_on_disk.contains("203.0.113.10"));

        // Simulate full application restart with a fresh ConfigStore instance.
        let restarted_store = ConfigStore::new(&path);
        let reloaded = restarted_store.load().expect("reload after restart");
        assert_eq!(state, reloaded);
        assert_eq!(
            reloaded.connections[0].ssh.jump_host.password,
            "super-secret-jump-pw"
        );
        assert_eq!(
            reloaded.connections[0].ssh.target_password,
            "super-secret-target-pw"
        );

        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(store.key_file_path());
    }

    #[test]
    fn config_store_auto_migrates_legacy_plaintext_to_encrypted() {
        let path = temp_config_path("store-migrate");
        let state = JumpWorkspaceState::with_samples();
        let legacy_json = serde_json::to_string_pretty(&state).expect("legacy json");
        std::fs::write(&path, legacy_json).expect("write legacy");

        let store = ConfigStore::new(&path);
        let loaded = store.load().expect("load and migrate");
        assert_eq!(state, loaded);

        // File must now be encrypted on disk.
        let raw_after = std::fs::read_to_string(&path).expect("read migrated");
        assert!(raw_after.contains("jump-server-vault"));
        assert!(!raw_after.contains("203.0.113.10"));

        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(store.key_file_path());
    }

    #[test]
    fn resolves_ephemeral_local_port_when_zero() {
        let port = resolve_and_check_local_port("127.0.0.1", 0).expect("free port");
        assert!(port > 0);
    }

    #[cfg(unix)]
    #[test]
    fn tunnel_manager_spawns_and_stops_process_cleanly() {
        let mut manager = TunnelManager::new();
        let profile = ConnectionProfile::sample_profiles().remove(0);

        let spec = CommandSpec {
            program: "sleep".to_string(),
            args: vec!["5".to_string()],
            working_dir: None,
            resolved_local_port: 3307,
            remote_endpoint: "127.0.0.1:3306".to_string(),
        };

        let snap = manager.spawn_with_spec(&profile, spec).expect("spawn");
        assert!(snap.status.is_active());
        assert_eq!(manager.active_count(), 1);

        let stopped = manager.stop_tunnel(&profile.id).expect("stop");
        assert!(stopped);
        assert_eq!(manager.active_count(), 0);
        assert!(!manager.status(&profile.id).is_active());
    }

    #[cfg(unix)]
    #[test]
    fn askpass_script_selects_jump_and_target_passwords_by_prompt() {
        let script = tunnel::create_unix_askpass_script().expect("create askpass");

        let out_jump = std::process::Command::new(&script)
            .arg("jump_user@203.0.113.10's password: ")
            .env("JUMP_SSH_JUMP_HOST", "203.0.113.10")
            .env("JUMP_SSH_PASS_JUMP", "jump-secret-123")
            .env("JUMP_SSH_PASS_TARGET", "target-secret-456")
            .output()
            .expect("run askpass for jump");
        assert!(out_jump.status.success());
        assert_eq!(
            String::from_utf8_lossy(&out_jump.stdout).trim(),
            "jump-secret-123"
        );

        let out_target = std::process::Command::new(&script)
            .arg("app_user@10.0.1.20's password: ")
            .env("JUMP_SSH_JUMP_HOST", "203.0.113.10")
            .env("JUMP_SSH_PASS_JUMP", "jump-secret-123")
            .env("JUMP_SSH_PASS_TARGET", "target-secret-456")
            .output()
            .expect("run askpass for target");
        assert!(out_target.status.success());
        assert_eq!(
            String::from_utf8_lossy(&out_target.stdout).trim(),
            "target-secret-456"
        );

        let _ = std::fs::remove_file(script);
    }

    #[test]
    fn builds_per_hop_ssh_config_cross_platform() {
        let mut profile = ConnectionProfile::new_terminal_default("conn-term-1");
        profile.name = "Demo Server".to_string();
        profile.terminal.host = "10.0.1.30".to_string();
        profile.terminal.username = "app_user".to_string();
        profile.terminal.password = "pw-test".to_string();
        profile.terminal.jump_host.enabled = true;
        profile.terminal.jump_host.host = "203.0.113.10".to_string();
        profile.terminal.jump_host.username = "jump1".to_string();
        profile.terminal.jump_host_2.enabled = true;
        profile.terminal.jump_host_2.host = "198.51.100.20".to_string();
        profile.terminal.jump_host_2.username = "jump2".to_string();

        let hops = profile.terminal.active_jump_hops();
        let (cfg_path, _) = terminal::write_per_hop_ssh_config(
            &hops,
            &profile.terminal.host,
            profile.terminal.port,
            &profile.terminal.username,
            "",
            None,
            true,
        )
        .expect("write per-hop ssh config");
        let cfg = std::fs::read_to_string(&cfg_path).expect("read ssh cfg");
        assert!(cfg.contains("Host jump_hop_1"));
        assert!(cfg.contains("HostName 203.0.113.10"));
        assert!(cfg.contains("Host jump_hop_2"));
        assert!(cfg.contains("ProxyJump jump_hop_1"));
        assert!(cfg.contains("Host jump_target"));
        assert!(cfg.contains("ProxyJump jump_hop_2"));
        assert!(cfg.contains("ConnectTimeout 15"));
        let _ = std::fs::remove_file(&cfg_path);

        #[cfg(unix)]
        {
            let spec = profile.build_command_spec(None).expect("spec");
            let launcher = terminal::build_unix_terminal_launcher_script(&profile, &spec.args)
                .expect("launcher");
            let content = std::fs::read_to_string(&launcher).expect("read launcher");
            assert!(content.contains("SSH_ASKPASS_REQUIRE=force"));
            assert!(content.contains("ssh -F "));
            assert!(content.contains("jump_target"));
            assert!(content.contains("trap 'rm -f"));
            let _ = std::fs::remove_file(&launcher);
        }
    }

    #[test]
    fn normalizes_single_line_openssh_private_key_and_rejects_invalid() {
        let one_line = "-----BEGIN OPENSSH PRIVATE KEY----- b3BlbnNzaC1rZXktdjEAAAAABG5vbmU= -----END OPENSSH PRIVATE KEY-----";
        let fixed = terminal::normalize_pem_private_key(one_line).expect("reformat");
        assert!(fixed.starts_with("-----BEGIN OPENSSH PRIVATE KEY-----\n"));
        assert!(fixed.ends_with("-----END OPENSSH PRIVATE KEY-----\n"));
        assert_eq!(fixed.lines().count(), 3);

        assert!(terminal::normalize_pem_private_key("not a key at all").is_err());
        assert!(
            terminal::normalize_pem_private_key("-----BEGIN OPENSSH PRIVATE KEY-----\nabc")
                .is_err()
        );
    }

    #[test]
    fn augmented_path_includes_platform_tool_directories() {
        let path = tunnel::build_augmented_path();
        #[cfg(target_os = "macos")]
        {
            assert!(path.contains("/opt/homebrew/bin"));
            assert!(path.contains("/usr/local/bin"));
        }
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            assert!(path.contains("/usr/local/bin"));
            assert!(path.contains("/snap/bin"));
        }
        #[cfg(target_os = "windows")]
        {
            assert!(!path.is_empty());
        }
    }

    #[cfg(unix)]
    #[test]
    fn kubectl_tunnel_auto_reconnects_after_lost_connection_and_stops_cleanly() {
        let marker = temp_config_path("k8s-reconnect-marker");
        let _ = std::fs::remove_file(&marker);

        let mut manager = TunnelManager::new();
        manager.set_reconnect_base_delay(std::time::Duration::from_millis(50));

        let profile = ConnectionProfile::sample_profiles().remove(1);
        assert_eq!(
            profile.protocol,
            jump_core::ConnectionProtocol::KubectlPortForward
        );

        let script = format!(
            "if [ ! -f '{m}' ]; then \
               touch '{m}'; \
               echo 'Forwarding from 127.0.0.1:5433 -> 5432'; \
               sleep 0.05; \
               echo 'error: lost connection to pod' >&2; \
               exit 1; \
             else \
               echo 'Forwarding from 127.0.0.1:5433 -> 5432'; \
               sleep 5; \
             fi",
            m = marker.display()
        );
        let spec = CommandSpec {
            program: "sh".to_string(),
            args: vec!["-c".to_string(), script],
            working_dir: None,
            resolved_local_port: 5433,
            remote_endpoint: "pod/postgres-0:5432".to_string(),
        };

        let first = manager.spawn_with_spec(&profile, spec).expect("spawn k8s");
        let first_pid = match first.status {
            jump_core::TunnelStatus::Running { pid, .. } => pid,
            other => panic!("expected Running on first spawn, got {other:?}"),
        };

        // Wait for first process to exit and trigger auto-reconnect into a new PID.
        let mut saw_reconnecting = false;
        let mut second_pid = None;
        for _ in 0..80 {
            std::thread::sleep(std::time::Duration::from_millis(25));
            manager.poll_statuses();
            match manager.status(&profile.id) {
                jump_core::TunnelStatus::Starting => {
                    saw_reconnecting = true;
                }
                jump_core::TunnelStatus::Running { pid, .. } if pid != first_pid => {
                    second_pid = Some(pid);
                    break;
                }
                _ => {}
            }
        }

        assert!(saw_reconnecting, "expected Starting/reconnecting state");
        assert!(
            second_pid.is_some(),
            "expected tunnel to auto-reconnect with a new PID; logs={:?}",
            manager.logs(&profile.id)
        );

        assert!(manager.stop_tunnel(&profile.id).expect("stop reconnected"));
        assert!(!manager.status(&profile.id).is_active());
        let _ = std::fs::remove_file(&marker);
    }

    #[cfg(unix)]
    #[test]
    fn kubectl_tunnel_does_not_reconnect_on_fatal_not_found_error() {
        let mut manager = TunnelManager::new();
        manager.set_reconnect_base_delay(std::time::Duration::from_millis(50));

        let profile = ConnectionProfile::sample_profiles().remove(1);
        let spec = CommandSpec {
            program: "sh".to_string(),
            args: vec![
                "-c".to_string(),
                "echo 'Error from server (NotFound): pods \"missing\" not found' >&2; sleep 0.05; exit 1"
                    .to_string(),
            ],
            working_dir: None,
            resolved_local_port: 5433,
            remote_endpoint: "pod/missing:5432".to_string(),
        };

        manager.spawn_with_spec(&profile, spec).expect("spawn");
        for _ in 0..40 {
            std::thread::sleep(std::time::Duration::from_millis(25));
            manager.poll_statuses();
            if matches!(
                manager.status(&profile.id),
                jump_core::TunnelStatus::Error { .. }
            ) {
                break;
            }
        }

        assert!(
            matches!(
                manager.status(&profile.id),
                jump_core::TunnelStatus::Error { .. }
            ),
            "expected immediate Error on NotFound, got {:?}",
            manager.status(&profile.id)
        );
    }
}
