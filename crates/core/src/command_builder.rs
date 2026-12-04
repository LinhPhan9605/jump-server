use crate::error::CoreResult;
use crate::model::{ConnectionProfile, ConnectionProtocol, JumpHostConfig};

/// Structured, executable process invocation derived from a [`ConnectionProfile`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandSpec {
    pub program: String,
    pub args: Vec<String>,
    pub working_dir: Option<String>,
    pub resolved_local_port: u16,
    pub remote_endpoint: String,
}

impl CommandSpec {
    /// Renders a copy-pastable shell command line with safe quoting for arguments with spaces.
    pub fn to_shell_string(&self) -> String {
        let mut parts = Vec::with_capacity(self.args.len() + 1);
        parts.push(shell_quote(&self.program));
        for arg in &self.args {
            parts.push(shell_quote(arg));
        }
        parts.join(" ")
    }
}

/// Builds a validated [`CommandSpec`] from a [`ConnectionProfile`].
/// If `resolved_local_port` is `Some(port)`, it overrides a `0` (auto) local port.
pub fn build_command_spec(
    profile: &ConnectionProfile,
    resolved_local_port: Option<u16>,
) -> CoreResult<CommandSpec> {
    profile.validate()?;

    match profile.protocol {
        ConnectionProtocol::SshTunnel => {
            let ssh = &profile.ssh;
            let local_port = resolved_local_port.unwrap_or(ssh.local_port);
            let mut args = Vec::new();

            let mut keys: Vec<&str> = Vec::new();
            let target_key = ssh.private_key_path.trim();
            if !target_key.is_empty() {
                keys.push(target_key);
            }
            for hop in ssh.active_jump_hops() {
                let k = hop.private_key_path.trim();
                if !k.is_empty() && !keys.contains(&k) {
                    keys.push(k);
                }
            }
            for key in keys {
                args.push("-i".to_string());
                args.push(key.to_string());
            }

            let hops = ssh.active_jump_hops();
            if !hops.is_empty() {
                args.push("-J".to_string());
                args.push(format_jump_chain(&hops));
            }

            if ssh.target_port != 22 {
                args.push("-p".to_string());
                args.push(ssh.target_port.to_string());
            }

            let mut target_dest = String::new();
            if !ssh.target_username.trim().is_empty() {
                target_dest.push_str(ssh.target_username.trim());
                target_dest.push('@');
            }
            target_dest.push_str(ssh.target_host.trim());
            args.push(target_dest);

            if ssh.enabled {
                args.push("-L".to_string());
                let bind = ssh.local_bind_address.trim();
                let forward_spec = if bind.is_empty() || bind == "127.0.0.1" {
                    format!("{}:{}:{}", local_port, ssh.remote_host.trim(), ssh.remote_port)
                } else {
                    format!(
                        "{}:{}:{}:{}",
                        bind,
                        local_port,
                        ssh.remote_host.trim(),
                        ssh.remote_port
                    )
                };
                args.push(forward_spec);
            }

            if ssh.no_remote_command {
                args.push("-N".to_string());
            }

            for extra in &ssh.extra_args {
                let trimmed = extra.trim();
                if !trimmed.is_empty() {
                    args.push(trimmed.to_string());
                }
            }

            let working_dir = if ssh.working_dir.trim().is_empty() {
                None
            } else {
                Some(ssh.working_dir.trim().to_string())
            };

            Ok(CommandSpec {
                program: "ssh".to_string(),
                args,
                working_dir,
                resolved_local_port: local_port,
                remote_endpoint: format!("{}:{}", ssh.remote_host.trim(), ssh.remote_port),
            })
        }
        ConnectionProtocol::KubectlPortForward => {
            let k8s = &profile.kubectl;
            let local_port = resolved_local_port.unwrap_or(k8s.local_port);
            let mut args = Vec::new();

            if !k8s.kubeconfig.trim().is_empty() {
                args.push("--kubeconfig".to_string());
                args.push(k8s.kubeconfig.trim().to_string());
            }

            if !k8s.context.trim().is_empty() {
                args.push("--context".to_string());
                args.push(k8s.context.trim().to_string());
            }

            args.push("port-forward".to_string());

            if !k8s.namespace.trim().is_empty() {
                args.push("-n".to_string());
                args.push(k8s.namespace.trim().to_string());
            }

            let addr = k8s.address.trim();
            if !addr.is_empty() && addr != "127.0.0.1" {
                args.push("--address".to_string());
                args.push(addr.to_string());
            }

            args.push(k8s.resource.trim().to_string());
            args.push(format!("{}:{}", local_port, k8s.remote_port));

            for extra in &k8s.extra_args {
                let trimmed = extra.trim();
                if !trimmed.is_empty() {
                    args.push(trimmed.to_string());
                }
            }

            Ok(CommandSpec {
                program: "kubectl".to_string(),
                args,
                working_dir: None,
                resolved_local_port: local_port,
                remote_endpoint: format!("{}:{}", k8s.resource.trim(), k8s.remote_port),
            })
        }
        ConnectionProtocol::SshTerminal => {
            let term = &profile.terminal;
            let mut args = Vec::new();

            let mut keys: Vec<&str> = Vec::new();
            let target_key = term.private_key_path.trim();
            if !target_key.is_empty() {
                keys.push(target_key);
            }
            for hop in term.active_jump_hops() {
                let k = hop.private_key_path.trim();
                if !k.is_empty() && !keys.contains(&k) {
                    keys.push(k);
                }
            }
            for key in keys {
                args.push("-i".to_string());
                args.push(key.to_string());
            }

            let hops = term.active_jump_hops();
            if !hops.is_empty() {
                args.push("-J".to_string());
                args.push(format_jump_chain(&hops));
            }

            if term.port != 22 {
                args.push("-p".to_string());
                args.push(term.port.to_string());
            }

            for extra in &term.extra_args {
                let trimmed = extra.trim();
                if !trimmed.is_empty() {
                    args.push(trimmed.to_string());
                }
            }

            if !term.startup_command.trim().is_empty() {
                args.push("-t".to_string());
            }

            let mut dest = String::new();
            if !term.username.trim().is_empty() {
                dest.push_str(term.username.trim());
                dest.push('@');
            }
            dest.push_str(term.host.trim());
            args.push(dest);

            if !term.startup_command.trim().is_empty() {
                args.push(format!("{}; exec $SHELL -l", term.startup_command.trim()));
            }

            let working_dir = if term.working_dir.trim().is_empty() {
                None
            } else {
                Some(term.working_dir.trim().to_string())
            };

            Ok(CommandSpec {
                program: "ssh".to_string(),
                args,
                working_dir,
                resolved_local_port: 0,
                remote_endpoint: format!("{}:{}", term.host.trim(), term.port),
            })
        }
    }
}

fn format_jump_chain(hops: &[&JumpHostConfig]) -> String {
    hops.iter()
        .map(|hop| {
            let mut s = String::new();
            if !hop.username.trim().is_empty() {
                s.push_str(hop.username.trim());
                s.push('@');
            }
            s.push_str(hop.host.trim());
            if hop.port != 22 {
                s.push(':');
                s.push_str(&hop.port.to_string());
            }
            s
        })
        .collect::<Vec<_>>()
        .join(",")
}

fn shell_quote(arg: &str) -> String {
    if arg.is_empty() {
        return "''".to_string();
    }
    let safe = arg.chars().all(|c| {
        c.is_ascii_alphanumeric()
            || matches!(c, '-' | '_' | '.' | '/' | ':' | '@' | '=' | ',' | '+' | '~')
    });
    if safe {
        arg.to_string()
    } else {
        let escaped = arg.replace('\'', "'\\''");
        format!("'{escaped}'")
    }
}
