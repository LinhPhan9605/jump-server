use serde::{Deserialize, Serialize};

use crate::command_builder::{CommandSpec, build_command_spec};
use crate::error::{CoreResult, JumpError};

/// Target database / service badge kind (inspired by TablePlus circular badges).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ServiceKind {
    MySql,
    PostgreSql,
    Redis,
    MongoDb,
    Kubernetes,
    HttpApi,
    GenericTcp,
}

impl ServiceKind {
    pub const fn all() -> &'static [Self] {
        &[
            Self::MySql,
            Self::PostgreSql,
            Self::Redis,
            Self::MongoDb,
            Self::Kubernetes,
            Self::HttpApi,
            Self::GenericTcp,
        ]
    }

    pub const fn short_badge(self) -> &'static str {
        match self {
            Self::MySql => "Ms",
            Self::PostgreSql => "Pg",
            Self::Redis => "Rd",
            Self::MongoDb => "Mg",
            Self::Kubernetes => "K8",
            Self::HttpApi => "Ht",
            Self::GenericTcp => "SH",
        }
    }

    pub const fn display_name(self) -> &'static str {
        match self {
            Self::MySql => "MySQL / MariaDB",
            Self::PostgreSql => "PostgreSQL",
            Self::Redis => "Redis",
            Self::MongoDb => "MongoDB",
            Self::Kubernetes => "Kubernetes",
            Self::HttpApi => "HTTP / API",
            Self::GenericTcp => "SSH / TCP",
        }
    }

    pub const fn default_remote_port(self) -> u16 {
        match self {
            Self::MySql => 3306,
            Self::PostgreSql => 5432,
            Self::Redis => 6379,
            Self::MongoDb => 27017,
            Self::Kubernetes => 6443,
            Self::HttpApi => 8080,
            Self::GenericTcp => 22,
        }
    }

    pub fn infer_from_hint(resource_or_name: &str, remote_port: u16) -> Self {
        let lower = resource_or_name.to_ascii_lowercase();
        if lower.contains("postgres") || lower.contains("psql") || remote_port == 5432 {
            return Self::PostgreSql;
        }
        if lower.contains("mysql") || lower.contains("mariadb") || remote_port == 3306 {
            return Self::MySql;
        }
        if lower.contains("redis") || remote_port == 6379 {
            return Self::Redis;
        }
        if lower.contains("mongo") || remote_port == 27017 {
            return Self::MongoDb;
        }
        if matches!(remote_port, 80 | 443 | 3000 | 8000 | 8080 | 8443) {
            return Self::HttpApi;
        }
        Self::GenericTcp
    }
}

/// Environment tag pill displayed beside connection names (TablePlus style).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum EnvironmentTag {
    Local,
    Development,
    Staging,
    Production,
}

impl EnvironmentTag {
    pub const fn all() -> &'static [Self] {
        &[
            Self::Local,
            Self::Development,
            Self::Staging,
            Self::Production,
        ]
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Local => "local",
            Self::Development => "development",
            Self::Staging => "staging",
            Self::Production => "production",
        }
    }

    pub fn infer_from_text(text: &str) -> Self {
        let lower = text.to_ascii_lowercase();
        if lower.contains("prod") {
            Self::Production
        } else if lower.contains("stag") || lower.contains("uat") {
            Self::Staging
        } else if lower.contains("dev") {
            Self::Development
        } else {
            Self::Local
        }
    }
}

/// Tunnel / session protocol mechanism.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ConnectionProtocol {
    SshTunnel,
    KubectlPortForward,
    SshTerminal,
}

impl ConnectionProtocol {
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::SshTunnel => "SSH Tunnel (-L / -J)",
            Self::KubectlPortForward => "Kubernetes (kubectl port-forward)",
            Self::SshTerminal => "SSH Terminal (Server)",
        }
    }

    pub const fn is_terminal(self) -> bool {
        matches!(self, Self::SshTerminal)
    }
}

/// Termius-style server icon badge for SSH Terminal Hosts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum HostIconKind {
    #[default]
    Ubuntu,
    Server,
    Cloud,
    Database,
    Storage,
}

