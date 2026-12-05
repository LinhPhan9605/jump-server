#![forbid(unsafe_code)]

//! `jump-core`: Domain models, SSH / `kubectl port-forward` parser & command builder,
//! unified errors, and workspace events.

pub mod command_builder;
pub mod error;
pub mod events;
pub mod model;
pub mod parser;

pub use command_builder::{CommandSpec, build_command_spec};
pub use error::{CoreResult, ErrorCode, JumpError};
pub use events::{EventEnvelope, TunnelStatus, WorkspaceEvent};
pub use model::{
    AppLanguage, ConnectionGroup, ConnectionProfile, ConnectionProtocol, EnvironmentTag,
    HostIconKind, JumpHostConfig, JumpWorkspaceState, KubectlPortForwardConfig, ServiceKind,
    SshTerminalConfig, SshTunnelConfig, TerminalApp, slugify,
};
pub use parser::{ParsedCommand, parse_command_line, parse_quick_connect, tokenize_shell};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_sample_ssh_jump_command_and_roundtrips() {
        let raw = "ssh -i ./example-key -J jump_user@203.0.113.10 app_user@10.0.1.20 -L 3307:127.0.0.1:3306 -N";
        let parsed = parse_command_line(raw).expect("should parse ssh command");

        assert_eq!(parsed.protocol, ConnectionProtocol::SshTunnel);
        assert_eq!(parsed.service, ServiceKind::MySql);
        let ssh = parsed.ssh.as_ref().expect("ssh config");
        assert!(ssh.enabled);
        assert!(ssh.jump_host.enabled);
        assert_eq!(ssh.jump_host.username, "jump_user");
        assert_eq!(ssh.jump_host.host, "203.0.113.10");
        assert_eq!(ssh.jump_host.port, 22);
        assert_eq!(ssh.target_username, "app_user");
        assert_eq!(ssh.target_host, "10.0.1.20");
        assert_eq!(ssh.target_port, 22);
        assert_eq!(ssh.private_key_path, "./example-key");
        assert_eq!(ssh.local_port, 3307);
        assert_eq!(ssh.remote_host, "127.0.0.1");
        assert_eq!(ssh.remote_port, 3306);
        assert!(ssh.no_remote_command);

        let mut profile = ConnectionProfile::new_ssh_default("conn-1");
        parsed.apply_to_profile(&mut profile, true);
        let spec = profile.build_command_spec(None).expect("build spec");
        assert_eq!(spec.to_shell_string(), raw);
    }

    #[test]
    fn parses_sample_kubectl_port_forward_and_roundtrips() {
        let raw = "kubectl port-forward -n my-app-dev pod/postgres-0 5433:5432";
        let parsed = parse_command_line(raw).expect("should parse kubectl command");

        assert_eq!(parsed.protocol, ConnectionProtocol::KubectlPortForward);
        assert_eq!(parsed.service, ServiceKind::PostgreSql);
        assert_eq!(parsed.environment, EnvironmentTag::Development);
        let k8s = parsed.kubectl.as_ref().expect("kubectl config");
        assert_eq!(k8s.namespace, "my-app-dev");
        assert_eq!(k8s.resource, "pod/postgres-0");
        assert_eq!(k8s.local_port, 5433);
        assert_eq!(k8s.remote_port, 5432);

        let mut profile = ConnectionProfile::new_kubectl_default("conn-2");
        parsed.apply_to_profile(&mut profile, true);
        let spec = profile.build_command_spec(None).expect("build spec");
        assert_eq!(spec.to_shell_string(), raw);
    }

    #[test]
    fn parses_ssh_with_custom_ports_and_bind_address() {
        let raw = "$ ssh -i '/Users/me/my key.pem' -J admin@10.0.0.1:2222 -p 2200 dev@10.0.0.2 -L 0.0.0.0:15432:db.internal:5432 -fN";
        let parsed = parse_command_line(raw).expect("should parse");
        let ssh = parsed.ssh.expect("ssh");
        assert_eq!(ssh.private_key_path, "/Users/me/my key.pem");
        assert_eq!(ssh.jump_host.port, 2222);
        assert_eq!(ssh.target_port, 2200);
        assert_eq!(ssh.local_bind_address, "0.0.0.0");
        assert_eq!(ssh.local_port, 15432);
        assert_eq!(ssh.remote_host, "db.internal");
        assert_eq!(ssh.remote_port, 5432);
        assert!(ssh.no_remote_command);
        assert_eq!(parsed.service, ServiceKind::PostgreSql);
    }

    #[test]
    fn rejects_invalid_commands_without_panicking() {
        assert!(parse_command_line("").is_err());
        assert!(parse_command_line("curl https://example.com").is_err());
        assert!(parse_command_line("kubectl get pods").is_err());
        assert!(parse_command_line("ssh -L invalid host").is_err());
        assert!(parse_command_line("ssh 'unclosed").is_err());
    }

    #[test]
    fn sample_profiles_are_valid_and_build_commands() {
        let samples = ConnectionProfile::sample_profiles();
        assert_eq!(samples.len(), 3);
        assert_eq!(
            samples[0].command_preview(),
            "ssh -i ./example-key -J jump_user@203.0.113.10 app_user@10.0.1.20 -L 3307:127.0.0.1:3306 -N"
        );
        assert_eq!(
            samples[1].command_preview(),
            "kubectl port-forward -n my-app-dev pod/postgres-0 5433:5432"
        );
        assert_eq!(
            samples[2].command_preview(),
            "ssh -i ~/.ssh/id_rsa ubuntu@203.0.113.10"
        );
    }

    #[test]
    fn parses_interactive_ssh_terminal_and_quick_connect() {
        let parsed = parse_command_line("ssh -i ~/.ssh/id_rsa -p 2222 ubuntu@203.0.113.10")
            .expect("parse interactive ssh");
        assert_eq!(parsed.protocol, ConnectionProtocol::SshTerminal);
        let term = parsed.terminal.as_ref().expect("terminal cfg");
        assert_eq!(term.host, "203.0.113.10");
        assert_eq!(term.port, 2222);
        assert_eq!(term.username, "ubuntu");
        assert_eq!(term.private_key_path, "~/.ssh/id_rsa");

        let quick = parse_quick_connect("dev_user@198.51.100.20:2200").expect("quick connect");
        assert_eq!(quick.protocol, ConnectionProtocol::SshTerminal);
        let qt = quick.terminal.expect("quick term");
        assert_eq!(qt.username, "dev_user");
        assert_eq!(qt.host, "198.51.100.20");
        assert_eq!(qt.port, 2200);
    }

    #[test]
    fn parses_and_builds_two_hop_jump_chain_for_terminal_and_tunnel() {
        let raw_term = "ssh -i ./example-key -J jump1@203.0.113.10,jump2@198.51.100.20:2222 app@10.0.1.30";
        let parsed = parse_command_line(raw_term).expect("parse 2-hop terminal");
        assert_eq!(parsed.protocol, ConnectionProtocol::SshTerminal);
        let term = parsed.terminal.as_ref().expect("term");
        assert!(term.jump_host.enabled);
        assert_eq!(term.jump_host.host, "203.0.113.10");
        assert!(term.jump_host_2.enabled);
        assert_eq!(term.jump_host_2.host, "198.51.100.20");
        assert_eq!(term.jump_host_2.port, 2222);

        let mut profile = ConnectionProfile::new_terminal_default("conn-2hop");
        parsed.apply_to_profile(&mut profile, true);
        assert_eq!(profile.command_preview(), raw_term);

        let raw_tunnel = "ssh -i ./example-key -J jump1@203.0.113.10,jump2@198.51.100.20 app@10.0.1.30 -L 3307:127.0.0.1:3306 -N";
        let parsed_t = parse_command_line(raw_tunnel).expect("parse 2-hop tunnel");
        assert_eq!(parsed_t.protocol, ConnectionProtocol::SshTunnel);
        let mut tprof = ConnectionProfile::new_ssh_default("conn-2hop-tunnel");
        parsed_t.apply_to_profile(&mut tprof, true);
        assert_eq!(tprof.command_preview(), raw_tunnel);
    }
}
