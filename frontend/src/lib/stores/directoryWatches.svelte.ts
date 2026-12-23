// Live watchers of Directory Sync. Polls while one is active, also when the modal is closed, so a
// failed background upload is announced instead of going unnoticed.
import { listWatches, type WatchInfo } from '$lib/api/sync';
import { t } from '$lib/i18n/index.svelte';
import { showToast } from '$lib/stores/uiNotifications.svelte';

const POLL_MS = 3000;

let watches = $state<WatchInfo[]>([]);
let announced = new Set<string>();
let timer: ReturnType<typeof setTimeout> | undefined;

export function getWatches(): WatchInfo[] {
  return watches;
}

export async function refreshWatches(): Promise<void> {
  clearTimeout(timer);
  try {
    watches = await listWatches();
    announceNewFailures();
  } catch (e) {
    console.error('Failed to list watches:', e);
  }
  clearTimeout(timer);
  if (watches.some((w) => w.is_active)) {
    timer = setTimeout(() => void refreshWatches(), POLL_MS);
  }
}

/** One toast per batch; a file is announced again only after it uploaded in between. */
function announceNewFailures() {
  const failing = watches.flatMap((w) => w.failures.map((f) => ({ key: `${w.id}|${f.path}`, ...f })));
  const fresh = failing.filter((f) => !announced.has(f.key));
  announced = new Set(failing.map((f) => f.key));
  if (fresh.length === 1) {
    showToast(t('dirSync.watchUploadFailed', { path: fresh[0].path, error: fresh[0].error }), 'error');
  } else if (fresh.length > 1) {
    showToast(t('dirSync.watchUploadsFailed', { count: fresh.length }), 'error');
  }
}
