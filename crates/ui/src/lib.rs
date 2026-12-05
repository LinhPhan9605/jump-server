#![forbid(unsafe_code)]

//! `jump-ui`: Headless UI state machine, connection editor form, filtering,
//! and deterministic text-frame renderer (offline testable without GPU).

pub mod editor_form;

pub use editor_form::ConnectionEditorForm;

use std::path::Path;

use jump_core::{
    AppLanguage, ConnectionProfile, ConnectionProtocol, CoreResult, EnvironmentTag, JumpError,
    JumpWorkspaceState, TunnelStatus, parse_quick_connect,
};
use jump_engine::{
    CommandDispatcher, ConfigStore, CreateGroupCommand, DeleteConnectionCommand,
    DeleteGroupCommand, DuplicateConnectionCommand, EventBus, TunnelManager, TunnelSnapshot,
    UpsertConnectionCommand, launch_ssh_terminal,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidebarView {
    /// Termius-style SSH Server Hosts (interactive terminal sessions).
    Hosts,
    /// TablePlus-style Port Forwarding tunnels (SSH -L/-J & kubectl port-forward).
    Connections,
    /// Currently running active tunnels.
    ActiveTunnels,
}

/// Complete headless controller backing both the native `eframe` GUI and `--headless` mode.
pub struct JumpAppShell {
    pub state: JumpWorkspaceState,
    pub store: ConfigStore,
    pub dispatcher: CommandDispatcher,
    pub bus: EventBus,
    pub tunnels: TunnelManager,

    pub sidebar_view: SidebarView,
    pub search_query: String,
    pub env_filter: Option<EnvironmentTag>,
    pub group_filter: Option<String>,
    pub editor_modal: Option<ConnectionEditorForm>,
    pub new_group_modal_open: bool,
    pub new_group_name: String,
    pub show_log_drawer: bool,
    pub status_toast: Option<String>,
}

impl JumpAppShell {
    pub fn open(config_path: impl AsRef<Path>) -> CoreResult<Self> {
        let store = ConfigStore::new(config_path.as_ref());
        let state = store.load_or_init_samples()?;
        Ok(Self {
            state,
            store,
            dispatcher: CommandDispatcher::default(),
            bus: EventBus::default(),
            tunnels: TunnelManager::new(),
            sidebar_view: SidebarView::Connections,
            search_query: String::new(),
            env_filter: None,
            group_filter: None,
            editor_modal: None,
            new_group_modal_open: false,
            new_group_name: String::new(),
            show_log_drawer: true,
            status_toast: None,
        })
    }

    pub fn open_default() -> CoreResult<Self> {
        Self::open(ConfigStore::default_path())
    }

    pub fn language(&self) -> AppLanguage {
        self.state.language
    }

    pub fn set_language(&mut self, lang: AppLanguage) {
        if self.state.language != lang {
            self.state.language = lang;
            let _ = self.store.save(&self.state);
        }
    }

    pub fn filtered_connections(&self) -> Vec<&ConnectionProfile> {
        self.state
            .connections
            .iter()
            .filter(|conn| {
                if let Some(env) = self.env_filter
                    && conn.environment != env
                {
                    return false;
                }
                if let Some(grp) = &self.group_filter
                    && conn.group_id.as_deref() != Some(grp.as_str())
                {
                    return false;
                }
                match self.sidebar_view {
                    SidebarView::Hosts => {
                        if !conn.protocol.is_terminal() {
                            return false;
                        }
                    }
                    SidebarView::Connections => {
                        if conn.protocol.is_terminal() {
                            return false;
                        }
                    }
                    SidebarView::ActiveTunnels => {
                        if !self.tunnels.status(&conn.id).is_active() {
                            return false;
                        }
                    }
                }
                conn.matches_query(&self.search_query)
            })
            .collect()
    }

    pub fn selected_connection(&self) -> Option<&ConnectionProfile> {
        let id = self.state.selected_connection_id.as_deref()?;
        self.state.find_connection(id)
    }

    pub fn select_connection(&mut self, id: &str) {
        if self.state.find_connection(id).is_some() {
            self.state.selected_connection_id = Some(id.to_string());
        }
    }

    pub fn open_new_connection_modal(&mut self, protocol: ConnectionProtocol) {
        let mut form = ConnectionEditorForm::new_for_protocol(protocol);
        form.group_id = self.group_filter.clone();
        self.editor_modal = Some(form);
    }

    pub fn open_edit_connection_modal(&mut self, id: &str) -> CoreResult<()> {
        let Some(profile) = self.state.find_connection(id) else {
            return Err(JumpError::NotFound(format!("kết nối '{id}'")));
        };
        self.editor_modal = Some(ConnectionEditorForm::from_profile(profile));
        Ok(())
    }

    pub fn close_editor_modal(&mut self) {
        self.editor_modal = None;
    }

    /// Saves the currently open editor modal via `CommandDispatcher`, persists to disk,
    /// and optionally starts the tunnel immediately ("Lưu & Kết nối ngay").
    pub fn save_editor_modal(&mut self, connect_after: bool) -> CoreResult<String> {
        let Some(form) = self.editor_modal.as_ref() else {
            return Err(JumpError::InvalidInput("Không có form đang mở".to_string()));
        };

        let id = match &form.editing_id {
            Some(existing) => existing.clone(),
            None => self.state.next_connection_id(&form.name),
        };

        let profile = match form.to_profile(id.clone()) {
            Ok(p) => p,
            Err(err) => {
                if let Some(modal) = self.editor_modal.as_mut() {
                    modal.validation_error = Some(err.to_string());
                }
                return Err(err);
            }
        };

        self.dispatcher.dispatch_and_publish(
            &mut self.state,
            Box::new(UpsertConnectionCommand::new(profile.clone())),
            &mut self.bus,
        )?;
        self.store.save(&self.state)?;
        self.editor_modal = None;

        if connect_after {
            if profile.protocol.is_terminal() {
                let msg = launch_ssh_terminal(&profile)?;
                self.status_toast = Some(msg);
            } else {
                let _ = self.tunnels.stop_tunnel(&id);
                let snap = self.tunnels.start_tunnel(&profile)?;
                self.show_log_drawer = true;
                self.status_toast = Some(format!(
                    "Đã lưu & mở cổng 127.0.0.1:{} cho '{}'",
                    snap.local_port, profile.name
                ));
            }
        } else {
            self.status_toast = Some(format!("Đã lưu kết nối '{}'", profile.name));
        }

        Ok(id)
    }

    pub fn duplicate_connection(&mut self, id: &str) -> CoreResult<()> {
        self.dispatcher.dispatch_and_publish(
            &mut self.state,
            Box::new(DuplicateConnectionCommand::new(id)),
            &mut self.bus,
        )?;
        self.store.save(&self.state)?;
        self.status_toast = Some("Đã nhân bản kết nối".to_string());
        Ok(())
    }

    pub fn delete_connection(&mut self, id: &str) -> CoreResult<()> {
        let _ = self.tunnels.stop_tunnel(id);
        self.dispatcher.dispatch_and_publish(
            &mut self.state,
            Box::new(DeleteConnectionCommand::new(id)),
            &mut self.bus,
        )?;
        self.store.save(&self.state)?;
        self.status_toast = Some("Đã xoá kết nối (có thể hoàn tác Ctrl/Cmd+Z)".to_string());
        Ok(())
    }

    pub fn create_group(&mut self, name: String) -> CoreResult<()> {
        self.dispatcher.dispatch_and_publish(
            &mut self.state,
            Box::new(CreateGroupCommand::new(name.clone())),
            &mut self.bus,
        )?;
        self.store.save(&self.state)?;
        self.new_group_modal_open = false;
        self.new_group_name.clear();
        self.status_toast = Some(format!("Đã tạo thư mục '{}'", name.trim()));
        Ok(())
    }

    pub fn delete_group(&mut self, group_id: &str) -> CoreResult<()> {
        if self.group_filter.as_deref() == Some(group_id) {
            self.group_filter = None;
        }
        self.dispatcher.dispatch_and_publish(
            &mut self.state,
            Box::new(DeleteGroupCommand::new(group_id)),
            &mut self.bus,
        )?;
        self.store.save(&self.state)?;
        self.status_toast = Some("Đã xoá thư mục".to_string());
        Ok(())
    }

    pub fn toggle_group_collapsed(&mut self, group_id: &str) -> CoreResult<()> {
        if let Some(grp) = self.state.groups.iter_mut().find(|g| g.id == group_id) {
            grp.collapsed = !grp.collapsed;
            self.store.save(&self.state)?;
        }
        Ok(())
    }

    /// Opens an interactive native SSH terminal for a saved Host profile (Termius-style).
    pub fn open_ssh_terminal(&mut self, id: &str) -> CoreResult<String> {
        let Some(profile) = self.state.find_connection(id).cloned() else {
            return Err(JumpError::NotFound(format!("host '{id}'")));
        };
        self.state.selected_connection_id = Some(profile.id.clone());
        let msg = launch_ssh_terminal(&profile)?;
        self.status_toast = Some(msg.clone());
        Ok(msg)
    }

    /// Parses Termius-style quick connect (`user@host` or `ssh ...`) and launches Terminal immediately.
    pub fn quick_connect_ssh(&mut self, raw_input: &str) -> CoreResult<String> {
        let parsed = parse_quick_connect(raw_input)?;
        let mut profile = ConnectionProfile::new_terminal_default("quick-connect");
        parsed.apply_to_profile(&mut profile, true);
        profile.protocol = ConnectionProtocol::SshTerminal;
        let msg = launch_ssh_terminal(&profile)?;
        self.status_toast = Some(msg.clone());
        Ok(msg)
    }

    pub fn host_count(&self) -> usize {
        self.state
            .connections
            .iter()
            .filter(|c| c.protocol.is_terminal())
            .count()
    }

    pub fn tunnel_profile_count(&self) -> usize {
        self.state
            .connections
            .iter()
            .filter(|c| !c.protocol.is_terminal())
            .count()
    }

    pub fn start_tunnel(&mut self, id: &str) -> CoreResult<TunnelSnapshot> {
        let Some(profile) = self.state.find_connection(id).cloned() else {
            return Err(JumpError::NotFound(format!("kết nối '{id}'")));
        };
        let snap = self.tunnels.start_tunnel(&profile)?;
        self.state.selected_connection_id = Some(profile.id.clone());
        self.show_log_drawer = true;
        self.status_toast = Some(format!(
            "Đã kết nối '{}' tại 127.0.0.1:{}",
            profile.name, snap.local_port
        ));
        Ok(snap)
    }

    pub fn stop_tunnel(&mut self, id: &str) -> CoreResult<bool> {
        let stopped = self.tunnels.stop_tunnel(id)?;
        if stopped {
            self.status_toast = Some("Đã ngắt tunnel".to_string());
        }
        Ok(stopped)
    }

    /// Toggles a connection tunnel on/off. Returns `true` if now running, `false` if stopped.
    pub fn toggle_tunnel(&mut self, id: &str) -> CoreResult<bool> {
        if self.tunnels.status(id).is_active() {
            self.stop_tunnel(id)?;
            Ok(false)
        } else {
            self.start_tunnel(id)?;
            Ok(true)
        }
    }

    pub fn stop_all_tunnels(&mut self) -> usize {
        let stopped = self.tunnels.stop_all();
        self.status_toast = Some(format!("Đã dừng {stopped} tunnel đang chạy"));
        stopped
    }

    pub fn undo(&mut self) -> CoreResult<bool> {
        let changed = self.dispatcher.undo(&mut self.state)?;
        if changed {
            self.store.save(&self.state)?;
            self.status_toast = Some("Đã hoàn tác".to_string());
        }
        Ok(changed)
    }

    pub fn redo(&mut self) -> CoreResult<bool> {
        let changed = self.dispatcher.redo(&mut self.state)?;
        if changed {
            self.store.save(&self.state)?;
            self.status_toast = Some("Đã làm lại".to_string());
        }
        Ok(changed)
    }

    pub fn poll_tunnels(&mut self) {
        self.tunnels.poll_statuses();
    }

    pub fn tunnel_status(&self, id: &str) -> TunnelStatus {
        self.tunnels.status(id)
    }

    /// Deterministic text snapshot for `--headless` mode and automated UI tests.
    pub fn render_text_frame(&self) -> String {
        let mut out = String::new();
        out.push_str("=== JumpServer (Headless Snapshot) ===\n");
        out.push_str(&format!(
            "Config: {} | Total: {} | Active Tunnels: {}\n",
            self.store.path().display(),
            self.state.connections.len(),
            self.tunnels.active_count()
        ));
        if !self.search_query.is_empty() {
            out.push_str(&format!("Search: '{}'\n", self.search_query));
        }
        out.push_str("--------------------------------------\n");
        for conn in self.filtered_connections() {
            let status = self.tunnels.status(&conn.id);
            let marker = if self.state.selected_connection_id.as_deref() == Some(&conn.id) {
                ">"
            } else {
                " "
            };
            out.push_str(&format!(
                "{marker} [{}] {} [{}] ({})\n    {}\n    $ {}\n",
                conn.service.short_badge(),
                conn.name,
                conn.environment.as_str(),
                status.label(),
                conn.subtitle(),
                conn.command_preview()
            ));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::*;

    fn temp_path(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        std::env::temp_dir().join(format!("jump-ui-test-{tag}-{nanos}.json"))
    }

    #[test]
    fn editor_form_auto_parses_ssh_and_saves_to_shell() {
        let path = temp_path("editor-ssh");
        let mut shell = JumpAppShell::open(&path).expect("open shell");
        assert_eq!(shell.state.connections.len(), 3);

        shell.open_new_connection_modal(ConnectionProtocol::SshTunnel);
        if let Some(modal) = shell.editor_modal.as_mut() {
            modal.paste_command_input = "ssh -i ./prod-key -J bastion@10.0.0.1 app@10.0.1.5 -L 3308:127.0.0.1:3306 -N".to_string();
            modal.apply_pasted_command().expect("parse");
            modal.name = "Prod MySQL".to_string();
        }
        let created_id = shell.save_editor_modal(false).expect("save");
        assert_eq!(shell.state.connections.len(), 4);
        let saved = shell.state.find_connection(&created_id).expect("found");
        assert_eq!(saved.ssh.local_port, 3308);
        assert_eq!(saved.ssh.jump_host.host, "10.0.0.1");

        let frame = shell.render_text_frame();
        assert!(frame.contains("Prod MySQL"));

        let key_path = shell.store.key_file_path();
        let _ = std::fs::remove_file(path);
        let _ = std::fs::remove_file(key_path);
    }

    #[test]
    fn editor_form_auto_parses_kubectl_command() {
        let mut form = ConnectionEditorForm::new_for_protocol(ConnectionProtocol::SshTunnel);
        form.paste_command_input =
            "kubectl port-forward -n my-app-dev pod/postgres-0 5433:5432".to_string();
        form.apply_pasted_command().expect("parse kubectl");

        assert_eq!(form.protocol, ConnectionProtocol::KubectlPortForward);
        assert_eq!(form.k8s_namespace, "my-app-dev");
        assert_eq!(form.k8s_resource, "pod/postgres-0");
        assert_eq!(form.k8s_local_port_str, "5433");
        assert_eq!(form.k8s_remote_port_str, "5432");
        assert_eq!(
            form.live_command_preview(),
            "kubectl port-forward -n my-app-dev pod/postgres-0 5433:5432"
        );
    }
}
