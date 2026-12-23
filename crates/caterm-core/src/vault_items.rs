//! Vault items: passwords, API keys, server access and secure notes, with custom fields.
//!
//! What the list and search need (title, username, URL, tags, field names) is stored as columns;
//! everything secret goes into one encrypted payload per item. Secret values leave this module
//! only one at a time, through [`reveal_secret`].
//!
//! An item can ask for the master password again (`reprompt`). That is enforced here, not in the
//! UI: until [`reprompt`] succeeds for it, the item cannot be opened, revealed, changed or
//! deleted, and the vault cannot be exported.

use crate::db;
use crate::error::{CatermError, DbError, ValidationError, VaultError};
use crate::record_key;
use parking_lot::Mutex;
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::time::{Duration, Instant};

/// Previous passwords kept per item.
const HISTORY_LIMIT: usize = 5;
/// How long one confirmed master password keeps one item open.
const REPROMPT_TTL: Duration = Duration::from_secs(5 * 60);
/// [`reprompt`] scope that allows exporting the vault.
pub const BACKUP_SCOPE: &str = "backup";

/// The one item (or [`BACKUP_SCOPE`]) the master password was last confirmed for, and when.
static CONFIRMED: Mutex<Option<(String, Instant)>> = Mutex::new(None);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemKind {
    Login,
    ApiKey,
    Server,
    Note,
}

impl ItemKind {
    fn as_str(self) -> &'static str {
        match self {
            Self::Login => "login",
            Self::ApiKey => "api_key",
            Self::Server => "server",
            Self::Note => "note",
        }
    }

    fn parse(value: &str) -> Self {
        match value {
            "api_key" => Self::ApiKey,
            "server" => Self::Server,
            "note" => Self::Note,
            _ => Self::Login,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FieldKind {
    Text,
    Secret,
    Url,
    Date,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredField {
    pub id: String,
    pub name: String,
    pub kind: FieldKind,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OldPassword {
    pub password: String,
    pub replaced_at: i64,
}

/// The encrypted part of an item.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Payload {
    pub password: String,
    pub notes: String,
    pub fields: Vec<StoredField>,
    pub history: Vec<OldPassword>,
}

/// What the list shows. Never contains a secret.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultItemSummary {
    pub id: String,
    pub kind: ItemKind,
    pub title: String,
    pub username: String,
    pub url: String,
    pub group_id: Option<String>,
    pub tags: Vec<String>,
    pub field_names: Vec<String>,
    pub favorite: bool,
    pub reprompt: bool,
    /// `YYYY-MM-DD`.
    pub expires_on: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FieldView {
    pub id: String,
    pub name: String,
    pub kind: FieldKind,
    /// `None` for a secret field; read it with [`reveal_secret`].
    pub value: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultItemDetail {
    #[serde(flatten)]
    pub summary: VaultItemSummary,
    pub has_password: bool,
    pub notes: String,
    pub fields: Vec<FieldView>,
    /// When each earlier password was replaced, newest first.
    pub history: Vec<i64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FieldInput {
    pub id: Option<String>,
    pub name: String,
    pub kind: FieldKind,
    /// `None` keeps the stored value.
    pub value: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultItemInput {
    pub id: Option<String>,
    pub kind: ItemKind,
    pub title: String,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub url: String,
    pub group_id: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub favorite: bool,
    #[serde(default)]
    pub reprompt: bool,
    pub expires_on: Option<String>,
    /// `None` keeps the stored password, an empty one removes it.
    pub password: Option<String>,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub fields: Vec<FieldInput>,
}

/// A whole item, secrets included. Only ever written inside an encrypted backup.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultItemBackup {
    pub item: VaultItemSummary,
    /// `None` when it could not be decrypted.
    pub payload: Option<Payload>,
}

fn db_err(e: rusqlite::Error) -> CatermError {
    CatermError::Db(DbError::Generic(e.to_string()))
}

fn json_err(e: serde_json::Error) -> CatermError {
    CatermError::Db(DbError::Generic(format!("vault item: {e}")))
}

fn invalid(message: &str) -> CatermError {
    CatermError::Validation(ValidationError::Generic(message.into()))
}

fn new_id(prefix: &str) -> String {
    format!("{prefix}-{}", uuid::Uuid::new_v4().simple())
}

// ---- Asking for the master password again ---------------------------------------------------

/// Confirms the master password for `scope`: an item id, or [`BACKUP_SCOPE`]. Holds for five
/// minutes, for that one scope, and never past a vault lock.
pub fn reprompt(scope: &str, master_password: &str) -> Result<(), CatermError> {
    crate::vault::get_active_dek()?;
    crate::vault::verify_master_password(master_password)?;
    *CONFIRMED.lock() = Some((scope.to_string(), Instant::now()));
    Ok(())
}

pub(crate) fn forget_reprompt() {
    CONFIRMED.lock().take();
}

fn require_confirmed(scope: &str) -> Result<(), CatermError> {
    let confirmed = CONFIRMED
        .lock()
        .as_ref()
        .is_some_and(|(id, at)| id == scope && at.elapsed() < REPROMPT_TTL);
    if confirmed {
        Ok(())
    } else {
        Err(CatermError::Vault(VaultError::RepromptRequired))
    }
}

fn require_open(item: &VaultItemSummary) -> Result<(), CatermError> {
    if item.reprompt {
        require_confirmed(&item.id)
    } else {
        Ok(())
    }
}

/// A backup file contains every item, so with a protected item in the vault, exporting needs the
/// master password too. Otherwise it would be a way around the protection.
pub fn require_export_allowed() -> Result<(), CatermError> {
    let protected: bool = db::open()?
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM vault_items WHERE reprompt = 1)",
            [],
            |row| row.get(0),
        )
        .map_err(db_err)?;
    if protected {
        require_confirmed(BACKUP_SCOPE)
    } else {
        Ok(())
    }
}

// ---- Storage --------------------------------------------------------------------------------

const COLUMNS: &str = "id, kind, title, username, url, group_id, tags, field_names, favorite, \
                       reprompt, expires_on, created_at, updated_at, payload_enc";

fn json_column(row: &Row, name: &str) -> rusqlite::Result<Vec<String>> {
    let raw: String = row.get(name)?;
    serde_json::from_str(&raw).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(e))
    })
}

