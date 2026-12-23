//! Key for the per-record encryption of 2FA secrets and Vault items.
//!
//! It is random and lives inside the SQLCipher database, so it does not depend on the master
//! password: changing the password re-keys the database file and leaves every record readable.
//! 2FA secrets used to be encrypted with the database key itself, which made all of them
//! unreadable after a password change; [`adopt_legacy_totp_secrets`] moves those over.
//!
//! Confidentiality at rest comes from SQLCipher. This layer keeps secrets out of plain query
//! results.

use crate::error::{CatermError, DbError};
use rand::RngCore;
use rusqlite::{Connection, OptionalExtension, params};
use zeroize::Zeroizing;

const RECORD_KEY: &str = "record_key";

fn db_err(e: rusqlite::Error) -> CatermError {
    CatermError::Db(DbError::Generic(e.to_string()))
}

fn stored_key(conn: &Connection) -> Result<Option<Zeroizing<String>>, CatermError> {
    conn.query_row(
        "SELECT value FROM vault_meta WHERE name = ?1",
        params![RECORD_KEY],
        |row| row.get::<_, String>(0),
    )
    .optional()
    .map(|value| value.map(Zeroizing::new))
    .map_err(db_err)
}

fn load_or_create(conn: &Connection) -> Result<Zeroizing<String>, CatermError> {
    if let Some(key) = stored_key(conn)? {
        return Ok(key);
    }
    let mut raw = Zeroizing::new([0u8; 32]);
    rand::rngs::OsRng.fill_bytes(raw.as_mut());
    let fresh = Zeroizing::new(hex::encode(raw.as_ref()));
    // OR IGNORE and read back: two connections creating it at once must agree on one key.
    conn.execute(
        "INSERT OR IGNORE INTO vault_meta (name, value) VALUES (?1, ?2)",
        params![RECORD_KEY, fresh.as_str()],
    )
    .map_err(db_err)?;
    stored_key(conn)?
        .ok_or_else(|| CatermError::Db(DbError::Generic("record key was not stored".into())))
}

pub(crate) fn encrypt(conn: &Connection, plaintext: &str) -> Result<String, CatermError> {
    crate::secret::encrypt(&load_or_create(conn)?, plaintext)
}

pub(crate) fn decrypt(conn: &Connection, encoded: &str) -> Result<String, CatermError> {
    crate::secret::decrypt(&load_or_create(conn)?, encoded)
}

/// Like [`decrypt`], and also reads 2FA secrets saved before the record key existed.
pub(crate) fn decrypt_totp(conn: &Connection, encoded: &str) -> Result<String, CatermError> {
    decrypt(conn, encoded).or_else(|e| {
        let dek = Zeroizing::new(hex::encode(crate::vault::get_active_dek()?));
        crate::secret::decrypt(&dek, encoded).map_err(|_| e)
    })
}

/// Re-encrypts 2FA secrets still tied to `database_key_hex`. Must run before that key is
/// replaced. All or nothing, and the result is readable under the old and the new password, so a
/// crash at any later point of the password change loses nothing. A secret neither key opens is
/// left as it is.
pub(crate) fn adopt_legacy_totp_secrets(
    conn: &mut Connection,
    database_key_hex: &str,
) -> Result<(), CatermError> {
    let key = load_or_create(conn)?;
    let tx = conn.transaction().map_err(db_err)?;
    let rows: Vec<(String, String)> = {
        let mut stmt = tx
            .prepare("SELECT id, secret_enc FROM totp_entries")
            .map_err(db_err)?;
        stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
            .and_then(Iterator::collect)
            .map_err(db_err)?
    };
    for (id, encoded) in rows {
        if crate::secret::decrypt(&key, &encoded).is_ok() {
            continue;
        }
        if let Ok(plain) = crate::secret::decrypt(database_key_hex, &encoded).map(Zeroizing::new) {
            tx.execute(
                "UPDATE totp_entries SET secret_enc = ?1 WHERE id = ?2",
                params![crate::secret::encrypt(&key, &plain)?, id],
            )
            .map_err(db_err)?;
        }
    }
    tx.commit().map_err(db_err)
}
