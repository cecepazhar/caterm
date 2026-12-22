//! DevOps Network & Security Audit Tooling (`network_audit.rs`).
//!
//! Provides automated, agentless remote audits over SSH exec sessions:
//! 1. Egress Port & Hole Hunter: tests outbound connectivity to critical/dangerous ports
//!    (25 SMTP, 53 DNS leak, 445 SMB, 3306 MySQL, 5432 Postgres, 6379 Redis).
//! 2. Inbound Exposure Audit: detects listening ports (`ss -tulpn` / `netstat`) binding to `0.0.0.0` or `::`
//!    without authentication or internal isolation.
//! 3. Network Benchmark & Latency Probe: MTR/traceroute hop analysis, ping latency, and packet loss visualizer.
//! 4. SSH & Host Hardening Checklist: verifies `/etc/ssh/sshd_config` (PermitRootLogin, PasswordAuthentication),
//!    firewall status (UFW / iptables), and kernel security baselines.
//!
//! Rule for every tool in this file: a value that was not measured is `None` (the UI shows "not
//! measured") or the whole call is an error. Never substitute a typical or default number.

use crate::error::{CatermError, IoError, ValidationError};
use serde::{Deserialize, Serialize};

pub use crate::tls_audit::{TlsAuditResult, run_tls_audit};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EgressPortResult {
    pub port: u16,
    pub target: String,
    pub service_label: String,
    pub status: String, // "OPEN_LEAK", "BLOCKED", "TIMEOUT", "SKIPPED" (not tested)
    pub risk_level: String, // "CRITICAL", "HIGH", "MEDIUM", "LOW"
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InboundListeningPort {
    pub proto: String,
    pub local_address: String,
    pub port: u16,
    pub process: String,
    pub is_wildcard: bool, // 0.0.0.0 or [::]
    pub risk_level: String,
    pub recommendation: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LatencyProbeResult {
    pub target: String,
    pub packet_loss_pct: Option<f64>,
    pub avg_latency_ms: Option<f64>,
    pub min_latency_ms: Option<f64>,
    pub max_latency_ms: Option<f64>,
    pub hops: Vec<String>,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HardeningCheckItem {
    pub name: String,
    pub category: String, // "SSH", "FIREWALL", "KERNEL"
    pub current_value: String,
    pub recommended_value: String,
    pub status: String, // "PASS", "WARN", "FAIL", "UNKNOWN" (could not be read)
    pub details: String,
}

// ---------------------------------------------------------------------------
// DevOps Diagnostics & Lab Suite Structs
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerBenchmarkResult {
    pub host_id: String,
    pub timestamp: i64,
    pub cpu_cores: Option<usize>,
    pub cpu_single_score: Option<f64>,
    pub cpu_multi_score: Option<f64>,
    pub ram_bandwidth_mbps: Option<f64>,
    pub disk_write_iops_4k: Option<f64>,
    pub disk_write_mbps_64k: Option<f64>,
    pub disk_write_mbps_1m: Option<f64>,
    pub details: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpeedTestResult {
    pub host_id: String,
    pub timestamp: i64,
    pub server_target: String,
    pub ping_ms: Option<f64>,
    pub jitter_ms: Option<f64>,
    pub download_mbps: Option<f64>,
    pub upload_mbps: Option<f64>,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QosAuditResult {
    pub host_id: String,
    pub timestamp: i64,
    pub idle_latency_ms: f64,
    pub download_load_latency_ms: Option<f64>,
    pub upload_load_latency_ms: Option<f64>,
    /// "A+", "A", "B", "C", "D", "F"; `None` unless both loaded latencies were measured.
    pub bufferbloat_grade: Option<String>,
    pub delta_load_ms: Option<f64>,
    pub recommendation: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MeshNodePing {
    pub target_host: String,
    pub target_label: String,
    pub reachable: bool,
    pub rtt_ms: Option<f64>,
    /// `None` when ping gave no result at all (for example the name did not resolve).
    pub packet_loss_pct: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MeshLatencyMatrix {
    pub source_host_id: String,
    pub timestamp: i64,
    pub nodes: Vec<MeshNodePing>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PmtudResult {
    pub host_id: String,
    pub target_ip: String,
    pub optimal_mtu: u16,
    pub hops_tested: Vec<u16>,
    pub status: String,
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubnetDiscoveredHost {
    pub ip: String,
    pub is_alive: bool,
    /// `None` when the source host has no bash/timeout to test ports with.
    pub open_ports: Option<Vec<u16>>,
    pub rtt_ms: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubnetSweepResult {
    pub host_id: String,
    pub cidr: String,
    pub total_scanned: usize,
    pub active_hosts: usize,
    pub hosts: Vec<SubnetDiscoveredHost>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SuspiciousOutboundSocket {
    pub pid: u32,
    pub process_name: String,
    pub exe_path: String,
    pub cmdline: String,
    pub remote_address: String,
    pub severity: String, // "CRITICAL", "HIGH", "WARN"
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ThreatWatchdogResult {
    pub host_id: String,
    pub timestamp: i64,
    pub suspicious_sockets: Vec<SuspiciousOutboundSocket>,
    pub total_analyzed: usize,
    /// Processes whose executable path this SSH user may not read.
    pub unreadable_processes: usize,
    /// "CLEAN", "PARTIAL" (nothing found, but not everything was readable), "COMPROMISED"
    pub threat_level: String,
    pub summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditReport {
    pub host_id: String,
    pub timestamp: i64,
    pub egress_results: Vec<EgressPortResult>,
    pub inbound_ports: Vec<InboundListeningPort>,
    pub latency_probe: LatencyProbeResult,
    pub hardening_checklist: Vec<HardeningCheckItem>,
    /// False when neither `ss` nor `netstat` could list listening ports.
    pub inbound_checked: bool,
    /// Names of checks that could not be carried out. They are not part of the score.
    pub unchecked: Vec<String>,
    /// 0 - 100%; `None` when the listening ports or the SSH configuration could not be read.
    pub summary_score: Option<u32>,
}

/// Bash script executed on remote host to gather all audit information in a structured, parseable format.
const AUDIT_SCRIPT: &str = r#"
LC_ALL=C; export LC_ALL
PATH="$PATH:/usr/sbin:/sbin"; export PATH
echo "===CATERM_AUDIT_START==="

echo "---SECTION:EGRESS---"
# Only targets that are known to listen on the port say anything about egress filtering.
test_egress() {
    port=$1
    host=$2
    label=$3
    risk=$4
    if ! command -v bash >/dev/null 2>&1 || ! command -v timeout >/dev/null 2>&1; then
        echo "$port|$host|$label|SKIPPED|$risk|Not tested: needs bash and timeout on the host"
        return
    fi
    if command -v getent >/dev/null 2>&1 && ! getent hosts "$host" >/dev/null 2>&1; then
        echo "$port|$host|$label|SKIPPED|$risk|Not tested: the host cannot resolve $host"
        return
    fi
    timeout 4 bash -c "</dev/tcp/$host/$port" 2>/dev/null
    res=$?
    if [ $res -eq 0 ]; then
        echo "$port|$host|$label|OPEN_LEAK|$risk|Outbound connection succeeded"
    elif [ $res -eq 124 ]; then
        echo "$port|$host|$label|TIMEOUT|$risk|No answer within 4 seconds: filtered or unreachable"
    else
        echo "$port|$host|$label|BLOCKED|$risk|Connection refused or no route"
    fi
}
skip_egress() {
    echo "$1||$2|SKIPPED|$3|Not tested: no public server to test this port against"
}

test_egress 25 "smtp.gmail.com" "SMTP Mail" "HIGH"
test_egress 53 "one.one.one.one" "DNS Leak" "MEDIUM"
skip_egress 445 "SMB NetBIOS" "CRITICAL"
skip_egress 3306 "MySQL Remote" "HIGH"
skip_egress 5432 "Postgres Remote" "HIGH"
skip_egress 6379 "Redis Unauth" "CRITICAL"

echo "---SECTION:INBOUND---"
# Check listening ports
if command -v ss >/dev/null 2>&1; then
    ss -tuln >/dev/null 2>&1 && echo "INBOUND_OK"
    ss -tulpn 2>/dev/null | tail -n +2 | while read -r line; do
        proto=$(echo "$line" | awk '{print $1}')
        local_addr=$(echo "$line" | awk '{print $5}')
        proc=$(echo "$line" | awk '{print $7}')
        echo "$proto|$local_addr|$proc"
    done
elif command -v netstat >/dev/null 2>&1; then
    netstat -tuln >/dev/null 2>&1 && echo "INBOUND_OK"
    netstat -tulpn 2>/dev/null | tail -n +3 | while read -r line; do
        proto=$(echo "$line" | awk '{print $1}')
        local_addr=$(echo "$line" | awk '{print $4}')
        proc=$(echo "$line" | awk '{print $7}')
        echo "$proto|$local_addr|$proc"
    done
fi

echo "---SECTION:PROBE---"
# Latency & ping check to 1.1.1.1
if command -v ping >/dev/null 2>&1; then
    ping_out=$(ping -c 4 -W 2 1.1.1.1 2>/dev/null || true)
    echo "$ping_out"
fi
echo "---HOPS---"
if command -v traceroute >/dev/null 2>&1; then
    traceroute -m 8 -q 1 1.1.1.1 2>/dev/null || true
elif command -v tracepath >/dev/null 2>&1; then
    tracepath -m 8 1.1.1.1 2>/dev/null || true
fi

echo "---SECTION:HARDENING---"
# Effective sshd settings. `sshd -T` needs root; otherwise read the files in sshd order (the
# first value wins, and distributions include sshd_config.d at the top). A file that exists but
# cannot be read makes the answer unknown.
sshd_file="/etc/ssh/sshd_config"
effective=$(sshd -T 2>/dev/null || true)
sshd_value() {
    if [ -n "$effective" ]; then
        echo "$effective" | awk -v k="$1" 'tolower($1)==tolower(k) {print $2; exit}'
        return
    fi
    if [ ! -r "$sshd_file" ]; then echo unknown; return; fi
    files="$sshd_file"
    if grep -Eqi '^[[:space:]]*Include' "$sshd_file"; then
        files=""
        for f in /etc/ssh/sshd_config.d/*.conf; do [ -e "$f" ] && files="$files $f"; done
        files="$files $sshd_file"
    fi
    for f in $files; do
        if [ ! -r "$f" ]; then echo unknown; return; fi
        v=$(awk -v k="$1" 'tolower($1)=="match" {exit} tolower($1)==tolower(k) {print $2; exit}' "$f")
        if [ -n "$v" ]; then echo "$v"; return; fi
    done
    echo "$2 (default)"
}
echo "PermitRootLogin|$(sshd_value PermitRootLogin prohibit-password)"
echo "PasswordAuthentication|$(sshd_value PasswordAuthentication yes)"
echo "PubkeyAuthentication|$(sshd_value PubkeyAuthentication yes)"

# Firewall check. Both tools need root to answer.
if command -v ufw >/dev/null 2>&1; then
    echo "UFWStatus|$(ufw status 2>/dev/null | head -1)"
elif command -v iptables >/dev/null 2>&1; then
    if rules=$(iptables -S 2>/dev/null); then
        echo "IptablesRulesCount|$(echo "$rules" | grep -c '^-A')"
    else
        echo "IptablesRulesCount|"
    fi
else
    echo "Firewall|none"
fi

echo "===CATERM_AUDIT_END==="
"#;

pub fn run_network_security_audit(host_id: &str) -> Result<AuditReport, CatermError> {
    let raw_output = execute_shell_or_ssh(host_id, AUDIT_SCRIPT)?;
    let report = parse_audit_output(host_id, &raw_output)?;

    let score = report
        .summary_score
        .map_or_else(|| "not determined".to_string(), |s| format!("{s}%"));
    let _ = crate::audit::log_event(
        "SECURITY_AUDIT",
        Some(host_id),
        &format!("Completed Network & Security Audit for host {host_id}. Score: {score}"),
    );

    Ok(report)
}

pub(crate) fn parse_audit_output(host_id: &str, raw: &str) -> Result<AuditReport, CatermError> {
    require_marker(raw, "===CATERM_AUDIT_END===", "The security audit")?;
    let mut inbound_checked = false;
    let mut unchecked: Vec<String> = Vec::new();
    let now = jiff::Timestamp::now().as_millisecond();
    let mut egress_results = Vec::new();
    let mut inbound_ports = Vec::new();
    let mut hardening_checklist = Vec::new();
    let mut ping_lines = Vec::new();
    let mut hop_lines = Vec::new();

    let mut current_section = "";

    for line in raw.lines() {
        let line = line.trim();
        if line.starts_with("---SECTION:EGRESS---") {
            current_section = "EGRESS";
            continue;
        } else if line.starts_with("---SECTION:INBOUND---") {
            current_section = "INBOUND";
            continue;
        } else if line.starts_with("---SECTION:PROBE---") {
            current_section = "PROBE";
            continue;
        } else if line.starts_with("---HOPS---") {
            current_section = "HOPS";
            continue;
        } else if line.starts_with("---SECTION:HARDENING---") {
            current_section = "HARDENING";
            continue;
        } else if line.starts_with("===CATERM_AUDIT_") {
            continue;
        }

        if line.is_empty() {
            continue;
        }

        match current_section {
            "EGRESS" => {
                let parts: Vec<&str> = line.split('|').collect();
                if parts.len() >= 6 {
                    let Some(port) = parts.first().and_then(|p| p.parse::<u16>().ok()) else {
                        continue;
                    };
                    let target = parts.get(1).unwrap_or(&"").to_string();
                    let service_label = parts.get(2).unwrap_or(&"").to_string();
                    let status = parts.get(3).unwrap_or(&"SKIPPED").to_string();
                    let risk_level = parts.get(4).unwrap_or(&"MEDIUM").to_string();
                    let notes = parts.get(5).unwrap_or(&"").to_string();
                    if status == "SKIPPED" {
                        unchecked.push(format!("Egress {port} ({service_label})"));
                    }

                    egress_results.push(EgressPortResult {
                        port,
                        target,
                        service_label,
                        status,
                        risk_level,
                        notes,
                    });
                }
            }
            "INBOUND" if line == "INBOUND_OK" => inbound_checked = true,
            "INBOUND" => {
                let parts: Vec<&str> = line.split('|').collect();
                if parts.len() >= 3 {
                    let proto = parts.first().unwrap_or(&"tcp").to_string();
                    let full_addr = parts.get(1).unwrap_or(&"").to_string();
                    let proc = parts.get(2).unwrap_or(&"-").to_string();

                    let Some((addr, port)) = parse_addr_and_port(&full_addr) else {
                        continue;
                    };
                    let is_wildcard =
                        addr == "0.0.0.0" || addr == "::" || addr == "*" || addr.is_empty();

                    let risk_level = if is_wildcard && (port == 22 || port == 80 || port == 443) {
                        "LOW".to_string()
                    } else if is_wildcard
                        && (port == 3306
                            || port == 5432
                            || port == 6379
                            || port == 27017
                            || port == 9200)
                    {
                        "CRITICAL".to_string()
                    } else if is_wildcard {
                        "HIGH".to_string()
                    } else {
                        "LOW".to_string()
                    };

                    let recommendation = if risk_level == "CRITICAL" {
                        "Bind to 127.0.0.1 or protect with firewall/UFW rules immediately."
                            .to_string()
                    } else if is_wildcard {
                        "Exposed to all interfaces (0.0.0.0). Verify if public exposure is required.".to_string()
                    } else {
                        "Protected / Localhost binding only.".to_string()
                    };

                    inbound_ports.push(InboundListeningPort {
                        proto,
                        local_address: full_addr,
                        port,
                        process: proc,
                        is_wildcard,
                        risk_level,
                        recommendation,
                    });
                }
            }
            "PROBE" => {
                ping_lines.push(line.to_string());
            }
            "HOPS" => {
                hop_lines.push(line.to_string());
            }
            "HARDENING" => {
                let parts: Vec<&str> = line.split('|').collect();
                if let [key, value, ..] = parts.as_slice()
                    && let Some(item) = hardening_item(key, value.trim())
                {
                    if item.status == "UNKNOWN" {
                        unchecked.push(item.name.clone());
                    }
                    hardening_checklist.push(item);
                }
            }
            _ => {}
        }
    }

    let ping = parse_ping_summary(&ping_lines);
    if ping.avg_ms.is_none() {
        unchecked.push("Latency (ping 1.1.1.1)".to_string());
    }
    if !inbound_checked {
        unchecked.push("Listening ports".to_string());
    }
    let latency_probe = LatencyProbeResult {
        target: "1.1.1.1 (Cloudflare DNS)".to_string(),
        packet_loss_pct: ping.loss_pct,
        avg_latency_ms: ping.avg_ms,
        min_latency_ms: ping.min_ms,
        max_latency_ms: ping.max_ms,
        hops: hop_lines,
        status: match ping.loss_pct {
            None => "NOT_MEASURED",
            Some(loss) if loss >= 20.0 => "DEGRADED",
            Some(loss) if loss > 0.0 => "FAIR",
            Some(_) => "EXCELLENT",
        }
        .to_string(),
    };

    // Calculate score
    let mut total_score: i32 = 100;
    for e in &egress_results {
        if e.status == "OPEN_LEAK" && e.risk_level == "CRITICAL" {
            total_score -= 15;
        } else if e.status == "OPEN_LEAK" && e.risk_level == "HIGH" {
            total_score -= 10;
        }
    }

    for p in &inbound_ports {
        if p.risk_level == "CRITICAL" {
            total_score -= 20;
        } else if p.risk_level == "HIGH" {
            total_score -= 8;
        }
    }

    for h in &hardening_checklist {
        if h.status == "FAIL" {
            total_score -= 12;
        } else if h.status == "WARN" {
            total_score -= 5;
        }
    }

    let ssh: Vec<&HardeningCheckItem> = hardening_checklist
        .iter()
        .filter(|h| h.category == "SSH")
        .collect();
    let ssh_known = !ssh.is_empty() && ssh.iter().all(|h| h.status != "UNKNOWN");
    let summary_score = (inbound_checked && ssh_known).then(|| total_score.clamp(0, 100) as u32);

    Ok(AuditReport {
        host_id: host_id.to_string(),
        timestamp: now,
        egress_results,
        inbound_ports,
        latency_probe,
        hardening_checklist,
        inbound_checked,
        unchecked,
        summary_score,
    })
}

/// One checklist line. `value` is empty or "unknown" when the host could not tell us.
fn hardening_item(key: &str, value: &str) -> Option<HardeningCheckItem> {
    let v = value.to_lowercase();
    let setting = v.split_whitespace().next().unwrap_or("");
    let unknown = setting.is_empty() || setting == "unknown";
    let (name, category, recommended, passed, pass_text, bad, bad_text) = match key {
        "PermitRootLogin" => (
            "SSH PermitRootLogin",
            "SSH",
            "no / prohibit-password",
            matches!(
                setting,
                "no" | "prohibit-password" | "without-password" | "forced-commands-only"
            ),
            "Root login over SSH is restricted.",
            "FAIL",
            "Direct root SSH logins permitted. High security risk.",
        ),
        "PasswordAuthentication" => (
            "SSH PasswordAuthentication",
            "SSH",
            "no",
            setting == "no",
            "Password auth disabled; keys required.",
            "WARN",
            "Password authentication is active; consider SSH keys only.",
        ),
        "PubkeyAuthentication" => (
            "SSH PubkeyAuthentication",
            "SSH",
            "yes",
            setting != "no",
            "Public key authentication is enabled.",
            "FAIL",
            "Public key authentication is disabled.",
        ),
        "UFWStatus" => (
            "UFW Firewall Status",
            "FIREWALL",
            "active",
            v == "status: active",
            "UFW firewall is enabled and active.",
            "FAIL",
            "UFW firewall is inactive or disabled.",
        ),
        "IptablesRulesCount" => (
            "Iptables Rules Present",
            "FIREWALL",
            "> 0 filtering rules",
            v.parse::<u32>().is_ok_and(|n| n > 0),
            "Iptables rules detected in system.",
            "WARN",
            "No iptables filtering rules found.",
        ),
        "Firewall" => (
            "Firewall",
            "FIREWALL",
            "active",
            false,
            "",
            "UNKNOWN",
            "Neither ufw nor iptables is installed. nftables and cloud firewalls are not checked.",
        ),
        _ => return None,
    };
    let (status, details) = if unknown {
        (
            "UNKNOWN",
            "Could not be read. This check usually needs root on the host.",
        )
    } else if passed {
        ("PASS", pass_text)
    } else {
        (bad, bad_text)
    };
    Some(HardeningCheckItem {
        name: name.to_string(),
        category: category.to_string(),
        current_value: if unknown { "unknown" } else { value }.to_string(),
        recommended_value: recommended.to_string(),
        status: status.to_string(),
        details: details.to_string(),
    })
}

fn parse_addr_and_port(addr_str: &str) -> Option<(String, u16)> {
    let (ip, port) = addr_str.trim().rsplit_once(':')?;
    let ip = ip.trim_matches(|c| c == '[' || c == ']').to_string();
    Some((ip, port.parse().ok()?))
}

fn not_measured(msg: impl Into<String>) -> CatermError {
    CatermError::Io(IoError::Generic(msg.into()))
}

fn invalid(msg: impl Into<String>) -> CatermError {
    CatermError::Validation(ValidationError::Generic(msg.into()))
}

/// Every script ends by printing `marker`. Without it the output is empty or cut short, and
/// "nothing found" would be a guess.
fn require_marker(raw: &str, marker: &str, what: &str) -> Result<(), CatermError> {
    if raw.lines().any(|l| l.trim() == marker) {
        return Ok(());
    }
    Err(not_measured(format!(
        "{what} did not finish on the host, so there is no result (it needs a POSIX shell)"
    )))
}

/// Host names and IP addresses that are safe to place in a shell script.
fn is_network_host(s: &str) -> bool {
    !s.is_empty()
        && !s.starts_with('-')
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | ':' | '-' | '_' | '%'))
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

fn execute_shell_or_ssh(host_id: &str, script: &str) -> Result<String, CatermError> {
    if host_id.trim().is_empty() {
        return Err(CatermError::Validation(ValidationError::Generic(
            "host_id cannot be empty".to_string(),
        )));
    }

    if host_id == "local" || host_id == "__local__" {
        #[cfg(not(windows))]
        {
            let mut cmd = std::process::Command::new("sh");
            cmd.args(["-c", script]);
            let out = cmd.output().map_err(|e| {
                CatermError::Io(IoError::Generic(format!(
                    "Failed to execute local shell script: {e}"
                )))
            })?;
            Ok(String::from_utf8_lossy(&out.stdout).to_string())
        }
        #[cfg(windows)]
        {
            Err(CatermError::Validation(ValidationError::Generic(
                "Local diagnostic script on Windows is not supported, run against Linux SSH host"
                    .to_string(),
            )))
        }
    } else {
        use std::io::Read;
        crate::ssh::with_exec_session(host_id, |sess| {
            let mut channel = sess.channel_session().map_err(|e| {
                CatermError::Ssh(crate::error::SshError::Generic(format!(
                    "Failed to open SSH exec channel: {e}"
                )))
            })?;
            channel.exec(script).map_err(|e| {
                CatermError::Ssh(crate::error::SshError::Generic(format!(
                    "Failed to execute script over SSH: {e}"
                )))
            })?;

            let mut buf = Vec::new();
            let _ = channel.read_to_end(&mut buf);
            let _ = channel.wait_close();
            Ok(String::from_utf8_lossy(&buf).to_string())
        })
    }
}

/// CPU and memory work runs inside python3 and is timed there, so a missing python3 yields no
/// score instead of the time it took to fail.
const BENCH_SCRIPT: &str = r#"
LC_ALL=C; export LC_ALL
echo "CORES|$(nproc 2>/dev/null || getconf _NPROCESSORS_ONLN 2>/dev/null)"
python3 - 2>/dev/null <<'PY'
import time, os
N = 2500000
def work(n):
    return sum(i * i for i in range(n))
t = time.perf_counter(); work(N); dt = time.perf_counter() - t
print("CPU_SINGLE|%d|%.6f" % (N, dt), flush=True)
try:
    import multiprocessing
    cores = os.cpu_count()
    with multiprocessing.get_context("fork").Pool(cores) as pool:
        pool.map(work, [1000] * cores, 1)
        t = time.perf_counter(); pool.map(work, [N] * cores, 1); dt = time.perf_counter() - t
    print("CPU_MULTI|%d|%.6f" % (N * cores, dt), flush=True)
except Exception:
    pass
try:
    size = 64 * 1024 * 1024
    src = bytearray(os.urandom(1024) * (size // 1024)); dst = bytearray(size)
    best = None
    for _ in range(6):
        t = time.perf_counter(); dst[:] = src; dt = time.perf_counter() - t
        best = dt if best is None else min(best, dt)
    print("RAM_COPY|%d|%.6f" % (size, best), flush=True)
except Exception:
    pass
PY

# Direct writes, on a directory that is not held in memory.
for d in "$TMPDIR" /var/tmp /tmp "$HOME"; do
    [ -n "$d" ] && [ -w "$d" ] || continue
    case "$(stat -f -c %T "$d" 2>/dev/null)" in tmpfs|ramfs) continue ;; esac
    f_bench="$d/caterm_bench_$$"
    disk() {
        echo "$1|$(dd if=/dev/zero of="$f_bench" bs=$2 count=$3 oflag=direct 2>&1 | grep copied)"
    }
    disk DISK_4K 4096 2500
    disk DISK_64K 65536 500
    disk DISK_1M 1048576 64
    rm -f "$f_bench"
    break
done
echo "===BENCH_END==="
"#;

pub fn run_server_benchmark(host_id: &str) -> Result<ServerBenchmarkResult, CatermError> {
    let raw = execute_shell_or_ssh(host_id, BENCH_SCRIPT)?;
    let result = parse_benchmark(host_id, &raw)?;
    let _ = crate::audit::log_event(
        "SERVER_BENCHMARK",
        Some(host_id),
        &format!(
            "Executed Server Benchmark on host {host_id}. {}",
            result.details
        ),
    );
    Ok(result)
}

fn parse_benchmark(host_id: &str, raw: &str) -> Result<ServerBenchmarkResult, CatermError> {
    require_marker(raw, "===BENCH_END===", "The benchmark")?;
    let field = |key: &str| {
        raw.lines()
            .filter_map(|l| l.trim().split_once('|'))
            .find(|(k, _)| *k == key)
            .map(|(_, v)| v)
    };
    // "<amount>|<seconds>" as amount per second
    let rate = |key: &str| {
        let (amount, secs) = field(key)?.split_once('|')?;
        per_second(amount.parse().ok()?, secs.parse().ok()?)
    };
    let cores = field("CORES")
        .and_then(|v| v.parse::<usize>().ok())
        .filter(|n| *n > 0);
    // 1 point = 25,000 loop iterations per second, the same scale for one core and for all.
    let single = rate("CPU_SINGLE").map(|r| round1(r / 25_000.0));
    let multi = rate("CPU_MULTI").map(|r| round1(r / 25_000.0));
    let ram = rate("RAM_COPY").map(|r| round1(r / 1e6));
    let disk = |key: &str| field(key).and_then(parse_dd_bytes_per_second);
    let iops_4k = disk("DISK_4K").map(|r| round1(r / 4096.0));
    let mbps_64k = disk("DISK_64K").map(|r| round1(r / 1e6));
    let mbps_1m = disk("DISK_1M").map(|r| round1(r / 1e6));

    if [single, multi, ram, iops_4k, mbps_64k, mbps_1m]
        .iter()
        .all(Option::is_none)
    {
        return Err(not_measured(
            "Nothing could be measured: the host has no python3 (CPU, RAM) and does not allow direct disk writes (dd oflag=direct)",
        ));
    }

    let mut details = Vec::new();
    if let Some(n) = cores {
        details.push(format!("{n} cores"));
    }
    if let Some(v) = ram {
        details.push(format!("RAM {v:.1} MB/s"));
    }
    if let Some(v) = mbps_1m {
        details.push(format!("Disk Seq {v:.1} MB/s"));
    }
    if single.is_none() {
        details.push("CPU and RAM not measured (needs python3)".to_string());
    }
    if mbps_1m.is_none() {
        details.push("disk not measured (direct writes unavailable)".to_string());
    }
    Ok(ServerBenchmarkResult {
        host_id: host_id.to_string(),
        timestamp: jiff::Timestamp::now().as_millisecond(),
        cpu_cores: cores,
        cpu_single_score: single,
        cpu_multi_score: multi,
        ram_bandwidth_mbps: ram,
        disk_write_iops_4k: iops_4k,
        disk_write_mbps_64k: mbps_64k,
        disk_write_mbps_1m: mbps_1m,
        details: details.join(", "),
    })
}

fn per_second(amount: f64, secs: f64) -> Option<f64> {
    (amount > 0.0 && secs > 0.0).then(|| amount / secs)
}

/// `10240000 bytes (10 MB, 9.8 MiB) copied, 0.0123 s, 832 MB/s` (GNU) or
/// `10240000 bytes (9.8MB) copied, 0.012300 seconds, 794.0MB/s` (BusyBox)
fn parse_dd_bytes_per_second(line: &str) -> Option<f64> {
    let bytes = line.split_whitespace().next()?.parse().ok()?;
    let (_, after) = line.split_once("copied,")?;
    per_second(bytes, after.split_whitespace().next()?.parse().ok()?)
}

/// curl reports its own exit code, HTTP status, byte count and speed, so an error page or a
/// dropped connection is never mistaken for a fast transfer.
const SPEED_SCRIPT: &str = r#"
LC_ALL=C; export LC_ALL
ping -c 5 -W 2 1.1.1.1 2>/dev/null
if command -v curl >/dev/null 2>&1; then
    out=$(curl -s -o /dev/null --max-time 60 -w '%{http_code}|%{size_download}|%{speed_download}' "https://speed.cloudflare.com/__down?bytes=10000000")
    echo "DOWN|$?|$out"
    out=$(head -c 2097152 /dev/zero | curl -s -o /dev/null --max-time 60 -w '%{http_code}|%{size_upload}|%{speed_upload}' -X POST --data-binary @- "https://speed.cloudflare.com/__up")
    echo "UP|$?|$out"
else
    echo "NO_CURL"
fi
echo "===SPEED_END==="
"#;

pub fn run_network_speed_test(host_id: &str) -> Result<SpeedTestResult, CatermError> {
    let raw = execute_shell_or_ssh(host_id, SPEED_SCRIPT)?;
    parse_speed_test(host_id, &raw)
}

fn parse_speed_test(host_id: &str, raw: &str) -> Result<SpeedTestResult, CatermError> {
    require_marker(raw, "===SPEED_END===", "The speed test")?;
    let lines: Vec<String> = raw.lines().map(|l| l.trim().to_string()).collect();
    let ping = parse_ping_summary(&lines);
    let transfer = |key: &str, expected_bytes: f64| {
        let line = lines.iter().find_map(|l| l.strip_prefix(key))?;
        let parts: Vec<&str> = line.split('|').collect();
        let [exit, code, size, speed] = parts.as_slice() else {
            return None;
        };
        let size: f64 = size.parse().ok()?;
        let speed: f64 = speed.parse().ok()?;
        (*exit == "0" && *code == "200" && size >= expected_bytes && speed > 0.0)
            .then(|| round1(speed * 8.0 / 1e6))
    };
    let download = transfer("DOWN|", 10_000_000.0);
    let upload = transfer("UP|", 2_097_152.0);

    if download.is_none() && upload.is_none() {
        let why = if lines.iter().any(|l| l == "NO_CURL") {
            "curl is not installed on the host"
        } else {
            "the host could not complete a transfer with speed.cloudflare.com"
        };
        return Err(not_measured(format!("Bandwidth not measured: {why}")));
    }
    let complete = download.is_some() && upload.is_some() && ping.avg_ms.is_some();
    Ok(SpeedTestResult {
        host_id: host_id.to_string(),
        timestamp: jiff::Timestamp::now().as_millisecond(),
        server_target: "Cloudflare Speed CDN Edge".to_string(),
        ping_ms: ping.avg_ms.map(round1),
        jitter_ms: ping.mdev_ms.map(round1),
        download_mbps: download,
        upload_mbps: upload,
        status: if complete { "COMPLETED" } else { "PARTIAL" }.to_string(),
    })
}

/// Pings while a transfer is running. `LOAD_OK` is printed only if the transfer had moved data
/// without an error and was still running when the pings finished; without that the "loaded"
/// latency would just be the idle latency again.
const QOS_SCRIPT: &str = r#"
LC_ALL=C; export LC_ALL
tmp=$(mktemp -d) || exit 1
probe() { ping -c 8 -i 0.2 -W 1 1.1.1.1 2>/dev/null || ping -c 4 -W 1 1.1.1.1 2>/dev/null; }
transfer() {
    if [ "$1" = DL ]; then
        curl -s -f -o /dev/null --max-time 6 -w '%{size_download}\n' "https://speed.cloudflare.com/__down?bytes=25000000"
    else
        head -c 10000000 /dev/zero | curl -s -f -o /dev/null --max-time 6 -w '%{size_upload}\n' -X POST --data-binary @- "https://speed.cloudflare.com/__up"
    fi
}
under_load() {
    rm -f "$tmp/stop" "$tmp/bytes" "$tmp/failed" "$tmp/done"
    (
        n=0
        while [ ! -e "$tmp/stop" ] && [ $n -lt 12 ]; do
            transfer "$1" >>"$tmp/bytes" 2>/dev/null
            rc=$?
            if [ $rc -ne 0 ] && [ $rc -ne 28 ]; then touch "$tmp/failed"; break; fi
            n=$((n + 1))
        done
        touch "$tmp/done"
    ) >/dev/null 2>&1 &
    sleep 1
    result=$(probe)
    ended_early=0; [ -e "$tmp/done" ] && ended_early=1
    touch "$tmp/stop"
    wait
    echo "LOAD_$1_PING"
    echo "$result"
    if [ $ended_early -eq 0 ] && [ ! -e "$tmp/failed" ] && grep -q '^[1-9]' "$tmp/bytes" 2>/dev/null; then
        echo "LOAD_OK"
    fi
}
echo "IDLE_PING"
probe
if command -v curl >/dev/null 2>&1; then
    under_load DL
    under_load UL
fi
rm -rf "$tmp"
echo "===QOS_END==="
"#;

pub fn run_qos_audit(host_id: &str) -> Result<QosAuditResult, CatermError> {
    let raw = execute_shell_or_ssh(host_id, QOS_SCRIPT)?;
    parse_qos(host_id, &raw)
}

fn parse_qos(host_id: &str, raw: &str) -> Result<QosAuditResult, CatermError> {
    require_marker(raw, "===QOS_END===", "The bufferbloat test")?;
    let section = |name: &str| -> Vec<String> {
        raw.lines()
            .map(str::trim)
            .skip_while(|l| *l != name)
            .skip(1)
            .take_while(|l| !l.ends_with("_PING") && !l.starts_with("==="))
            .map(str::to_string)
            .collect()
    };
    let loaded = |name: &str| {
        let lines = section(name);
        let ok = lines.iter().any(|l| l == "LOAD_OK");
        parse_ping_summary(&lines).avg_ms.filter(|_| ok)
    };
    let idle = parse_ping_summary(&section("IDLE_PING"))
        .avg_ms
        .ok_or_else(|| {
            not_measured("Latency not measured: the host got no ping reply from 1.1.1.1")
        })?;
    let dl = loaded("LOAD_DL_PING");
    let ul = loaded("LOAD_UL_PING");
    if dl.is_none() && ul.is_none() {
        return Err(not_measured(
            "Latency under load not measured: the test transfer to speed.cloudflare.com failed or could not keep the link busy",
        ));
    }

    let delta = dl.zip(ul).map(|(d, u)| (d.max(u) - idle).max(0.0));
    let (grade, rec) = match delta {
        None => (
            None,
            "No grade: latency was measured under only one of the two loads (download, upload).",
        ),
        Some(d) if d < 5.0 => (
            Some("A+"),
            "Bufferbloat minimal. Kualitas QoS koneksi sempurna untuk streaming & real-time gaming.",
        ),
        Some(d) if d < 15.0 => (
            Some("A"),
            "Kualitas antrian jaringan sangat baik, latensi stabil dalam beban tinggi.",
        ),
        Some(d) if d < 40.0 => (
            Some("B"),
            "Sedikit pembengkakan buffer (bufferbloat). Pertimbangkan implementasi CAKE/FQ-CoDel pada router.",
        ),
        Some(d) if d < 100.0 => (
            Some("C"),
            "Lonjakan latensi terasa signifikan saat ada proses unduh/unggah serentak.",
        ),
        Some(d) if d < 200.0 => (
            Some("D"),
            "Bufferbloat parah! Aktifkan Smart Queue Management (SQM) di router upstream.",
        ),
        Some(_) => (
            Some("F"),
            "Koneksi mengalami degradasi ekstrem saat beban penuh (Bufferbloat kritis).",
        ),
    };

    Ok(QosAuditResult {
        host_id: host_id.to_string(),
        timestamp: jiff::Timestamp::now().as_millisecond(),
        idle_latency_ms: round1(idle),
        download_load_latency_ms: dl.map(round1),
        upload_load_latency_ms: ul.map(round1),
        bufferbloat_grade: grade.map(str::to_string),
        delta_load_ms: delta.map(round1),
        recommendation: rec.to_string(),
    })
}

/// Pings every target from the source host. Targets are network addresses, not CATerm host ids.
pub fn run_mesh_latency_matrix(
    source_host_id: &str,
    target_hosts: Vec<(String, String)>, // (address, label)
) -> Result<MeshLatencyMatrix, CatermError> {
    let mut nodes = Vec::new();
    if !target_hosts.is_empty() {
        // The label stays here: it is free text and has no business in a shell script.
        let mut script = String::from(
            "LC_ALL=C; export LC_ALL\ncommand -v ping >/dev/null 2>&1 || echo NO_PING\n",
        );
        for (idx, (target, _)) in target_hosts.iter().enumerate() {
            let target = target.trim();
            if !is_network_host(target) {
                return Err(invalid(format!(
                    "'{target}' is not a valid host name or IP address"
                )));
            }
            script.push_str(&format!(
                "echo 'NODE|{idx}'; ping -c 3 -W 1 '{target}' 2>/dev/null\n"
            ));
        }
        script.push_str("echo '===MESH_END==='\n");
        let raw = execute_shell_or_ssh(source_host_id, &script)?;
        nodes = parse_mesh(&target_hosts, &raw)?;
    }
    Ok(MeshLatencyMatrix {
        source_host_id: source_host_id.to_string(),
        timestamp: jiff::Timestamp::now().as_millisecond(),
        nodes,
    })
}

fn parse_mesh(targets: &[(String, String)], raw: &str) -> Result<Vec<MeshNodePing>, CatermError> {
    require_marker(raw, "===MESH_END===", "The latency matrix")?;
    if raw.lines().any(|l| l.trim() == "NO_PING") {
        return Err(not_measured("ping is not installed on the source host"));
    }
    Ok(targets
        .iter()
        .enumerate()
        .map(|(idx, (target, label))| {
            let head = format!("NODE|{idx}");
            let lines: Vec<String> = raw
                .lines()
                .map(str::trim)
                .skip_while(|l| *l != head)
                .skip(1)
                .take_while(|l| !l.starts_with("NODE|"))
                .map(str::to_string)
                .collect();
            let ping = parse_ping_summary(&lines);
            MeshNodePing {
                target_host: target.trim().to_string(),
                target_label: label.clone(),
                reachable: ping.avg_ms.is_some(),
                rtt_ms: ping.avg_ms.map(round1),
                packet_loss_pct: ping.loss_pct,
            }
        })
        .collect())
}

pub fn run_pmtud_probe(host_id: &str, target_ip: &str) -> Result<PmtudResult, CatermError> {
    let target = if target_ip.trim().is_empty() {
        "1.1.1.1"
    } else {
        target_ip.trim()
    };
    if !is_network_host(target) {
        return Err(invalid(format!(
            "'{target}' is not a valid host name or IP address"
        )));
    }

    // IPv4 ICMP payload = MTU - 28 (20 bytes IP header + 8 bytes ICMP header). Two packets per
    // size, so one lost packet does not lower the answer.
    let script = format!(
        r#"
for size in 1500 1492 1450 1400 1360 1280; do
    ping -c 2 -M do -s $((size - 28)) -W 1 '{target}' >/dev/null 2>&1
    echo "MTU|$size|$?"
done
echo "===MTU_END==="
"#
    );
    let raw = execute_shell_or_ssh(host_id, &script)?;
    parse_pmtud(host_id, target, &raw)
}

fn parse_pmtud(host_id: &str, target: &str, raw: &str) -> Result<PmtudResult, CatermError> {
    require_marker(raw, "===MTU_END===", "The MTU probe")?;
    let mut hops_tested = Vec::new();
    let mut largest: Option<u16> = None;
    for line in raw.lines() {
        let Some((size, exit)) = line
            .trim()
            .strip_prefix("MTU|")
            .and_then(|r| r.split_once('|'))
        else {
            continue;
        };
        if let Ok(size) = size.parse::<u16>() {
            hops_tested.push(size);
            if exit == "0" {
                largest = largest.max(Some(size));
            }
        }
    }
    let Some(optimal_mtu) = largest else {
        return Err(not_measured(format!(
            "MTU not measured: no size from 1280 to 1500 got a reply from {target}. The target may block ping, or the host's ping has no -M option"
        )));
    };

    let notes = if optimal_mtu >= 1500 {
        "Standard Ethernet MTU (1500) didukung tanpa fragmentasi."
    } else if optimal_mtu >= 1492 {
        "Paket 1492 lolos, 1500 tidak: biasanya karena overhead PPPoE."
    } else if optimal_mtu >= 1400 {
        "Biasanya karena overhead tunnel / WireGuard / overlay network."
    } else {
        "Path MTU kecil. Disarankan set interface MTU ke nilai ini."
    };
    Ok(PmtudResult {
        host_id: host_id.to_string(),
        target_ip: target.to_string(),
        optimal_mtu,
        hops_tested,
        status: "SUCCESS".to_string(),
        notes: notes.to_string(),
    })
}

/// Address base ("192.168.1") with the first and last host number of an IPv4 /24 to /32 block.
fn parse_sweep_cidr(cidr: &str) -> Result<(String, u8, u8), CatermError> {
    let bad = || {
        invalid(format!(
            "'{cidr}' is not an IPv4 block from /24 to /32, for example 192.168.1.0/24"
        ))
    };
    let (ip, prefix) = cidr.split_once('/').ok_or_else(bad)?;
    let ip: std::net::Ipv4Addr = ip.trim().parse().map_err(|_| bad())?;
    let prefix: u32 = prefix.trim().parse().map_err(|_| bad())?;
    if !(24..=32).contains(&prefix) {
        return Err(bad());
    }
    let [a, b, c, d] = ip.octets();
    let size = 1u16 << (32 - prefix);
    let net = u16::from(d) & !(size - 1);
    // /31 and /32 have no network or broadcast address.
    let (first, last) = if size <= 2 {
        (net, net + size - 1)
    } else {
        (net + 1, net + size - 2)
    };
    Ok((format!("{a}.{b}.{c}"), first as u8, last as u8))
}

pub fn run_subnet_sweep(host_id: &str, cidr: &str) -> Result<SubnetSweepResult, CatermError> {
    let cidr = if cidr.trim().is_empty() {
        "192.168.1.0/24"
    } else {
        cidr.trim()
    };
    let (base, first, last) = parse_sweep_cidr(cidr)?;
    let script = format!(
        r#"
LC_ALL=C; export LC_ALL
command -v ping >/dev/null 2>&1 || echo NO_PING
ports=no
command -v bash >/dev/null 2>&1 && command -v timeout >/dev/null 2>&1 && ports=yes
check() {{
    out=$(ping -c 1 -W 1 "$1" 2>/dev/null) || return
    rtt=$(echo "$out" | sed -n 's/.*time[=<]\([0-9.]*\).*/\1/p' | head -1)
    open="-"
    if [ $ports = yes ]; then
        open=""
        for p in 22 80 443 8080; do
            timeout 1 bash -c "</dev/tcp/$1/$p" >/dev/null 2>&1 && open="$open $p"
        done
    fi
    echo "HOST|$1|$rtt|$open"
}}
i={first}
while [ $i -le {last} ]; do
    check "{base}.$i" &
    [ $((i % 32)) -eq 0 ] && wait
    i=$((i + 1))
done
wait
echo "===SWEEP_END==="
"#
    );
    let raw = execute_shell_or_ssh(host_id, &script)?;
    let hosts = parse_sweep(&raw)?;
    Ok(SubnetSweepResult {
        host_id: host_id.to_string(),
        cidr: cidr.to_string(),
        total_scanned: usize::from(last - first) + 1,
        active_hosts: hosts.len(),
        hosts,
    })
}

fn parse_sweep(raw: &str) -> Result<Vec<SubnetDiscoveredHost>, CatermError> {
    require_marker(raw, "===SWEEP_END===", "The subnet sweep")?;
    if raw.lines().any(|l| l.trim() == "NO_PING") {
        return Err(not_measured("ping is not installed on the source host"));
    }
    let mut hosts: Vec<SubnetDiscoveredHost> = raw
        .lines()
        .filter_map(|line| {
            let parts: Vec<&str> = line.trim().split('|').collect();
            let ["HOST", ip, rtt, ports] = parts.as_slice() else {
                return None;
            };
            Some(SubnetDiscoveredHost {
                ip: ip.to_string(),
                is_alive: true,
                open_ports: (*ports != "-").then(|| {
                    ports
                        .split_whitespace()
                        .filter_map(|p| p.parse().ok())
                        .collect()
                }),
                rtt_ms: rtt.parse().ok(),
            })
        })
        .collect();
    hosts.sort_by_key(|h| h.ip.parse::<std::net::Ipv4Addr>().ok());
    Ok(hosts)
}

/// `__TOKEN__` is replaced with a random id per run, so that the scan can leave out its own
/// processes: their command line is this very script, reverse shell patterns included.
const WATCHDOG_SCRIPT: &str = r#"
# caterm-watchdog-__TOKEN__
clean() { tr '|\n\r' '   '; }
total=0
unreadable=0
if [ -d /proc/1 ]; then
    for dir in /proc/[0-9]*; do
        pid=${dir#/proc/}
        cmd=$(tr '\0' ' ' 2>/dev/null < "$dir/cmdline")
        case "$cmd" in *caterm-watchdog-__TOKEN__*) continue ;; esac
        name=$(cat "$dir/comm" 2>/dev/null) || continue
        total=$((total + 1))
        exe=$(readlink "$dir/exe" 2>/dev/null)
        # Kernel threads have neither a command line nor an executable.
        [ -z "$exe" ] && [ -n "$cmd" ] && unreadable=$((unreadable + 1))

        reason=""
        if echo "$exe" | grep -qE '^/(tmp|dev/shm|var/tmp)/'; then
            reason="Executing binary from world-writable path"
        elif echo "$exe" | grep -q '(deleted)'; then
            reason="Executing unlinked/deleted binary from memory"
        elif echo "$cmd" | grep -qE '(nc -e|bash -i >& /dev/tcp|python[0-9.]* -c .import socket,subprocess|socat exec:)'; then
            reason="Interactive reverse shell payload in arguments"
        fi
        if [ -n "$reason" ]; then
            remote=""
            if command -v ss >/dev/null 2>&1; then
                remote=$(ss -tanp 2>/dev/null | grep "pid=$pid," | awk '{print $5}' | head -1)
            fi
            echo "THREAT|$pid|$(echo "$name" | clean)|$(echo "$exe" | clean)|$(echo "$cmd" | clean)|$remote|CRITICAL|$reason"
        fi
    done
fi
echo "TOTAL|$total|$unreadable"
echo "===WATCHDOG_END==="
"#;

pub fn run_threat_watchdog(host_id: &str) -> Result<ThreatWatchdogResult, CatermError> {
    let script = WATCHDOG_SCRIPT.replace("__TOKEN__", &uuid::Uuid::new_v4().simple().to_string());
    let raw = execute_shell_or_ssh(host_id, &script)?;
    let result = parse_watchdog(host_id, &raw)?;
    let _ = crate::audit::log_event(
        "THREAT_WATCHDOG",
        Some(host_id),
        &format!(
            "Threat watchdog scan on host {host_id}: {}",
            result.threat_level
        ),
    );
    Ok(result)
}

fn parse_watchdog(host_id: &str, raw: &str) -> Result<ThreatWatchdogResult, CatermError> {
    require_marker(raw, "===WATCHDOG_END===", "The watchdog scan")?;
    let (total_analyzed, unreadable_processes) = raw
        .lines()
        .find_map(|l| {
            let (total, unreadable) = l.trim().strip_prefix("TOTAL|")?.split_once('|')?;
            Some((
                total.parse::<usize>().ok()?,
                unreadable.parse::<usize>().ok()?,
            ))
        })
        .filter(|(total, _)| *total > 0)
        .ok_or_else(|| {
            not_measured(
                "No processes could be inspected: the host has no readable /proc (Linux only)",
            )
        })?;

    let suspicious_sockets: Vec<SuspiciousOutboundSocket> = raw
        .lines()
        .filter_map(|line| {
            let parts: Vec<&str> = line.trim().split('|').map(str::trim).collect();
            let ["THREAT", pid, name, exe, cmd, remote, severity, reason] = parts.as_slice() else {
                return None;
            };
            Some(SuspiciousOutboundSocket {
                pid: pid.parse().ok()?,
                process_name: name.to_string(),
                exe_path: exe.to_string(),
                cmdline: cmd.to_string(),
                remote_address: remote.to_string(),
                severity: severity.to_string(),
                reason: reason.to_string(),
            })
        })
        .collect();

    let (threat_level, summary) = if !suspicious_sockets.is_empty() {
        (
            "COMPROMISED",
            format!(
                "PERINGATAN KRITIS: Terdeteksi {} proses anomali/reverse shell aktif!",
                suspicious_sockets.len()
            ),
        )
    } else if unreadable_processes > 0 {
        (
            "PARTIAL",
            format!(
                "Tidak ada temuan, tetapi lokasi program {unreadable_processes} dari {total_analyzed} proses tidak bisa dibaca oleh user SSH ini. Jalankan sebagai root untuk pemeriksaan penuh."
            ),
        )
    } else {
        (
            "CLEAN",
            format!(
                "Tidak ditemukan indikasi reverse shell atau executable dari /tmp, /dev/shm pada {total_analyzed} proses."
            ),
        )
    };
    Ok(ThreatWatchdogResult {
        host_id: host_id.to_string(),
        timestamp: jiff::Timestamp::now().as_millisecond(),
        suspicious_sockets,
        total_analyzed,
        unreadable_processes,
        threat_level: threat_level.to_string(),
        summary,
    })
}

#[derive(Debug, Default, PartialEq)]
struct PingSummary {
    loss_pct: Option<f64>,
    min_ms: Option<f64>,
    avg_ms: Option<f64>,
    max_ms: Option<f64>,
    mdev_ms: Option<f64>, // BusyBox does not print it
}

fn parse_ping_summary(lines: &[String]) -> PingSummary {
    let mut ping = PingSummary::default();
    for line in lines {
        if let Some((before, _)) = line.split_once("% packet loss") {
            ping.loss_pct = before
                .rsplit([' ', ','])
                .next()
                .and_then(|v| v.parse().ok());
        }
        if (line.starts_with("rtt ") || line.starts_with("round-trip "))
            && let Some((_, stats)) = line.split_once('=')
        {
            let mut values = stats
                .split('/')
                .map(|v| v.split_whitespace().next().and_then(|n| n.parse().ok()));
            let mut next = || values.next().flatten();
            ping.min_ms = next();
            ping.avg_ms = next();
            ping.max_ms = next();
            ping.mdev_ms = next();
        }
    }
    ping
}

#[cfg(test)]
mod tests {
    use super::*;

    const PING: &str = "4 packets transmitted, 4 received, 0% packet loss, time 3004ms\nrtt min/avg/max/mdev = 12.3/15.8/20.1/3.2 ms";

    fn audit_sample(inbound: &str, probe: &str, hardening: &str) -> String {
        format!(
            "===CATERM_AUDIT_START===\n---SECTION:EGRESS---\n25|smtp.gmail.com|SMTP Mail|TIMEOUT|HIGH|No answer\n53|1.1.1.1|DNS Leak|OPEN_LEAK|MEDIUM|ok\n6379||Redis Unauth|SKIPPED|CRITICAL|Not tested\n---SECTION:INBOUND---\n{inbound}\n---SECTION:PROBE---\n{probe}\n---HOPS---\n1 192.168.1.1 1.2ms\n---SECTION:HARDENING---\n{hardening}\n===CATERM_AUDIT_END===\n"
        )
    }

    #[test]
    fn audit_reports_what_was_read() {
        let raw = audit_sample(
            "INBOUND_OK\ntcp|0.0.0.0:22|sshd\ntcp|0.0.0.0:6379|redis-server\ntcp|127.0.0.1:3306|mysqld\ntcp|[::]:22|sshd",
            PING,
            "PermitRootLogin|without-password\nPasswordAuthentication|yes (default)\nPubkeyAuthentication|yes\nUFWStatus|Status: active",
        );
        let r = parse_audit_output("test-host", &raw).unwrap();
        assert_eq!(r.egress_results.len(), 3);
        let risks: Vec<&str> = r
            .inbound_ports
            .iter()
            .map(|p| p.risk_level.as_str())
            .collect();
        assert_eq!(risks, ["LOW", "CRITICAL", "LOW", "LOW"]);
        assert_eq!(r.latency_probe.avg_latency_ms, Some(15.8));
        assert_eq!(r.latency_probe.packet_loss_pct, Some(0.0));
        let status: Vec<&str> = r
            .hardening_checklist
            .iter()
            .map(|h| h.status.as_str())
            .collect();
        assert_eq!(status, ["PASS", "WARN", "PASS", "PASS"]);
        assert_eq!(r.summary_score, Some(75)); // -20 redis, -5 password auth
        assert_eq!(r.unchecked, ["Egress 6379 (Redis Unauth)"]);
    }

    #[test]
    fn audit_without_access_has_no_score_and_no_pass() {
        let raw = audit_sample(
            "",
            "",
            "PermitRootLogin|unknown\nPasswordAuthentication|unknown\nPubkeyAuthentication|unknown\nUFWStatus|",
        );
        let r = parse_audit_output("h", &raw).unwrap();
        assert_eq!(r.summary_score, None);
        assert!(!r.inbound_checked);
        assert_eq!(r.latency_probe.avg_latency_ms, None);
        assert_eq!(r.latency_probe.status, "NOT_MEASURED");
        assert!(r.hardening_checklist.iter().all(|h| h.status == "UNKNOWN"));
        assert!(r.unchecked.contains(&"Listening ports".to_string()));
    }

    #[test]
    fn inactive_firewall_does_not_pass() {
        let status = |k, v| hardening_item(k, v).unwrap().status;
        assert_eq!(status("UFWStatus", "Status: inactive"), "FAIL");
        assert_eq!(status("UFWStatus", ""), "UNKNOWN");
        assert_eq!(status("IptablesRulesCount", ""), "UNKNOWN");
        assert_eq!(status("IptablesRulesCount", "0"), "WARN");
        assert_eq!(status("Firewall", "none"), "UNKNOWN");
    }

    #[test]
    fn empty_or_cut_output_is_an_error_everywhere() {
        for raw in ["", "sh: syntax error\n", "TOTAL|5|0\nCORES|4\n"] {
            assert!(parse_audit_output("h", raw).is_err());
            assert!(parse_benchmark("h", raw).is_err());
            assert!(parse_speed_test("h", raw).is_err());
            assert!(parse_qos("h", raw).is_err());
            assert!(parse_mesh(&[("a".into(), "b".into())], raw).is_err());
            assert!(parse_pmtud("h", "1.1.1.1", raw).is_err());
            assert!(parse_sweep(raw).is_err());
            assert!(parse_watchdog("h", raw).is_err());
        }
    }

    #[test]
    fn ping_summary_formats() {
        let parse =
            |s: &str| parse_ping_summary(&s.lines().map(str::to_string).collect::<Vec<_>>());
        let linux = parse(PING);
        assert_eq!((linux.avg_ms, linux.mdev_ms), (Some(15.8), Some(3.2)));
        let busybox = parse(
            "3 packets transmitted, 3 packets received, 0% packet loss\nround-trip min/avg/max = 1.0/2.0/3.0 ms",
        );
        assert_eq!((busybox.max_ms, busybox.mdev_ms), (Some(3.0), None));
        let dead = parse("3 packets transmitted, 0 received, 100% packet loss, time 2040ms");
        assert_eq!((dead.loss_pct, dead.avg_ms), (Some(100.0), None));
        assert_eq!(parse(""), PingSummary::default());
    }

    #[test]
    fn benchmark_uses_only_measured_values() {
        let raw = "CORES|4\nCPU_SINGLE|2500000|0.200000\nCPU_MULTI|10000000|0.250000\nRAM_COPY|64000000|0.010000\nDISK_4K|10240000 bytes (10 MB, 9.8 MiB) copied, 0.5 s, 20.5 MB/s\nDISK_64K|\nDISK_1M|67108864 bytes (64.0MB) copied, 0.500000 seconds, 128.0MB/s\n===BENCH_END===";
        let r = parse_benchmark("h", raw).unwrap();
        assert_eq!(r.cpu_single_score, Some(500.0));
        assert_eq!(r.cpu_multi_score, Some(1600.0));
        assert_eq!(r.ram_bandwidth_mbps, Some(6400.0));
        assert_eq!(r.disk_write_iops_4k, Some(5000.0));
        assert_eq!(r.disk_write_mbps_64k, None);
        assert_eq!(r.disk_write_mbps_1m, Some(134.2));

        assert!(parse_benchmark("h", "CORES|4\nDISK_4K|\n===BENCH_END===").is_err());
    }

    #[test]
    fn speed_test_rejects_failed_transfers() {
        let ok = format!(
            "{PING}\nDOWN|0|200|10000000|12500000\nUP|0|200|2097152|1250000.000\n===SPEED_END==="
        );
        let r = parse_speed_test("h", &ok).unwrap();
        assert_eq!((r.download_mbps, r.upload_mbps), (Some(100.0), Some(10.0)));
        assert_eq!((r.ping_ms, r.jitter_ms), (Some(15.8), Some(3.2)));
        assert_eq!(r.status, "COMPLETED");

        let partial = "DOWN|0|200|10000000|12500000\nUP|0|429|2097152|99999999\n===SPEED_END===";
        let r = parse_speed_test("h", partial).unwrap();
        assert_eq!((r.upload_mbps, r.ping_ms), (None, None));
        assert_eq!(r.status, "PARTIAL");

        for failed in [
            "DOWN|6|000|0|0\nUP|6|000|0|0\n===SPEED_END===",
            "DOWN|28|200|400000|6666\nUP|28|000|0|0\n===SPEED_END===",
            "NO_CURL\n===SPEED_END===",
        ] {
            assert!(parse_speed_test("h", failed).is_err());
        }
    }

    #[test]
    fn qos_grade_needs_both_loads() {
        let sample = |dl_ok: &str, ul_ok: &str| {
            format!(
                "IDLE_PING\nrtt min/avg/max/mdev = 9/10/11/1 ms\nLOAD_DL_PING\nrtt min/avg/max/mdev = 9/30/40/1 ms\n{dl_ok}\nLOAD_UL_PING\nrtt min/avg/max/mdev = 9/20/40/1 ms\n{ul_ok}\n===QOS_END==="
            )
        };
        let r = parse_qos("h", &sample("LOAD_OK", "LOAD_OK")).unwrap();
        assert_eq!(r.delta_load_ms, Some(20.0));
        assert_eq!(r.bufferbloat_grade.as_deref(), Some("B"));
        let r = parse_qos("h", &sample("LOAD_OK", "")).unwrap();
        assert_eq!(r.upload_load_latency_ms, None);
        assert_eq!(r.bufferbloat_grade, None);
        assert!(parse_qos("h", &sample("", "")).is_err());
        assert!(parse_qos("h", "IDLE_PING\n===QOS_END===").is_err());
    }

    #[test]
    fn mesh_keeps_labels_and_marks_unmeasured() {
        let targets = [
            ("10.0.0.1".to_string(), "web | $(id)".to_string()),
            ("10.0.0.2".to_string(), "db".to_string()),
            ("no.such.host".to_string(), "gone".to_string()),
        ];
        let raw = format!(
            "NODE|0\n{PING}\nNODE|1\n3 packets transmitted, 0 received, 100% packet loss\nNODE|2\n===MESH_END==="
        );
        let n = parse_mesh(&targets, &raw).unwrap();
        assert_eq!(n[0].target_label, "web | $(id)");
        assert_eq!(n[0].rtt_ms, Some(15.8));
        assert_eq!((n[1].reachable, n[1].packet_loss_pct), (false, Some(100.0)));
        assert_eq!((n[2].rtt_ms, n[2].packet_loss_pct), (None, None));
        assert!(parse_mesh(&targets, "NO_PING\n===MESH_END===").is_err());
    }

    #[test]
    fn unsafe_targets_never_reach_a_shell() {
        for bad in ["$(id)", "a;b", "a b", "-f", "a'b"] {
            assert!(!is_network_host(bad));
            assert!(run_pmtud_probe("local", bad).is_err());
            assert!(run_mesh_latency_matrix("local", vec![(bad.into(), String::new())]).is_err());
        }
        assert!(is_network_host("db-1.example.com") && is_network_host("fe80::1%eth0"));
    }

    #[test]
    fn pmtud_reports_largest_size_or_fails() {
        let r = parse_pmtud(
            "h",
            "t",
            "MTU|1500|1\nMTU|1492|0\nMTU|1450|0\n===MTU_END===",
        )
        .unwrap();
        assert_eq!(r.optimal_mtu, 1492);
        assert!(parse_pmtud("h", "t", "MTU|1500|1\nMTU|1280|1\n===MTU_END===").is_err());
    }

    #[test]
    fn sweep_covers_the_requested_block() {
        let range = |c| parse_sweep_cidr(c).unwrap();
        assert_eq!(range("192.168.1.0/24"), ("192.168.1".into(), 1, 254));
        assert_eq!(range("10.0.0.130/26"), ("10.0.0".into(), 129, 190));
        assert_eq!(range("10.0.0.7/32"), ("10.0.0".into(), 7, 7));
        for bad in ["10.0.0.0/16", "10.0.0.0", "x/24", "10.0.0.0/33", "$(id)/24"] {
            assert!(parse_sweep_cidr(bad).is_err());
        }
        let hosts =
            parse_sweep("HOST|10.0.0.20|0.52| 22 443\nHOST|10.0.0.3||-\n===SWEEP_END===").unwrap();
        assert_eq!(hosts[0].rtt_ms, None);
        assert_eq!(hosts[0].open_ports, None);
        assert_eq!(hosts[1].rtt_ms, Some(0.52));
        assert_eq!(hosts[1].open_ports, Some(vec![22, 443]));
    }

    #[test]
    fn watchdog_is_clean_only_when_everything_was_read() {
        let level = |raw: &str| parse_watchdog("h", raw).map(|r| r.threat_level);
        assert_eq!(level("TOTAL|120|0\n===WATCHDOG_END===").unwrap(), "CLEAN");
        assert_eq!(
            level("TOTAL|120|80\n===WATCHDOG_END===").unwrap(),
            "PARTIAL"
        );
        assert!(level("TOTAL|0|0\n===WATCHDOG_END===").is_err());
        let r = parse_watchdog(
            "h",
            "THREAT|7|sh|/tmp/x|sh  x|1.2.3.4:9|CRITICAL|Executing\nTOTAL|9|0\n===WATCHDOG_END===",
        )
        .unwrap();
        assert_eq!(r.threat_level, "COMPROMISED");
        assert_eq!(r.total_analyzed, 9);
        assert_eq!(r.suspicious_sockets[0].remote_address, "1.2.3.4:9");
    }

    /// On Windows there is no local shell to run these in, which must be an error, not a result.
    #[test]
    #[cfg(windows)]
    fn local_diagnostics_on_windows_fail_clearly() {
        assert!(run_server_benchmark("local").is_err());
        assert!(run_threat_watchdog("local").is_err());
        assert!(run_network_security_audit("local").is_err());
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn local_scripts_run_on_linux() {
        let watchdog = run_threat_watchdog("local").unwrap();
        assert!(watchdog.total_analyzed > 0);
        assert!(run_network_security_audit("local").is_ok());
    }

    /// Writes the scripts out so they can be checked with a real shell:
    /// `cargo test -p caterm-core --lib dump_scripts -- --ignored`
    #[test]
    #[ignore]
    fn dump_scripts() {
        let dir = std::env::temp_dir().join("caterm-scripts");
        std::fs::create_dir_all(&dir).unwrap();
        for (name, script) in [
            ("audit", AUDIT_SCRIPT),
            ("bench", BENCH_SCRIPT),
            ("speed", SPEED_SCRIPT),
            ("qos", QOS_SCRIPT),
            ("watchdog", WATCHDOG_SCRIPT),
        ] {
            std::fs::write(dir.join(format!("{name}.sh")), script).unwrap();
        }
    }
}