fn read_row(row: &Row) -> rusqlite::Result<(VaultItemSummary, String)> {
    Ok((
        VaultItemSummary {
            id: row.get("id")?,
            kind: ItemKind::parse(&row.get::<_, String>("kind")?),
            title: row.get("title")?,
            username: row.get("username")?,
            url: row.get("url")?,
            group_id: row.get("group_id")?,
            tags: json_column(row, "tags")?,
            field_names: json_column(row, "field_names")?,
            favorite: row.get("favorite")?,
            reprompt: row.get("reprompt")?,
            expires_on: row.get("expires_on")?,
            created_at: row.get("created_at")?,
            updated_at: row.get("updated_at")?,
        },
        row.get("payload_enc")?,
    ))
}

fn read_all(conn: &Connection) -> Result<Vec<(VaultItemSummary, String)>, CatermError> {
    conn.prepare(&format!(
        "SELECT {COLUMNS} FROM vault_items ORDER BY favorite DESC, title COLLATE NOCASE ASC"
    ))
    .and_then(|mut stmt| stmt.query_map([], read_row)?.collect())
    .map_err(db_err)
}

fn find(conn: &Connection, id: &str) -> Result<Option<(VaultItemSummary, String)>, CatermError> {
    conn.query_row(
        &format!("SELECT {COLUMNS} FROM vault_items WHERE id = ?1"),
        params![id],
        read_row,
    )
    .optional()
    .map_err(db_err)
}

/// Loads an item for use, which a protected item only allows after [`reprompt`].
fn open_item(conn: &Connection, id: &str) -> Result<(VaultItemSummary, Payload), CatermError> {
    let (item, encoded) = find(conn, id)?.ok_or_else(|| invalid("Vault item not found"))?;
    require_open(&item)?;
    let payload = decode(conn, &encoded)?;
    Ok((item, payload))
}

fn decode(conn: &Connection, encoded: &str) -> Result<Payload, CatermError> {
    serde_json::from_str(&record_key::decrypt(conn, encoded)?).map_err(json_err)
}

