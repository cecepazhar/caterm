<script lang="ts">
  import { onMount } from 'svelte';
  import { open } from '@tauri-apps/plugin-dialog';
  import { Button, Input } from '@cecepazhar/caui';
  import ProGate from '$lib/components/ProGate.svelte';
  import { getPro } from '$lib/stores/pro.svelte';
  import { showToast } from '$lib/stores/uiNotifications.svelte';
  import { t, intlLocale } from '$lib/i18n/index.svelte';
  import { getAutoBackup, saveAutoBackup, runAutoBackup, type AutoBackupStatus, type BackupFrequency } from '$lib/api/backup';

  const MUTED = 'text-neutral-500 dark:text-neutral-400';
  const FIELD = 'w-full rounded-lg border border-neutral-300 dark:border-neutral-700 bg-white dark:bg-neutral-950 px-3 py-2 text-sm text-neutral-900 dark:text-white';
  const LABEL = 'block text-xs font-medium text-neutral-700 dark:text-neutral-300 mb-1';

  const pro = getPro();

  let status = $state<AutoBackupStatus | null>(null);
  let enabled = $state(false);
  let folder = $state('');
  let keep = $state(7);
  let frequency = $state<BackupFrequency>('daily');
  let everyHours = $state(6);
  let time = $state('12:00');
  let weekday = $state(1);
  let passphrase = $state('');
  let masterPassword = $state('');
  let busy = $state(false);
  let error = $state('');

  /** 5 January 2026 is a Monday. */
  const weekdayName = (day: number) =>
    new Date(2026, 0, 4 + day).toLocaleDateString(intlLocale(), { weekday: 'long' });

  const message = (err: unknown) =>
    (err as { message?: string } | null)?.message ?? String(err);

  function apply(next: AutoBackupStatus) {
    status = next;
    enabled = next.enabled;
    folder = next.folder;
    keep = next.keep;
    frequency = next.schedule.frequency;
    everyHours = next.schedule.everyHours;
    time = `${String(next.schedule.hour).padStart(2, '0')}:${String(next.schedule.minute).padStart(2, '0')}`;
    weekday = next.schedule.weekday;
  }

  // Loads once Pro is known; the Community app has no such command.
  let loaded = false;
  $effect(() => {
    if (loaded || pro.isCommunityEdition || !pro.isPro) return;
    loaded = true;
    void getAutoBackup().then(apply).catch((err) => (error = message(err)));
  });

  // The scheduler runs in the background, so the "last backup" line refreshes on its own.
  onMount(() => {
    const timer = setInterval(async () => {
      if (!status) return;
      try {
        const next = await getAutoBackup();
        status = next;
      } catch {
        // Keeps the last known state; saving or running reports errors.
      }
    }, 60_000);
    return () => clearInterval(timer);
  });

  async function chooseFolder() {
    const picked = await open({ directory: true, multiple: false });
    if (typeof picked === 'string') folder = picked;
  }

  async function save(e: Event) {
    e.preventDefault();
    error = '';
    busy = true;
    const [hour, minute] = time.split(':').map(Number);
    try {
      apply(
        await saveAutoBackup(
          { enabled, folder, keep, schedule: { frequency, everyHours, hour, minute, weekday }, passphrase: passphrase || null },
          masterPassword || null
        )
      );
      passphrase = '';
      masterPassword = '';
      showToast(t('settings.autoBackup.saved'), 'success');
    } catch (err) {
      error = message(err);
    } finally {
      busy = false;
    }
  }

  async function runNow() {
    error = '';
    busy = true;
    try {
      apply(await runAutoBackup());
      showToast(t('settings.autoBackup.done'), 'success');
    } catch (err) {
      error = message(err);
    } finally {
      busy = false;
    }
  }
</script>