impl HostIconKind {
    pub const fn all() -> &'static [Self] {
        &[
            Self::Ubuntu,
            Self::Server,
            Self::Cloud,
            Self::Database,
            Self::Storage,
        ]
    }

    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Ubuntu => "Linux / Ubuntu",
            Self::Server => "VPS / Server",
            Self::Cloud => "Cloud / AWS",
            Self::Database => "DB Server",
            Self::Storage => "NAS / Storage",
        }
    }
}

/// Preferred macOS terminal emulator when launching interactive SSH sessions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum TerminalApp {
    #[default]
    MacTerminal,
    ITerm2,
    Warp,
    Ghostty,
}

impl TerminalApp {
    pub const fn all() -> &'static [Self] {
        &[Self::MacTerminal, Self::ITerm2, Self::Warp, Self::Ghostty]
    }

    pub const fn display_name(self) -> &'static str {
        match self {
            Self::MacTerminal => "macOS Terminal",
            Self::ITerm2 => "iTerm2",
            Self::Warp => "Warp",
            Self::Ghostty => "Ghostty",
        }
    }
}

/// Termius-style interactive SSH Host configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SshTerminalConfig {
    pub host: String,
    #[serde(default = "default_ssh_port")]
    pub port: u16,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub password: String,
    #[serde(default)]
    pub private_key_path: String,
    #[serde(default)]
    pub jump_host: JumpHostConfig,
    /// Optional second jump host (`-J hop1,hop2`) for 2-server jump chains.
    #[serde(default)]
    pub jump_host_2: JumpHostConfig,
    #[serde(default)]
    pub use_shared_jump_password: bool,
    #[serde(default)]
    pub startup_command: String,
    #[serde(default)]
    pub working_dir: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub icon: HostIconKind,
    #[serde(default)]
    pub terminal_app: TerminalApp,
    #[serde(default)]
    pub extra_args: Vec<String>,
}

const fn default_ssh_port() -> u16 {
    22
}

impl Default for SshTerminalConfig {
    fn default() -> Self {
        Self {
            host: String::new(),
            port: 22,
            username: "root".to_string(),
            password: String::new(),
            private_key_path: String::new(),
            jump_host: JumpHostConfig::default(),
            jump_host_2: JumpHostConfig::default(),
            use_shared_jump_password: false,
            startup_command: String::new(),
            working_dir: String::new(),
            tags: Vec::new(),
            icon: HostIconKind::Ubuntu,
            terminal_app: TerminalApp::MacTerminal,
            extra_args: Vec::new(),
        }
    }
}

impl SshTerminalConfig {
    pub fn effective_password(&self) -> &str {
        if self.use_shared_jump_password && !self.jump_host.password.is_empty() {
            &self.jump_host.password
        } else {
            &self.password
        }
    }

    /// Active jump hops in traversal order (`[Jump 1]` or `[Jump 1, Jump 2]`).
    pub fn active_jump_hops(&self) -> Vec<&JumpHostConfig> {
        let mut hops = Vec::new();
        if self.jump_host.enabled {
            hops.push(&self.jump_host);
            if self.jump_host_2.enabled {
                hops.push(&self.jump_host_2);
            }
        }
        hops
    }
}

/// Step 1: Jump Host (`-J ProxyJump`) settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JumpHostConfig {
    pub enabled: bool,
    pub host: String,
    pub port: u16,
    pub username: String,
    #[serde(default)]
    pub password: String,
    #[serde(default)]
    pub private_key_path: String,
}

impl Default for JumpHostConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            host: String::new(),
            port: 22,
            username: String::new(),
            password: String::new(),
            private_key_path: String::new(),
        }
    }
}

/// Step 2: Target SSH Server & Local Port Forwarding (`-L`) settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SshTunnelConfig {
    pub enabled: bool,
    pub jump_host: JumpHostConfig,
    /// Optional second jump host (`-J hop1,hop2`) for 2-server jump chains.
    #[serde(default)]
    pub jump_host_2: JumpHostConfig,
    pub use_shared_jump_password: bool,
    pub target_host: String,
    pub target_port: u16,
    pub target_username: String,
    #[serde(default)]
    pub target_password: String,
    #[serde(default)]
    pub private_key_path: String,
    #[serde(default = "default_bind_address")]
    pub local_bind_address: String,
    /// `0` means auto-select a free local ephemeral port at launch time.
    pub local_port: u16,
    #[serde(default = "default_bind_address")]
    pub remote_host: String,
    pub remote_port: u16,
    #[serde(default = "default_true")]
    pub no_remote_command: bool,
    #[serde(default)]
    pub working_dir: String,
    #[serde(default)]
    pub extra_args: Vec<String>,
}

