import { invoke } from '@tauri-apps/api/core';

export interface EgressPortResult {
  port: number;
  target: string;
  serviceLabel: string;
  status: 'BLOCKED' | 'OPEN_LEAK' | 'TIMEOUT' | 'SKIPPED' | string;
  riskLevel: 'CRITICAL' | 'HIGH' | 'MEDIUM' | 'LOW' | string;
  notes: string;
}

export interface InboundListeningPort {
  proto: string;
  localAddress: string;
  port: number;
  process: string;
  isWildcard: boolean;
  riskLevel: 'CRITICAL' | 'HIGH' | 'LOW' | string;
  recommendation: string;
}

export interface LatencyProbeResult {
  target: string;
  packetLossPct: number | null;
  avgLatencyMs: number | null;
  minLatencyMs: number | null;
  maxLatencyMs: number | null;
  hops: string[];
  status: 'EXCELLENT' | 'FAIR' | 'DEGRADED' | 'NOT_MEASURED' | string;
}

export interface HardeningCheckItem {
  name: string;
  category: 'SSH' | 'FIREWALL' | 'KERNEL' | string;
  currentValue: string;
  recommendedValue: string;
  status: 'PASS' | 'WARN' | 'FAIL' | 'UNKNOWN' | string;
  details: string;
}

export interface AuditReport {
  hostId: string;
  timestamp: number;
  egressResults: EgressPortResult[];
  inboundPorts: InboundListeningPort[];
  latencyProbe: LatencyProbeResult;
  hardeningChecklist: HardeningCheckItem[];
  inboundChecked: boolean;
  /** Names of checks that could not be carried out. */
  unchecked: string[];
  summaryScore: number | null;
}

// DevOps Diagnostics & Lab Suite Data Interfaces

export interface ServerBenchmarkResult {
  hostId: string;
  timestamp: number;
  cpuCores: number | null;
  cpuSingleScore: number | null;
  cpuMultiScore: number | null;
  ramBandwidthMbps: number | null;
  diskWriteIops4k: number | null;
  diskWriteMbps64k: number | null;
  diskWriteMbps1m: number | null;
  details: string;
}

export interface SpeedTestResult {
  hostId: string;
  timestamp: number;
  serverTarget: string;
  pingMs: number | null;
  jitterMs: number | null;
  downloadMbps: number | null;
  uploadMbps: number | null;
  status: string;
}

export interface QosAuditResult {
  hostId: string;
  timestamp: number;
  idleLatencyMs: number;
  downloadLoadLatencyMs: number | null;
  uploadLoadLatencyMs: number | null;
  bufferbloatGrade: 'A+' | 'A' | 'B' | 'C' | 'D' | 'F' | string | null;
  deltaLoadMs: number | null;
  recommendation: string;
}

export interface MeshNodePing {
  targetHost: string;
  targetLabel: string;
  reachable: boolean;
  rttMs: number | null;
  packetLossPct: number | null;
}

export interface MeshLatencyMatrix {
  sourceHostId: string;
  timestamp: number;
  nodes: MeshNodePing[];
}

export interface PmtudResult {
  hostId: string;
  targetIp: string;
  optimalMtu: number;
  hopsTested: number[];
  status: string;
  notes: string;
}

export interface SubnetDiscoveredHost {
  ip: string;
  isAlive: boolean;
  openPorts: number[] | null;
  rttMs: number | null;
}

export interface SubnetSweepResult {
  hostId: string;
  cidr: string;
  totalScanned: number;
  activeHosts: number;
  hosts: SubnetDiscoveredHost[];
}

export interface SuspiciousOutboundSocket {
  pid: number;
  processName: string;
  exePath: string;
  cmdline: string;
  remoteAddress: string;
  severity: 'CRITICAL' | 'HIGH' | 'WARN' | string;
  reason: string;
}

export interface ThreatWatchdogResult {
  hostId: string;
  timestamp: number;
  suspiciousSockets: SuspiciousOutboundSocket[];
  totalAnalyzed: number;
  unreadableProcesses: number;
  threatLevel: 'CLEAN' | 'PARTIAL' | 'COMPROMISED' | string;
  summary: string;
}

export interface TlsAuditResult {
  targetHost: string;
  targetPort: number;
  subject: string;
  issuer: string;
  validFrom: string;
  validTo: string;
  daysRemaining: number;
  protocol: string;
  cipherSuite: string;
  isExpired: boolean;
  isSelfSigned: boolean;
  trusted: boolean;
  trustError: string | null;
  status: 'HEALTHY' | 'EXPIRING_SOON' | 'EXPIRED' | 'NOT_YET_VALID' | 'UNTRUSTED' | string;
}

// API Invocation Wrappers

export async function runNetworkSecurityAudit(hostId: string): Promise<AuditReport> {
  return invoke<AuditReport>('plugin:caterm-pro|run_network_security_audit', { hostId, host_id: hostId });
}

export async function runServerBenchmark(hostId: string): Promise<ServerBenchmarkResult> {
  return invoke<ServerBenchmarkResult>('plugin:caterm-pro|run_server_benchmark', { hostId, host_id: hostId });
}

export async function runNetworkSpeedTest(hostId: string): Promise<SpeedTestResult> {
  return invoke<SpeedTestResult>('plugin:caterm-pro|run_network_speed_test', { hostId, host_id: hostId });
}

export async function runQosAudit(hostId: string): Promise<QosAuditResult> {
  return invoke<QosAuditResult>('plugin:caterm-pro|run_qos_audit', { hostId, host_id: hostId });
}

export async function runMeshLatencyMatrix(
  sourceHostId: string,
  targetHosts: [string, string][]
): Promise<MeshLatencyMatrix> {
  return invoke<MeshLatencyMatrix>('plugin:caterm-pro|run_mesh_latency_matrix', {
    sourceHostId,
    source_host_id: sourceHostId,
    targetHosts,
    target_hosts: targetHosts
  });
}

export async function runPmtudProbe(hostId: string, targetIp: string): Promise<PmtudResult> {
  return invoke<PmtudResult>('plugin:caterm-pro|run_pmtud_probe', {
    hostId,
    host_id: hostId,
    targetIp,
    target_ip: targetIp
  });
}

export async function runSubnetSweep(hostId: string, cidr: string): Promise<SubnetSweepResult> {
  return invoke<SubnetSweepResult>('plugin:caterm-pro|run_subnet_sweep', {
    hostId,
    host_id: hostId,
    cidr
  });
}

export async function runThreatWatchdog(hostId: string): Promise<ThreatWatchdogResult> {
  return invoke<ThreatWatchdogResult>('plugin:caterm-pro|run_threat_watchdog', { hostId, host_id: hostId });
}

export async function runTlsAudit(targetHost: string, port?: number): Promise<TlsAuditResult> {
  return invoke<TlsAuditResult>('plugin:caterm-pro|run_tls_audit', {
    targetHost,
    target_host: targetHost,
    port
  });
}
