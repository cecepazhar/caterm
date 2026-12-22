use serde::{Deserialize, Serialize};
use std::net::{TcpStream, ToSocketAddrs};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BastionHop {
    pub id: String,
    pub name: String,
    pub host: String,
    pub port: u16,
    pub username: String,
    pub auth_type: String, // "password", "key", "agent"
    pub key_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JumpChainConfig {
    pub id: String,
    pub name: String,
    pub target_host: String,
    pub target_port: u16,
    pub target_username: String,
    pub hops: Vec<BastionHop>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HopProbeStatus {
    pub hop_index: usize,
    pub name: String,
    pub host: String,
    pub port: u16,
    /// Direct TCP connection from this computer. `None`: not known, because a hop behind the
    /// first bastion is normally reachable only through that bastion.
    pub reachable: Option<bool>,
    pub latency_ms: Option<u64>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JumpChainProbeResult {
    pub chain_id: String,
    /// Only the first hop can be tested from here. The hops behind it and the target need an SSH
    /// login on the bastion, so this probe never claims that the whole chain works.
    pub first_hop_reachable: Option<bool>,
    pub hop_statuses: Vec<HopProbeStatus>,
    pub ssh_proxy_command: String,
    pub ssh_jump_directive: String,
}

/// Generates standard OpenSSH `ProxyJump` and `-J` CLI options for multi-hop
pub fn generate_ssh_jump_directives(
    hops: &[BastionHop],
    target_host: &str,
    target_port: u16,
    target_user: &str,
) -> (String, String) {
    // Without a user name OpenSSH uses its own configuration; never fill one in.
    let login = |user: &str, host: &str| {
        if user.is_empty() {
            host.to_string()
        } else {
            format!("{user}@{host}")
        }
    };
    let target = login(target_user, target_host);
    if hops.is_empty() {
        let direct_cmd = format!("ssh -p {target_port} {target}");
        return (direct_cmd.clone(), direct_cmd);
    }

    let jump_list: Vec<String> = hops
        .iter()
        .map(|h| {
            if h.port == 22 {
                login(&h.username, &h.host)
            } else {
                format!("{}:{}", login(&h.username, &h.host), h.port)
            }
        })
        .collect();

    let jump_spec = jump_list.join(",");
    let ssh_jump_directive = format!("-J {jump_spec}");
    let ssh_proxy_command = format!("ssh -J {jump_spec} -p {target_port} {target}");

    (ssh_proxy_command, ssh_jump_directive)
}

/// TCP connection to the hop by name or address. Returns the connect time in milliseconds.
fn probe_tcp(host: &str, port: u16) -> Result<u64, String> {
    let addrs = (host, port)
        .to_socket_addrs()
        .map_err(|e| format!("Could not resolve {host}: {e}"))?;
    let mut error = format!("{host} has no address");
    for addr in addrs {
        let start = std::time::Instant::now();
        match TcpStream::connect_timeout(&addr, std::time::Duration::from_secs(2)) {
            Ok(_) => return Ok(start.elapsed().as_millis() as u64),
            Err(e) => error = format!("Failed to connect to {addr}: {e}"),
        }
    }
    Err(error)
}

/// Tests from this computer which hops accept a direct TCP connection.
pub fn probe_jump_chain(config: &JumpChainConfig) -> JumpChainProbeResult {
    let hop_statuses: Vec<HopProbeStatus> = config
        .hops
        .iter()
        .enumerate()
        .map(|(idx, hop)| {
            let probe = probe_tcp(&hop.host, hop.port);
            HopProbeStatus {
                hop_index: idx,
                name: hop.name.clone(),
                host: hop.host.clone(),
                port: hop.port,
                reachable: match (&probe, idx) {
                    (Ok(_), _) => Some(true),
                    (Err(_), 0) => Some(false),
                    (Err(_), _) => None,
                },
                latency_ms: probe.as_ref().ok().copied(),
                error: probe.err(),
            }
        })
        .collect();

    let (ssh_proxy_command, ssh_jump_directive) = generate_ssh_jump_directives(
        &config.hops,
        &config.target_host,
        config.target_port,
        &config.target_username,
    );

    JumpChainProbeResult {
        chain_id: config.id.clone(),
        first_hop_reachable: hop_statuses.first().and_then(|h| h.reachable),
        hop_statuses,
        ssh_proxy_command,
        ssh_jump_directive,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_jump_directives_generation() {
        let hops = vec![
            BastionHop {
                id: "h1".into(),
                name: "Perimeter Bastion".into(),
                host: "jump1.corp.internal".into(),
                port: 22,
                username: "gatekeeper".into(),
                auth_type: "key".into(),
                key_id: None,
            },
            BastionHop {
                id: "h2".into(),
                name: "DMZ Step".into(),
                host: "dmz-jump.corp.internal".into(),
                port: 2222,
                username: "ops".into(),
                auth_type: "key".into(),
                key_id: None,
            },
        ];

        let (cmd, directive) = generate_ssh_jump_directives(&hops, "10.0.50.2", 22, "root");
        assert_eq!(
            directive,
            "-J gatekeeper@jump1.corp.internal,ops@dmz-jump.corp.internal:2222"
        );
        assert_eq!(
            cmd,
            "ssh -J gatekeeper@jump1.corp.internal,ops@dmz-jump.corp.internal:2222 -p 22 root@10.0.50.2"
        );
    }

    fn hop(host: &str, port: u16) -> BastionHop {
        BastionHop {
            id: String::new(),
            name: String::new(),
            host: host.into(),
            port,
            username: String::new(),
            auth_type: "key".into(),
            key_id: None,
        }
    }

    fn probe(hops: Vec<BastionHop>) -> JumpChainProbeResult {
        probe_jump_chain(&JumpChainConfig {
            id: "c".into(),
            name: String::new(),
            target_host: "t".into(),
            target_port: 22,
            target_username: String::new(),
            hops,
            created_at: String::new(),
        })
    }

    #[test]
    fn host_names_are_resolved_and_probed_on_their_own_port() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let r = probe(vec![hop("localhost", port)]);
        assert_eq!(r.first_hop_reachable, Some(true));
        assert!(r.hop_statuses[0].latency_ms.is_some());
        assert_eq!(
            r.ssh_proxy_command,
            format!("ssh -J localhost:{port} -p 22 t")
        );
    }

    #[test]
    fn unresolvable_hops_are_never_reachable() {
        let r = probe(vec![hop("bastion.invalid", 22), hop("inner.invalid", 22)]);
        assert_eq!(r.first_hop_reachable, Some(false));
        assert_eq!(r.hop_statuses[1].reachable, None);
        assert!(
            r.hop_statuses
                .iter()
                .all(|h| h.error.is_some() && h.latency_ms.is_none())
        );
        assert_eq!(probe(vec![]).first_hop_reachable, None);
    }
}