fn write(conn: &Connection, item: &VaultItemSummary, payload: &Payload) -> Result<(), CatermError> {
    let encoded = record_key::encrypt(conn, &serde_json::to_string(payload).map_err(json_err)?)?;
    conn.execute(
        &format!(
            "INSERT OR REPLACE INTO vault_items ({COLUMNS})
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)"
        ),
        params![
            item.id,
            item.kind.as_str(),
            item.title,
            item.username,
            item.url,
            item.group_id,
            serde_json::to_string(&item.tags).map_err(json_err)?,
            serde_json::to_string(&item.field_names).map_err(json_err)?,
            item.favorite,
            item.reprompt,
            item.expires_on,
            item.created_at,
            item.updated_at,
            encoded,
        ],
    )
    .map(drop)
    .map_err(db_err)
}

fn group_exists(conn: &Connection, id: &str) -> Result<bool, CatermError> {
    conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM groups WHERE id = ?1)",
        params![id],
        |row| row.get(0),
    )
    .map_err(db_err)
}

/// Items of a deleted group stay in the vault, without a group.
pub(crate) fn strip_group_from_items(conn: &Connection, group_id: &str) -> Result<(), CatermError> {
    conn.execute(
        "UPDATE vault_items SET group_id = NULL WHERE group_id = ?1",
        params![group_id],
    )
    .map(drop)
    .map_err(db_err)
}

// ---- Public API -----------------------------------------------------------------------------

pub fn list_items() -> Result<Vec<VaultItemSummary>, CatermError> {
    Ok(read_all(&db::open()?)?
        .into_iter()
        .map(|(item, _)| item)
        .collect())
}

fn detail(summary: VaultItemSummary, payload: Payload) -> VaultItemDetail {
    VaultItemDetail {
        summary,
        has_password: !payload.password.is_empty(),
        notes: payload.notes,
        fields: payload
            .fields
            .into_iter()
            .map(|field| FieldView {
                value: (field.kind != FieldKind::Secret).then_some(field.value),
                id: field.id,
                name: field.name,
                kind: field.kind,
            })
            .collect(),
        history: payload.history.iter().map(|old| old.replaced_at).collect(),
    }
}

pub fn get_item(id: &str) -> Result<VaultItemDetail, CatermError> {
    let (item, payload) = open_item(&db::open()?, id)?;
    Ok(detail(item, payload))
}

/// One secret of an item. `slot` is `password`, `history:<index>`, or the id of a custom field.
pub fn reveal_secret(id: &str, slot: &str) -> Result<String, CatermError> {
    let (_, payload) = open_item(&db::open()?, id)?;
    let value = if slot == "password" {
        Some(payload.password)
    } else if let Some(index) = slot.strip_prefix("history:") {
        index
            .parse::<usize>()
            .ok()
            .and_then(|i| payload.history.into_iter().nth(i))
            .map(|old| old.password)
    } else {
        payload
            .fields
            .into_iter()
            .find(|field| field.id == slot)
            .map(|field| field.value)
    };
    value.ok_or_else(|| invalid("Vault field not found"))
}

