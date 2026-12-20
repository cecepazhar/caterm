import { invoke } from '@tauri-apps/api/core';

// Mirrors caterm_core::pro (serialized camelCase). Server contract: GCC internal/catermpro/API.md.

export interface ProAccount {
  id: string;
  email: string;
  name: string;
}

export type LicenseStatus = 'trialing' | 'active' | 'past_due' | 'cancelled' | 'expired';

export interface ProLicense {
  status: LicenseStatus;
  tier: string;
  trialEndsAt: number | null;
  currentPeriodEnd: number | null;
  entitled: boolean;
}

/** What the account may do now: own plan (`tier` "pro") or team membership (`tier` "team"). */
export interface ProAccess {
  entitled: boolean;
  tier: string | null;
  features: string[];
  deviceLimit: number;
}

export interface ProPerson {
  email: string;
  name: string;
}

export interface ProMembership {
  teamId: string;
  owner: ProPerson;
  joinedAt: number;
  /** False while the owner is not subscribed. */
  active: boolean;
}

export interface ProTeamMember {
  accountId: string;
  email: string;
  name: string;
  joinedAt: number;
  activeDevices: number;
}

export interface ProTeamInvite {
  id: string;
  email: string;
  invitedAt: number;
  expiresAt: number;
}

export interface ProOwnedTeam {
  id: string;
  active: boolean;
  members: ProTeamMember[];
  invites: ProTeamInvite[];
}

/** A pending invitation addressed to the signed-in account's email. */
export interface ProInvitation {
  id: string;
  owner: ProPerson;
  invitedAt: number;
  expiresAt: number;
}

export interface ProTeamView {
  owned: ProOwnedTeam | null;
  canInvite: boolean;
  maxMembers: number;
  membership: ProMembership | null;
  invitations: ProInvitation[];
}

export interface ProDevice {
  id: string;
  name: string;
  os: string;
  clientVersion: string;
  firstSeenAt: number;
  lastSeenAt: number;
  current: boolean;
}

export type Entitlement =
  | { state: 'none' }
  | { state: 'valid'; expiresAt: number; tier: string; features: string[] }
  | { state: 'expired' }
  | { state: 'revalidationRequired'; reason: string }
  | { state: 'invalid'; reason: string };

export interface ProStatus {
  signedIn: boolean;
  /** Signed in on the lock screen; saved once the vault unlocks. */
  pending: boolean;
  account: ProAccount | null;
  license: ProLicense | null;
  licenseKeyMasked: string | null;
  entitlement: Entitlement;
  lastSyncAt: number | null;
  /** False in builds without the licence public key (dev builds, forks). */
  keyConfigured: boolean;
}

export interface DeviceLimit {
  limit: number;
  devices: ProDevice[];
}

export interface SyncOutcome {
  status: ProStatus;
  /** Set when this device couldn't be activated: the account's devices, to free a slot. */
  deviceLimit: DeviceLimit | null;
}

export interface AccountDetails {
  account: ProAccount | null;
  license: ProLicense | null;
  access: ProAccess | null;
  membership: ProMembership | null;
  devices: ProDevice[];
}

export const proStatus = () => invoke<ProStatus>('pro_status');
/**
 * Calls the account server's /health. Registered in the backend but unused in v2.1.50: only the
 * held trial button and Team panel read it.
 */
export const proServerAvailable = () => invoke<boolean>('pro_server_available');
/** Renews the serial token; the backend asks the server only in the token's last 7 days. */
export const proSync = () => invoke<SyncOutcome>('pro_sync');
/** "Release this device": frees the serial's device slot on the server, then drops to Free. */
export const proLogout = () => invoke<void>('pro_logout');
export const proActivateLicense = (licenseKey: string) =>
  invoke<ProStatus>('pro_activate_license', { licenseKey });

// HOLD(serial-v1): the account, trial, Cloud Sync, device-list and Team wrappers live in
// `./proHold.ts`. Their Tauri commands are not registered in v2.1.50, so nothing outside the
// held components (ProLoginForm, ProTeamPanel) may import them.

/**
 * The server's stable error code for a failed Pro call (`INVALID_CREDENTIALS`, `NETWORK`, ...),
 * or null for anything else. The backend sends it as the message of a `CAT-PRO-000` error.
 */
export function proErrorCode(err: unknown): string | null {
  if (!err || typeof err !== 'object') return null;
  const record = err as Record<string, unknown>;
  if (record.code !== 'CAT-PRO-000' || typeof record.message !== 'string') return null;
  const code = record.message.replace(/^pro:\s*/, '').split(':')[0].trim();
  return /^[A-Z0-9_]+$/.test(code) ? code : null;
}