fn default_bind_address() -> String {
    "127.0.0.1".to_string()
}

const fn default_true() -> bool {
    true
}

impl Default for SshTunnelConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            jump_host: JumpHostConfig::default(),
            jump_host_2: JumpHostConfig::default(),
            use_shared_jump_password: false,
            target_host: String::new(),
            target_port: 22,
            target_username: String::new(),
            target_password: String::new(),
            private_key_path: String::new(),
            local_bind_address: default_bind_address(),
            local_port: 3307,
            remote_host: default_bind_address(),
            remote_port: 3306,
            no_remote_command: true,
            working_dir: String::new(),
            extra_args: Vec::new(),
        }
    }
}

impl SshTunnelConfig {
    /// Effective password for target SSH when `use_shared_jump_password` is enabled.
    pub fn effective_target_password(&self) -> &str {
        if self.use_shared_jump_password && !self.jump_host.password.is_empty() {
            &self.jump_host.password
        } else {
            &self.target_password
        }
    }

    /// Effective private key path (prefers target/shared key, falls back to jump key).
    pub fn effective_private_key(&self) -> &str {
        if !self.private_key_path.trim().is_empty() {
            self.private_key_path.trim()
        } else {
            self.jump_host.private_key_path.trim()
        }
    }

    /// Active jump hops in traversal order (`[Jump 1]` or `[Jump 1, Jump 2]`).
    pub fn active_jump_hops(&self) -> Vec<&JumpHostConfig> {
        let mut hops = Vec::new();
        if self.jump_host.enabled {
            hops.push(&self.jump_host);
            if self.jump_host_2.enabled {
                hops.push(&self.jump_host_2);
            }
        }
        hops
    }
}

/// Kubernetes `kubectl port-forward` configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KubectlPortForwardConfig {
    pub namespace: String,
    pub resource: String,
    /// `0` means auto-select a free local ephemeral port at launch time.
    pub local_port: u16,
    pub remote_port: u16,
    #[serde(default)]
    pub context: String,
    #[serde(default)]
    pub kubeconfig: String,
    #[serde(default = "default_bind_address")]
    pub address: String,
    #[serde(default)]
    pub extra_args: Vec<String>,
}

impl Default for KubectlPortForwardConfig {
    fn default() -> Self {
        Self {
            namespace: "default".to_string(),
            resource: String::new(),
            local_port: 5433,
            remote_port: 5432,
            context: String::new(),
            kubeconfig: String::new(),
            address: default_bind_address(),
            extra_args: Vec::new(),
        }
    }
}

/// Optional folder / group in the connection list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConnectionGroup {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub collapsed: bool,
}

/// A saved port-forwarding connection profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConnectionProfile {
    pub id: String,
    pub name: String,
    pub service: ServiceKind,
    pub environment: EnvironmentTag,
    #[serde(default)]
    pub group_id: Option<String>,
    pub protocol: ConnectionProtocol,
    #[serde(default)]
    pub ssh: SshTunnelConfig,
    #[serde(default)]
    pub kubectl: KubectlPortForwardConfig,
    #[serde(default)]
    pub terminal: SshTerminalConfig,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub raw_command_hint: String,
}

