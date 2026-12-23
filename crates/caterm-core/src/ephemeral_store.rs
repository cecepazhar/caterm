//! List of short-lived SSH keys that CATerm installed on servers, so a key can still be removed
//! after the app was restarted. Lives in the encrypted database; the private key is never stored.

use crate::error::{CatermError, DbError};
use rusqlite::{Connection, OptionalExtension, Row, params};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EphemeralKeyRow {
    pub id: String,
    pub name: String,
    pub host_id: String,
    pub host_label: String,
    pub public_key: String,
    pub comment: String,
    pub created_at: i64,
    pub expires_at: i64,
    /// The line is, or may still be, in the server's `authorized_keys`.
    pub on_server: bool,
    /// Removed by the user before it expired.
    pub revoked: bool,
}

fn db_err(e: rusqlite::Error) -> CatermError {
    CatermError::Db(DbError::Generic(format!("ephemeral_keys: {e}")))
}

fn open() -> Result<Connection, CatermError> {
    let conn = crate::db::open()?;
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS ephemeral_keys (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            host_id TEXT NOT NULL,
            host_label TEXT NOT NULL,
            public_key TEXT NOT NULL,
            comment TEXT NOT NULL,
            created_at INTEGER NOT NULL,
            expires_at INTEGER NOT NULL,
            on_server INTEGER NOT NULL,
            revoked INTEGER NOT NULL
        );",
    )
    .map_err(db_err)?;
    Ok(conn)
}

fn from_row(r: &Row) -> rusqlite::Result<EphemeralKeyRow> {
    Ok(EphemeralKeyRow {
        id: r.get("id")?,
        name: r.get("name")?,
        host_id: r.get("host_id")?,
        host_label: r.get("host_label")?,
        public_key: r.get("public_key")?,
        comment: r.get("comment")?,
        created_at: r.get("created_at")?,
        expires_at: r.get("expires_at")?,
        on_server: r.get("on_server")?,
        revoked: r.get("revoked")?,
    })
}

/// Inserts the row, or replaces the one with the same id.
pub fn save(k: &EphemeralKeyRow) -> Result<(), CatermError> {
    open()?
        .execute(
            "INSERT OR REPLACE INTO ephemeral_keys (id, name, host_id, host_label, public_key, \
             comment, created_at, expires_at, on_server, revoked) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                k.id,
                k.name,
                k.host_id,
                k.host_label,
                k.public_key,
                k.comment,
                k.created_at,
                k.expires_at,
                k.on_server,
                k.revoked
            ],
        )
        .map_err(db_err)?;
    Ok(())
}

pub fn get(id: &str) -> Result<Option<EphemeralKeyRow>, CatermError> {
    open()?
        .query_row(
            "SELECT * FROM ephemeral_keys WHERE id = ?1",
            params![id],
            from_row,
        )
        .optional()
        .map_err(db_err)
}

/// Newest first.
pub fn list() -> Result<Vec<EphemeralKeyRow>, CatermError> {
    let conn = open()?;
    let mut stmt = conn
        .prepare("SELECT * FROM ephemeral_keys ORDER BY created_at DESC, id DESC")
        .map_err(db_err)?;
    let rows = stmt.query_map([], from_row).map_err(db_err)?;
    rows.collect::<Result<_, _>>().map_err(db_err)
}

pub fn delete(id: &str) -> Result<(), CatermError> {
    open()?
        .execute("DELETE FROM ephemeral_keys WHERE id = ?1", params![id])
        .map_err(db_err)?;
    Ok(())
}
