use jump_core::{
    ConnectionProfile, ConnectionProtocol, CoreResult, EnvironmentTag, HostIconKind, JumpError,
    JumpHostConfig, KubectlPortForwardConfig, ServiceKind, SshTerminalConfig, SshTunnelConfig,
    TerminalApp, parse_command_line, tokenize_shell,
};

/// State for the "Chỉnh sửa kết nối" modal dialog (styled after user's reference screenshot).
#[derive(Debug, Clone)]
pub struct ConnectionEditorForm {
    pub editing_id: Option<String>,
    pub paste_command_input: String,
    pub parse_feedback: Option<Result<String, String>>,
    pub show_passwords: bool,

    pub name: String,
    pub service: ServiceKind,
    pub environment: EnvironmentTag,
    pub group_id: Option<String>,
    pub protocol: ConnectionProtocol,

    // SSH Tunnel fields (Steps 1 & 2)
    pub ssh_enabled: bool,
    pub jump_enabled: bool,
    pub jump_host: String,
    pub jump_port_str: String,
    pub jump_username: String,
    pub jump_password: String,
    pub jump_private_key: String,

    pub jump2_enabled: bool,
    pub jump2_host: String,
    pub jump2_port_str: String,
    pub jump2_username: String,
    pub jump2_password: String,
    pub jump2_private_key: String,

    pub use_shared_jump_password: bool,
    pub target_host: String,
    pub target_port_str: String,
    pub target_username: String,
    pub target_password: String,
    pub private_key_path: String,
    pub local_bind_address: String,
    pub local_port_str: String,
    pub remote_host: String,
    pub remote_port_str: String,
    pub no_remote_command: bool,
    pub working_dir: String,
    pub ssh_extra_args_str: String,

    // Kubernetes port-forward fields
    pub k8s_namespace: String,
    pub k8s_resource: String,
    pub k8s_local_port_str: String,
    pub k8s_remote_port_str: String,
    pub k8s_context: String,
    pub k8s_kubeconfig: String,
    pub k8s_address: String,
    pub k8s_extra_args_str: String,

    // SSH Terminal Host fields (Termius-style)
    pub term_host: String,
    pub term_port_str: String,
    pub term_username: String,
    pub term_password: String,
    pub term_private_key: String,
    pub term_jump_enabled: bool,
    pub term_jump_host: String,
    pub term_jump_port_str: String,
    pub term_jump_username: String,
    pub term_jump_password: String,
    pub term_jump_private_key: String,
    pub term_jump2_enabled: bool,
    pub term_jump2_host: String,
    pub term_jump2_port_str: String,
    pub term_jump2_username: String,
    pub term_jump2_password: String,
    pub term_jump2_private_key: String,
    pub term_use_shared_jump_password: bool,
    pub term_startup_command: String,
    pub term_working_dir: String,
    pub term_tags_str: String,
    pub term_icon: HostIconKind,
    pub term_app: TerminalApp,
    pub term_extra_args_str: String,

    pub notes: String,
    pub validation_error: Option<String>,
}

impl ConnectionEditorForm {
    pub fn new_for_protocol(protocol: ConnectionProtocol) -> Self {
        let profile = match protocol {
            ConnectionProtocol::SshTunnel => ConnectionProfile::new_ssh_default("draft"),
            ConnectionProtocol::KubectlPortForward => {
                ConnectionProfile::new_kubectl_default("draft")
            }
            ConnectionProtocol::SshTerminal => ConnectionProfile::new_terminal_default("draft"),
        };
        let mut form = Self::from_profile(&profile);
        form.editing_id = None;
        form
    }