impl ConnectionProfile {
    pub fn new_ssh_default(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            name: String::new(),
            service: ServiceKind::MySql,
            environment: EnvironmentTag::Staging,
            group_id: None,
            protocol: ConnectionProtocol::SshTunnel,
            ssh: SshTunnelConfig::default(),
            kubectl: KubectlPortForwardConfig::default(),
            terminal: SshTerminalConfig::default(),
            notes: String::new(),
            raw_command_hint: String::new(),
        }
    }

    pub fn new_kubectl_default(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            name: String::new(),
            service: ServiceKind::PostgreSql,
            environment: EnvironmentTag::Development,
            group_id: None,
            protocol: ConnectionProtocol::KubectlPortForward,
            ssh: SshTunnelConfig::default(),
            kubectl: KubectlPortForwardConfig::default(),
            terminal: SshTerminalConfig::default(),
            notes: String::new(),
            raw_command_hint: String::new(),
        }
    }

    pub fn new_terminal_default(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            name: String::new(),
            service: ServiceKind::GenericTcp,
            environment: EnvironmentTag::Production,
            group_id: None,
            protocol: ConnectionProtocol::SshTerminal,
            ssh: SshTunnelConfig::default(),
            kubectl: KubectlPortForwardConfig::default(),
            terminal: SshTerminalConfig::default(),
            notes: String::new(),
            raw_command_hint: String::new(),
        }
    }

    pub fn configured_local_port(&self) -> u16 {
        match self.protocol {
            ConnectionProtocol::SshTunnel => self.ssh.local_port,
            ConnectionProtocol::KubectlPortForward => self.kubectl.local_port,
            ConnectionProtocol::SshTerminal => 0,
        }
    }

    pub fn configured_remote_port(&self) -> u16 {
        match self.protocol {
            ConnectionProtocol::SshTunnel => self.ssh.remote_port,
            ConnectionProtocol::KubectlPortForward => self.kubectl.remote_port,
            ConnectionProtocol::SshTerminal => self.terminal.port,
        }
    }

    pub fn validate(&self) -> CoreResult<()> {
        if self.id.trim().is_empty() {
            return Err(JumpError::InvalidInput("ID kết nối không được để trống".to_string()));
        }
        if self.name.trim().is_empty() {
            return Err(JumpError::InvalidInput("Tên kết nối không được để trống".to_string()));
        }

        match self.protocol {
            ConnectionProtocol::SshTunnel => {
                if self.ssh.target_host.trim().is_empty() {
                    return Err(JumpError::InvalidInput(
                        "Target Host / IP không được để trống".to_string(),
                    ));
                }
                if self.ssh.target_port == 0 {
                    return Err(JumpError::InvalidInput(
                        "Target SSH Port phải lớn hơn 0".to_string(),
                    ));
                }
                if self.ssh.jump_host.enabled {
                    if self.ssh.jump_host.host.trim().is_empty() {
                        return Err(JumpError::InvalidInput(
                            "Jump Host / IP không được để trống khi bật -J ProxyJump".to_string(),
                        ));
                    }
                    if self.ssh.jump_host.port == 0 {
                        return Err(JumpError::InvalidInput(
                            "Jump Host 1 Port phải lớn hơn 0".to_string(),
                        ));
                    }
                    if self.ssh.jump_host_2.enabled {
                        if self.ssh.jump_host_2.host.trim().is_empty() {
                            return Err(JumpError::InvalidInput(
                                "Jump Host 2 / IP không được để trống khi bật Jump 2 server"
                                    .to_string(),
                            ));
                        }
                        if self.ssh.jump_host_2.port == 0 {
                            return Err(JumpError::InvalidInput(
                                "Jump Host 2 Port phải lớn hơn 0".to_string(),
                            ));
                        }
                    }
                }
                if self.ssh.enabled {
                    if self.ssh.remote_host.trim().is_empty() {
                        return Err(JumpError::InvalidInput(
                            "Remote Host không được để trống khi bật SSH Tunnel".to_string(),
                        ));
                    }
                    if self.ssh.remote_port == 0 {
                        return Err(JumpError::InvalidInput(
                            "Remote Port phải lớn hơn 0".to_string(),
                        ));
                    }
                }
            }
            ConnectionProtocol::KubectlPortForward => {
                if self.kubectl.resource.trim().is_empty() {
                    return Err(JumpError::InvalidInput(
                        "Kubernetes Resource (vd: pod/postgres-0) không được để trống".to_string(),
                    ));
                }
                if self.kubectl.remote_port == 0 {
                    return Err(JumpError::InvalidInput(
                        "Remote Port của Kubernetes phải lớn hơn 0".to_string(),
                    ));
                }
            }
            ConnectionProtocol::SshTerminal => {
                if self.terminal.host.trim().is_empty() {
                    return Err(JumpError::InvalidInput(
                        "Địa chỉ Host / IP không được để trống".to_string(),
                    ));
                }
                if self.terminal.port == 0 {
                    return Err(JumpError::InvalidInput(
                        "SSH Port phải lớn hơn 0".to_string(),
                    ));
                }
                if self.terminal.jump_host.enabled {
                    if self.terminal.jump_host.host.trim().is_empty() {
                        return Err(JumpError::InvalidInput(
                            "Jump Host / IP không được để trống khi bật -J ProxyJump".to_string(),
                        ));
                    }
                    if self.terminal.jump_host.port == 0 {
                        return Err(JumpError::InvalidInput(
                            "Jump Host 1 Port phải lớn hơn 0".to_string(),
                        ));
                    }
                    if self.terminal.jump_host_2.enabled {
                        if self.terminal.jump_host_2.host.trim().is_empty() {
                            return Err(JumpError::InvalidInput(
                                "Jump Host 2 / IP không được để trống khi bật Jump 2 server"
                                    .to_string(),
                            ));
                        }
                        if self.terminal.jump_host_2.port == 0 {
                            return Err(JumpError::InvalidInput(
                                "Jump Host 2 Port phải lớn hơn 0".to_string(),
                            ));
                        }
                    }
                }
            }
        }
        Ok(())
    }

    /// Concise TablePlus-style subtitle line under the connection name.
    pub fn subtitle(&self) -> String {
        match self.protocol {
            ConnectionProtocol::SshTunnel => {
                let local_str = if self.ssh.local_port == 0 {
                    "auto".to_string()
                } else {
                    self.ssh.local_port.to_string()
                };
                if self.ssh.jump_host.enabled && !self.ssh.jump_host.host.trim().is_empty() {
                    if self.ssh.jump_host_2.enabled && !self.ssh.jump_host_2.host.trim().is_empty()
                    {
                        format!(
                            "SSH : {} -> {} -> {}  •  127.0.0.1:{} -> {}:{}",
                            self.ssh.jump_host.host.trim(),
                            self.ssh.jump_host_2.host.trim(),
                            self.ssh.target_host.trim(),
                            local_str,
                            self.ssh.remote_host.trim(),
                            self.ssh.remote_port
                        )
                    } else {
                        format!(
                            "SSH : {} -> {}  •  127.0.0.1:{} -> {}:{}",
                            self.ssh.jump_host.host.trim(),
                            self.ssh.target_host.trim(),
                            local_str,
                            self.ssh.remote_host.trim(),
                            self.ssh.remote_port
                        )
                    }
                } else {
                    format!(
                        "SSH : {}  •  127.0.0.1:{} -> {}:{}",
                        self.ssh.target_host.trim(),
                        local_str,
                        self.ssh.remote_host.trim(),
                        self.ssh.remote_port
                    )
                }
            }
            ConnectionProtocol::KubectlPortForward => {
                let local_str = if self.kubectl.local_port == 0 {
                    "auto".to_string()
                } else {
                    self.kubectl.local_port.to_string()
                };
                let ns = if self.kubectl.namespace.trim().is_empty() {
                    "default"
                } else {
                    self.kubectl.namespace.trim()
                };
                format!(
                    "K8S : {} / {}  •  127.0.0.1:{} -> {}",
                    ns,
                    self.kubectl.resource.trim(),
                    local_str,
                    self.kubectl.remote_port
                )
            }
            ConnectionProtocol::SshTerminal => {
                let user = if self.terminal.username.trim().is_empty() {
                    "ssh".to_string()
                } else {
                    format!("ssh, {}", self.terminal.username.trim())
                };
                if self.terminal.jump_host.enabled && !self.terminal.jump_host.host.trim().is_empty()
                {
                    if self.terminal.jump_host_2.enabled
                        && !self.terminal.jump_host_2.host.trim().is_empty()
                    {
                        format!(
                            "{user}  •  via {} -> {} -> {}:{}",
                            self.terminal.jump_host.host.trim(),
                            self.terminal.jump_host_2.host.trim(),
                            self.terminal.host.trim(),
                            self.terminal.port
                        )
                    } else {
                        format!(
                            "{user}  •  via {} -> {}:{}",
                            self.terminal.jump_host.host.trim(),
                            self.terminal.host.trim(),
                            self.terminal.port
                        )
                    }
                } else if self.terminal.port != 22 {
                    format!("{user}  •  {}:{}", self.terminal.host.trim(), self.terminal.port)
                } else {
                    format!("{user}  •  {}", self.terminal.host.trim())
                }
            }
        }
    }

    /// Builds a structured executable `CommandSpec` for this profile.
    pub fn build_command_spec(&self, resolved_local_port: Option<u16>) -> CoreResult<CommandSpec> {
        build_command_spec(self, resolved_local_port)
    }

    /// Renders a human-readable shell command preview (never includes passwords).
    pub fn command_preview(&self) -> String {
        match self.build_command_spec(None) {
            Ok(spec) => spec.to_shell_string(),
            Err(err) => format!("# Cấu hình chưa đầy đủ: {err}"),
        }
    }

    /// Matches a free-text search query (case-insensitive).
    pub fn matches_query(&self, query: &str) -> bool {
        let q = query.trim().to_ascii_lowercase();
        if q.is_empty() {
            return true;
        }
        let haystack = format!(
            "{} {} {} {} {} {} {} {} {} {} {}",
            self.name,
            self.service.display_name(),
            self.environment.as_str(),
            self.ssh.jump_host.host,
            self.ssh.target_host,
            self.kubectl.namespace,
            self.kubectl.resource,
            self.terminal.host,
            self.terminal.username,
            self.terminal.tags.join(" "),
            self.subtitle()
        )
        .to_ascii_lowercase();
        haystack.contains(&q)
    }

    /// Generic RFC 5737 documentation examples for unit tests (contains no real hosts).
    pub fn sample_profiles() -> Vec<Self> {
        let ssh_sample = Self {
            id: "conn-demo-mysql-ssh".to_string(),
            name: "Demo MySQL (SSH)".to_string(),
            service: ServiceKind::MySql,
            environment: EnvironmentTag::Staging,
            group_id: Some("grp-demo".to_string()),
            protocol: ConnectionProtocol::SshTunnel,
            ssh: SshTunnelConfig {
                enabled: true,
                jump_host: JumpHostConfig {
                    enabled: true,
                    host: "203.0.113.10".to_string(),
                    port: 22,
                    username: "jump_user".to_string(),
                    password: String::new(),
                    private_key_path: String::new(),
                },
                use_shared_jump_password: false,
                target_host: "10.0.1.20".to_string(),
                target_port: 22,
                target_username: "app_user".to_string(),
                target_password: String::new(),
                private_key_path: "./example-key".to_string(),
                jump_host_2: JumpHostConfig::default(),
                local_bind_address: "127.0.0.1".to_string(),
                local_port: 3307,
                remote_host: "127.0.0.1".to_string(),
                remote_port: 3306,
                no_remote_command: true,
                working_dir: String::new(),
                extra_args: Vec::new(),
            },
            kubectl: KubectlPortForwardConfig::default(),
            terminal: SshTerminalConfig::default(),
            notes: "Ví dụ SSH Jump Host tới MySQL".to_string(),
            raw_command_hint: "ssh -i ./example-key -J jump_user@203.0.113.10 app_user@10.0.1.20 -L 3307:127.0.0.1:3306 -N".to_string(),
        };

        let k8s_sample = Self {
            id: "conn-demo-postgres-k8s".to_string(),
            name: "Demo Postgres (K8s)".to_string(),
            service: ServiceKind::PostgreSql,
            environment: EnvironmentTag::Development,
            group_id: Some("grp-demo".to_string()),
            protocol: ConnectionProtocol::KubectlPortForward,
            ssh: SshTunnelConfig::default(),
            kubectl: KubectlPortForwardConfig {
                namespace: "my-app-dev".to_string(),
                resource: "pod/postgres-0".to_string(),
                local_port: 5433,
                remote_port: 5432,
                context: String::new(),
                kubeconfig: String::new(),
                address: "127.0.0.1".to_string(),
                extra_args: Vec::new(),
            },
            terminal: SshTerminalConfig::default(),
            notes: "Ví dụ kubectl port-forward tới PostgreSQL".to_string(),
            raw_command_hint: "kubectl port-forward -n my-app-dev pod/postgres-0 5433:5432".to_string(),
        };

        let term_sample = Self {
            id: "conn-demo-ubuntu-host".to_string(),
            name: "Demo Ubuntu VPS".to_string(),
            service: ServiceKind::GenericTcp,
            environment: EnvironmentTag::Staging,
            group_id: Some("grp-demo".to_string()),
            protocol: ConnectionProtocol::SshTerminal,
            ssh: SshTunnelConfig::default(),
            kubectl: KubectlPortForwardConfig::default(),
            terminal: SshTerminalConfig {
                host: "203.0.113.10".to_string(),
                port: 22,
                username: "ubuntu".to_string(),
                password: String::new(),
                private_key_path: "~/.ssh/id_rsa".to_string(),
                jump_host: JumpHostConfig::default(),
                jump_host_2: JumpHostConfig::default(),
                use_shared_jump_password: false,
                startup_command: String::new(),
                working_dir: String::new(),
                tags: vec!["linux".to_string(), "vps".to_string()],
                icon: HostIconKind::Ubuntu,
                terminal_app: TerminalApp::MacTerminal,
                extra_args: Vec::new(),
            },
            notes: "Ví dụ cấu hình Host SSH Terminal giống Termius".to_string(),
            raw_command_hint: "ssh -i ~/.ssh/id_rsa ubuntu@203.0.113.10".to_string(),
        };

        vec![ssh_sample, k8s_sample, term_sample]
    }
}