fn trimmed(value: Option<String>) -> Option<String> {
    value
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

fn clean_tags(tags: Vec<String>) -> Vec<String> {
    let mut seen = HashSet::new();
    tags.into_iter()
        .filter_map(|tag| trimmed(Some(tag)))
        .filter(|tag| seen.insert(tag.to_lowercase()))
        .collect()
}

fn check_date(value: &str) -> Result<(), CatermError> {
    value
        .parse::<jiff::civil::Date>()
        .map(drop)
        .map_err(|_| invalid("Expiry date must be YYYY-MM-DD"))
}

fn merge_fields(
    input: Vec<FieldInput>,
    stored: &[StoredField],
) -> Result<Vec<StoredField>, CatermError> {
    input
        .into_iter()
        .map(|field| {
            let name = field.name.trim().to_string();
            if name.is_empty() {
                return Err(invalid("Every custom field needs a name"));
            }
            let old = field
                .id
                .as_deref()
                .and_then(|id| stored.iter().find(|s| s.id == id));
            let value = match (field.value, old) {
                (Some(value), _) => value,
                (None, Some(old)) => old.value.clone(),
                (None, None) => String::new(),
            };
            Ok(StoredField {
                id: old.map_or_else(|| new_id("field"), |s| s.id.clone()),
                name,
                kind: field.kind,
                value,
            })
        })
        .collect()
}

/// Puts `next` in place of the current password and keeps the current one in the history.
fn replace_password(payload: &mut Payload, next: String, now: i64) {
    if next == payload.password {
        return;
    }
    let previous = std::mem::replace(&mut payload.password, next);
    if !previous.is_empty() {
        payload.history.insert(
            0,
            OldPassword {
                password: previous,
                replaced_at: now,
            },
        );
        payload.history.truncate(HISTORY_LIMIT);
    }
}

pub fn save_item(input: VaultItemInput) -> Result<VaultItemDetail, CatermError> {
    let title = input.title.trim().to_string();
    if title.is_empty() {
        return Err(invalid("Title is required"));
    }
    let expires_on = trimmed(input.expires_on);
    if let Some(date) = &expires_on {
        check_date(date)?;
    }

    let conn = db::open()?;
    let group_id = trimmed(input.group_id);
    if let Some(group) = &group_id
        && !group_exists(&conn, group)?
    {
        return Err(invalid("The selected group no longer exists"));
    }

    let now = jiff::Timestamp::now().as_second();
    let (id, created_at, mut payload) = match trimmed(input.id) {
        Some(id) => {
            let (item, payload) = open_item(&conn, &id)?;
            (item.id, item.created_at, payload)
        }
        None => (new_id("vault"), now, Payload::default()),
    };

    if let Some(password) = input.password {
        replace_password(&mut payload, password, now);
    }
    payload.fields = merge_fields(input.fields, &payload.fields)?;
    payload.notes = input.notes;

    let item = VaultItemSummary {
        id,
        kind: input.kind,
        title,
        username: input.username.trim().to_string(),
        url: input.url.trim().to_string(),
        group_id,
        tags: clean_tags(input.tags),
        field_names: payload.fields.iter().map(|f| f.name.clone()).collect(),
        favorite: input.favorite,
        reprompt: input.reprompt,
        expires_on,
        created_at,
        updated_at: now,
    };
    write(&conn, &item, &payload)?;
    Ok(detail(item, payload))
}

pub fn delete_item(id: &str) -> Result<(), CatermError> {
    let conn = db::open()?;
    // Not `open_item`: an item whose payload cannot be decrypted must still be deletable.
    let (item, _) = find(&conn, id)?.ok_or_else(|| invalid("Vault item not found"))?;
    require_open(&item)?;
    conn.execute("DELETE FROM vault_items WHERE id = ?1", params![id])
        .map(drop)
        .map_err(db_err)
}

// ---- Backup ---------------------------------------------------------------------------------

pub fn list_for_backup() -> Result<Vec<VaultItemBackup>, CatermError> {
    let conn = db::open()?;
    Ok(read_all(&conn)?
        .into_iter()
        .map(|(item, encoded)| VaultItemBackup {
            payload: decode(&conn, &encoded).ok(),
            item,
        })
        .collect())
}

/// Writes an item from a backup. A password it replaces moves to the item's history, an item
/// protected here stays protected, and a group this vault does not have is dropped.
pub fn restore_item(backup: VaultItemBackup) -> Result<(), CatermError> {
    let VaultItemBackup { mut item, payload } = backup;
    let mut payload = payload.ok_or_else(|| invalid("the backup holds no data for it"))?;
    let conn = db::open()?;

    if let Some((current, encoded)) = find(&conn, &item.id)? {
        item.reprompt |= current.reprompt;
        let current = decode(&conn, &encoded)?;
        if payload.password.is_empty() {
            payload.password = current.password;
        } else {
            let incoming = std::mem::replace(&mut payload.password, current.password);
            replace_password(&mut payload, incoming, jiff::Timestamp::now().as_second());
        }
    }
    if let Some(group) = &item.group_id
        && !group_exists(&conn, group)?
    {
        item.group_id = None;
    }
    write(&conn, &item, &payload)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::groups::{GroupInput, delete_group, save_group};

    const MASTER: &str = "test-master-password";

    fn unlocked(label: &str) -> crate::test_support::IsolatedDataDir {
        let data = crate::test_support::isolated_data_dir(label);
        crate::vault::unlock_vault(MASTER).expect("unlock");
        data
    }

    fn input(title: &str, password: &str) -> VaultItemInput {
        VaultItemInput {
            id: None,
            kind: ItemKind::ApiKey,
            title: title.into(),
            username: "cecep".into(),
            url: "https://example.test".into(),
            group_id: None,
            tags: vec!["prod".into(), " Prod ".into(), "".into()],
            favorite: false,
            reprompt: false,
            expires_on: Some("2027-01-31".into()),
            password: Some(password.into()),
            notes: "a note".into(),
            fields: vec![
                FieldInput {
                    id: None,
                    name: "Region".into(),
                    kind: FieldKind::Text,
                    value: Some("ap-southeast-3".into()),
                },
                FieldInput {
                    id: None,
                    name: "Client Secret".into(),
                    kind: FieldKind::Secret,
                    value: Some("field-secret".into()),
                },
            ],
        }
    }

    fn edit(item: &VaultItemDetail) -> VaultItemInput {
        VaultItemInput {
            id: Some(item.summary.id.clone()),
            password: None,
            reprompt: item.summary.reprompt,
            fields: item
                .fields
                .iter()
                .map(|f| FieldInput {
                    id: Some(f.id.clone()),
                    name: f.name.clone(),
                    kind: f.kind,
                    value: f.value.clone(),
                })
                .collect(),
            ..input(&item.summary.title, "")
        }
    }

    fn needs_reprompt<T: std::fmt::Debug>(result: Result<T, CatermError>) -> bool {
        result.is_err_and(|e| e.code() == "CAT-VAULT-001")
    }

    #[test]
    fn list_and_detail_never_carry_a_secret() {
        let _data = unlocked("items_no_leak");
        let saved = save_item(input("OpenAI", "sk-main")).unwrap();
        let list = serde_json::to_string(&list_items().unwrap()).unwrap();
        let detail = serde_json::to_string(&get_item(&saved.summary.id).unwrap()).unwrap();
        for secret in ["sk-main", "field-secret"] {
            assert!(!list.contains(secret) && !detail.contains(secret));
        }
        assert!(list.contains("Client Secret"), "field names are searchable");
        assert_eq!(saved.summary.tags, ["prod"]);

        let id = &saved.summary.id;
        assert_eq!(reveal_secret(id, "password").unwrap(), "sk-main");
        assert_eq!(
            reveal_secret(id, &saved.fields[1].id).unwrap(),
            "field-secret"
        );
        assert!(reveal_secret(id, "nope").is_err());
    }

    #[test]
    fn edit_without_values_keeps_secrets_and_a_new_password_keeps_the_old_one() {
        let _data = unlocked("items_edit");
        let saved = save_item(input("OpenAI", "first")).unwrap();
        let id = saved.summary.id.clone();

        let same = save_item(edit(&saved)).unwrap();
        assert!(same.history.is_empty());
        assert_eq!(reveal_secret(&id, "password").unwrap(), "first");
        assert_eq!(
            reveal_secret(&id, &saved.fields[1].id).unwrap(),
            "field-secret"
        );

        for n in 0..7 {
            let mut change = edit(&saved);
            change.password = Some(format!("next-{n}"));
            save_item(change).unwrap();
        }
        assert_eq!(get_item(&id).unwrap().history.len(), HISTORY_LIMIT);
        assert_eq!(reveal_secret(&id, "password").unwrap(), "next-6");
        assert_eq!(reveal_secret(&id, "history:0").unwrap(), "next-5");
    }

    #[test]
    fn invalid_input_is_rejected() {
        let _data = unlocked("items_invalid");
        assert!(save_item(input("  ", "x")).is_err());
        let mut bad_date = input("A", "x");
        bad_date.expires_on = Some("31-01-2027".into());
        assert!(save_item(bad_date).is_err());
        let mut bad_group = input("A", "x");
        bad_group.group_id = Some("group-gone".into());
        assert!(save_item(bad_group).is_err());
        assert!(list_items().unwrap().is_empty());
    }

    #[test]
    fn a_protected_item_needs_the_master_password_for_everything() {
        let _data = unlocked("items_reprompt");
        let mut protected = input("Bank", "pin");
        protected.reprompt = true;
        let saved = save_item(protected).unwrap();
        let id = saved.summary.id.clone();
        let other = {
            let mut other = input("Other", "pin");
            other.reprompt = true;
            save_item(other).unwrap().summary.id
        };

        let mut unprotect = edit(&saved);
        unprotect.reprompt = false;
        assert!(needs_reprompt(get_item(&id)));
        assert!(needs_reprompt(reveal_secret(&id, "password")));
        assert!(needs_reprompt(save_item(unprotect)));
        assert!(needs_reprompt(delete_item(&id)));
        assert!(needs_reprompt(crate::backup::export_encrypted_backup(
            "backup-passphrase"
        )));

        assert!(reprompt(&id, "wrong-password").is_err());
        assert!(needs_reprompt(get_item(&id)));

        reprompt(&id, MASTER).unwrap();
        assert_eq!(reveal_secret(&id, "password").unwrap(), "pin");
        assert!(needs_reprompt(get_item(&other)), "only the confirmed item");

        crate::vault::lock_vault().unwrap();
        crate::vault::unlock_vault(MASTER).unwrap();
        assert!(
            needs_reprompt(get_item(&id)),
            "a lock ends the confirmation"
        );

        reprompt(BACKUP_SCOPE, MASTER).unwrap();
        assert!(crate::backup::export_encrypted_backup("backup-passphrase").is_ok());
        assert!(needs_reprompt(get_item(&id)));
    }

    #[test]
    fn items_survive_a_master_password_change() {
        let _data = unlocked("items_rekey");
        let id = save_item(input("OpenAI", "sk-main")).unwrap().summary.id;
        crate::vault::change_master_password(MASTER, "another-master-password").unwrap();
        crate::vault::lock_vault().unwrap();
        crate::vault::unlock_vault("another-master-password").unwrap();
        assert_eq!(reveal_secret(&id, "password").unwrap(), "sk-main");
    }

    #[test]
    fn deleting_a_group_keeps_its_items() {
        let _data = unlocked("items_group");
        let group = save_group(GroupInput {
            id: None,
            name: "Prod".into(),
            color: "#3b82f6".into(),
            host_ids: vec![],
            categories: None,
        })
        .unwrap();
        let mut grouped = input("OpenAI", "sk-main");
        grouped.group_id = Some(group.id.clone());
        let id = save_item(grouped).unwrap().summary.id;

        delete_group(&group.id).unwrap();
        assert_eq!(get_item(&id).unwrap().summary.group_id, None);
    }

    #[test]
    fn backup_brings_items_back_and_restore_never_unprotects() {
        let _data = unlocked("items_backup");
        let saved = save_item(input("OpenAI", "sk-main")).unwrap();
        let id = saved.summary.id.clone();
        let file = crate::backup::export_encrypted_backup("backup-passphrase").unwrap();

        delete_item(&id).unwrap();
        crate::backup::import_encrypted_backup(&file, "backup-passphrase").unwrap();
        assert_eq!(reveal_secret(&id, "password").unwrap(), "sk-main");
        assert_eq!(
            reveal_secret(&id, &saved.fields[1].id).unwrap(),
            "field-secret"
        );

        let mut newer = edit(&saved);
        newer.password = Some("sk-newer".into());
        newer.reprompt = true;
        save_item(newer).unwrap();
        crate::backup::import_encrypted_backup(&file, "backup-passphrase").unwrap();
        assert!(needs_reprompt(get_item(&id)));
        reprompt(&id, MASTER).unwrap();
        assert_eq!(reveal_secret(&id, "password").unwrap(), "sk-main");
        assert_eq!(reveal_secret(&id, "history:0").unwrap(), "sk-newer");
    }

    #[test]
    fn an_unreadable_item_stops_the_backup_and_can_be_deleted() {
        let _data = unlocked("items_unreadable");
        let id = save_item(input("OpenAI", "sk-main")).unwrap().summary.id;
        db::open()
            .unwrap()
            .execute("UPDATE vault_items SET payload_enc = 'gcm1:AAAA'", [])
            .unwrap();
        let message = crate::backup::export_encrypted_backup("backup-passphrase")
            .unwrap_err()
            .to_string();
        assert!(message.contains("OpenAI"), "{message}");
        delete_item(&id).unwrap();
    }
}
