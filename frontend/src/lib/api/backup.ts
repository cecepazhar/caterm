import { invoke } from '@tauri-apps/api/core';

export function exportEncryptedBackup(passphrase: string): Promise<string> {
  return invoke('export_encrypted_backup', { passphrase });
}

export function importEncryptedBackup(encryptedB64: string, passphrase: string): Promise<number> {
  return invoke('import_encrypted_backup', { encryptedB64, passphrase });
}

// ---- Automatic backup (CATerm Pro) -----------------------------------------------------------

export type BackupFrequency = 'hourly' | 'daily' | 'weekly';

export interface BackupSchedule {
  frequency: BackupFrequency;
  everyHours: number;
  /** Local time, for daily and weekly. */
  hour: number;
  minute: number;
  /** 1 = Monday .. 7 = Sunday. */
  weekday: number;
}

export interface AutoBackupStatus {
  enabled: boolean;
  folder: string;
  keep: number;
  schedule: BackupSchedule;
  hasPassphrase: boolean;
  lastSuccess: number | null;
  lastError: string | null;
}

export interface AutoBackupInput {
  enabled: boolean;
  folder: string;
  keep: number;
  schedule: BackupSchedule;
  /** null keeps the stored one. */
  passphrase: string | null;
}

export function getAutoBackup(): Promise<AutoBackupStatus> {
  return invoke('plugin:caterm-pro|get_auto_backup');
}

/** Turning it on or changing it needs the master password. */
export function saveAutoBackup(input: AutoBackupInput, masterPassword: string | null): Promise<AutoBackupStatus> {
  return invoke('plugin:caterm-pro|save_auto_backup', { input, masterPassword });
}

export function runAutoBackup(): Promise<AutoBackupStatus> {
  return invoke('plugin:caterm-pro|run_auto_backup');
}
