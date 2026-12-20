// HOLD(serial-v1): wrappers for the Tauri commands that v2.1.50 does not register (account
// sign-in, trial, Cloud Sync, device list, Team). Kept so the held components ProLoginForm and
// ProTeamPanel still type-check and can be restored as they are. Calling any of these in
// v2.1.50 fails with "command not found": do not import this file from active code.
import { invoke } from '@tauri-apps/api/core';
import type { AccountDetails, ProAccount, ProTeamView, SyncOutcome } from './pro';

export const proRegister = (email: string, password: string, name: string, locale: string) =>
  invoke<void>('pro_register', { email, password, name, locale });
export const proResendVerification = (email: string) => invoke<void>('pro_resend_verification', { email });
export const proForgotPassword = (email: string, locale: string) => invoke<void>('pro_forgot_password', { email, locale });
export const proLogin = (email: string, password: string) => invoke<ProAccount>('pro_login', { email, password });
export const proCommitPending = () => invoke<boolean>('pro_commit_pending');
export const proSyncVault = () => invoke<boolean>('pro_sync_vault');
export const proStartTrial = () => invoke<SyncOutcome>('pro_start_trial');
export const proAccount = () => invoke<AccountDetails>('pro_account');
export const proRevokeDevice = (deviceId: string) => invoke<void>('pro_revoke_device', { deviceId });

export const proTeam = () => invoke<ProTeamView>('pro_team');
export const proTeamInvite = (email: string, locale: string) => invoke<ProTeamView>('pro_team_invite', { email, locale });
export const proTeamCancelInvite = (inviteId: string) => invoke<ProTeamView>('pro_team_cancel_invite', { inviteId });
export const proTeamRemoveMember = (accountId: string) => invoke<ProTeamView>('pro_team_remove_member', { accountId });
/** Joining or leaving changes this device's entitlement: sync afterwards. */
export const proTeamAccept = (invitationId: string) => invoke<ProTeamView>('pro_team_accept', { invitationId });
export const proTeamDecline = (invitationId: string) => invoke<ProTeamView>('pro_team_decline', { invitationId });
export const proTeamLeave = () => invoke<ProTeamView>('pro_team_leave');