<div class="space-y-4">
  <h3 class="text-base font-semibold text-neutral-900 dark:text-white">{t('settings.autoBackup.title')}</h3>
  <p class="text-xs {MUTED}">{t('settings.autoBackup.body')}</p>

  <ProGate title={t('settings.autoBackup.title')} description={t('settings.autoBackup.proDesc')}>
    <form onsubmit={save} class="max-w-md space-y-4 pt-2">
      <label class="flex items-center gap-2 text-sm text-neutral-900 dark:text-white">
        <input type="checkbox" bind:checked={enabled} class="h-4 w-4" />
        {t('settings.autoBackup.enable')}
      </label>

      {#if enabled}
        <div>
          <span class={LABEL}>{t('settings.autoBackup.folder')}</span>
          <div class="flex gap-2">
            <input readonly value={folder} placeholder={t('settings.autoBackup.noFolder')} aria-label={t('settings.autoBackup.folder')} class={FIELD} />
            <Button type="button" variant="secondary" size="md" onclick={chooseFolder}>{t('settings.autoBackup.choose')}</Button>
          </div>
        </div>

        <div class="grid grid-cols-2 gap-3">
          <label>
            <span class={LABEL}>{t('settings.autoBackup.frequency')}</span>
            <select bind:value={frequency} class={FIELD}>
              <option value="hourly">{t('settings.autoBackup.hourly')}</option>
              <option value="daily">{t('settings.autoBackup.daily')}</option>
              <option value="weekly">{t('settings.autoBackup.weekly')}</option>
            </select>
          </label>
          {#if frequency === 'hourly'}
            <label>
              <span class={LABEL}>{t('settings.autoBackup.everyHours')}</span>
              <input type="number" min="1" max="168" required bind:value={everyHours} class={FIELD} />
            </label>
          {:else}
            <label>
              <span class={LABEL}>{t('settings.autoBackup.time')}</span>
              <input type="time" required bind:value={time} class={FIELD} />
            </label>
          {/if}
          {#if frequency === 'weekly'}
            <label>
              <span class={LABEL}>{t('settings.autoBackup.weekday')}</span>
              <select bind:value={weekday} class={FIELD}>
                {#each [1, 2, 3, 4, 5, 6, 7] as day (day)}
                  <option value={day}>{weekdayName(day)}</option>
                {/each}
              </select>
            </label>
          {/if}
          <label>
            <span class={LABEL}>{t('settings.autoBackup.keep')}</span>
            <input type="number" min="1" max="100" required bind:value={keep} class={FIELD} />
          </label>
        </div>

        <Input
          id="auto-backup-pass"
          type="password"
          label={status?.hasPassphrase ? t('settings.autoBackup.newPassphrase') : t('settings.autoBackup.passphrase')}
          required={!status?.hasPassphrase}
          bind:value={passphrase}
        />
        <Input id="auto-backup-master" type="password" label={t('settings.autoBackup.master')} required bind:value={masterPassword} />
        <p class="text-xs {MUTED}">{t('settings.autoBackup.note')}</p>
      {/if}

      {#if error}
        <p class="text-xs text-red-600 dark:text-red-500" role="alert">{error}</p>
      {/if}
      {#if status?.lastError}
        <p class="text-xs text-red-600 dark:text-red-500" role="status">{t('settings.autoBackup.failed', { error: status.lastError })}</p>
      {/if}
      <p class="text-xs {MUTED}">
        {status?.lastSuccess
          ? t('settings.autoBackup.last', { date: new Date(status.lastSuccess * 1000).toLocaleString(intlLocale()) })
          : t('settings.autoBackup.never')}
      </p>

      <div class="flex gap-2">
        <Button type="submit" variant="primary" size="md" disabled={busy}>{t('settings.autoBackup.save')}</Button>
        {#if status?.hasPassphrase}
          <Button type="button" variant="secondary" size="md" disabled={busy} onclick={runNow}>{t('settings.autoBackup.now')}</Button>
        {/if}
      </div>
    </form>
  </ProGate>
</div>