/// Persisted UI language preference (Vietnamese / English).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AppLanguage {
    #[default]
    Vi,
    En,
}

/// Complete persisted workspace state for JumpServer.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct JumpWorkspaceState {
    #[serde(default)]
    pub groups: Vec<ConnectionGroup>,
    #[serde(default)]
    pub connections: Vec<ConnectionProfile>,
    #[serde(default)]
    pub selected_connection_id: Option<String>,
    #[serde(default)]
    pub language: AppLanguage,
}

impl JumpWorkspaceState {
    pub fn with_samples() -> Self {
        let connections = ConnectionProfile::sample_profiles();
        let selected_connection_id = connections.first().map(|c| c.id.clone());
        Self {
            groups: vec![ConnectionGroup {
                id: "grp-demo".to_string(),
                name: "Demo".to_string(),
                collapsed: false,
            }],
            connections,
            selected_connection_id,
            language: AppLanguage::default(),
        }
    }

    pub fn find_connection(&self, id: &str) -> Option<&ConnectionProfile> {
        self.connections.iter().find(|c| c.id == id)
    }

    pub fn find_connection_mut(&mut self, id: &str) -> Option<&mut ConnectionProfile> {
        self.connections.iter_mut().find(|c| c.id == id)
    }

    pub fn find_group(&self, id: &str) -> Option<&ConnectionGroup> {
        self.groups.iter().find(|g| g.id == id)
    }

    pub fn next_connection_id(&self, base_name: &str) -> String {
        let slug = slugify(base_name);
        let prefix = if slug.is_empty() {
            "conn".to_string()
        } else {
            format!("conn-{slug}")
        };
        if self.find_connection(&prefix).is_none() {
            return prefix;
        }
        let mut idx = 2usize;
        loop {
            let candidate = format!("{prefix}-{idx}");
            if self.find_connection(&candidate).is_none() {
                return candidate;
            }
            idx = idx.saturating_add(1);
        }
    }

    pub fn next_group_id(&self, base_name: &str) -> String {
        let slug = slugify(base_name);
        let prefix = if slug.is_empty() {
            "grp".to_string()
        } else {
            format!("grp-{slug}")
        };
        if self.find_group(&prefix).is_none() {
            return prefix;
        }
        let mut idx = 2usize;
        loop {
            let candidate = format!("{prefix}-{idx}");
            if self.find_group(&candidate).is_none() {
                return candidate;
            }
            idx = idx.saturating_add(1);
        }
    }
}

pub fn slugify(input: &str) -> String {
    let mut out = String::new();
    let mut prev_dash = false;
    for ch in input.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    out
}
