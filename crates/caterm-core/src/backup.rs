//! Encrypted JSON Vault Backup & Restore (`T2-EXIM-01`).
//! Exports all hosts, groups, snippets, and keys as an encrypted JSON archive.
//! Imports and merges encrypted backup archives with integrity validation.

use crate::ai::{self, AiSettings};
use crate::audit::{self, CommandLog};
use crate::error::{CatermError, VaultError};
use crate::groups::{self, GroupInput, GroupRecord};
use crate::investigations::{self, InvestigationInput, InvestigationRecord};
use crate::keys::{self, KeyBackupRecord, KeyRecord};
use crate::scheduler::store as scheduler_store;
use crate::scheduler::task::{ScheduledTaskRecord, TaskInput};
use crate::snippets::{self, SnippetInput, SnippetRecord};
use crate::store::{self, HostInput, HostRecord};
use crate::teams::{self, TeamInput, TeamRecord};
use crate::totp_store::{self, TotpBackupRecord, TotpEntryInput};
use crate::tunnels::{self, TunnelRecord};
use crate::vault_items::{self, VaultItemBackup};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HostBackupSecretRecord {
    pub host: HostRecord,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secret: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VaultBackupPayload {
    pub version: String,
    pub timestamp: u64,
    #[serde(default)]
    pub hosts: Vec<HostRecord>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hosts_with_secrets: Vec<HostBackupSecretRecord>,
    #[serde(default)]
    pub groups: Vec<GroupRecord>,
    #[serde(default)]
    pub teams: Vec<TeamRecord>,
    #[serde(default)]
    pub snippets: Vec<SnippetRecord>,
    #[serde(default)]
    pub keys: Vec<KeyRecord>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keys_with_private: Vec<KeyBackupRecord>,
    #[serde(default)]
    pub tunnels: Vec<TunnelRecord>,
    #[serde(default)]
    pub tasks: Vec<ScheduledTaskRecord>,
    #[serde(default)]
    pub investigations: Vec<InvestigationRecord>,
    #[serde(default)]
    pub totp: Vec<TotpBackupRecord>,
    #[serde(default)]
    pub vault_items: Vec<VaultItemBackup>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub command_logs: Vec<CommandLog>,
    #[serde(default)]
    pub ai_settings: Option<AiSettings>,
}

pub fn build_backup_payload() -> Result<VaultBackupPayload, CatermError> {
    build_backup_payload_with_secrets(crate::pro::is_pro())
}

/// Reads the whole vault into a payload. Fails when any table cannot be read or any included
/// secret cannot be decrypted: a backup with silent gaps is only discovered when it is needed.
pub fn build_backup_payload_with_secrets(
    include_secrets: bool,
) -> Result<VaultBackupPayload, CatermError> {
    let mut unreadable: Vec<String> = Vec::new();

    let hosts = store::list_hosts()?;
    let hosts_with_secrets: Vec<HostBackupSecretRecord> = if include_secrets {
        store::list_hosts_with_secrets()?
            .into_iter()
            .map(|(host, secret)| HostBackupSecretRecord { host, secret })
            .collect()
    } else {
        Vec::new()
    };
    for item in &hosts_with_secrets {
        if item.host.has_secret && item.secret.is_none() {
            unreadable.push(format!("host '{}'", item.host.label));
        }
    }

    let groups = groups::list_groups()?;
    let teams = teams::list_teams()?;
    let snippets = snippets::list_snippets()?;
    let keys = keys::list_keys()?;
    let mut keys_with_private = if include_secrets {
        keys::list_keys_for_backup()?
    } else {
        Vec::new()
    };
    for key in &mut keys_with_private {
        match key.private_key.as_deref() {
            None => unreadable.push(format!("SSH key '{}'", key.name)),
            // Public-only entry: there is no private key to back up.
            Some("") => key.private_key = None,
            Some(_) => {}
        }
    }

    let tunnels = tunnels::list_tunnels()?;
    let tasks = scheduler_store::list_tasks()?;
    let investigations = investigations::list_investigations()?;
    let totp = totp_store::list_totp_for_backup()?;
    for entry in &totp {
        if entry.secret.is_empty() {
            unreadable.push(format!("2FA '{}'", entry.label));
        }
    }
    let vault_items = vault_items::list_for_backup()?;
    for entry in &vault_items {
        if entry.payload.is_none() {
            unreadable.push(format!("Vault '{}'", entry.item.title));
        }
    }
    let command_logs = if include_secrets {
        audit::get_logs(None, None, Some(1000))?
    } else {
        Vec::new()
    };
    let ai_settings = ai::get_ai_settings()?;
    // get_ai_settings hands back the stored ciphertext when it cannot decrypt it.
    if crate::secret::is_encrypted(&ai_settings.api_key) {
        unreadable.push("AI API key".to_string());
    }

    if !unreadable.is_empty() {
        return Err(CatermError::Vault(VaultError::Generic(format!(
            "Backup not created: these secrets cannot be decrypted: {}. Enter them again or delete them, then retry.",
            unreadable.join(", ")
        ))));
    }

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    Ok(VaultBackupPayload {
        version: "2.1.18".to_string(),
        timestamp: now,
        hosts,
        hosts_with_secrets,
        groups,
        teams,
        snippets,
        keys,
        keys_with_private,
        tunnels,
        tasks,
        investigations,
        totp,
        vault_items,
        command_logs,
        ai_settings: Some(ai_settings),
    })
}

/// What a restore did: how many records were written, and which ones were not and why.
#[derive(Debug, Default)]
struct RestoreReport {
    imported: usize,
    failures: Vec<String>,
}

impl RestoreReport {
    fn record<T>(&mut self, item: String, result: Result<T, CatermError>) {
        match result {
            Ok(_) => self.imported += 1,
            Err(e) => self.failures.push(format!("{item} ({e})")),
        }
    }

    fn into_result(self) -> Result<usize, CatermError> {
        const SHOWN: usize = 5;
        if self.failures.is_empty() {
            return Ok(self.imported);
        }
        let more = match self.failures.len().saturating_sub(SHOWN) {
            0 => String::new(),
            n => format!("; +{n} more"),
        };
        let shown: Vec<&str> = self
            .failures
            .iter()
            .take(SHOWN)
            .map(String::as_str)
            .collect();
        Err(CatermError::Vault(VaultError::Generic(format!(
            "Restore incomplete: {} items restored, {} failed: {}{more}",
            self.imported,
            self.failures.len(),
            shown.join("; ")
        ))))
    }
}

/// Merges a backup into the vault. A secret the backup does not carry never replaces one the
/// vault already has. One bad record does not stop the rest, but any failure makes the whole
/// restore return an error that names what was not restored.
pub fn apply_backup_payload(payload: VaultBackupPayload) -> Result<usize, CatermError> {
    restore_payload(payload).into_result()
}

fn restore_payload(payload: VaultBackupPayload) -> RestoreReport {
    let mut report = RestoreReport::default();

    let hosts: Vec<(HostRecord, Option<String>)> = if payload.hosts_with_secrets.is_empty() {
        payload.hosts.into_iter().map(|host| (host, None)).collect()
    } else {
        payload
            .hosts_with_secrets
            .into_iter()
            .map(|item| (item.host, item.secret))
            .collect()
    };
    for (host, secret) in hosts {
        let item = format!("host '{}'", host.label);
        let result = store::save_host(HostInput {
            id: Some(host.id),
            label: host.label,
            address: host.address,
            port: host.port,
            username: host.username,
            auth_method: host.auth_method,
            tags: host.tags,
            os: host.os,
            protocol: Some(host.protocol),
            options: Some(host.options),
            // `Some("")` would clear the stored password; `None` keeps it.
            secret: secret.filter(|s| !s.is_empty()),
        });
        report.record(item, result);
    }

    for group in payload.groups {
        let item = format!("group '{}'", group.name);
        let result = groups::save_group(GroupInput {
            id: Some(group.id),
            name: group.name,
            color: group.color,
            host_ids: group.host_ids,
            categories: Some(group.categories),
        });
        report.record(item, result);
    }

    for team in payload.teams {
        let item = format!("team '{}'", team.name);
        let result = teams::save_team(TeamInput {
            id: Some(team.id),
            name: team.name,
            color: team.color,
            avatar: team.avatar,
            members: team.members,
            host_ids: team.host_ids,
            group_ids: team.group_ids,
        });
        report.record(item, result);
    }

    for snippet in payload.snippets {
        let item = format!("snippet '{}'", snippet.label);
        let result = snippets::save_snippet(SnippetInput {
            id: Some(snippet.id),
            label: snippet.label,
            description: snippet.description,
            command: snippet.command,
            tags: snippet.tags,
        });
        report.record(item, result);
    }

    let keys: Vec<KeyBackupRecord> = if payload.keys_with_private.is_empty() {
        payload
            .keys
            .into_iter()
            .map(|key| KeyBackupRecord {
                id: key.id,
                name: key.name,
                algorithm: key.algorithm,
                fingerprint: key.fingerprint,
                public_key: key.public_key,
                created_at: key.created_at,
                private_key: None,
            })
            .collect()
    } else {
        payload.keys_with_private
    };
    for key in keys {
        let result = keys::restore_key_with_private(
            &key.id,
            &key.name,
            &key.algorithm,
            &key.fingerprint,
            &key.public_key,
            key.private_key.as_deref().unwrap_or_default(),
            &key.created_at,
        );
        report.record(format!("SSH key '{}'", key.name), result);
    }

    for log in payload.command_logs {
        report.record(format!("log {}", log.id), audit::restore_log(&log));
    }

    for tunnel in payload.tunnels {
        report.record(
            format!("tunnel {}:{}", tunnel.bind_addr, tunnel.bind_port),
            tunnels::save_tunnel_record(&tunnel),
        );
    }

    for task in payload.tasks {
        let item = format!("task '{}'", task.name);
        let result = scheduler_store::save_task(TaskInput {
            id: Some(task.id),
            name: task.name,
            description: task.description,
            task_type: task.task_type,
            host_id: task.host_id,
            schedule_expr: task.schedule_expr,
            is_enabled: task.is_enabled,
            command_script: task.command_script,
            timeout_seconds: task.timeout_seconds,
            remote_src_path: task.remote_src_path,
            local_dest_dir: task.local_dest_dir,
            remote_pre_cmd: task.remote_pre_cmd,
            remote_post_cmd: task.remote_post_cmd,
            retention_count: task.retention_count,
            notify_on_success: task.notify_on_success,
            notify_on_failure: task.notify_on_failure,
        });
        report.record(item, result);
    }

    for inv in payload.investigations {
        let item = format!("investigation '{}'", inv.title);
        let result = investigations::save_investigation(InvestigationInput {
            id: Some(inv.id),
            title: inv.title,
            host_id: inv.host_id,
            status: inv.status,
            notes: inv.notes,
            evidence: inv.evidence,
        });
        report.record(item, result);
    }

    for entry in payload.totp {
        let item = format!("2FA '{}'", entry.label);
        // An empty secret keeps the stored one (see save_totp_entry).
        let result = totp_store::save_totp_entry(TotpEntryInput {
            id: Some(entry.id),
            label: entry.label,
            issuer: entry.issuer,
            secret: Some(entry.secret),
        });
        report.record(item, result);
    }

    for entry in payload.vault_items {
        let item = format!("Vault '{}'", entry.item.title);
        report.record(item, vault_items::restore_item(entry));
    }

    if let Some(settings) = payload.ai_settings
        && let Err(e) = restore_ai_settings(settings)
    {
        report.failures.push(format!("AI settings ({e})"));
    }

    report
}

/// Settings without an API key never replace settings that have one. The endpoint is left alone
/// too, so a stored key is never pointed at a server it was not entered for.
fn restore_ai_settings(mut settings: AiSettings) -> Result<(), CatermError> {
    // Older versions exported the ciphertext when they could not decrypt the key.
    if crate::secret::is_encrypted(&settings.api_key) {
        settings.api_key = String::new();
    }
    if settings.api_key.is_empty() {
        // The defaults are what a vault that never configured AI exports.
        if settings == AiSettings::default() || !ai::get_ai_settings()?.api_key.is_empty() {
            return Ok(());
        }
    }
    ai::save_ai_settings(settings).map(drop)
}

pub fn export_encrypted_backup(passphrase: &str) -> Result<String, CatermError> {
    if passphrase.len() < crate::vault::MIN_PASSWORD_LEN {
        return Err(CatermError::Vault(VaultError::Generic(format!(
            "Backup passphrase must be at least {} characters",
            crate::vault::MIN_PASSWORD_LEN
        ))));
    }
    vault_items::require_export_allowed()?;

    let payload = build_backup_payload()?;

    let json_bytes = serde_json::to_vec(&payload)
        .map_err(|e| CatermError::Vault(VaultError::Generic(e.to_string())))?;

    // Encrypt with passphrase derived key using Argon2id + AES-256-GCM
    let mut derived_key = [0u8; 32];
    let params = argon2::Params::new(64 * 1024, 3, 4, Some(32))
        .map_err(|e| CatermError::Vault(VaultError::Generic(e.to_string())))?;
    let argon2 = argon2::Argon2::new(argon2::Algorithm::Argon2id, argon2::Version::V0x13, params);
    let salt = b"caterm.vault.backup.salt.2026";
    argon2
        .hash_password_into(passphrase.as_bytes(), salt, &mut derived_key)
        .map_err(|e| CatermError::Vault(VaultError::Generic(e.to_string())))?;

    let encrypted_b64 = crate::secret::encrypt_bytes(&derived_key, &json_bytes)?;
    Ok(encrypted_b64)
}

pub fn export_encrypted_backup_with_dek(dek: &[u8; 32]) -> Result<String, CatermError> {
    let payload = build_backup_payload()?;

    let json_bytes = serde_json::to_vec(&payload)
        .map_err(|e| CatermError::Vault(VaultError::Generic(e.to_string())))?;

    crate::secret::encrypt_bytes(dek, &json_bytes)
}

/// An error means either "could not decrypt" or "some records were not restored" (see
/// [`apply_backup_payload`]); a caller must not answer it by overwriting the source blob.
pub fn import_encrypted_backup_with_dek(
    encrypted_b64: &str,
    dek: &[u8; 32],
) -> Result<usize, CatermError> {
    let decrypted_bytes = crate::secret::decrypt_bytes(dek, encrypted_b64)?;
    let payload: VaultBackupPayload = serde_json::from_slice(&decrypted_bytes).map_err(|e| {
        CatermError::Vault(VaultError::Generic(format!("Corrupt backup file: {}", e)))
    })?;

    apply_backup_payload(payload)
}

pub fn import_encrypted_backup(
    encrypted_b64: &str,
    passphrase: &str,
) -> Result<usize, CatermError> {
    let mut derived_key = [0u8; 32];
    let params = argon2::Params::new(64 * 1024, 3, 4, Some(32))
        .map_err(|e| CatermError::Vault(VaultError::Generic(e.to_string())))?;
    let argon2 = argon2::Argon2::new(argon2::Algorithm::Argon2id, argon2::Version::V0x13, params);
    let salt = b"caterm.vault.backup.salt.2026";
    argon2
        .hash_password_into(passphrase.as_bytes(), salt, &mut derived_key)
        .map_err(|e| CatermError::Vault(VaultError::Generic(e.to_string())))?;

    let decrypted_bytes = crate::secret::decrypt_bytes(&derived_key, encrypted_b64)?;
    let payload: VaultBackupPayload = serde_json::from_slice(&decrypted_bytes).map_err(|e| {
        CatermError::Vault(VaultError::Generic(format!("Corrupt backup file: {}", e)))
    })?;

    apply_backup_payload(payload)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_backup_roundtrip() {
        // We can test this by mocking the store, but here we can at least test that
        // encryption/decryption works and doesn't leak plaintext.
        let passphrase = "correct-horse-battery";
        let payload = VaultBackupPayload {
            version: "2.0.10".to_string(),
            timestamp: 1234567890,
            hosts: vec![HostRecord {
                id: "h1".into(),
                label: "Test".into(),
                address: "127.0.0.1".into(),
                port: 22,
                username: "root".into(),
                auth_method: crate::store::AuthMethod::Password,
                tags: vec![],
                os: None,
                protocol: crate::store::ConnectionProtocol::Ssh,
                options: Default::default(),
                created_at: 1,
                updated_at: 1,
                has_secret: false,
            }],
            groups: vec![],
            teams: vec![],
            snippets: vec![],
            keys: vec![],
            tunnels: vec![],
            tasks: vec![],
            investigations: vec![],
            totp: vec![],
            vault_items: vec![],
            command_logs: vec![],
            hosts_with_secrets: vec![],
            keys_with_private: vec![],
            ai_settings: None,
        };
        let json_bytes = serde_json::to_vec(&payload).unwrap();

        // Encrypt with passphrase derived key using Argon2id + AES-256-GCM
        let mut derived_key = [0u8; 32];
        let params = argon2::Params::new(64 * 1024, 3, 4, Some(32)).unwrap();
        let argon2 =
            argon2::Argon2::new(argon2::Algorithm::Argon2id, argon2::Version::V0x13, params);
        let salt = b"caterm.vault.backup.salt.2026";
        argon2
            .hash_password_into(passphrase.as_bytes(), salt, &mut derived_key)
            .unwrap();

        let encrypted_b64 = crate::secret::encrypt_bytes(&derived_key, &json_bytes).unwrap();

        // Ensure no plaintext leakage
        assert!(!encrypted_b64.contains("Test"));
        assert!(!encrypted_b64.contains("127.0.0.1"));

        // Decrypt
        let decrypted_bytes = crate::secret::decrypt_bytes(&derived_key, &encrypted_b64).unwrap();
        let decrypted_payload: VaultBackupPayload =
            serde_json::from_slice(&decrypted_bytes).unwrap();

        assert_eq!(decrypted_payload.hosts[0].label, "Test");
    }

    // ---- Restoring a backup without secrets must not destroy the ones in the vault ----------

    const PASSWORD: &str = "test-master-password";
    const TOTP_SECRET: &str = "JBSWY3DPEHPK3PXP";

    fn unlocked_vault(label: &str) -> crate::test_support::IsolatedDataDir {
        let data = crate::test_support::isolated_data_dir(label);
        crate::vault::unlock_vault(PASSWORD).expect("unlock test vault");
        data
    }

    fn add_key(name: &str) -> KeyRecord {
        keys::generate_key(keys::KeyInput {
            name: name.into(),
            algorithm: "Ed25519".into(),
        })
        .expect("generate key")
    }

    fn add_host(secret: &str) -> HostRecord {
        store::save_host(HostInput {
            id: None,
            label: "Test".into(),
            address: "127.0.0.1".into(),
            port: 22,
            username: "root".into(),
            auth_method: store::AuthMethod::Password,
            tags: vec![],
            os: None,
            protocol: None,
            options: None,
            secret: Some(secret.into()),
        })
        .expect("save host")
    }

    fn host_secret(id: &str) -> Option<String> {
        store::load_host_for_connect(id).expect("load host").1
    }

    fn ai_with_key(api_key: &str) -> AiSettings {
        AiSettings {
            provider: "openai".into(),
            base_url: "https://ai.example.test/v1".into(),
            api_key: api_key.into(),
            model: "test-model".into(),
        }
    }

    fn execute_sql(sql: &str) {
        crate::db::open()
            .expect("open db")
            .execute_batch(sql)
            .expect("execute sql");
    }

    #[test]
    fn restore_without_secrets_keeps_private_key_and_host_password() {
        let _data = unlocked_vault("backup_free");
        let key = add_key("deploy");
        let private = keys::get_private_key(&key.id).expect("private key");
        let host = add_host("host-password");

        let payload = build_backup_payload_with_secrets(false).expect("build");
        assert!(payload.keys_with_private.is_empty());
        apply_backup_payload(payload).expect("restore");

        assert_eq!(keys::get_private_key(&key.id).expect("key"), private);
        assert_eq!(host_secret(&host.id).as_deref(), Some("host-password"));
    }

    #[test]
    fn restore_of_empty_secret_records_keeps_stored_secrets() {
        let _data = unlocked_vault("backup_empty_records");
        let key = add_key("deploy");
        let private = keys::get_private_key(&key.id).expect("private key");
        let host = add_host("host-password");

        for empty in [None, Some(String::new())] {
            let mut payload = build_backup_payload_with_secrets(true).expect("build");
            payload.keys_with_private[0].private_key = empty.clone();
            payload.hosts_with_secrets[0].secret = empty;
            apply_backup_payload(payload).expect("restore");

            assert_eq!(keys::get_private_key(&key.id).expect("key"), private);
            assert_eq!(host_secret(&host.id).as_deref(), Some("host-password"));
        }
    }

    #[test]
    fn restore_without_api_key_keeps_configured_ai_settings() {
        let _data = unlocked_vault("backup_ai");
        let mine = ai_with_key("test-api-key");
        ai::save_ai_settings(mine.clone()).expect("save ai");

        // What a vault that never configured AI exports, another endpoint without a key, and
        // the ciphertext old versions exported when they could not decrypt the key.
        let elsewhere = AiSettings {
            base_url: "https://other.example.test/v1".into(),
            ..ai_with_key("")
        };
        for incoming in [AiSettings::default(), elsewhere, ai_with_key("gcm1:AAAA")] {
            let mut payload = build_backup_payload_with_secrets(false).expect("build");
            payload.ai_settings = Some(incoming);
            apply_backup_payload(payload).expect("restore");
            assert_eq!(ai::get_ai_settings().expect("ai"), mine);
        }
    }

    #[test]
    fn restore_with_empty_totp_secret_keeps_the_stored_one() {
        let _data = unlocked_vault("backup_totp");
        totp_store::save_totp_entry(TotpEntryInput {
            id: None,
            label: "GitHub".into(),
            issuer: None,
            secret: Some(TOTP_SECRET.into()),
        })
        .expect("save totp");

        let mut payload = build_backup_payload_with_secrets(false).expect("build");
        payload.totp[0].secret = String::new();
        apply_backup_payload(payload).expect("restore");

        let stored = totp_store::list_totp_for_backup().expect("list");
        assert_eq!(stored[0].secret, TOTP_SECRET);
    }

    #[test]
    fn restore_with_secrets_brings_them_back() {
        let _data = unlocked_vault("backup_full");
        let key = add_key("deploy");
        let private = keys::get_private_key(&key.id).expect("private key");
        let host = add_host("host-password");
        ai::save_ai_settings(ai_with_key("test-api-key")).expect("save ai");
        let payload = build_backup_payload_with_secrets(true).expect("build");

        // Also the repair path for a private key wiped by an older version.
        keys::delete_key(&key.id).expect("delete key");
        keys::restore_key_with_private(
            &key.id,
            &key.name,
            &key.algorithm,
            &key.fingerprint,
            &key.public_key,
            "",
            &key.created_at,
        )
        .expect("public-only key");
        store::delete_host(&host.id).expect("delete host");
        execute_sql("DELETE FROM ai_settings;");

        apply_backup_payload(payload).expect("restore");
        assert_eq!(keys::get_private_key(&key.id).expect("key"), private);
        assert_eq!(host_secret(&host.id).as_deref(), Some("host-password"));
        assert_eq!(
            ai::get_ai_settings().expect("ai"),
            ai_with_key("test-api-key")
        );
    }

    // ---- A backup or restore that lost something must not look successful -------------------

    #[test]
    fn export_fails_when_a_table_cannot_be_read() {
        let _data = unlocked_vault("backup_unreadable");
        add_host("host-password");
        execute_sql("UPDATE hosts SET tags = 'not json';");
        assert!(build_backup_payload_with_secrets(false).is_err());
    }

    #[test]
    fn export_names_every_secret_it_cannot_decrypt() {
        let _data = unlocked_vault("backup_undecryptable");
        add_key("deploy");
        add_host("host-password");
        totp_store::save_totp_entry(TotpEntryInput {
            id: None,
            label: "GitHub".into(),
            issuer: None,
            secret: Some(TOTP_SECRET.into()),
        })
        .expect("save totp");
        ai::save_ai_settings(ai_with_key("test-api-key")).expect("save ai");
        execute_sql(
            "UPDATE hosts SET secret_enc = 'gcm1:AAAA';
             UPDATE ssh_keys SET secret_enc = 'gcm1:AAAA';
             UPDATE totp_entries SET secret_enc = 'gcm1:AAAA';
             UPDATE ai_settings SET api_key = 'gcm1:AAAA';",
        );

        let message = build_backup_payload_with_secrets(true)
            .expect_err("unreadable secrets must stop the export")
            .to_string();
        for name in ["Test", "deploy", "GitHub", "API key"] {
            assert!(message.contains(name), "{name} missing from: {message}");
        }
    }

    #[test]
    fn restore_reports_failed_items_and_still_restores_the_rest() {
        let _data = unlocked_vault("backup_partial");
        let mut payload = build_backup_payload_with_secrets(false).expect("build");
        payload.totp = vec![
            TotpBackupRecord {
                id: "totp-bad".into(),
                label: "Broken".into(),
                issuer: None,
                secret: "0189!".into(),
            },
            TotpBackupRecord {
                id: "totp-good".into(),
                label: "Good".into(),
                issuer: None,
                secret: TOTP_SECRET.into(),
            },
        ];

        let message = apply_backup_payload(payload)
            .expect_err("a lost item must not be counted as restored")
            .to_string();
        assert!(message.contains("Broken"), "{message}");
        assert!(!message.contains("0189!"), "{message}");
        let stored = totp_store::list_totp_for_backup().expect("list");
        assert_eq!(stored.len(), 1);
        assert_eq!(stored[0].id, "totp-good");
    }
}
