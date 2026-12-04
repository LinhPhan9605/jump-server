use crate::error::{CoreResult, JumpError};
use crate::model::{
    ConnectionProfile, ConnectionProtocol, EnvironmentTag, HostIconKind, JumpHostConfig,
    KubectlPortForwardConfig, ServiceKind, SshTerminalConfig, SshTunnelConfig, TerminalApp,
};

/// Result of parsing a pasted `ssh ...` or `kubectl port-forward ...` command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedCommand {
    pub suggested_name: String,
    pub service: ServiceKind,
    pub environment: EnvironmentTag,
    pub protocol: ConnectionProtocol,
    pub ssh: Option<SshTunnelConfig>,
    pub kubectl: Option<KubectlPortForwardConfig>,
    pub terminal: Option<SshTerminalConfig>,
    pub raw_command: String,
}

impl ParsedCommand {
    /// Applies the parsed values into an existing [`ConnectionProfile`] (preserving ID/group/notes
    /// and optionally preserving an already-typed name).
    pub fn apply_to_profile(&self, profile: &mut ConnectionProfile, overwrite_name: bool) {
        if overwrite_name || profile.name.trim().is_empty() {
            profile.name = self.suggested_name.clone();
        }
        profile.service = self.service;
        profile.environment = self.environment;
        profile.protocol = self.protocol;
        profile.raw_command_hint = self.raw_command.clone();
        if let Some(ssh) = &self.ssh {
            profile.ssh = ssh.clone();
        }
        if let Some(kubectl) = &self.kubectl {
            profile.kubectl = kubectl.clone();
        }
        if let Some(terminal) = &self.terminal {
            profile.terminal = terminal.clone();
        }
    }
}

/// Parses an SSH tunnel or `kubectl port-forward` command line into structured settings.
pub fn parse_command_line(input: &str) -> CoreResult<ParsedCommand> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(JumpError::ParseError(
            "Vui lòng dán lệnh ssh hoặc kubectl port-forward".to_string(),
        ));
    }

    let mut tokens = tokenize_shell(trimmed)?;
    if tokens.first().map(String::as_str) == Some("$") {
        tokens.remove(0);
    }
    let Some(program) = tokens.first() else {
        return Err(JumpError::ParseError("Lệnh trống".to_string()));
    };

    let binary = program
        .rsplit('/')
        .next()
        .unwrap_or(program)
        .to_ascii_lowercase();

    match binary.as_str() {
        "ssh" => parse_ssh_tokens(&tokens[1..], trimmed),
        "kubectl" | "k" => parse_kubectl_tokens(&tokens[1..], trimmed),
        other => Err(JumpError::ParseError(format!(
            "Chưa hỗ trợ lệnh '{other}'. Hỗ trợ: 'ssh ...' và 'kubectl port-forward ...'"
        ))),
    }
}