    pub fn from_profile(profile: &ConnectionProfile) -> Self {
        let paste_hint = if !profile.raw_command_hint.trim().is_empty() {
            profile.raw_command_hint.clone()
        } else if !profile.name.trim().is_empty() {
            profile.command_preview()
        } else {
            String::new()
        };

        Self {
            editing_id: Some(profile.id.clone()),
            paste_command_input: paste_hint,
            parse_feedback: None,
            show_passwords: false,

            name: profile.name.clone(),
            service: profile.service,
            environment: profile.environment,
            group_id: profile.group_id.clone(),
            protocol: profile.protocol,

            ssh_enabled: profile.ssh.enabled,
            jump_enabled: profile.ssh.jump_host.enabled,
            jump_host: profile.ssh.jump_host.host.clone(),
            jump_port_str: profile.ssh.jump_host.port.to_string(),
            jump_username: profile.ssh.jump_host.username.clone(),
            jump_password: profile.ssh.jump_host.password.clone(),
            jump_private_key: profile.ssh.jump_host.private_key_path.clone(),

            jump2_enabled: profile.ssh.jump_host_2.enabled,
            jump2_host: profile.ssh.jump_host_2.host.clone(),
            jump2_port_str: profile.ssh.jump_host_2.port.to_string(),
            jump2_username: profile.ssh.jump_host_2.username.clone(),
            jump2_password: profile.ssh.jump_host_2.password.clone(),
            jump2_private_key: profile.ssh.jump_host_2.private_key_path.clone(),

            use_shared_jump_password: profile.ssh.use_shared_jump_password,
            target_host: profile.ssh.target_host.clone(),
            target_port_str: profile.ssh.target_port.to_string(),
            target_username: profile.ssh.target_username.clone(),
            target_password: profile.ssh.target_password.clone(),
            private_key_path: profile.ssh.private_key_path.clone(),
            local_bind_address: profile.ssh.local_bind_address.clone(),
            local_port_str: profile.ssh.local_port.to_string(),
            remote_host: profile.ssh.remote_host.clone(),
            remote_port_str: profile.ssh.remote_port.to_string(),
            no_remote_command: profile.ssh.no_remote_command,
            working_dir: profile.ssh.working_dir.clone(),
            ssh_extra_args_str: profile.ssh.extra_args.join(" "),

            k8s_namespace: profile.kubectl.namespace.clone(),
            k8s_resource: profile.kubectl.resource.clone(),
            k8s_local_port_str: profile.kubectl.local_port.to_string(),
            k8s_remote_port_str: profile.kubectl.remote_port.to_string(),
            k8s_context: profile.kubectl.context.clone(),
            k8s_kubeconfig: profile.kubectl.kubeconfig.clone(),
            k8s_address: profile.kubectl.address.clone(),
            k8s_extra_args_str: profile.kubectl.extra_args.join(" "),

            term_host: profile.terminal.host.clone(),
            term_port_str: profile.terminal.port.to_string(),
            term_username: profile.terminal.username.clone(),
            term_password: profile.terminal.password.clone(),
            term_private_key: profile.terminal.private_key_path.clone(),
            term_jump_enabled: profile.terminal.jump_host.enabled,
            term_jump_host: profile.terminal.jump_host.host.clone(),
            term_jump_port_str: profile.terminal.jump_host.port.to_string(),
            term_jump_username: profile.terminal.jump_host.username.clone(),
            term_jump_password: profile.terminal.jump_host.password.clone(),
            term_jump_private_key: profile.terminal.jump_host.private_key_path.clone(),
            term_jump2_enabled: profile.terminal.jump_host_2.enabled,
            term_jump2_host: profile.terminal.jump_host_2.host.clone(),
            term_jump2_port_str: profile.terminal.jump_host_2.port.to_string(),
            term_jump2_username: profile.terminal.jump_host_2.username.clone(),
            term_jump2_password: profile.terminal.jump_host_2.password.clone(),
            term_jump2_private_key: profile.terminal.jump_host_2.private_key_path.clone(),
            term_use_shared_jump_password: profile.terminal.use_shared_jump_password,
            term_startup_command: profile.terminal.startup_command.clone(),
            term_working_dir: profile.terminal.working_dir.clone(),
            term_tags_str: profile.terminal.tags.join(", "),
            term_icon: profile.terminal.icon,
            term_app: profile.terminal.terminal_app,
            term_extra_args_str: profile.terminal.extra_args.join(" "),

            notes: profile.notes.clone(),
            validation_error: None,
        }
    }

