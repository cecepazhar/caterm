// CATerm Pro state for the UI: what this device is entitled to by its serial number. The
// entitlement comes from the signed token checked offline by the backend, so being offline
// never downgrades a paying user while the token lasts (GCC issues 30-day tokens).
//
// Serial-only v2.1.50: no account sign-in, Cloud Sync, Team or trial (HOLD(serial-v1)), and
// no periodic timer. The backend is asked when the vault opens and, at most once an hour, when
// the window becomes active again; it contacts the licence server only in the token's last 7
// days, so a normal launch sends nothing.
import {
  proStatus,
  proServerAvailable,
  proSync,
  proErrorCode,
  type ProStatus,
  type SyncOutcome
} from '$lib/api/pro';
import { appEdition, type AppEdition } from '$lib/api/edition';
import { setProfilePlan } from '$lib/stores/profile.svelte';

let status = $state<ProStatus | null>(null);
let edition = $state<AppEdition | null>(null);
let serverAvailable = $state<boolean | null>(null);
let syncing = $state(false);

export function getPro() {
  return {
    get status() {
      return status;
    },
    /** A valid serial token for this device. */
    get isPro() {
      // GCC License v2: only the backend's verdict on the Ed25519-signed token counts. Licence
      // JSON, sign-in state and localStorage are editable on this machine and never grant Pro.
      return status?.entitlement?.state === 'valid';
    },
    /**
     * This is the Community app: Pro features are not in the binary, so a serial cannot unlock
     * them here. False until the backend answered (and in the browser preview).
     */
    get isCommunityEdition() {
      return edition === 'community';
    },
    /** HOLD(serial-v1): access through someone else's team. Always false for serials. */
    get isTeamMember() {
      const ent = status?.entitlement;
      return ent?.state === 'valid' && ent.tier === 'team';
    },
    /**
     * A serial is stored on this device but its token ran out (offline for longer than the token
     * lifetime) or must be re-checked: going online and reopening CATerm renews it.
     */
    get needsRenewal() {
      const state = status?.entitlement?.state;
      return Boolean(status?.licenseKeyMasked) && (state === 'expired' || state === 'revalidationRequired');
    },
    /** null while unknown (not checked yet / browser preview). Only held UI reads it. */
    get serverAvailable() {
      return serverAvailable;
    },
    get syncing() {
      return syncing;
    }
  };
}

/** Asks once which edition is running; the answer cannot change while the app is open. */
async function loadEdition(): Promise<void> {
  if (edition) return;
  try {
    edition = await appEdition();
  } catch {
    // Browser preview: stays null, which shows the same gate as the Pro edition.
  }
}

export async function refreshProStatus(): Promise<void> {
  // The lock screen calls this first, so the edition is known before any ProGate is shown.
  void loadEdition();
  try {
    status = await proStatus();
    setProfilePlan(status?.entitlement?.state === 'valid' ? 'pro' : 'free');
  } catch {
    // Browser preview or vault locked mid-call: keep last in-memory status.
    // The backend pro_status() already falls back to pro_cache.json when the vault is
    // locked, so a successful read there persists the valid entitlement; only a
    // truly failed invoke leaves `status` as-is (possibly null).
  }
}

/** HOLD(serial-v1): asks the account server's /health. Not called by active screens. */
export async function checkProServer(): Promise<boolean> {
  try {
    serverAvailable = await proServerAvailable();
  } catch {
    serverAvailable = false;
  }
  return serverAvailable;
}

/** Renews the serial token if it is due. Throws on failure so callers can show why. */
export async function syncPro(): Promise<SyncOutcome | null> {
  if (syncing) return null;
  syncing = true;
  try {
    const outcome = await proSync();
    status = outcome.status;
    setProfilePlan(status?.entitlement?.state === 'valid' ? 'pro' : 'free');
    return outcome;
  } catch (err) {
    if (proErrorCode(err) === 'SESSION_EXPIRED') await refreshProStatus();
    throw err;
  } finally {
    syncing = false;
  }
}

export function setProStatus(next: ProStatus): void {
  status = next;
}

/** An app left open for weeks must still renew, but switching windows must not add up. */
const ACTIVE_CHECK_INTERVAL_MS = 60 * 60 * 1000;
let lastCheckAt = 0;

/**
 * Called once the vault is open. Asks the backend once: it renews the serial token only in the
 * token's last 7 days (or when it ran out), and drops a sign-in left by builds before 2.1.50.
 */
export async function onVaultUnlocked(): Promise<void> {
  lastCheckAt = Date.now();
  // HOLD(serial-v1): saving a lock-screen sign-in (proCommitPending) and the Cloud Sync of the
  // vault (proSyncVault, at unlock and every 6 hours) are gone with the account sign-in.
  await refreshProStatus();
  if (status?.signedIn || status?.licenseKeyMasked) {
    void syncPro().catch(() => {});
  }
}

/** Window focused or visible again (vault open): same check as at unlock, at most once an hour. */
export async function onWindowActive(): Promise<void> {
  // abs(): a clock set back must not postpone the check.
  if (Math.abs(Date.now() - lastCheckAt) < ACTIVE_CHECK_INTERVAL_MS) return;
  await onVaultUnlocked();
}

/** Vault locked: keep the status only while its signed entitlement is valid. */
export function onVaultLocked(): void {
  const ent = status?.entitlement;
  const cachedValid = ent?.state === 'valid';
  if (!cachedValid) {
    status = null;
  }
}