fn parse_ssh_tokens(args: &[String], raw: &str) -> CoreResult<ParsedCommand> {
    let mut cfg = SshTunnelConfig {
        enabled: false,
        no_remote_command: false,
        ..SshTunnelConfig::default()
    };
    let mut positional: Vec<String> = Vec::new();

    let mut i = 0usize;
    while i < args.len() {
        let tok = &args[i];
        match tok.as_str() {
            "-i" => {
                let val = next_arg(args, &mut i, "-i")?;
                cfg.private_key_path = val;
            }
            "-J" => {
                let val = next_arg(args, &mut i, "-J")?;
                let (h1, h2) = parse_jump_chain(&val)?;
                cfg.jump_host = h1;
                if let Some(second) = h2 {
                    cfg.jump_host_2 = second;
                }
            }
            "-p" => {
                let val = next_arg(args, &mut i, "-p")?;
                cfg.target_port = parse_port(&val, "SSH target port")?;
            }
            "-l" => {
                let val = next_arg(args, &mut i, "-l")?;
                cfg.target_username = val;
            }
            "-L" => {
                let val = next_arg(args, &mut i, "-L")?;
                let (bind_addr, local_port, remote_host, remote_port) = parse_local_forward(&val)?;
                if let Some(bind) = bind_addr {
                    cfg.local_bind_address = bind;
                }
                cfg.local_port = local_port;
                cfg.remote_host = remote_host;
                cfg.remote_port = remote_port;
                cfg.enabled = true;
            }
            "-o" => {
                let val = next_arg(args, &mut i, "-o")?;
                cfg.extra_args.push("-o".to_string());
                cfg.extra_args.push(val);
            }
            "-N" => {
                cfg.no_remote_command = true;
            }
            "-f" | "-T" | "-v" | "-vv" | "-vvv" | "-C" | "-4" | "-6" => {
                cfg.extra_args.push(tok.clone());
            }
            other if other.starts_with("-i") && other.len() > 2 => {
                cfg.private_key_path = other[2..].to_string();
            }
            other if other.starts_with("-J") && other.len() > 2 => {
                let (h1, h2) = parse_jump_chain(&other[2..])?;
                cfg.jump_host = h1;
                if let Some(second) = h2 {
                    cfg.jump_host_2 = second;
                }
            }
            other if other.starts_with("-p") && other.len() > 2 => {
                cfg.target_port = parse_port(&other[2..], "SSH target port")?;
            }
            other if other.starts_with("-L") && other.len() > 2 => {
                let (bind_addr, local_port, remote_host, remote_port) =
                    parse_local_forward(&other[2..])?;
                if let Some(bind) = bind_addr {
                    cfg.local_bind_address = bind;
                }
                cfg.local_port = local_port;
                cfg.remote_host = remote_host;
                cfg.remote_port = remote_port;
                cfg.enabled = true;
            }
            other if other.starts_with('-') && other.len() > 2 && !other.starts_with("--") => {
                // Combined short flags like `-fN` or `-NT`
                let flags = &other[1..];
                let mut rest = String::new();
                for ch in flags.chars() {
                    if ch == 'N' {
                        cfg.no_remote_command = true;
                    } else {
                        rest.push(ch);
                    }
                }
                if !rest.is_empty() {
                    cfg.extra_args.push(format!("-{rest}"));
                }
            }
            other if other.starts_with('-') => {
                cfg.extra_args.push(other.to_string());
            }
            other => {
                positional.push(other.to_string());
            }
        }
        i += 1;
    }

    if let Some(dest) = positional.first() {
        let (user, host, port) = parse_user_host_port(dest)?;
        if let Some(u) = user
            && cfg.target_username.is_empty()
        {
            cfg.target_username = u;
        }
        cfg.target_host = host;
        if let Some(p) = port {
            cfg.target_port = p;
        }
    } else {
        return Err(JumpError::ParseError(
            "Không tìm thấy target host trong lệnh ssh (vd: user@192.168.1.10)".to_string(),
        ));
    }

    let is_tunnel = cfg.enabled || cfg.no_remote_command;
    let protocol = if is_tunnel {
        ConnectionProtocol::SshTunnel
    } else {
        ConnectionProtocol::SshTerminal
    };

    let terminal_cfg = SshTerminalConfig {
        host: cfg.target_host.clone(),
        port: cfg.target_port,
        username: cfg.target_username.clone(),
        password: String::new(),
        private_key_path: cfg.private_key_path.clone(),
        jump_host: cfg.jump_host.clone(),
        jump_host_2: cfg.jump_host_2.clone(),
        use_shared_jump_password: false,
        startup_command: if positional.len() > 1 {
            positional[1..].join(" ")
        } else {
            String::new()
        },
        working_dir: String::new(),
        tags: Vec::new(),
        icon: HostIconKind::Ubuntu,
        terminal_app: TerminalApp::MacTerminal,
        extra_args: cfg.extra_args.clone(),
    };

    let service = if is_tunnel {
        ServiceKind::infer_from_hint(&cfg.target_host, cfg.remote_port)
    } else {
        ServiceKind::GenericTcp
    };
    let env = EnvironmentTag::infer_from_text(raw);
    let suggested_name = if !cfg.private_key_path.is_empty() && is_tunnel {
        let stem = cfg
            .private_key_path
            .rsplit('/')
            .next()
            .unwrap_or(&cfg.target_host)
            .trim_end_matches(".pem")
            .trim_end_matches(".key")
            .trim_end_matches("-rsa");
        if stem.is_empty() {
            cfg.target_host.clone()
        } else {
            stem.to_string()
        }
    } else {
        cfg.target_host.clone()
    };

    Ok(ParsedCommand {
        suggested_name,
        service,
        environment: env,
        protocol,
        ssh: Some(cfg),
        kubectl: None,
        terminal: Some(terminal_cfg),
        raw_command: raw.to_string(),
    })
}

