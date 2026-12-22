<script lang="ts">
  import { Button, Modal } from '@cecepazhar/caui';
  import { onMount } from 'svelte';
  import {
    runNetworkSecurityAudit,
    runServerBenchmark,
    runNetworkSpeedTest,
    runQosAudit,
    runMeshLatencyMatrix,
    runPmtudProbe,
    runSubnetSweep,
    runThreatWatchdog,
    runTlsAudit,
    type AuditReport,
    type ServerBenchmarkResult,
    type SpeedTestResult,
    type QosAuditResult,
    type MeshLatencyMatrix,
    type PmtudResult,
    type SubnetSweepResult,
    type ThreatWatchdogResult,
    type TlsAuditResult
  } from '$lib/api/audit';
  import { listHosts, type HostRecord } from '$lib/api/hosts';
  import { saveInvestigation } from '$lib/api/investigations';
  import { showToast } from '$lib/stores/uiNotifications.svelte';
  import { errorText } from '$lib/errors';
  import { measured } from '$lib/measure';
  import { t } from '$lib/i18n/index.svelte';
  import ProGate from '$lib/components/ProGate.svelte';

  let { hostId, onClose }: { hostId?: string; onClose: () => void } = $props();

  let open = $state(true);
  let hosts = $state<HostRecord[]>([]);
  let selectedHostId = $state<string>(hostId || '');
  let activeMainTab = $state<'security' | 'speed_qos' | 'benchmark' | 'mesh_tools'>('security');

  // Loading States
  let isRunningSecurity = $state(false);
  let isRunningSpeed = $state(false);
  let isRunningQos = $state(false);
  let isRunningBench = $state(false);
  let isRunningMesh = $state(false);
  let isRunningSubnet = $state(false);
  let isRunningPmtud = $state(false);
  let isRunningWatchdog = $state(false);
  let isRunningTls = $state(false);
  let isSavingIncident = $state(false);

  // Results State
  let securityReport = $state<AuditReport | null>(null);
  let speedResult = $state<SpeedTestResult | null>(null);
  let qosResult = $state<QosAuditResult | null>(null);
  let benchResult = $state<ServerBenchmarkResult | null>(null);
  let meshResult = $state<MeshLatencyMatrix | null>(null);
  let subnetResult = $state<SubnetSweepResult | null>(null);
  let pmtudResult = $state<PmtudResult | null>(null);
  let watchdogResult = $state<ThreatWatchdogResult | null>(null);
  let tlsResult = $state<TlsAuditResult | null>(null);

  // Subnet & Tools inputs
  let subnetCidr = $state('192.168.1.0/24');
  let pmtudTarget = $state('1.1.1.1');
  let tlsHost = $state('cloudflare.com');
  let tlsPort = $state<number>(443);

  onMount(async () => {
    try {
      hosts = await listHosts();
      if (!selectedHostId && hosts.length > 0) {
        selectedHostId = hosts[0].id;
      }
    } catch {
      // ignore
    }
  });

  // Action Handlers
  async function startSecurityAudit() {
    if (!selectedHostId) {
      showToast(t('audit.selectHostFirst'), 'error');
      return;
    }
    isRunningSecurity = true;
    securityReport = null;
    try {
      const res = await runNetworkSecurityAudit(selectedHostId);
      securityReport = res;
      showToast(t('audit.securityDone', { score: scoreText(res) }), res.summaryScore === null ? 'info' : res.summaryScore > 70 ? 'success' : 'error');
    } catch (e) {
      showToast(t('audit.securityFailed', { error: errorText(e) }), 'error');
    } finally {
      isRunningSecurity = false;
    }
  }

  async function startSpeedTest() {
    if (!selectedHostId) return;
    isRunningSpeed = true;
    try {
      speedResult = await runNetworkSpeedTest(selectedHostId);
      showToast(t('audit.speedDone', { down: measured(speedResult.downloadMbps, 'Mbps'), up: measured(speedResult.uploadMbps, 'Mbps') }), 'success');
    } catch (e) {
      showToast(t('audit.speedFailed', { error: errorText(e) }), 'error');
    } finally {
      isRunningSpeed = false;
    }
  }

  async function startQosAudit() {
    if (!selectedHostId) return;
    isRunningQos = true;
    try {
      qosResult = await runQosAudit(selectedHostId);
      showToast(t('audit.qosDone', { grade: measured(qosResult.bufferbloatGrade) }), 'success');
    } catch (e) {
      showToast(t('audit.qosFailed', { error: errorText(e) }), 'error');
    } finally {
      isRunningQos = false;
    }
  }

  async function startBenchmark() {
    if (!selectedHostId) return;
    isRunningBench = true;
    try {
      benchResult = await runServerBenchmark(selectedHostId);
      showToast(t('audit.benchDone', { ram: measured(benchResult.ramBandwidthMbps, 'MB/s') }), 'success');
    } catch (e) {
      showToast(t('audit.benchFailed', { error: errorText(e) }), 'error');
    } finally {
      isRunningBench = false;
    }
  }

  async function startThreatWatchdog() {
    if (!selectedHostId) return;
    isRunningWatchdog = true;
    try {
      watchdogResult = await runThreatWatchdog(selectedHostId);
      showToast(
        t('audit.watchdogDone', { status: watchdogResult.threatLevel }),
        watchdogResult.threatLevel === 'CLEAN' ? 'success' : watchdogResult.threatLevel === 'PARTIAL' ? 'info' : 'error'
      );
    } catch (e) {
      showToast(t('audit.watchdogFailed', { error: errorText(e) }), 'error');
    } finally {
      isRunningWatchdog = false;
    }
  }

  async function startMeshMatrix() {
    if (!selectedHostId) return;
    isRunningMesh = true;
    try {
      const targets: [string, string][] = hosts
        .filter((h) => h.id !== selectedHostId)
        .map((h) => [h.address, h.label || h.address]);
      
      if (targets.length === 0) {
        // Fallback probe local gateway & public DNS
        targets.push(['1.1.1.1', 'Cloudflare DNS'], ['8.8.8.8', 'Google DNS']);
      }
      meshResult = await runMeshLatencyMatrix(selectedHostId, targets);
      showToast(t('audit.meshDone'), 'success');
    } catch (e) {
      showToast(t('audit.meshFailed', { error: errorText(e) }), 'error');
    } finally {
      isRunningMesh = false;
    }
  }

  async function startSubnetSweep() {
    if (!selectedHostId) return;
    isRunningSubnet = true;
    try {
      subnetResult = await runSubnetSweep(selectedHostId, subnetCidr);
      showToast(t('audit.subnetDone', { count: subnetResult.activeHosts }), 'success');
    } catch (e) {
      showToast(t('audit.subnetFailed', { error: errorText(e) }), 'error');
    } finally {
      isRunningSubnet = false;
    }
  }

  async function startPmtudProbe() {
    if (!selectedHostId) return;
    isRunningPmtud = true;
    try {
      pmtudResult = await runPmtudProbe(selectedHostId, pmtudTarget);
      showToast(t('audit.pmtudDone', { mtu: pmtudResult.optimalMtu }), 'success');
    } catch (e) {
      showToast(t('audit.pmtudFailed', { error: errorText(e) }), 'error');
    } finally {
      isRunningPmtud = false;
    }
  }

  async function startTlsAudit() {
    isRunningTls = true;
    try {
      tlsResult = await runTlsAudit(tlsHost, tlsPort);
      showToast(t('audit.tlsDone', { status: tlsResult.status, days: tlsResult.daysRemaining }), tlsResult.status === 'HEALTHY' ? 'success' : 'error');
    } catch (e) {
      showToast(t('audit.tlsFailed', { error: errorText(e) }), 'error');
    } finally {
      isRunningTls = false;
    }
  }

  async function exportToInvestigation() {
    if (!securityReport) return;
    isSavingIncident = true;
    try {
      const title = `DevOps Security & Lab Report - Host ${getHostLabel(securityReport.hostId)} (Skor: ${scoreText(securityReport)})`;
      const notes = `Otomatis diekspor dari DevOps Diagnostics & Security Lab Suite.
Skor Keamanan: ${scoreText(securityReport)}
Tidak diperiksa: ${securityReport.unchecked.join(', ') || '-'}
Temuan Inbound Wildcard: ${securityReport.inboundPorts.filter((p) => p.riskLevel === 'CRITICAL' || p.riskLevel === 'HIGH').length} port
Temuan Egress Leak: ${securityReport.egressResults.filter((e) => e.status === 'OPEN_LEAK').length} port
SSH Hardening Fail/Warn: ${securityReport.hardeningChecklist.filter((h) => h.status === 'FAIL' || h.status === 'WARN').length} check`;

      await saveInvestigation({
        title,
        host_id: securityReport.hostId,
        status: securityReport.summaryScore === null || securityReport.summaryScore < 70 ? 'OPEN' : 'CLOSED',
        notes,
        evidence: JSON.stringify(
          {
            security: securityReport,
            benchmark: benchResult,
            speed: speedResult,
            qos: qosResult,
            watchdog: watchdogResult
          },
          null,
          2
        )
      });
      showToast(t('audit.exportInvestigationSuccess'), 'success');
    } catch (e) {
      showToast(t('audit.exportInvestigationFailed', { error: errorText(e) }), 'error');
    } finally {
      isSavingIncident = false;
    }
  }

  function scoreText(report: AuditReport): string {
    return report.summaryScore === null ? t('common.notMeasured') : `${report.summaryScore}%`;
  }

  function getHostLabel(id: string): string {
    const found = hosts.find((h) => h.id === id);
    return found ? found.label || found.address : id;
  }

  function handleClose() {
    open = false;
    onClose();
  }