    /// Runs the command parser on `paste_command_input` and auto-fills all form fields.
    pub fn apply_pasted_command(&mut self) -> Result<String, String> {
        match parse_command_line(&self.paste_command_input) {
            Ok(parsed) => {
                if self.name.trim().is_empty() {
                    self.name = parsed.suggested_name.clone();
                }
                self.service = parsed.service;
                self.environment = parsed.environment;
                self.protocol = parsed.protocol;

                if let Some(ssh) = parsed.ssh {
                    self.ssh_enabled = ssh.enabled;
                    self.jump_enabled = ssh.jump_host.enabled;
                    self.jump_host = ssh.jump_host.host;
                    self.jump_port_str = ssh.jump_host.port.to_string();
                    self.jump_username = ssh.jump_host.username;
                    if !ssh.jump_host.private_key_path.is_empty() {
                        self.jump_private_key = ssh.jump_host.private_key_path;
                    }
                    self.jump2_enabled = ssh.jump_host_2.enabled;
                    self.jump2_host = ssh.jump_host_2.host;
                    self.jump2_port_str = ssh.jump_host_2.port.to_string();
                    self.jump2_username = ssh.jump_host_2.username;
                    if !ssh.jump_host_2.private_key_path.is_empty() {
                        self.jump2_private_key = ssh.jump_host_2.private_key_path;
                    }

                    self.target_host = ssh.target_host;
                    self.target_port_str = ssh.target_port.to_string();
                    self.target_username = ssh.target_username;
                    self.private_key_path = ssh.private_key_path;
                    self.local_bind_address = ssh.local_bind_address;
                    self.local_port_str = ssh.local_port.to_string();
                    self.remote_host = ssh.remote_host;
                    self.remote_port_str = ssh.remote_port.to_string();
                    self.no_remote_command = ssh.no_remote_command;
                    self.ssh_extra_args_str = ssh.extra_args.join(" ");
                }

                if let Some(k8s) = parsed.kubectl {
                    self.k8s_namespace = k8s.namespace;
                    self.k8s_resource = k8s.resource;
                    self.k8s_local_port_str = k8s.local_port.to_string();
                    self.k8s_remote_port_str = k8s.remote_port.to_string();
                    self.k8s_context = k8s.context;
                    self.k8s_kubeconfig = k8s.kubeconfig;
                    self.k8s_address = k8s.address;
                    self.k8s_extra_args_str = k8s.extra_args.join(" ");
                }

                if let Some(term) = parsed.terminal {
                    self.term_host = term.host;
                    self.term_port_str = term.port.to_string();
                    self.term_username = term.username;
                    self.term_private_key = term.private_key_path;
                    self.term_jump_enabled = term.jump_host.enabled;
                    self.term_jump_host = term.jump_host.host;
                    self.term_jump_port_str = term.jump_host.port.to_string();
                    self.term_jump_username = term.jump_host.username;
                    self.term_jump2_enabled = term.jump_host_2.enabled;
                    self.term_jump2_host = term.jump_host_2.host;
                    self.term_jump2_port_str = term.jump_host_2.port.to_string();
                    self.term_jump2_username = term.jump_host_2.username;
                    self.term_startup_command = term.startup_command;
                    self.term_extra_args_str = term.extra_args.join(" ");
                }

                self.validation_error = None;
                let msg = format!(
                    "Đã phân tích tự động ({}) thành công!",
                    self.protocol.display_name()
                );
                self.parse_feedback = Some(Ok(msg.clone()));
                Ok(msg)
            }
            Err(err) => {
                let msg = err.to_string();
                self.parse_feedback = Some(Err(msg.clone()));
                Err(msg)
            }
        }
    }