fn parse_kubectl_tokens(args: &[String], raw: &str) -> CoreResult<ParsedCommand> {
    let mut cfg = KubectlPortForwardConfig::default();
    let mut saw_port_forward = false;
    let mut positional: Vec<String> = Vec::new();

    let mut i = 0usize;
    while i < args.len() {
        let tok = &args[i];
        match tok.as_str() {
            "port-forward" | "pf" => {
                saw_port_forward = true;
            }
            "-n" | "--namespace" => {
                cfg.namespace = next_arg(args, &mut i, tok)?;
            }
            "--context" => {
                cfg.context = next_arg(args, &mut i, "--context")?;
            }
            "--kubeconfig" => {
                cfg.kubeconfig = next_arg(args, &mut i, "--kubeconfig")?;
            }
            "--address" => {
                cfg.address = next_arg(args, &mut i, "--address")?;
            }
            other if other.starts_with("--namespace=") => {
                cfg.namespace = other["--namespace=".len()..].to_string();
            }
            other if other.starts_with("-n") && other.len() > 2 => {
                cfg.namespace = other[2..].to_string();
            }
            other if other.starts_with("--context=") => {
                cfg.context = other["--context=".len()..].to_string();
            }
            other if other.starts_with("--kubeconfig=") => {
                cfg.kubeconfig = other["--kubeconfig=".len()..].to_string();
            }
            other if other.starts_with("--address=") => {
                cfg.address = other["--address=".len()..].to_string();
            }
            other if other.starts_with('-') => {
                cfg.extra_args.push(other.to_string());
            }
            other => {
                positional.push(other.to_string());
            }
        }
        i += 1;
    }

    if !saw_port_forward {
        return Err(JumpError::ParseError(
            "Lệnh kubectl phải chứa subcommand 'port-forward'".to_string(),
        ));
    }

    let Some(resource) = positional.first() else {
        return Err(JumpError::ParseError(
            "Thiếu Kubernetes resource (vd: pod/postgres-0 hoặc svc/postgres)".to_string(),
        ));
    };
    cfg.resource = resource.clone();

    let Some(port_spec) = positional.get(1) else {
        return Err(JumpError::ParseError(
            "Thiếu ánh xạ port (vd: 5433:5432)".to_string(),
        ));
    };

    let (local_port, remote_port) = parse_kubectl_ports(port_spec)?;
    cfg.local_port = local_port;
    cfg.remote_port = remote_port;

    let resource_short = cfg
        .resource
        .rsplit('/')
        .next()
        .unwrap_or(&cfg.resource)
        .to_string();
    let suggested_name = if cfg.namespace.is_empty() || cfg.namespace == "default" {
        resource_short
    } else {
        format!("{} ({})", resource_short, cfg.namespace)
    };

    let mut service = ServiceKind::infer_from_hint(&cfg.resource, cfg.remote_port);
    if service == ServiceKind::GenericTcp {
        service = ServiceKind::Kubernetes;
    }
    let env = EnvironmentTag::infer_from_text(&format!("{} {}", cfg.namespace, cfg.resource));

    Ok(ParsedCommand {
        suggested_name,
        service,
        environment: env,
        protocol: ConnectionProtocol::KubectlPortForward,
        ssh: None,
        kubectl: Some(cfg),
        terminal: None,
        raw_command: raw.to_string(),
    })
}

/// Parses Termius-style quick connect input such as `ssh ubuntu@203.0.113.10` or `ubuntu@203.0.113.10:2222`.
pub fn parse_quick_connect(input: &str) -> CoreResult<ParsedCommand> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(JumpError::ParseError(
            "Nhập địa chỉ host hoặc lệnh ssh (vd: ubuntu@203.0.113.10)".to_string(),
        ));
    }
    if trimmed.starts_with("ssh ")
        || trimmed.starts_with("$ ssh ")
        || trimmed.starts_with("kubectl ")
    {
        return parse_command_line(trimmed);
    }
    parse_command_line(&format!("ssh {trimmed}"))
}

fn parse_jump_chain(spec: &str) -> CoreResult<(JumpHostConfig, Option<JumpHostConfig>)> {
    let parts: Vec<&str> = spec
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    if parts.is_empty() {
        return Err(JumpError::ParseError("Thiếu giá trị cho -J".to_string()));
    }
    let first = parse_jump_host(parts[0])?;
    let second = if let Some(p2) = parts.get(1) {
        Some(parse_jump_host(p2)?)
    } else {
        None
    };
    Ok((first, second))
}

fn parse_jump_host(spec: &str) -> CoreResult<JumpHostConfig> {
    let trimmed = spec.trim();
    if trimmed.is_empty() {
        return Err(JumpError::ParseError("Thiếu giá trị cho -J".to_string()));
    }
    let (user, host, port) = parse_user_host_port(trimmed)?;
    Ok(JumpHostConfig {
        enabled: true,
        host,
        port: port.unwrap_or(22),
        username: user.unwrap_or_default(),
        password: String::new(),
        private_key_path: String::new(),
    })
}