</script>

<Modal
  bind:open={open}
  onclose={handleClose}
  size="xl"
  class="!max-w-5xl"
  title="DevOps Diagnostics & Security Lab Suite"
  description="Security Hole Hunter, Speed & QoS Bufferbloat, Hardware Benchmark & Mesh Matrix Lab"
>
  <!-- Controls Bar -->
  <div class="sticky -top-5 z-10 -mx-6 -mt-5 px-6 py-3 border-b border-neutral-200 dark:border-neutral-800 flex flex-wrap items-center justify-between gap-3 bg-neutral-50 dark:bg-neutral-900 shadow-xs mb-6">
      <div class="flex items-center gap-3">
        <label for="audit-host-select" class="text-xs font-medium text-neutral-500 uppercase">Target Host:</label>
        <select 
          id="audit-host-select"
          bind:value={selectedHostId}
          class="px-3 py-1.5 text-xs bg-white dark:bg-neutral-900 border border-neutral-300 dark:border-neutral-700 rounded-lg text-neutral-900 dark:text-white focus:outline-none focus:border-sky-500"
        >
          <option value="">{t('ui.netAudit.selectHost')}</option>
          <option value="local">Mesin Lokal (Localhost CLI)</option>
          {#each hosts as h}
            <option value={h.id}>{h.label || h.address} ({h.address})</option>
          {/each}
        </select>
      </div>

      <!-- Main Navigation Tabs -->
      <div class="flex items-center gap-1 bg-neutral-200/60 dark:bg-neutral-800/60 p-1 rounded-lg text-xs font-semibold">
        <Button
          variant={activeMainTab === 'security' ? 'primary' : 'ghost'}
          size="sm"
          onclick={() => (activeMainTab = 'security')}
          class="flex items-center gap-1.5"
        >
          <svg class="w-3.5 h-3.5 shrink-0" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z"/></svg>
          <span>Security & Hole Hunter</span>
        </Button>
        <Button
          variant={activeMainTab === 'speed_qos' ? 'primary' : 'ghost'}
          size="sm"
          onclick={() => (activeMainTab = 'speed_qos')}
          class="flex items-center gap-1.5"
        >
          <svg class="w-3.5 h-3.5 shrink-0" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M13 10V3L4 14h7v7l9-11h-7z"/></svg>
          <span>Speed & QoS Bufferbloat</span>
        </Button>
        <Button
          variant={activeMainTab === 'benchmark' ? 'primary' : 'ghost'}
          size="sm"
          onclick={() => (activeMainTab = 'benchmark')}
          class="flex items-center gap-1.5"
        >
          <svg class="w-3.5 h-3.5 shrink-0" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="4" y="4" width="16" height="16" rx="2"/><rect x="9" y="9" width="6" height="6"/><path d="M9 1v3M15 1v3M9 20v3M15 20v3M20 9h3M20 14h3M1 9h3M1 14h3"/></svg>
          <span>Server Benchmark</span>
        </Button>
        <Button
          variant={activeMainTab === 'mesh_tools' ? 'primary' : 'ghost'}
          size="sm"
          onclick={() => (activeMainTab = 'mesh_tools')}
          class="flex items-center gap-1.5"
        >
          <svg class="w-3.5 h-3.5 shrink-0" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"/><line x1="2" y1="12" x2="22" y2="12"/><path d="M12 2a15.3 15.3 0 0 1 4 10 15.3 15.3 0 0 1-4 10 15.3 15.3 0 0 1-4-10 15.3 15.3 0 0 1 4-10z"/></svg>
          <span>Mesh Matrix & Tools Lab</span>
        </Button>
      </div>

      {#if securityReport}
        <Button
          variant="secondary"
          size="sm"
          onclick={exportToInvestigation}
          disabled={isSavingIncident}
          loading={isSavingIncident}
        >
          <svg class="w-3.5 h-3.5 text-rose-500" fill="none" stroke="currentColor" viewBox="0 0 24 24"><path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 9v2m0 4h.01m-6.938 4h13.856c1.54 0 2.502-1.667 1.732-3L13.732 4c-.77-1.333-2.694-1.333-3.464 0L3.34 16c-.77 1.333.192 3 1.732 3z"/></svg>
          <span>{isSavingIncident ? t('audit.saving') : t('audit.exportInvestigation')}</span>
        </Button>
      {/if}
    </div>

    <!-- Content Area -->
    <div class="space-y-6">
      <!-- TAB 1: SECURITY & HOLE HUNTER -->
      {#if activeMainTab === 'security'}
        <div class="space-y-6">
          <div class="flex items-center justify-between">
            <div>
              <h3 class="text-sm font-bold text-neutral-900 dark:text-white">Security Exposure & Hole Hunter</h3>
              <p class="text-xs text-neutral-500">{t('audit.securitySubtitle')}</p>
            </div>
            <div class="flex items-center gap-2">
              <Button
                variant="danger"
                size="sm"
                onclick={startThreatWatchdog}
                disabled={isRunningWatchdog || !selectedHostId}
                loading={isRunningWatchdog}
                class="flex items-center gap-1.5"
              >
                <svg class="w-3.5 h-3.5 shrink-0" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M10.29 3.86L1.82 18a2 2 0 001.71 3h16.94a2 2 0 001.71-3L13.71 3.86a2 2 0 00-3.42 0z"/><line x1="12" y1="9" x2="12" y2="13"/><line x1="12" y1="17" x2="12.01" y2="17"/></svg>
                <span>Threat Watchdog Scan</span>
              </Button>
              <Button
                variant="primary"
                size="sm"
                onclick={startSecurityAudit}
                disabled={isRunningSecurity || !selectedHostId}
                loading={isRunningSecurity}
              >
                {#if !isRunningSecurity}
                  <svg class="w-3.5 h-3.5" fill="none" stroke="currentColor" viewBox="0 0 24 24"><path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M14.752 11.168l-3.197-2.132A1 1 0 0010 9.87v4.263a1 1 0 001.555.832l3.197-2.132a1 1 0 000-1.664z"/></svg>
                {/if}
                <span>{isRunningSecurity ? t('audit.auditing') : t('audit.runSecurity')}</span>
              </Button>
            </div>
          </div>

          <!-- Watchdog Threat Alert if active -->
          {#if watchdogResult}
            <div class="p-4 rounded-xl border {watchdogResult.threatLevel === 'CLEAN' ? 'border-emerald-500/30 bg-emerald-500/10 text-emerald-800 dark:text-emerald-300' : watchdogResult.threatLevel === 'PARTIAL' ? 'border-amber-500/30 bg-amber-500/10 text-amber-800 dark:text-amber-300' : 'border-rose-500/30 bg-rose-500/10 text-rose-800 dark:text-rose-300'}">
              <div class="flex items-center justify-between">
                <span class="font-bold text-xs uppercase tracking-wider">Status Threat Watchdog: {watchdogResult.threatLevel}</span>
                <span class="text-[11px] opacity-80">{new Date(watchdogResult.timestamp).toLocaleTimeString()}</span>
              </div>
              <p class="text-xs mt-1">{watchdogResult.summary}</p>
              {#if watchdogResult.suspiciousSockets.length > 0}
                <div class="mt-3 space-y-1">
                  {#each watchdogResult.suspiciousSockets as s}
                    <div class="bg-black/20 p-2 rounded text-xs font-mono">
                      PID {s.pid} ({s.processName}): {s.exePath} &rarr; {s.remoteAddress || 'Local Socket'} [{s.reason}]
                    </div>
                  {/each}
                </div>
              {/if}
            </div>
          {/if}

          {#if securityReport}
            <!-- Score Cards -->
            <div class="grid grid-cols-1 md:grid-cols-4 gap-4">
              <div class="p-4 rounded-xl border border-neutral-200 dark:border-neutral-800 bg-neutral-50 dark:bg-neutral-900">
                <span class="text-xs font-semibold text-neutral-500 uppercase">Skor Keamanan</span>
                <div class="flex items-baseline gap-2 mt-2">
                  <span class="text-3xl font-black {securityReport.summaryScore === null ? 'text-neutral-400' : securityReport.summaryScore >= 80 ? 'text-emerald-500' : securityReport.summaryScore >= 60 ? 'text-amber-500' : 'text-rose-500'}">
                    {scoreText(securityReport)}
                  </span>
                </div>
              </div>
              <div class="p-4 rounded-xl border border-neutral-200 dark:border-neutral-800 bg-neutral-50 dark:bg-neutral-900">
                <span class="text-xs font-semibold text-neutral-500 uppercase">Egress Leaks</span>
                <div class="text-2xl font-bold mt-2 {securityReport.egressResults.filter((e) => e.status === 'OPEN_LEAK').length > 0 ? 'text-rose-500' : 'text-emerald-500'}">
                  {securityReport.egressResults.filter((e) => e.status === 'OPEN_LEAK').length} port
                </div>
              </div>
              <div class="p-4 rounded-xl border border-neutral-200 dark:border-neutral-800 bg-neutral-50 dark:bg-neutral-900">
                <span class="text-xs font-semibold text-neutral-500 uppercase">Inbound Wildcard (0.0.0.0)</span>
                <div class="text-2xl font-bold mt-2 {!securityReport.inboundChecked ? 'text-neutral-400' : securityReport.inboundPorts.filter((p) => p.isWildcard && (p.riskLevel === 'CRITICAL' || p.riskLevel === 'HIGH')).length > 0 ? 'text-amber-500' : 'text-emerald-500'}">
                  {securityReport.inboundChecked ? `${securityReport.inboundPorts.filter((p) => p.isWildcard && (p.riskLevel === 'CRITICAL' || p.riskLevel === 'HIGH')).length} port` : t('common.notMeasured')}
                </div>
              </div>
              <div class="p-4 rounded-xl border border-neutral-200 dark:border-neutral-800 bg-neutral-50 dark:bg-neutral-900">
                <span class="text-xs font-semibold text-neutral-500 uppercase">Latency Ping</span>
                <div class="text-2xl font-bold text-sky-500 mt-2">
                  {measured(securityReport.latencyProbe.avgLatencyMs, 'ms')}
                </div>
              </div>
            </div>

            {#if securityReport.unchecked.length > 0}
              <p class="text-xs text-amber-600 dark:text-amber-400">{t('security.uncheckedItems', { items: securityReport.unchecked.join(', ') })}</p>
            {/if}

            <!-- Inbound and Egress Tables -->
            <div class="grid grid-cols-1 md:grid-cols-2 gap-4">
              <div class="border border-neutral-200 dark:border-neutral-800 rounded-xl p-4 bg-white dark:bg-neutral-900 space-y-2">
                <h4 class="text-xs font-bold uppercase text-neutral-500">Inbound Exposure ({securityReport.inboundPorts.length})</h4>
                <div class="max-h-60 overflow-y-auto space-y-1 text-xs font-mono">
                  {#each securityReport.inboundPorts as p}
                    <div class="p-2 rounded bg-neutral-50 dark:bg-neutral-800/50 flex items-center justify-between">
                      <div>
                        <span class="font-bold text-neutral-900 dark:text-white">{p.localAddress}</span>
                        <span class="text-neutral-400 text-[11px] block">{p.process}</span>
                      </div>
                      <span class="text-[11px] px-2 py-0.5 rounded font-bold {p.riskLevel === 'CRITICAL' ? 'bg-rose-500/20 text-rose-500' : p.riskLevel === 'HIGH' ? 'bg-amber-500/20 text-amber-500' : 'bg-neutral-200 dark:bg-neutral-700 text-neutral-400'}">
                        {p.riskLevel}
                      </span>
                    </div>
                  {/each}
                </div>
              </div>

              <div class="border border-neutral-200 dark:border-neutral-800 rounded-xl p-4 bg-white dark:bg-neutral-900 space-y-2">
                <h4 class="text-xs font-bold uppercase text-neutral-500">Egress Hole Hunter ({securityReport.egressResults.length})</h4>
                <div class="max-h-60 overflow-y-auto space-y-1 text-xs font-mono">
                  {#each securityReport.egressResults as e}
                    <div class="p-2 rounded bg-neutral-50 dark:bg-neutral-800/50 flex items-center justify-between">
                      <div>
                        <span class="font-bold text-neutral-900 dark:text-white">{e.port} ({e.serviceLabel})</span>
                        <span class="text-neutral-400 text-[11px] block">{e.target ? `${e.target}: ` : ''}{e.notes}</span>
                      </div>
                      <span class="text-[11px] px-2 py-0.5 rounded font-bold {e.status === 'OPEN_LEAK' ? 'bg-rose-500/20 text-rose-500' : e.status === 'SKIPPED' ? 'bg-neutral-200 dark:bg-neutral-700 text-neutral-500' : 'bg-emerald-500/20 text-emerald-500'}">
                        {e.status}
                      </span>
                    </div>
                  {/each}
                </div>
              </div>
            </div>
          {:else}
            <div class="py-12 text-center text-neutral-400 text-xs">{t('audit.securityPrompt')}</div>
          {/if}
        </div>
      {/if}

      <!-- TAB 2: SPEED & QOS BUFFERBLOAT -->
      {#if activeMainTab === 'speed_qos'}
        <div class="space-y-6">
          <div class="flex items-center justify-between">
            <div>
              <h3 class="text-sm font-bold text-neutral-900 dark:text-white">Throughput & QoS Bufferbloat Auditor</h3>
              <p class="text-xs text-neutral-500">Mengukur bandwidth download/upload real-time dan degradasi latensi di bawah beban (Bufferbloat A+ sampai F).</p>
            </div>
            <div class="flex items-center gap-2">
              <Button
                variant="primary"
                size="sm"
                onclick={startSpeedTest}
                disabled={isRunningSpeed || !selectedHostId}
                loading={isRunningSpeed}
                class="flex items-center gap-1.5"
              >
                <svg class="w-3.5 h-3.5 shrink-0" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M13 10V3L4 14h7v7l9-11h-7z"/></svg>
                <span>{isRunningSpeed ? 'Testing Speed...' : 'Test Speedometer'}</span>
              </Button>
              <Button
                variant="primary"
                size="sm"
                onclick={startQosAudit}
                disabled={isRunningQos || !selectedHostId}
                loading={isRunningQos}
                class="flex items-center gap-1.5"
              >
                <svg class="w-3.5 h-3.5 shrink-0" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M18 20V10M12 20V4M6 20v-6"/></svg>
                <span>{isRunningQos ? 'Auditing QoS...' : 'Audit Bufferbloat'}</span>
              </Button>
            </div>
          </div>

          <div class="grid grid-cols-1 md:grid-cols-2 gap-6">
            <!-- Speedometer Card -->
            <div class="p-5 rounded-xl border border-neutral-200 dark:border-neutral-800 bg-white dark:bg-neutral-900 space-y-4">
              <span class="text-xs font-bold text-neutral-500 uppercase tracking-wider">Hasil Speed Test (CDN Edge)</span>
              {#if speedResult}
                <div class="grid grid-cols-2 gap-4 text-center">
                  <div class="p-4 rounded-lg bg-sky-500/10 border border-sky-500/20">
                    <span class="text-xs text-sky-600 dark:text-sky-400 font-medium">Download</span>
                    <div class="text-2xl font-black text-sky-600 dark:text-sky-300 mt-1">{measured(speedResult.downloadMbps)}</div>
                    <span class="text-[11px] text-neutral-400">Mbps</span>
                  </div>
                  <div class="p-4 rounded-lg bg-emerald-500/10 border border-emerald-500/20">
                    <span class="text-xs text-emerald-600 dark:text-emerald-400 font-medium">Upload</span>
                    <div class="text-2xl font-black text-emerald-600 dark:text-emerald-300 mt-1">{measured(speedResult.uploadMbps)}</div>
                    <span class="text-[11px] text-neutral-400">Mbps</span>
                  </div>
                </div>
                <div class="flex justify-between text-xs text-neutral-500 pt-2 border-t border-neutral-100 dark:border-neutral-800">
                  <span>Ping: <strong class="text-neutral-900 dark:text-white font-mono">{measured(speedResult.pingMs, 'ms')}</strong></span>
                  <span>Jitter: <strong class="text-neutral-900 dark:text-white font-mono">{measured(speedResult.jitterMs, 'ms')}</strong></span>
                  <span>Target: <strong class="text-neutral-900 dark:text-white">{speedResult.serverTarget}</strong></span>
                </div>
              {:else}
                <div class="py-12 text-center text-neutral-400 text-xs">{t('ui.netAudit.noSpeed')}</div>
              {/if}
            </div>

            <!-- QoS Bufferbloat Card -->
            <div class="p-5 rounded-xl border border-neutral-200 dark:border-neutral-800 bg-white dark:bg-neutral-900 space-y-4">
              <span class="text-xs font-bold text-neutral-500 uppercase tracking-wider">Bufferbloat & QoS Grading</span>
              {#if qosResult}
                <div class="flex items-center gap-4">
                  <div class="w-20 h-20 rounded-2xl flex items-center justify-center text-4xl font-black {qosResult.bufferbloatGrade === null ? 'bg-neutral-200 dark:bg-neutral-800 text-neutral-500' : qosResult.bufferbloatGrade === 'A+' || qosResult.bufferbloatGrade === 'A' ? 'bg-emerald-500/20 text-emerald-500 border border-emerald-500/30' : qosResult.bufferbloatGrade === 'B' || qosResult.bufferbloatGrade === 'C' ? 'bg-amber-500/20 text-amber-500 border border-amber-500/30' : 'bg-rose-500/20 text-rose-500 border border-rose-500/30'}">
                    {qosResult.bufferbloatGrade ?? '–'}
                  </div>
                  <div class="space-y-1">
                    <span class="text-xs font-semibold text-neutral-900 dark:text-white">Delta Lonjakan Latensi: {qosResult.deltaLoadMs === null ? t('common.notMeasured') : `+${qosResult.deltaLoadMs} ms`}</span>
                    <p class="text-xs text-neutral-500">{qosResult.recommendation}</p>
                  </div>
                </div>
                <div class="grid grid-cols-3 gap-2 pt-2 border-t border-neutral-100 dark:border-neutral-800 text-center font-mono text-xs">
                  <div class="p-2 rounded bg-neutral-50 dark:bg-neutral-800/50">
                    <span class="text-[11px] text-neutral-400 block font-sans">Idle Ping</span>
                    <strong>{qosResult.idleLatencyMs} ms</strong>
                  </div>
                  <div class="p-2 rounded bg-neutral-50 dark:bg-neutral-800/50">
                    <span class="text-[11px] text-neutral-400 block font-sans">Under Download</span>
                    <strong>{measured(qosResult.downloadLoadLatencyMs, 'ms')}</strong>
                  </div>
                  <div class="p-2 rounded bg-neutral-50 dark:bg-neutral-800/50">
                    <span class="text-[11px] text-neutral-400 block font-sans">Under Upload</span>
                    <strong>{measured(qosResult.uploadLoadLatencyMs, 'ms')}</strong>
                  </div>
                </div>
              {:else}
                <div class="py-12 text-center text-neutral-400 text-xs">{t('ui.netAudit.noQos')}</div>
              {/if}
            </div>
          </div>
        </div>
      {/if}

      <!-- TAB 3: SERVER BENCHMARK -->
      {#if activeMainTab === 'benchmark'}
        <ProGate title="Network Diagnostics & Server Benchmark Pro" description="Benchmark multi-core CPU, memory bandwidth RAM, dan disk storage IOPS memerlukan lisensi CATerm Pro.">
          <div class="space-y-6">
            <div class="flex items-center justify-between">
              <div>
                <h3 class="text-sm font-bold text-neutral-900 dark:text-white">Hardware & Storage Benchmark</h3>
                <p class="text-xs text-neutral-500">Benchmark komputasi multi-core CPU, memory bandwidth RAM, dan disk write IOPS (4k/64k/1M direct IO).</p>
              </div>
              <Button
                variant="primary"
                size="sm"
                onclick={startBenchmark}
                disabled={isRunningBench || !selectedHostId}
                loading={isRunningBench}
                class="flex items-center gap-1.5"
              >
                <svg class="w-3.5 h-3.5 shrink-0" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="4" y="4" width="16" height="16" rx="2"/><rect x="9" y="9" width="6" height="6"/><path d="M9 1v3M15 1v3M9 20v3M15 20v3M20 9h3M20 14h3M1 9h3M1 14h3"/></svg>
                <span>{isRunningBench ? 'Benchmarking Hardware...' : t('ui.netAudit.runBench')}</span>
              </Button>
            </div>

            {#if benchResult}
              <div class="grid grid-cols-1 md:grid-cols-3 gap-4">
                <!-- CPU Card -->
                <div class="p-5 rounded-xl border border-neutral-200 dark:border-neutral-800 bg-white dark:bg-neutral-900 space-y-3">
                  <span class="text-xs font-bold text-neutral-500 uppercase">CPU Computing Core ({measured(benchResult.cpuCores)} Cores)</span>
                  <div class="space-y-2 mt-2">
                    <div class="flex justify-between items-center text-xs">
                      <span class="text-neutral-500">Single-Core Score:</span>
                      <strong class="font-mono text-base text-neutral-900 dark:text-white">{measured(benchResult.cpuSingleScore, 'pts')}</strong>
                    </div>
                    <div class="flex justify-between items-center text-xs">
                      <span class="text-neutral-500">Multi-Core Score:</span>
                      <strong class="font-mono text-base text-amber-500">{measured(benchResult.cpuMultiScore, 'pts')}</strong>
                    </div>
                  </div>
                </div>

                <!-- RAM Card -->
                <div class="p-5 rounded-xl border border-neutral-200 dark:border-neutral-800 bg-white dark:bg-neutral-900 space-y-3">
                  <span class="text-xs font-bold text-neutral-500 uppercase">Memory RAM Bandwidth</span>
                  <div class="mt-2 text-center p-3 rounded-lg bg-sky-500/10 border border-sky-500/20">
                    <div class="text-2xl font-black text-sky-600 dark:text-sky-400 font-mono">{measured(benchResult.ramBandwidthMbps)}</div>
                    <span class="text-[11px] text-neutral-400">MB/s ({t('devops.ramCopy')})</span>
                  </div>
                </div>

                <!-- Disk IOPS Card -->
                <div class="p-5 rounded-xl border border-neutral-200 dark:border-neutral-800 bg-white dark:bg-neutral-900 space-y-3">
                  <span class="text-xs font-bold text-neutral-500 uppercase">Disk Storage Throughput</span>
                  <div class="space-y-1.5 text-xs font-mono">
                    <div class="flex justify-between">
                      <span class="text-neutral-500">{t('devops.disk4k')}:</span>
                      <strong>{measured(benchResult.diskWriteIops4k, 'IOPS')}</strong>
                    </div>
                    <div class="flex justify-between">
                      <span class="text-neutral-500">Sequential 64K:</span>
                      <strong>{measured(benchResult.diskWriteMbps64k, 'MB/s')}</strong>
                    </div>
                    <div class="flex justify-between">
                      <span class="text-neutral-500">Sequential 1M:</span>
                      <strong>{measured(benchResult.diskWriteMbps1m, 'MB/s')}</strong>
                    </div>
                  </div>
                </div>
              </div>
            {:else}
              <div class="py-16 text-center text-neutral-400 text-xs">{t('ui.netAudit.noBench')}</div>
            {/if}
          </div>
        </ProGate>
      {/if}

      <!-- TAB 4: MESH MATRIX & TOOLS LAB -->
      {#if activeMainTab === 'mesh_tools'}
        <ProGate title="Mesh Latency Matrix & Diagnostics Lab Pro" description="Latensi dari satu host ke host lainnya, pencari MTU, dan subnet sweeps memerlukan lisensi CATerm Pro.">
          <div class="space-y-6">
            <div class="flex items-center justify-between">
              <div>
                <h3 class="text-sm font-bold text-neutral-900 dark:text-white">Mesh Fleet Matrix, Subnet Sweeper & PMTUD</h3>
                <p class="text-xs text-neutral-500">{t('devops.meshDesc')}</p>
              </div>
              <Button
                variant="primary"
                size="sm"
                onclick={startMeshMatrix}
                disabled={isRunningMesh || !selectedHostId}
                loading={isRunningMesh}
                class="flex items-center gap-1.5"
              >
                <svg class="w-3.5 h-3.5 shrink-0" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"/><line x1="2" y1="12" x2="22" y2="12"/><path d="M12 2a15.3 15.3 0 0 1 4 10 15.3 15.3 0 0 1-4 10 15.3 15.3 0 0 1-4-10 15.3 15.3 0 0 1 4-10z"/></svg>
                <span>{isRunningMesh ? 'Probing Fleet...' : 'Probe Mesh Matrix Armada'}</span>
              </Button>
            </div>

            <!-- Mesh Grid View -->
            {#if meshResult}
              <div class="p-4 rounded-xl border border-neutral-200 dark:border-neutral-800 bg-white dark:bg-neutral-900 space-y-3">
                <span class="text-xs font-bold text-neutral-500 uppercase">Fleet Latency Grid ({meshResult.nodes.length} Target)</span>
                <div class="grid grid-cols-2 md:grid-cols-4 gap-3">
                  {#each meshResult.nodes as node}
                    <div class="p-3 rounded-lg border border-neutral-200 dark:border-neutral-800 bg-neutral-50 dark:bg-neutral-800/50">
                      <div class="font-bold text-xs truncate text-neutral-900 dark:text-white">{node.targetLabel}</div>
                      <div class="text-[11px] text-neutral-400 truncate">{node.targetHost}</div>
                      <div class="mt-2 flex items-baseline justify-between">
                        <span class="font-mono text-sm font-bold {node.reachable ? 'text-emerald-500' : node.packetLossPct === null ? 'text-neutral-400' : 'text-rose-500'}">
                          {node.reachable ? measured(node.rttMs, 'ms') : node.packetLossPct === null ? t('common.notMeasured') : t('devops.noPingReply')}
                        </span>
                        <span class="text-[11px] text-neutral-400">{node.packetLossPct === null ? '' : `${node.packetLossPct}% loss`}</span>
                      </div>
                    </div>
                  {/each}
                </div>
              </div>
            {/if}

            <!-- Subnet Sweeper & PMTUD Row -->
            <div class="grid grid-cols-1 md:grid-cols-3 gap-6">
              <!-- Subnet Sweeper -->
              <div class="p-4 rounded-xl border border-neutral-200 dark:border-neutral-800 bg-white dark:bg-neutral-900 space-y-3">
                <span class="text-xs font-bold text-neutral-500 uppercase">Subnet CIDR Sweeper</span>
                <div class="flex gap-2">
                  <input
                    type="text"
                    bind:value={subnetCidr}
                    placeholder="192.168.1.0/24"
                    class="flex-1 px-2.5 py-1 text-xs bg-neutral-50 dark:bg-neutral-800 border border-neutral-300 dark:border-neutral-700 rounded text-neutral-900 dark:text-white font-mono"
                  />
                  <Button
                    variant="primary"
                    size="sm"
                    onclick={startSubnetSweep}
                    disabled={isRunningSubnet || !selectedHostId}
                    loading={isRunningSubnet}
                  >
                    {isRunningSubnet ? '...' : 'Scan'}
                  </Button>
                </div>
                {#if subnetResult}
                  <div class="text-xs text-neutral-500">{t('devops.subnetFound', { active: subnetResult.activeHosts, total: subnetResult.totalScanned })}</div>
                  <div class="max-h-36 overflow-y-auto space-y-1 font-mono text-xs">
                    {#each subnetResult.hosts as h}
                      <div class="p-1.5 rounded bg-neutral-50 dark:bg-neutral-800 flex justify-between">
                        <span>{h.ip}</span>
                        <span class="text-[11px] text-sky-500">{h.openPorts === null ? t('devops.portsNotChecked') : h.openPorts.length ? `Ports: ${h.openPorts.join(', ')}` : t('devops.portsClosed')}</span>
                      </div>
                    {/each}
                  </div>
                {/if}
              </div>

              <!-- PMTUD Probe -->
              <div class="p-4 rounded-xl border border-neutral-200 dark:border-neutral-800 bg-white dark:bg-neutral-900 space-y-3">
                <span class="text-xs font-bold text-neutral-500 uppercase">PMTUD MTU Finder</span>
                <div class="flex gap-2">
                  <input
                    type="text"
                    bind:value={pmtudTarget}
                    placeholder="1.1.1.1"
                    class="flex-1 px-2.5 py-1 text-xs bg-neutral-50 dark:bg-neutral-800 border border-neutral-300 dark:border-neutral-700 rounded text-neutral-900 dark:text-white font-mono"
                  />
                  <Button
                    variant="primary"
                    size="sm"
                    onclick={startPmtudProbe}
                    disabled={isRunningPmtud || !selectedHostId}
                    loading={isRunningPmtud}
                  >
                    {isRunningPmtud ? '...' : 'Find'}
                  </Button>
                </div>
                {#if pmtudResult}
                  <div class="p-3 rounded-lg bg-sky-500/10 border border-sky-500/20 text-center">
                    <span class="text-xs text-neutral-400 block">{t('devops.largestMtu')}</span>
                    <div class="text-2xl font-black text-sky-600 dark:text-sky-300 font-mono mt-1">{pmtudResult.optimalMtu}</div>
                  </div>
                  <p class="text-xs text-neutral-500">{pmtudResult.notes}</p>
                {/if}
              </div>

              <!-- TLS Certificate Auditor -->
              <div class="p-4 rounded-xl border border-neutral-200 dark:border-neutral-800 bg-white dark:bg-neutral-900 space-y-3">
                <span class="text-xs font-bold text-neutral-500 uppercase">TLS Certificate Auditor</span>
                <div class="flex gap-2">
                  <input
                    type="text"
                    bind:value={tlsHost}
                    placeholder="domain.com"
                    class="flex-1 px-2.5 py-1 text-xs bg-neutral-50 dark:bg-neutral-800 border border-neutral-300 dark:border-neutral-700 rounded text-neutral-900 dark:text-white font-mono"
                  />
                  <Button
                    variant="primary"
                    size="sm"
                    onclick={startTlsAudit}
                    disabled={isRunningTls}
                    loading={isRunningTls}
                  >
                    {isRunningTls ? '...' : 'Check'}
                  </Button>
                </div>
                {#if tlsResult}
                  <div class="space-y-1.5 text-xs font-mono">
                    <div class="flex justify-between">
                      <span class="text-neutral-500">Status:</span>
                      <strong class="{tlsResult.status === 'HEALTHY' ? 'text-emerald-500' : 'text-rose-500'}">{tlsResult.status}</strong>
                    </div>
                    <div class="flex justify-between">
                      <span class="text-neutral-500">Sisa Hari:</span>
                      <strong>{tlsResult.daysRemaining} hari</strong>
                    </div>
                    <div class="flex justify-between gap-3">
                      <span class="text-neutral-500 shrink-0">{t('security.tlsSubject')}</span>
                      <span class="text-right break-all">{tlsResult.subject}</span>
                    </div>
                    <div class="flex justify-between gap-3">
                      <span class="text-neutral-500 shrink-0">{t('security.tlsIssuer')}</span>
                      <span class="text-right break-all">{tlsResult.issuer}{tlsResult.isSelfSigned ? ` (${t('security.tlsSelfSigned')})` : ''}</span>
                    </div>
                    <div class="flex justify-between gap-3">
                      <span class="text-neutral-500 shrink-0">{t('security.tlsValidity')}</span>
                      <span class="text-right">{tlsResult.validFrom.slice(0, 10)} – {tlsResult.validTo.slice(0, 10)}</span>
                    </div>
                    {#if tlsResult.trustError}
                      <p class="text-rose-500 break-words">{t('security.tlsNotTrusted', { error: tlsResult.trustError })}</p>
                    {/if}
                    <div class="truncate text-[11px] text-neutral-400 pt-1">
                      {tlsResult.protocol}, {tlsResult.cipherSuite}
                    </div>
                  </div>
                {/if}
              </div>
            </div>
          </div>
        </ProGate>
      {/if}
    </div>

    {#snippet footer()}
      <div class="flex items-center justify-end gap-2.5 w-full">
        <Button
          variant="secondary"
          size="sm"
          onclick={handleClose}
        >
          {t('common.close')}
        </Button>
      </div>
    {/snippet}
  </Modal>
