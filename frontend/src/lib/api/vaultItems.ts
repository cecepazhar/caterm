// JS <-> Rust binding for the Vault menu. Mirrors `caterm_core::vault_items` — see
// crates/caterm-core/src/vault_items.rs for the source of truth.
import { invoke } from '@tauri-apps/api/core';
import { copyText } from '$lib/utils/clipboard';

export type VaultItemKind = 'login' | 'api_key' | 'server' | 'note';
export type VaultFieldKind = 'text' | 'secret' | 'url' | 'date';

export interface VaultItemSummary {
  id: string;
  kind: VaultItemKind;
  title: string;
  username: string;
  url: string;
  groupId: string | null;
  tags: string[];
  fieldNames: string[];
  favorite: boolean;
  reprompt: boolean;
  /** YYYY-MM-DD */
  expiresOn: string | null;
  createdAt: number;
  updatedAt: number;
}

export interface VaultField {
  id: string;
  name: string;
  kind: VaultFieldKind;
  /** null for a secret field: read it with revealVaultSecret. */
  value: string | null;
}

export interface VaultItemDetail extends VaultItemSummary {
  hasPassword: boolean;
  notes: string;
  fields: VaultField[];
  /** Unix seconds at which each earlier password was replaced, newest first. */
  history: number[];
}

export interface VaultItemInput {
  id?: string;
  kind: VaultItemKind;
  title: string;
  username: string;
  url: string;
  groupId: string | null;
  tags: string[];
  favorite: boolean;
  reprompt: boolean;
  expiresOn: string | null;
  /** null keeps the stored password. */
  password: string | null;
  notes: string;
  /** A null value keeps the stored one. */
  fields: { id?: string; name: string; kind: VaultFieldKind; value: string | null }[];
}

/** `vaultReprompt` scope that allows exporting a backup. */
export const BACKUP_SCOPE = 'backup';
const CLEAR_AFTER_MS = 30_000;

export const listVaultItems = () => invoke<VaultItemSummary[]>('list_vault_items');
export const getVaultItem = (id: string) => invoke<VaultItemDetail>('get_vault_item', { id });
export const saveVaultItem = (input: VaultItemInput) =>
  invoke<VaultItemDetail>('save_vault_item', { input });
export const deleteVaultItem = (id: string) => invoke<void>('delete_vault_item', { id });

/** `slot`: `password`, `history:<index>`, or the id of a custom field. */
export const revealVaultSecret = (id: string, slot: string) =>
  invoke<string>('reveal_vault_secret', { id, slot });

/** Confirms the master password for one item id, or for BACKUP_SCOPE. */
export const vaultReprompt = (scope: string, password: string) =>
  invoke<void>('vault_reprompt', { scope, password });

/** The backend wants the master password again before it does this. */
export function needsReprompt(err: unknown): boolean {
  return (err as { code?: string } | null)?.code === 'CAT-VAULT-001';
}

/** Copies a secret; it leaves the clipboard after 30 seconds. Resolves to whether it worked. */
export async function copyVaultSecret(id: string, slot: string): Promise<boolean> {
  // On Windows and macOS the backend copies and clears by itself, and returns null.
  const secret = await invoke<string | null>('copy_vault_secret', { id, slot });
  if (secret === null) return true;
  const copied = await copyText(secret);
  if (copied) setTimeout(() => void clearCopied(secret), CLEAR_AFTER_MS);
  return copied;
}

async function clearCopied(secret: string) {
  try {
    // Leave the clipboard alone when it is known to hold something else by now.
    if ((await navigator.clipboard.readText()) !== secret) return;
  } catch {
    // Reading is not allowed here: clearing is the safer choice.
  }
  try {
    await navigator.clipboard.writeText('');
  } catch {
    // The window is not focused; nothing more can be done from the WebView.
  }
}