fn parse_user_host_port(spec: &str) -> CoreResult<(Option<String>, String, Option<u16>)> {
    let trimmed = spec.trim();
    if trimmed.is_empty() {
        return Err(JumpError::ParseError("Host không được để trống".to_string()));
    }
    let (user, host_port) = match trimmed.split_once('@') {
        Some((u, hp)) => (Some(u.to_string()), hp),
        None => (None, trimmed),
    };

    // Handle optional `:port` (if there is a single colon, i.e., not IPv6).
    let colon_count = host_port.chars().filter(|&c| c == ':').count();
    if colon_count == 1
        && let Some((h, p_str)) = host_port.split_once(':')
    {
        let port = parse_port(p_str, "SSH port")?;
        return Ok((user, h.to_string(), Some(port)));
    }
    Ok((user, host_port.to_string(), None))
}

/// Parses `-L [bind_address:]local_port:remote_host:remote_port`.
fn parse_local_forward(spec: &str) -> CoreResult<(Option<String>, u16, String, u16)> {
    let parts: Vec<&str> = spec.split(':').collect();
    match parts.as_slice() {
        [local_p, remote_h, remote_p] => {
            let local_port = parse_port_allow_zero(local_p, "Local Port")?;
            let remote_port = parse_port(remote_p, "Remote Port")?;
            Ok((None, local_port, (*remote_h).to_string(), remote_port))
        }
        [bind_addr, local_p, remote_h, remote_p] => {
            let local_port = parse_port_allow_zero(local_p, "Local Port")?;
            let remote_port = parse_port(remote_p, "Remote Port")?;
            let bind = if bind_addr.trim().is_empty() {
                None
            } else {
                Some((*bind_addr).to_string())
            };
            Ok((bind, local_port, (*remote_h).to_string(), remote_port))
        }
        _ => Err(JumpError::ParseError(format!(
            "Định dạng -L không hợp lệ: '{spec}'. Ví dụ đúng: 3307:127.0.0.1:3306"
        ))),
    }
}

fn parse_kubectl_ports(spec: &str) -> CoreResult<(u16, u16)> {
    if let Some((local_s, remote_s)) = spec.split_once(':') {
        let local_port = if local_s.trim().is_empty() {
            0
        } else {
            parse_port_allow_zero(local_s, "Local Port")?
        };
        let remote_port = parse_port(remote_s, "Remote Port")?;
        Ok((local_port, remote_port))
    } else {
        let port = parse_port(spec, "Port")?;
        Ok((port, port))
    }
}

fn next_arg(args: &[String], index: &mut usize, flag: &str) -> CoreResult<String> {
    if let Some(val) = args.get(*index + 1) {
        *index += 1;
        Ok(val.clone())
    } else {
        Err(JumpError::ParseError(format!(
            "Thiếu tham số ngay sau cờ '{flag}'"
        )))
    }
}

fn parse_port(raw: &str, label: &str) -> CoreResult<u16> {
    let port = raw
        .trim()
        .parse::<u16>()
        .map_err(|_| JumpError::ParseError(format!("{label} không hợp lệ: '{raw}'")))?;
    if port == 0 {
        return Err(JumpError::ParseError(format!("{label} phải > 0")));
    }
    Ok(port)
}

fn parse_port_allow_zero(raw: &str, label: &str) -> CoreResult<u16> {
    raw.trim()
        .parse::<u16>()
        .map_err(|_| JumpError::ParseError(format!("{label} không hợp lệ: '{raw}'")))
}

/// Shell-like tokenizer supporting single quotes, double quotes, and backslash escapes.
pub fn tokenize_shell(input: &str) -> CoreResult<Vec<String>> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut in_single = false;
    let mut in_double = false;
    let mut escaped = false;
    let mut token_started = false;

    for ch in input.chars() {
        if escaped {
            current.push(ch);
            escaped = false;
            token_started = true;
            continue;
        }
        if in_single {
            if ch == '\'' {
                in_single = false;
            } else {
                current.push(ch);
            }
            continue;
        }
        if in_double {
            match ch {
                '"' => in_double = false,
                '\\' => escaped = true,
                _ => current.push(ch),
            }
            continue;
        }
        match ch {
            '\\' => {
                escaped = true;
                token_started = true;
            }
            '\'' => {
                in_single = true;
                token_started = true;
            }
            '"' => {
                in_double = true;
                token_started = true;
            }
            c if c.is_whitespace() => {
                if token_started {
                    tokens.push(std::mem::take(&mut current));
                    token_started = false;
                }
            }
            _ => {
                current.push(ch);
                token_started = true;
            }
        }
    }

    if in_single || in_double {
        return Err(JumpError::ParseError(
            "Dấu ngoặc trích dẫn (' hoặc \") chưa được đóng".to_string(),
        ));
    }
    if escaped {
        current.push('\\');
    }
    if token_started {
        tokens.push(current);
    }

    Ok(tokens)
}