    /// Converts current form fields into a validated [`ConnectionProfile`].
    pub fn to_profile(&self, id: String) -> CoreResult<ConnectionProfile> {
        let jump_port = parse_u16_field(&self.jump_port_str, "Jump Host 1 Port", 22, false)?;
        let jump2_port = parse_u16_field(&self.jump2_port_str, "Jump Host 2 Port", 22, false)?;
        let target_port = parse_u16_field(&self.target_port_str, "Target SSH Port", 22, false)?;
        let ssh_local_port = parse_u16_field(&self.local_port_str, "Local Port", 0, true)?;
        let ssh_remote_port = parse_u16_field(
            &self.remote_port_str,
            "Remote DB Port",
            self.service.default_remote_port(),
            false,
        )?;
        let k8s_local_port = parse_u16_field(&self.k8s_local_port_str, "K8s Local Port", 0, true)?;
        let k8s_remote_port = parse_u16_field(
            &self.k8s_remote_port_str,
            "K8s Remote Port",
            self.service.default_remote_port(),
            false,
        )?;
        let term_port = parse_u16_field(&self.term_port_str, "SSH Port", 22, false)?;
        let term_jump_port =
            parse_u16_field(&self.term_jump_port_str, "Jump Host 1 Port", 22, false)?;
        let term_jump2_port =
            parse_u16_field(&self.term_jump2_port_str, "Jump Host 2 Port", 22, false)?;

        let ssh_extra = split_extra_args(&self.ssh_extra_args_str)?;
        let k8s_extra = split_extra_args(&self.k8s_extra_args_str)?;
        let term_extra = split_extra_args(&self.term_extra_args_str)?;
        let term_tags: Vec<String> = self
            .term_tags_str
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();

        let profile = ConnectionProfile {
            id,
            name: self.name.trim().to_string(),
            service: self.service,
            environment: self.environment,
            group_id: self.group_id.clone(),
            protocol: self.protocol,
            ssh: SshTunnelConfig {
                enabled: self.ssh_enabled,
                jump_host: JumpHostConfig {
                    enabled: self.jump_enabled,
                    host: self.jump_host.trim().to_string(),
                    port: jump_port,
                    username: self.jump_username.trim().to_string(),
                    password: self.jump_password.clone(),
                    private_key_path: self.jump_private_key.trim().to_string(),
                },
                jump_host_2: JumpHostConfig {
                    enabled: self.jump_enabled && self.jump2_enabled,
                    host: self.jump2_host.trim().to_string(),
                    port: jump2_port,
                    username: self.jump2_username.trim().to_string(),
                    password: self.jump2_password.clone(),
                    private_key_path: self.jump2_private_key.trim().to_string(),
                },
                use_shared_jump_password: self.use_shared_jump_password,
                target_host: self.target_host.trim().to_string(),
                target_port,
                target_username: self.target_username.trim().to_string(),
                target_password: self.target_password.clone(),
                private_key_path: self.private_key_path.trim().to_string(),
                local_bind_address: if self.local_bind_address.trim().is_empty() {
                    "127.0.0.1".to_string()
                } else {
                    self.local_bind_address.trim().to_string()
                },
                local_port: ssh_local_port,
                remote_host: if self.remote_host.trim().is_empty() {
                    "127.0.0.1".to_string()
                } else {
                    self.remote_host.trim().to_string()
                },
                remote_port: ssh_remote_port,
                no_remote_command: self.no_remote_command,
                working_dir: self.working_dir.trim().to_string(),
                extra_args: ssh_extra,
            },
            kubectl: KubectlPortForwardConfig {
                namespace: self.k8s_namespace.trim().to_string(),
                resource: self.k8s_resource.trim().to_string(),
                local_port: k8s_local_port,
                remote_port: k8s_remote_port,
                context: self.k8s_context.trim().to_string(),
                kubeconfig: self.k8s_kubeconfig.trim().to_string(),
                address: if self.k8s_address.trim().is_empty() {
                    "127.0.0.1".to_string()
                } else {
                    self.k8s_address.trim().to_string()
                },
                extra_args: k8s_extra,
            },
            terminal: SshTerminalConfig {
                host: self.term_host.trim().to_string(),
                port: term_port,
                username: self.term_username.trim().to_string(),
                password: self.term_password.clone(),
                private_key_path: self.term_private_key.trim().to_string(),
                jump_host: JumpHostConfig {
                    enabled: self.term_jump_enabled,
                    host: self.term_jump_host.trim().to_string(),
                    port: term_jump_port,
                    username: self.term_jump_username.trim().to_string(),
                    password: self.term_jump_password.clone(),
                    private_key_path: self.term_jump_private_key.trim().to_string(),
                },
                jump_host_2: JumpHostConfig {
                    enabled: self.term_jump_enabled && self.term_jump2_enabled,
                    host: self.term_jump2_host.trim().to_string(),
                    port: term_jump2_port,
                    username: self.term_jump2_username.trim().to_string(),
                    password: self.term_jump2_password.clone(),
                    private_key_path: self.term_jump2_private_key.trim().to_string(),
                },
                use_shared_jump_password: self.term_use_shared_jump_password,
                startup_command: self.term_startup_command.trim().to_string(),
                working_dir: self.term_working_dir.trim().to_string(),
                tags: term_tags,
                icon: self.term_icon,
                terminal_app: self.term_app,
                extra_args: term_extra,
            },
            notes: self.notes.trim().to_string(),
            raw_command_hint: self.paste_command_input.trim().to_string(),
        };

        profile.validate()?;
        Ok(profile)
    }

    /// Generates a live command preview string for display inside the modal footer.
    pub fn live_command_preview(&self) -> String {
        let mut preview_copy = self.clone();
        if preview_copy.name.trim().is_empty() {
            preview_copy.name = "preview".to_string();
        }
        match preview_copy.to_profile("preview".to_string()) {
            Ok(profile) => profile.command_preview(),
            Err(err) => format!("# {err}"),
        }
    }
}

fn parse_u16_field(raw: &str, label: &str, default_if_empty: u16, allow_zero: bool) -> CoreResult<u16> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(default_if_empty);
    }
    let val = trimmed.parse::<u16>().map_err(|_| {
        JumpError::InvalidInput(format!("{label} phải là số nguyên 0..65535 (nhận '{trimmed}')"))
    })?;
    if !allow_zero && val == 0 {
        return Err(JumpError::InvalidInput(format!("{label} phải lớn hơn 0")));
    }
    Ok(val)
}

fn split_extra_args(raw: &str) -> CoreResult<Vec<String>> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    tokenize_shell(trimmed)
}
