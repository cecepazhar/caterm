//! CATerm Pro client: serial-number (license key) activation and offline licence verification.
//!
//! v2.1.50 sells serial numbers only (1 serial = 1 device, no account, subscription or
//! telemetry). Server contract: GCC core `POST /api/v1/licenses/{activate,verify,deactivate}`.
//! - [`activate_license_key`] binds the serial to this device's HWID; the server answers with
//!   an Ed25519-signed token (GCC sets its lifetime: 30 days for CATerm). The public key is
//!   compiled in; the client can verify but never mint tokens.
//! - Entitlement is decided offline from that token on every launch ([`status`], [`is_pro`],
//!   and [`require_pro`] in every Pro command).
//! - [`sync`] renews the token only in its last 7 days (`RENEW_WINDOW_SECS`), so the app
//!   costs the licence server about one request per device per month. A device offline for
//!   longer than the token lifetime drops to Free until it reconnects.
//! - [`logout`] ("Lepas perangkat ini") frees the device slot at once through
//!   `/licenses/deactivate`; while the server cannot confirm it, the serial stays on this
//!   device. Moving a serial from the GCC dashboard takes effect when the old device's token
//!   runs out.
//!
//! HOLD(serial-v1): the account (email + password), Team, trial, Cloud Sync and hosted-AI
//! usage functions below are kept but not reachable from the app — their Tauri commands are
//! commented out in caterm-app (lib.rs, build.rs, capabilities/default.json).
//!
//! Errors are `CatermError::Pro` whose message is the server's stable code
//! (`INVALID_LICENSE_KEY`, `DEVICE_LIMIT_EXCEEDED`, `NETWORK`, ...) so the UI can translate it.

use crate::error::{CatermError, DbError, ProError};
use base64::{Engine, engine::general_purpose::STANDARD};
use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use once_cell::sync::Lazy;
use parking_lot::Mutex;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::time::Duration;

const DEFAULT_API_BASE: &str = "https://gcc.fathforce.com/api/caterm/pro/v1";
/// Core GCC API for key-based license activation (same endpoint CASHell/CAMark use).
/// This path is always registered (no separate module config needed), so it works
/// even when the catermpro module is not enabled.
const CORE_API_BASE: &str = "https://gcc.fathforce.com/api/v1";
const CLIENT_VERSION: &str = env!("CARGO_PKG_VERSION");
/// NTP jitter we tolerate before treating a clock that went backwards as tampering.
const CLOCK_DRIFT_TOLERANCE_SECS: i64 = 300;
const HTTP_TIMEOUT: Duration = Duration::from_secs(15);

fn pro_err(code: impl Into<String>) -> CatermError {
    CatermError::Pro(ProError::Generic(code.into()))
}

fn db_err(e: rusqlite::Error) -> CatermError {
    CatermError::Db(DbError::Generic(format!("pro_state: {e}")))
}

fn now() -> i64 {
    jiff::Timestamp::now().as_second()
}

/// `CATERM_PRO_API_BASE` at runtime (local GCC during development), else at build time, else
/// the product domain. Pointing it elsewhere cannot fake Pro: tokens still have to verify
/// against the compiled-in public key.
fn api_base() -> String {
    std::env::var("CATERM_PRO_API_BASE")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .or_else(|| option_env!("CATERM_PRO_API_BASE").map(str::to_string))
        .unwrap_or_else(|| DEFAULT_API_BASE.to_string())
        .trim_end_matches('/')
        .to_string()
}

// ---- Keys & tokens ---------------------------------------------------------------------------

/// Public key for a token's `key_version`, injected at build time from
/// `CATERM_PRO_LICENSE_PUBKEY_V<n>` (hex, made by GCC's `cmd/caterm-pro-keygen`). Old versions
/// stay listed after a rotation so tokens issued under them still verify until they expire.
/// Debug builds also accept `CATERM_PRO_LICENSE_PUBKEY` at runtime, for a local GCC.
fn public_key(version: u32) -> Option<VerifyingKey> {
    let compiled = match version {
        1 => option_env!("CA_LICENSE_PUBKEY_V1")
            .or(option_env!("CATERM_PRO_LICENSE_PUBKEY_V1"))
            .or(Some(
                "ac5b9954c8dc7648131e9682a90999de4d38a15deb00095eee4f6be9521e1dcf",
            )),
        2 => option_env!("CA_LICENSE_PUBKEY_V2").or(option_env!("CATERM_PRO_LICENSE_PUBKEY_V2")),
        _ => None,
    };
    #[cfg(debug_assertions)]
    let runtime = std::env::var("CATERM_PRO_LICENSE_PUBKEY").ok();
    #[cfg(not(debug_assertions))]
    let runtime: Option<String> = None;

    let hex_key = compiled.map(str::to_string).or(runtime)?;
    let bytes: [u8; 32] = hex::decode(hex_key.trim()).ok()?.try_into().ok()?;
    VerifyingKey::from_bytes(&bytes).ok()
}

/// # Infallible: only reads keys compiled into this build; there is nothing to fail.
pub fn key_configured() -> bool {
    public_key(1).is_some()
}

#[derive(Debug, Clone, Deserialize)]
struct TokenPayload {
    /// 2 = GCC License v2 (core `/api/v1/licenses/*`); absent on catermpro account tokens.
    #[serde(default)]
    v: u32,
    /// v2 only: the SKUs this licence unlocks (`ALL_ACCESS` founders get every product).
    #[serde(default)]
    products: Vec<String>,
    hwid: String,
    tier: String,
    features: Vec<String>,
    exp: i64,
}

/// This app's SKU in GCC License v2 tokens.
const PRODUCT_SKU: &str = "CATERM";

/// The signed token as the server sends it. `payload` is the exact signed string.
#[derive(Debug, Clone, Deserialize)]
struct SignedToken {
    payload: String,
    signature: String,
    key_version: u32,
}

fn verify_with(
    key: &VerifyingKey,
    payload: &str,
    signature_b64: &str,
) -> Result<TokenPayload, &'static str> {
    let sig_bytes = STANDARD
        .decode(signature_b64)
        .map_err(|_| "BAD_SIGNATURE")?;
    let signature = Signature::from_slice(&sig_bytes).map_err(|_| "BAD_SIGNATURE")?;
    key.verify(payload.as_bytes(), &signature)
        .map_err(|_| "BAD_SIGNATURE")?;
    serde_json::from_str(payload).map_err(|_| "BAD_PAYLOAD")
}

/// What this device may do right now, decided without the network.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum Entitlement {
    /// Never activated on this device, or signed out.
    None,
    Valid {
        #[serde(rename = "expiresAt")]
        expires_at: i64,
        tier: String,
        features: Vec<String>,
    },
    /// Token ran out (offline for longer than the token lifetime, or the licence ended).
    Expired,
    /// The clock went backwards past the last time we saw: go online before trusting it.
    RevalidationRequired { reason: String },
    /// Signature, key or device mismatch — the stored token can't be trusted.
    Invalid { reason: String },
}

/// Pure decision, separated for tests: verifies the token and applies the rollback guard.
/// Returns the entitlement and the new monotonic "last seen" wall clock.
fn evaluate(
    token: Option<(&str, &str, u32)>,
    key_for: impl Fn(u32) -> Option<VerifyingKey>,
    hwid: &str,
    last_seen: i64,
    now: i64,
) -> (Entitlement, i64) {
    let Some((payload, signature, version)) = token else {
        return (Entitlement::None, last_seen);
    };
    let Some(key) = key_for(version) else {
        return (
            Entitlement::Invalid {
                reason: "KEY_NOT_CONFIGURED".into(),
            },
            last_seen,
        );
    };
    let claims = match verify_with(&key, payload, signature) {
        Ok(c) => c,
        Err(reason) => {
            return (
                Entitlement::Invalid {
                    reason: reason.into(),
                },
                last_seen,
            );
        }
    };
    if claims.v >= 2 && !claims.products.iter().any(|p| p == PRODUCT_SKU) {
        // A valid licence for another CA product (e.g. CASHell) does not unlock CATerm.
        return (
            Entitlement::Invalid {
                reason: "OTHER_PRODUCT".into(),
            },
            last_seen,
        );
    }
    if claims.hwid != hwid {
        // A database copied from another machine carries that machine's token.
        return (
            Entitlement::Invalid {
                reason: "OTHER_DEVICE".into(),
            },
            last_seen,
        );
    }
    if now < last_seen - CLOCK_DRIFT_TOLERANCE_SECS {
        return (
            Entitlement::RevalidationRequired {
                reason: "CLOCK_ROLLBACK".into(),
            },
            last_seen,
        );
    }
    let seen = now.max(last_seen);
    if now >= claims.exp {
        return (Entitlement::Expired, seen);
    }
    (
        Entitlement::Valid {
            expires_at: claims.exp,
            tier: claims.tier,
            features: claims.features,
        },
        seen,
    )
}

// ---- Device identity -------------------------------------------------------------------------

#[cfg(not(target_os = "android"))]
fn get_machine_uid() -> Result<String, CatermError> {
    machine_uid::get().map_err(|e| pro_err(format!("HWID_UNAVAILABLE: {e}")))
}

#[cfg(target_os = "android")]
fn get_machine_uid() -> Result<String, CatermError> {
    Ok("caterm-android-client".to_string())
}

/// Stable per-machine id: SHA-256 of the machine-id (MachineGuid / machine-id / IOPlatformUUID,
/// no admin rights needed) + OS. A clean OS reinstall yields a new id; the same limit
/// as every other software-only licence (licensing notes 7.2).
pub fn hwid() -> Result<String, CatermError> {
    let machine = get_machine_uid()?;
    let mut hasher = Sha256::new();
    hasher.update(b"caterm-pro-hwid-v1\0");
    hasher.update(machine.trim().as_bytes());
    hasher.update(b"\0");
    hasher.update(std::env::consts::OS.as_bytes());
    Ok(hex::encode(hasher.finalize()))
}

fn device_name() -> String {
    std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .ok()
        .or_else(|| std::fs::read_to_string("/etc/hostname").ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "CATerm device".to_string())
}

fn device_body(hwid: &str) -> Value {
    json!({
        "hwid": hwid,
        "device_name": device_name(),
        "os": std::env::consts::OS,
        "client_version": CLIENT_VERSION,
    })
}

// ---- HTTP ------------------------------------------------------------------------------------

fn request(
    method: &str,
    path: &str,
    bearer: Option<&str>,
    body: Option<&Value>,
) -> Result<(u16, Value), CatermError> {
    request_with_token(method, path, bearer, None, body)
}

fn request_with_token(
    method: &str,
    path: &str,
    bearer: Option<&str>,
    caterm_token: Option<&str>,
    body: Option<&Value>,
) -> Result<(u16, Value), CatermError> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(HTTP_TIMEOUT))
        .http_status_as_error(false) // we need the JSON error code in 4xx bodies
        .build()
        .into();
    let url = format!("{}{path}", api_base());
    let result = match method {
        "GET" | "DELETE" => {
            let mut req = if method == "GET" {
                agent.get(&url)
            } else {
                agent.delete(&url)
            };
            if let Some(token) = bearer {
                req = req.header("Authorization", &format!("Bearer {token}"));
            }
            if let Some(token) = caterm_token {
                req = req.header("X-Caterm-Token", token);
            }
            req.call()
        }
        _ => {
            let mut req = agent.post(&url).header("Content-Type", "application/json");
            if let Some(token) = bearer {
                req = req.header("Authorization", &format!("Bearer {token}"));
            }
            if let Some(token) = caterm_token {
                req = req.header("X-Caterm-Token", token);
            }
            req.send_json(body.cloned().unwrap_or_else(|| json!({})))
        }
    };
    let mut response = result.map_err(|_| pro_err("NETWORK"))?;
    let status = response.status().as_u16();
    let text = response.body_mut().read_to_string().unwrap_or_default();
    let value = serde_json::from_str(&text).unwrap_or(Value::Null);
    Ok((status, value))
}

/// POST to the CORE GCC API (same /api/v1/licenses/* endpoints CASHell & CAMark use).
/// The core endpoints are always registered regardless of catermpro module config,
/// so this is the reliable path for key-based activation without a signed-in account.
fn core_request(path: &str, body: Option<&Value>) -> Result<(u16, Value), CatermError> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(HTTP_TIMEOUT))
        .http_status_as_error(false)
        .build()
        .into();
    let url = format!("{CORE_API_BASE}{path}");
    let mut resp = agent
        .post(&url)
        .header("Content-Type", "application/json")
        .send_json(body.cloned().unwrap_or_else(|| json!({})))
        .map_err(|_| pro_err("NETWORK"))?;
    let status = resp.status().as_u16();
    let text = resp.body_mut().read_to_string().unwrap_or_default();
    let value = serde_json::from_str(&text).unwrap_or(Value::Null);
    Ok((status, value))
}

fn api_error(status: u16, body: &Value) -> CatermError {
    match body.get("error").and_then(Value::as_str) {
        Some(code) => pro_err(code),
        None => pro_err(format!("HTTP_{status}")),
    }
}

/// Server ids (UUIDs) are interpolated into paths: refuse anything else.
fn path_id(id: &str) -> Result<&str, CatermError> {
    if !id.is_empty()
        && id.len() <= 64
        && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
    {
        Ok(id)
    } else {
        Err(pro_err("BAD_REQUEST"))
    }
}

fn parse<T: serde::de::DeserializeOwned>(body: &Value, key: &str) -> Option<T> {
    body.get(key)
        .filter(|v| !v.is_null())
        .and_then(|v| serde_json::from_value(v.clone()).ok())
}

// ---- Wire types ------------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase", deserialize = "snake_case"))]
pub struct ProAccount {
    pub id: String,
    pub email: String,
    pub name: String,
}

/// Licence info for display only: it is stored unsigned, so it never decides entitlement (see
/// [`Entitlement`]). A serial's stored copy ([`license_view`]) has no `entitled`, may have a
/// null `tier`, and carries `current_period_end` as the server's RFC 3339 `expires_at`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase", deserialize = "snake_case"))]
pub struct ProLicense {
    pub status: String,
    #[serde(default, deserialize_with = "null_as_empty")]
    pub tier: String,
    pub trial_ends_at: Option<i64>,
    #[serde(default, deserialize_with = "unix_or_rfc3339")]
    pub current_period_end: Option<i64>,
    /// Account licences only (HOLD(serial-v1)); false for serials.
    #[serde(default)]
    pub entitled: bool,
}

fn null_as_empty<'de, D: serde::Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    Ok(Option::<String>::deserialize(d)?.unwrap_or_default())
}

/// Unix seconds, or an RFC 3339 string as GCC's core API sends dates; anything else is `None`.
fn unix_or_rfc3339<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<i64>, D::Error> {
    Ok(match Value::deserialize(d)? {
        Value::String(s) => s.parse::<jiff::Timestamp>().ok().map(|t| t.as_second()),
        other => other.as_i64(),
    })
}

/// What the account may do right now: through its own licence (`tier` "pro") or as a member
/// of an entitled owner's team (`tier` "team").
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase", deserialize = "snake_case"))]
pub struct ProAccess {
    pub entitled: bool,
    pub tier: Option<String>,
    pub features: Vec<String>,
    pub device_limit: i64,
}

/// Another account as shown to someone else.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase", deserialize = "snake_case"))]
pub struct ProPerson {
    pub email: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase", deserialize = "snake_case"))]
pub struct ProMembership {
    pub team_id: String,
    pub owner: ProPerson,
    pub joined_at: i64,
    /// False while the owner is not subscribed.
    pub active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase", deserialize = "snake_case"))]
pub struct ProTeamMember {
    pub account_id: String,
    pub email: String,
    pub name: String,
    pub joined_at: i64,
    pub active_devices: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase", deserialize = "snake_case"))]
pub struct ProTeamInvite {
    pub id: String,
    pub email: String,
    pub invited_at: i64,
    pub expires_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase", deserialize = "snake_case"))]
pub struct ProOwnedTeam {
    pub id: String,
    pub active: bool,
    pub members: Vec<ProTeamMember>,
    pub invites: Vec<ProTeamInvite>,
}

/// A pending invitation addressed to the signed-in account's email.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase", deserialize = "snake_case"))]
pub struct ProInvitation {
    pub id: String,
    pub owner: ProPerson,
    pub invited_at: i64,
    pub expires_at: i64,
}

/// Everything team-related for the signed-in account; every team call returns it.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase", deserialize = "snake_case"))]
pub struct ProTeamView {
    pub owned: Option<ProOwnedTeam>,
    pub can_invite: bool,
    pub max_members: i64,
    pub membership: Option<ProMembership>,
    pub invitations: Vec<ProInvitation>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase", deserialize = "snake_case"))]
pub struct ProDevice {
    pub id: String,
    pub name: String,
    pub os: String,
    pub client_version: String,
    pub first_seen_at: i64,
    pub last_seen_at: i64,
    pub current: bool,
}

#[derive(Debug, Clone)]
struct Session {
    account: Value,
    refresh_token: String,
    access_token: String,
    access_expires_at: i64,
    license: Option<Value>,
    token: Option<SignedToken>,
}

fn parse_session(body: &Value) -> Result<Session, CatermError> {
    let field = |k: &str| body.get(k).and_then(Value::as_str).map(str::to_string);
    let license = body.get("license").filter(|l| !l.is_null()).cloned();
    let token = body
        .get("token")
        .filter(|t| !t.is_null())
        .and_then(|t| serde_json::from_value(t.clone()).ok());
    Ok(Session {
        account: body
            .get("account")
            .cloned()
            .ok_or_else(|| pro_err("BAD_RESPONSE"))?,
        refresh_token: field("refresh_token").ok_or_else(|| pro_err("BAD_RESPONSE"))?,
        access_token: field("access_token").ok_or_else(|| pro_err("BAD_RESPONSE"))?,
        access_expires_at: body
            .get("access_expires_at")
            .and_then(Value::as_i64)
            .unwrap_or(0),
        license,
        token,
    })
}

fn account_from(v: &Value) -> Option<ProAccount> {
    serde_json::from_value(v.clone()).ok()
}

// ---- In-memory state -------------------------------------------------------------------------

/// Signed in on the lock screen while the vault was still locked; saved by `commit_pending`.
static PENDING: Lazy<Mutex<Option<Session>>> = Lazy::new(|| Mutex::new(None));
/// Short-lived access token for the persisted session.
static ACCESS: Lazy<Mutex<Option<(String, i64)>>> = Lazy::new(|| Mutex::new(None));

// ---- Local persistence (inside the encrypted vault database) ---------------------------------

#[derive(serde::Serialize, serde::Deserialize, Debug, Clone)]
struct ProCacheFile {
    account: Value,
    license: Option<Value>,
    token_payload: Option<String>,
    token_signature: Option<String>,
    token_key_version: Option<u32>,
    last_sync_at: i64,
}

fn pro_cache_path() -> Option<std::path::PathBuf> {
    crate::paths::resolve_data_dir()
        .ok()
        .map(|d| d.path.join("pro_cache.json"))
}

fn write_pro_cache(state: &StoredState) {
    if let Some(p) = pro_cache_path() {
        let cache = ProCacheFile {
            account: state.account.clone(),
            license: state.license.clone(),
            token_payload: state.token.as_ref().map(|t| t.0.clone()),
            token_signature: state.token.as_ref().map(|t| t.1.clone()),
            token_key_version: state.token.as_ref().map(|t| t.2),
            last_sync_at: state.last_sync_at.unwrap_or_else(now),
        };
        if let Ok(data) = serde_json::to_string(&cache) {
            let _ = std::fs::write(p, data);
        }
    }
}

fn read_pro_cache() -> Option<StoredState> {
    let p = pro_cache_path()?;
    let data = std::fs::read_to_string(p).ok()?;
    let cache: ProCacheFile = serde_json::from_str(&data).ok()?;
    Some(StoredState {
        account: cache.account,
        refresh_token: String::new(),
        license: cache.license,
        token: match (
            cache.token_payload,
            cache.token_signature,
            cache.token_key_version,
        ) {
            (Some(pl), Some(sig), Some(ver)) => Some((pl, sig, ver)),
            _ => None,
        },
        last_seen: now(),
        last_sync_at: Some(cache.last_sync_at),
    })
}

fn clear_pro_cache() {
    if let Some(p) = pro_cache_path() {
        let _ = std::fs::remove_file(p);
    }
}

fn ensure_table(conn: &Connection) -> Result<(), CatermError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS pro_state (
            id                    INTEGER PRIMARY KEY CHECK (id = 1),
            account_json          TEXT NOT NULL,
            refresh_token         TEXT NOT NULL,
            license_json          TEXT,
            token_payload         TEXT,
            token_signature       TEXT,
            token_key_version     INTEGER,
            last_seen_wall_clock  INTEGER NOT NULL DEFAULT 0,
            last_sync_at          INTEGER
        )",
    )
    .map_err(db_err)
}

struct StoredState {
    account: Value,
    refresh_token: String,
    license: Option<Value>,
    token: Option<(String, String, u32)>,
    last_seen: i64,
    last_sync_at: Option<i64>,
}

fn load_state(conn: &Connection) -> Result<Option<StoredState>, CatermError> {
    ensure_table(conn)?;
    conn.query_row(
        "SELECT account_json, refresh_token, license_json, token_payload, token_signature,
                token_key_version, last_seen_wall_clock, last_sync_at
         FROM pro_state WHERE id = 1",
        [],
        |r| {
            let account: String = r.get(0)?;
            let license: Option<String> = r.get(2)?;
            let payload: Option<String> = r.get(3)?;
            let signature: Option<String> = r.get(4)?;
            let version: Option<u32> = r.get(5)?;
            Ok(StoredState {
                account: serde_json::from_str(&account).unwrap_or(Value::Null),
                refresh_token: r.get(1)?,
                license: license.and_then(|l| serde_json::from_str(&l).ok()),
                token: match (payload, signature, version) {
                    (Some(p), Some(s), Some(v)) => Some((p, s, v)),
                    _ => None,
                },
                last_seen: r.get(6)?,
                last_sync_at: r.get(7)?,
            })
        },
    )
    .optional()
    .map_err(db_err)
}

/// Persists the pro session to the unencrypted `pro_cache.json` outside the vault so it
/// remains visible when the main vault is locked or the app is restarted.
fn persist_pro_cache(conn: &Connection) {
    if let Ok(Some(state)) = load_state(conn) {
        write_pro_cache(&state);
    }
}

fn save_session(conn: &Connection, session: &Session) -> Result<(), CatermError> {
    ensure_table(conn)?;
    let previous_account = load_state(conn)?
        .and_then(|s| account_from(&s.account))
        .map(|a| a.id);
    let same_account =
        previous_account.as_deref() == account_from(&session.account).map(|a| a.id).as_deref();
    let account_json = session.account.to_string();
    let license_json = session
        .license
        .as_ref()
        .filter(|l| !l.is_null())
        .map(|l| l.to_string());
    let token_payload = session.token.as_ref().map(|t| t.payload.clone());
    let token_signature = session.token.as_ref().map(|t| t.signature.clone());
    let token_key_version = session.token.as_ref().map(|t| t.key_version);
    if same_account {
        // Same account: keep the stored licence, overwrite it only when the server
        // sent one with this response.
        if let Some(lic) = &license_json {
            conn.execute(
                "UPDATE pro_state SET account_json = ?1, refresh_token = ?2, license_json = ?3,
                token_payload = ?4, token_signature = ?5, token_key_version = ?6,
                last_sync_at = ?7 WHERE id = 1",
                params![
                    account_json,
                    session.refresh_token,
                    lic,
                    token_payload,
                    token_signature,
                    token_key_version,
                    now()
                ],
            )
            .map_err(db_err)?;
        } else {
            conn.execute(
                "UPDATE pro_state SET account_json = ?1, refresh_token = ?2 WHERE id = 1",
                params![account_json, session.refresh_token],
            )
            .map_err(db_err)?;
        }
    } else {
        // Different (or first) account: the previous account's licence must not carry over,
        // but persist this session's licence/token when the server provided one.
        if let Some(lic) = &license_json {
            conn.execute(
                "INSERT OR REPLACE INTO pro_state (id, account_json, refresh_token, license_json,
                token_payload, token_signature, token_key_version, last_sync_at)
                VALUES (1, ?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    account_json,
                    session.refresh_token,
                    lic,
                    token_payload,
                    token_signature,
                    token_key_version,
                    now()
                ],
            )
            .map_err(db_err)?;
        } else {
            conn.execute(
                "INSERT OR REPLACE INTO pro_state (id, account_json, refresh_token) VALUES (1, ?1, ?2)",
                params![account_json, session.refresh_token],
            )
            .map_err(db_err)?;
        }
    }
    *ACCESS.lock() = Some((session.access_token.clone(), session.access_expires_at));
    // Mirror the full DB row (account + refresh_token + license + token) to
    // pro_cache.json so entitlement survives a vault lock or app restart.
    persist_pro_cache(conn);
    Ok(())
}

fn save_license(
    conn: &Connection,
    license: &Value,
    token: Option<&SignedToken>,
) -> Result<(), CatermError> {
    let license_json = if license.is_null() {
        None
    } else {
        Some(license.to_string())
    };
    conn.execute(
        "UPDATE pro_state SET license_json = ?1, token_payload = ?2, token_signature = ?3,
                              token_key_version = ?4, last_sync_at = ?5
         WHERE id = 1",
        params![
            license_json,
            token.map(|t| t.payload.clone()),
            token.map(|t| t.signature.clone()),
            token.map(|t| t.key_version),
            now()
        ],
    )
    .map_err(db_err)?;
    persist_pro_cache(conn);
    Ok(())
}

fn clear_local(conn: &Connection) -> Result<(), CatermError> {
    ensure_table(conn)?;
    conn.execute("DELETE FROM pro_state", []).map_err(db_err)?;
    *ACCESS.lock() = None;
    clear_pro_cache();
    Ok(())
}

fn open_db() -> Result<Connection, CatermError> {
    crate::db::open()
}

// ---- Access tokens ---------------------------------------------------------------------------

/// Returns a valid access token, rotating the refresh token when needed. A refused refresh
/// means the session was revoked (password reset, logout elsewhere): sign out locally.
fn access_token(conn: &Connection) -> Result<String, CatermError> {
    if let Some((token, exp)) = ACCESS.lock().clone()
        && exp > now() + 30
    {
        return Ok(token);
    }
    let state = load_state(conn)?.ok_or_else(|| pro_err("NOT_SIGNED_IN"))?;
    let (status, body) = request(
        "POST",
        "/auth/refresh",
        None,
        Some(&json!({ "refresh_token": state.refresh_token, "hwid": hwid()? })),
    )?;
    if status == 401 {
        // Refresh token refused: session revoked (password reset / logout elsewhere).
        clear_local(conn)?;
        return Err(pro_err("SESSION_EXPIRED"));
    }
    if status != 200 {
        // 5xx / 530 / network error: the server may be down. Keep the local session
        // (license + token) intact so offline entitlement still works; never clear.
        return Err(api_error(status, &body));
    }
    let session = parse_session(&body)?;
    save_session(conn, &session)?;
    Ok(session.access_token)
}

fn authed(
    conn: &Connection,
    method: &str,
    path: &str,
    body: Option<&Value>,
) -> Result<(u16, Value), CatermError> {
    let token = access_token(conn)?;
    let caterm_tok = signed_license_token(conn)?;
    let (status, value) =
        request_with_token(method, path, Some(&token), caterm_tok.as_deref(), body)?;
    if status == 401 {
        // Access token rejected (e.g. server secret rotated): refresh once and retry.
        *ACCESS.lock() = None;
        let token = access_token(conn)?;
        let caterm_tok = signed_license_token(conn)?;
        return request_with_token(method, path, Some(&token), caterm_tok.as_deref(), body);
    }
    Ok((status, value))
}

fn signed_license_token(conn: &Connection) -> Result<Option<String>, CatermError> {
    let state = load_state(conn)?;
    match state {
        Some(s) => match s.token {
            Some((payload, signature, version)) => {
                let tok = json!({
                    "payload": payload,
                    "signature": signature,
                    "key_version": version,
                });
                Ok(Some(tok.to_string()))
            }
            None => Ok(None),
        },
        None => Ok(None),
    }
}

// ---- Public API (called from Tauri commands) -------------------------------------------------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProStatus {
    pub signed_in: bool,
    /// Signed in on the lock screen; saved once the vault unlocks.
    pub pending: bool,
    pub account: Option<ProAccount>,
    pub license: Option<ProLicense>,
    pub license_key_masked: Option<String>,
    pub entitlement: Entitlement,
    pub last_sync_at: Option<i64>,
    /// False in builds without an embedded licence public key (dev builds, forks).
    pub key_configured: bool,
}

fn mask_license_key(license_json: Option<&Value>) -> Option<String> {
    let key = license_json?
        .get("license_key")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())?;
    let parts: Vec<&str> = key.split('-').collect();
    if let [prefix, random, check] = parts.as_slice()
        && !prefix.is_empty()
        && !random.is_empty()
        && !check.is_empty()
    {
        return Some(format!(
            "{prefix}-{}-{check}",
            "•".repeat(random.chars().count())
        ));
    }
    let chars: Vec<char> = key.chars().collect();
    if chars.len() <= 6 {
        return Some("•".repeat(chars.len()));
    }
    let head: String = chars.iter().take(4).collect();
    let tail: String = chars
        .iter()
        .rev()
        .take(2)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    Some(format!(
        "{head}{}{tail}",
        "•".repeat(chars.len().saturating_sub(6))
    ))
}

/// This device could not be activated: the account already uses `limit` devices.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceLimit {
    pub limit: i64,
    pub devices: Vec<ProDevice>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncOutcome {
    pub status: ProStatus,
    pub device_limit: Option<DeviceLimit>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountDetails {
    pub account: Option<ProAccount>,
    pub license: Option<ProLicense>,
    pub access: Option<ProAccess>,
    pub membership: Option<ProMembership>,
    pub devices: Vec<ProDevice>,
}

/// # Infallible: a reachability probe — an unreachable or disabled server *is* the answer
/// (`false`), so there is no separate error to report.
pub fn server_available() -> bool {
    matches!(request("GET", "/health", None, None), Ok((200, body)) if body.get("enabled").and_then(Value::as_bool) == Some(true))
}

pub fn register(email: &str, password: &str, name: &str, locale: &str) -> Result<(), CatermError> {
    let (status, body) = request(
        "POST",
        "/auth/register",
        None,
        Some(
            &json!({ "email": email.trim(), "password": password, "name": name.trim(), "locale": locale }),
        ),
    )?;
    if status == 201 {
        Ok(())
    } else {
        Err(api_error(status, &body))
    }
}

pub fn resend_verification(email: &str) -> Result<(), CatermError> {
    request(
        "POST",
        "/auth/resend-verification",
        None,
        Some(&json!({ "email": email.trim() })),
    )
    .map(|_| ())
}

pub fn forgot_password(email: &str, locale: &str) -> Result<(), CatermError> {
    request(
        "POST",
        "/auth/password/forgot",
        None,
        Some(&json!({ "email": email.trim(), "locale": locale })),
    )
    .map(|_| ())
}

/// Signs in. With the vault unlocked the session is saved immediately; on the lock screen it
/// waits in memory for [`commit_pending`].
pub fn login(email: &str, password: &str) -> Result<ProAccount, CatermError> {
    let hwid = hwid()?;
    let body = json!({
        "email": email.trim(),
        "password": password,
        "hwid": hwid,
        "device_name": device_name(),
        "os": std::env::consts::OS,
        "client_version": CLIENT_VERSION,
    });
    let (status, value) = request("POST", "/auth/login", None, Some(&body))?;
    if status != 200 {
        return Err(api_error(status, &value));
    }
    let session = parse_session(&value)?;
    let account = account_from(&session.account).ok_or_else(|| pro_err("BAD_RESPONSE"))?;
    if crate::vault::is_unlocked().unwrap_or(false) {
        save_session(&open_db()?, &session)?;
    } else {
        *PENDING.lock() = Some(session.clone());
        let state = StoredState {
            account: session.account.clone(),
            refresh_token: session.refresh_token.clone(),
            license: session.license.clone(),
            token: session
                .token
                .as_ref()
                .map(|t| (t.payload.clone(), t.signature.clone(), t.key_version)),
            last_seen: now(),
            last_sync_at: Some(now()),
        };
        write_pro_cache(&state);
    }
    Ok(account)
}

/// Saves a lock-screen sign-in into the now-unlocked vault. Returns false if there was none.
pub fn commit_pending() -> Result<bool, CatermError> {
    let pending_opt = PENDING.lock().take();
    if let Some(session) = pending_opt {
        save_session(&open_db()?, &session)?;
        return Ok(true);
    }
    // If the app was closed before unlocking the vault, in-memory PENDING was lost.
    // Recover the cached session from pro_cache.json if pro_state is empty.
    let conn = open_db()?;
    if load_state(&conn)?.is_none()
        && let Some(cached) = read_pro_cache()
    {
        let session = Session {
            account: cached.account,
            refresh_token: cached.refresh_token,
            access_token: String::new(),
            access_expires_at: 0,
            license: cached.license,
            token: cached.token.map(|(p, s, v)| SignedToken {
                payload: p,
                signature: s,
                key_version: v,
            }),
        };
        save_session(&conn, &session)?;
        return Ok(true);
    }
    Ok(false)
}

/// Pure backend gate decision, separated for tests.
///
/// Any `Entitlement::Valid` is enough: `evaluate` already proved the signature, the CATERM
/// SKU, the HWID, the expiry and the clock-rollback guard before producing it (v2 lifetime
/// keys carry `tier: "lifetime"`, members carry `tier: "team"`). Everything else — no token,
/// expired, clock rollback, invalid signature/device/key — is denied.
fn gate_entitlement(entitlement: &Entitlement) -> Result<(), CatermError> {
    match entitlement {
        Entitlement::Valid { .. } => Ok(()),
        _ => Err(pro_err("PRO_REQUIRED")),
    }
}

/// # Infallible: returns false when status check fails or unentitled.
pub fn is_pro() -> bool {
    // Only a server-issued, Ed25519-signed, HWID-bound token can grant Pro (see `evaluate`).
    // No unsigned local file or hardcoded account may short-circuit this.
    status()
        .map(|s| gate_entitlement(&s.entitlement).is_ok())
        .unwrap_or(false)
}

/// Backend gate for every Pro-only command. Fails closed: no licence, expired token, clock
/// rollback, invalid/other-device token or a failed status read all return
/// `CatermError::Pro("PRO_REQUIRED")` before the feature does any work.
///
/// The UI `ProGate` hides Pro screens, but only this check protects the command itself when
/// the webview is bypassed or the frontend store is edited.
pub fn require_pro() -> Result<(), CatermError> {
    let status = status()?;
    gate_entitlement(&status.entitlement)
}

/// Offline status: what this device is entitled to right now, from the stored signed token.
pub fn status() -> Result<ProStatus, CatermError> {
    if !crate::vault::is_unlocked().unwrap_or(false) {
        // A sign-in made on the lock screen (PENDING) may already carry the server's
        // licence/token — serve it so Pro works before the vault unlocks.
        let pending = PENDING.lock().as_ref().cloned();
        if let Some(pending) = pending {
            let pending_account = account_from(&pending.account);
            let license = pending
                .license
                .as_ref()
                .and_then(|l| serde_json::from_value(l.clone()).ok());
            let token = pending
                .token
                .as_ref()
                .map(|t| (t.payload.as_str(), t.signature.as_str(), t.key_version));
            let hwid = hwid().unwrap_or_default();
            let (entitlement, _) = evaluate(token, public_key, &hwid, now(), now());
            return Ok(ProStatus {
                signed_in: true,
                pending: true,
                account: pending_account,
                license,
                license_key_masked: mask_license_key(pending.license.as_ref()),
                entitlement,
                last_sync_at: pending
                    .token
                    .as_ref()
                    .map(|_| now())
                    .or_else(|| pending.license.as_ref().map(|_| now())),
                key_configured: key_configured(),
            });
        }

        // No in-memory sign-in: the persisted Pro session survives the vault lock
        // (Option 3) — serve cached Pro status from pro_cache.json.
        if let Some(cached) = read_pro_cache() {
            let hwid = hwid().unwrap_or_default();
            let token = cached
                .token
                .as_ref()
                .map(|(p, s, v)| (p.as_str(), s.as_str(), *v));
            let (entitlement, _) = evaluate(token, public_key, &hwid, cached.last_seen, now());
            return Ok(ProStatus {
                signed_in: true,
                pending: false,
                account: account_from(&cached.account),
                license: cached
                    .license
                    .as_ref()
                    .and_then(|l| serde_json::from_value(l.clone()).ok()),
                license_key_masked: mask_license_key(cached.license.as_ref()),
                entitlement,
                last_sync_at: cached.last_sync_at,
                key_configured: key_configured(),
            });
        }

        return Ok(ProStatus {
            signed_in: false,
            pending: false,
            account: None,
            license: None,
            license_key_masked: None,
            entitlement: Entitlement::None,
            last_sync_at: None,
            key_configured: key_configured(),
        });
    }
    let conn = open_db()?;
    let Some(state) = load_state(&conn)? else {
        return Ok(ProStatus {
            signed_in: false,
            pending: false,
            account: None,
            license: None,
            license_key_masked: None,
            entitlement: Entitlement::None,
            last_sync_at: None,
            key_configured: key_configured(),
        });
    };
    let hwid = hwid()?;
    let token = state
        .token
        .as_ref()
        .map(|(p, s, v)| (p.as_str(), s.as_str(), *v));
    let (entitlement, seen) = evaluate(token, public_key, &hwid, state.last_seen, now());
    if seen != state.last_seen {
        conn.execute(
            "UPDATE pro_state SET last_seen_wall_clock = ?1 WHERE id = 1",
            params![seen],
        )
        .map_err(db_err)?;
    }
    Ok(ProStatus {
        signed_in: !state.refresh_token.is_empty(),
        pending: false,
        account: account_from(&state.account),
        license: state
            .license
            .as_ref()
            .and_then(|l| serde_json::from_value(l.clone()).ok()),
        license_key_masked: mask_license_key(state.license.as_ref()),
        entitlement,
        last_sync_at: state.last_sync_at,
        key_configured: key_configured(),
    })
}

fn apply_license_response(
    conn: &Connection,
    status: u16,
    body: &Value,
) -> Result<SyncOutcome, CatermError> {
    if status == 409 && body.get("error").and_then(Value::as_str) == Some("DEVICE_LIMIT_EXCEEDED") {
        let limit = DeviceLimit {
            limit: body
                .get("device_limit")
                .and_then(Value::as_i64)
                .unwrap_or(1),
            devices: parse(body, "devices").unwrap_or_default(),
        };
        return Ok(SyncOutcome {
            status: self::status()?,
            device_limit: Some(limit),
        });
    }
    if !(200..300).contains(&status) {
        return Err(api_error(status, body));
    }
    let license = body.get("license").cloned().unwrap_or(Value::Null);
    let token: Option<SignedToken> = body
        .get("token")
        .filter(|t| !t.is_null())
        .and_then(|t| serde_json::from_value(t.clone()).ok());
    save_license(conn, &license, token.as_ref())?;
    Ok(SyncOutcome {
        status: self::status()?,
        device_limit: None,
    })
}

/// D4 (serial-only v2.1.50): GCC issues a 30-day serial token and the app asks the licence
/// server again only in the token's last 7 days, so opening CATerm often costs the server
/// nothing — about one request per device per month. With today's 14-day tokens renewal starts
/// on day 7.
const RENEW_WINDOW_SECS: i64 = 7 * 24 * 3600;

/// What [`sync`] has to do, decided without the network so it can be tested.
#[derive(Debug, PartialEq)]
enum SyncAction {
    /// No serial on this device, or the stored one was revoked/released: nothing to renew.
    Nothing,
    /// The token is valid for more than [`RENEW_WINDOW_SECS`]: serve it, no request.
    Fresh,
    /// Renew through `POST /api/v1/licenses/verify`.
    Renew,
    /// HOLD(serial-v1): a session left by the account sign-in of builds before 2.1.50. This
    /// build never calls the account API: the session is dropped locally (Free) and the user
    /// enters a serial in Settings -> Pro.
    DropAccountSession,
}

fn sync_action(state: Option<&StoredState>, entitlement: &Entitlement, now: i64) -> SyncAction {
    let Some(state) = state else {
        return SyncAction::Nothing;
    };
    if !state.refresh_token.is_empty() {
        return SyncAction::DropAccountSession;
    }
    let has_key = state
        .license
        .as_ref()
        .and_then(|l| l.get("license_key"))
        .and_then(Value::as_str)
        .is_some();
    if !has_key {
        return SyncAction::Nothing;
    }
    match entitlement {
        Entitlement::Valid { expires_at, .. } if expires_at - now > RENEW_WINDOW_SECS => {
            SyncAction::Fresh
        }
        // Last 7 days, ran out (e.g. offline for a month), or the clock went backwards.
        Entitlement::Valid { .. }
        | Entitlement::Expired
        | Entitlement::RevalidationRequired { .. } => SyncAction::Renew,
        // A build without the public key can never verify a token: asking is pointless.
        Entitlement::Invalid { reason } if reason == "KEY_NOT_CONFIGURED" => SyncAction::Nothing,
        // Database copied from another machine, or a damaged token: one verify settles it.
        Entitlement::Invalid { .. } => SyncAction::Renew,
        // Serial kept without a token: it was revoked, refunded or released earlier. Activating
        // again is explicit (Settings -> Pro), so a revoked serial does not call on every launch.
        Entitlement::None => SyncAction::Nothing,
    }
}

/// Renews the serial token when `sync_action` says so; otherwise returns the local status
/// without touching the network. Called when the vault opens and, at most once an hour, when the
/// window becomes active again.
pub fn sync() -> Result<SyncOutcome, CatermError> {
    let conn = open_db()?;
    let state = load_state(&conn)?;
    let entitlement = match &state {
        Some(state) => {
            let token = state
                .token
                .as_ref()
                .map(|(p, s, v)| (p.as_str(), s.as_str(), *v));
            evaluate(token, public_key, &hwid()?, state.last_seen, now()).0
        }
        None => Entitlement::None,
    };
    match (sync_action(state.as_ref(), &entitlement, now()), state) {
        (SyncAction::Renew, Some(state)) => refresh_license_key(&conn, &state),
        (SyncAction::DropAccountSession, _) => {
            clear_local(&conn)?;
            Ok(SyncOutcome {
                status: self::status()?,
                device_limit: None,
            })
        }
        _ => Ok(SyncOutcome {
            status: self::status()?,
            device_limit: None,
        }),
    }
    // HOLD(serial-v1): account heartbeat of builds before 2.1.50.
    // let body = device_body(&hwid()?);
    // let (status, value) = authed(&conn, "POST", "/license/heartbeat", Some(&body))?;
    // apply_license_response(&conn, status, &value)
}

pub fn start_trial() -> Result<SyncOutcome, CatermError> {
    let conn = open_db()?;
    let body = device_body(&hwid()?);
    let (status, value) = authed(&conn, "POST", "/license/trial", Some(&body))?;
    apply_license_response(&conn, status, &value)
}

/// Redeems a license key through GCC's core API (`POST /api/v1/licenses/activate`, GCC License
/// v2). No account is needed. The key is never trusted on the client: the server validates it,
/// binds it to this device and returns an Ed25519 `signed_token`, which is verified here before
/// it is stored and again by `status()` on every launch. Fails closed — no valid signed token,
/// no Pro.
pub fn activate_license_key(key: &str) -> Result<ProStatus, CatermError> {
    let clean_key = key.trim().to_uppercase();
    if clean_key.is_empty() {
        return Err(pro_err("INVALID_LICENSE_KEY"));
    }
    // Cheap shape check only (CA[PRODUCT][TIER]-[RAND6]-[CK]); it is NOT an entitlement check.
    let parts: Vec<&str> = clean_key.split('-').collect();
    let [prefix, random, check] = parts.as_slice() else {
        return Err(pro_err("INVALID_LICENSE_KEY_FORMAT"));
    };
    if prefix.len() != 6 || random.len() != 6 || check.len() != 1 {
        return Err(pro_err("INVALID_LICENSE_KEY_FORMAT"));
    }
    if !prefix.starts_with("CA") {
        return Err(pro_err("INVALID_LICENSE_KEY"));
    }
    if !clean_key
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-')
    {
        return Err(pro_err("INVALID_LICENSE_KEY"));
    }

    let conn = open_db()?;
    ensure_table(&conn)?;
    let hwid = hwid()?;
    let body = json!({
        "license_key": clean_key,
        "device_id": hwid,
        "device_name": device_name(),
        "platform": std::env::consts::OS,
    });
    let (status, value) = core_request("/licenses/activate", Some(&body))?;
    if status != 200 {
        return Err(serial_error(status, &value));
    }
    let data = value.get("data").cloned().unwrap_or(Value::Null);
    store_core_grant(&conn, &clean_key, &data, &hwid)?;
    self::status()
}

/// Refreshes a license-key (no account) activation through `POST /api/v1/licenses/verify`,
/// which returns a new `signed_token` (lifetime set by GCC) while the licence is valid on this
/// device. Called by [`sync`] only inside the renewal window.
fn refresh_license_key(conn: &Connection, state: &StoredState) -> Result<SyncOutcome, CatermError> {
    let key = state
        .license
        .as_ref()
        .and_then(|l| l.get("license_key"))
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| pro_err("NOT_SIGNED_IN"))?;
    let hwid = hwid()?;
    let (status, value) = core_request(
        "/licenses/verify",
        Some(&json!({ "license_key": key, "device_id": hwid })),
    )?;
    if status != 200 {
        return Err(serial_error(status, &value));
    }
    let data = value.get("data").cloned().unwrap_or(Value::Null);
    let valid = data.get("valid").and_then(Value::as_bool) == Some(true);
    let registered = data.get("device_registered").and_then(Value::as_bool) == Some(true);
    if !valid || !registered {
        // Revoked, refunded, expired or device removed: drop the token so Pro ends now.
        save_key_license(conn, &license_view(&key, &data, false), None)?;
        return Ok(SyncOutcome {
            status: self::status()?,
            device_limit: None,
        });
    }
    store_core_grant(conn, &key, &data, &hwid)?;
    Ok(SyncOutcome {
        status: self::status()?,
        device_limit: None,
    })
}

/// Verifies the core API's `signed_token` for this device and stores it. Nothing is stored
/// unless the token verifies against the compiled-in public key.
fn store_core_grant(
    conn: &Connection,
    key: &str,
    data: &Value,
    hwid: &str,
) -> Result<(), CatermError> {
    let token: SignedToken = data
        .get("signed_token")
        .filter(|t| !t.is_null())
        .and_then(|t| serde_json::from_value(t.clone()).ok())
        .ok_or_else(|| pro_err("LICENSE_SIGNING_UNAVAILABLE"))?;
    let (entitlement, _) = evaluate(
        Some((
            token.payload.as_str(),
            token.signature.as_str(),
            token.key_version,
        )),
        public_key,
        hwid,
        now(),
        now(),
    );
    if let Entitlement::Invalid { reason } | Entitlement::RevalidationRequired { reason } =
        &entitlement
    {
        return Err(pro_err(format!("INVALID_LICENSE_TOKEN: {reason}")));
    }
    if entitlement == Entitlement::Expired {
        return Err(pro_err("LICENSE_EXPIRED"));
    }
    save_key_license(conn, &license_view(key, data, true), Some(&token))
}

/// Display-only licence info for the UI. Never used to decide entitlement.
fn license_view(key: &str, data: &Value, active: bool) -> Value {
    json!({
        "status": if active { "active" } else { data.get("status").and_then(Value::as_str).unwrap_or("inactive") },
        "tier": data.get("plan_tier").cloned().unwrap_or(Value::Null),
        "license_key": key,
        "current_period_end": data.get("expires_at").cloned().unwrap_or(Value::Null),
        "max_devices": data.get("max_devices").cloned().unwrap_or(Value::Null),
    })
}

/// Upserts the licence + token. Keeps an existing account session (if any) untouched; without
/// one the row has an empty refresh token, which marks a license-key-only activation.
fn save_key_license(
    conn: &Connection,
    license: &Value,
    token: Option<&SignedToken>,
) -> Result<(), CatermError> {
    ensure_table(conn)?;
    conn.execute(
        "INSERT INTO pro_state (id, account_json, refresh_token, license_json, token_payload,
                                token_signature, token_key_version, last_sync_at)
         VALUES (1, 'null', '', ?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(id) DO UPDATE SET license_json = excluded.license_json,
             token_payload = excluded.token_payload, token_signature = excluded.token_signature,
             token_key_version = excluded.token_key_version, last_sync_at = excluded.last_sync_at",
        params![
            license.to_string(),
            token.map(|t| t.payload.clone()),
            token.map(|t| t.signature.clone()),
            token.map(|t| t.key_version),
            now()
        ],
    )
    .map_err(db_err)?;
    persist_pro_cache(conn);
    Ok(())
}

/// Core API errors are `{ success: false, error: { message } }`.
fn core_error(status: u16, body: &Value) -> CatermError {
    let message = body
        .get("error")
        .and_then(|e| e.get("message").or(Some(e)))
        .and_then(Value::as_str);
    match (status, message) {
        (404, _) => pro_err("LICENSE_NOT_FOUND"),
        // GCC's wording is English prose; the UI translates only the code.
        (_, Some(m)) if m.to_ascii_lowercase().contains("device limit") => {
            pro_err("DEVICE_LIMIT_EXCEEDED")
        }
        (_, Some(m)) => pro_err(m.to_string()),
        _ => pro_err(format!("HTTP_{status}")),
    }
}

/// [`core_error`] for the serial endpoints, with GCC's remaining prose turned into codes the UI
/// translates: a licence that is not active ("license berstatus: revoked"), one past its date,
/// and server failures, whose text is not meant for users.
fn serial_error(status: u16, body: &Value) -> CatermError {
    let message = body
        .pointer("/error/message")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if status >= 500 {
        pro_err(format!("HTTP_{status}"))
    } else if message.starts_with("license berstatus") {
        pro_err("LICENSE_INACTIVE")
    } else if message == "license sudah kedaluwarsa" {
        pro_err("LICENSE_EXPIRED")
    } else {
        core_error(status, body)
    }
}

pub fn account_details() -> Result<AccountDetails, CatermError> {
    let conn = open_db()?;
    let (status, body) = authed(&conn, "GET", &format!("/account?hwid={}", hwid()?), None)?;
    if status != 200 {
        return Err(api_error(status, &body));
    }
    Ok(AccountDetails {
        account: body.get("account").and_then(account_from),
        license: parse(&body, "license"),
        access: parse(&body, "access"),
        membership: parse(&body, "membership"),
        devices: parse(&body, "devices").unwrap_or_default(),
    })
}

pub fn revoke_device(device_id: &str) -> Result<(), CatermError> {
    let conn = open_db()?;
    let path = format!("/license/devices/{}/revoke", path_id(device_id)?);
    let (status, body) = authed(&conn, "POST", &path, None)?;
    if status == 204 || status == 200 {
        Ok(())
    } else {
        Err(api_error(status, &body))
    }
}

// ---- Hosted AI (OmniRoute, via GCC's pooled proxy) --------------------------------------------

/// The signed-in account's hosted-AI pool for the current period. `entitled` mirrors the
/// `ai_hosted` feature; `pooled` is true when the quota belongs to a team owner rather than
/// this account's own license.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase", deserialize = "snake_case"))]
pub struct ProAiUsage {
    pub enabled: bool,
    pub entitled: bool,
    pub pooled: bool,
    pub period: String,
    pub used: i64,
    pub limit: i64,
    pub remaining: i64,
    pub resets_at: i64,
}

pub fn ai_usage() -> Result<ProAiUsage, CatermError> {
    let conn = open_db()?;
    let (status, body) = authed(&conn, "GET", "/ai/usage", None)?;
    if status != 200 {
        return Err(api_error(status, &body));
    }
    serde_json::from_value(body).map_err(|_| pro_err("BAD_RESPONSE"))
}

/// Sends an OpenAI-compatible chat payload through GCC's `/ai/chat/completions`, which counts
/// the request against the pooled quota and forwards it to OmniRoute with the server's own
/// key — this device never sees the upstream URL or key. `payload` should carry `messages` and
/// may omit `model`; the server assigns the pooled model. Returns the raw OpenAI-shaped
/// response body (not the extracted text), so callers can reuse existing parsers.
pub(crate) fn ai_chat_completion(payload: &Value) -> Result<Value, CatermError> {
    let conn = open_db()?;
    let (status, body) = authed(&conn, "POST", "/ai/chat/completions", Some(payload))?;
    if status != 200 {
        return Err(api_error(status, &body));
    }
    Ok(body)
}

// ---- Team ------------------------------------------------------------------------------------

fn team_call(method: &str, path: &str, body: Option<&Value>) -> Result<ProTeamView, CatermError> {
    let conn = open_db()?;
    let (status, value) = authed(&conn, method, path, body)?;
    if !(200..300).contains(&status) {
        return Err(api_error(status, &value));
    }
    serde_json::from_value(value).map_err(|_| pro_err("BAD_RESPONSE"))
}

pub fn team() -> Result<ProTeamView, CatermError> {
    team_call("GET", "/team", None)
}

/// Invites `email` to the signed-in owner's team; `locale` is used for the invite email when
/// the invitee has no account yet.
pub fn team_invite(email: &str, locale: &str) -> Result<ProTeamView, CatermError> {
    team_call(
        "POST",
        "/team/invites",
        Some(&json!({ "email": email.trim(), "locale": locale })),
    )
}

pub fn team_cancel_invite(invite_id: &str) -> Result<ProTeamView, CatermError> {
    team_call(
        "DELETE",
        &format!("/team/invites/{}", path_id(invite_id)?),
        None,
    )
}

pub fn team_remove_member(account_id: &str) -> Result<ProTeamView, CatermError> {
    team_call(
        "DELETE",
        &format!("/team/members/{}", path_id(account_id)?),
        None,
    )
}

/// Joining or leaving changes what this device may do: callers should [`sync`] afterwards.
pub fn team_accept(invitation_id: &str) -> Result<ProTeamView, CatermError> {
    team_call(
        "POST",
        &format!("/team/invitations/{}/accept", path_id(invitation_id)?),
        None,
    )
}

pub fn team_decline(invitation_id: &str) -> Result<ProTeamView, CatermError> {
    team_call(
        "POST",
        &format!("/team/invitations/{}/decline", path_id(invitation_id)?),
        None,
    )
}

pub fn team_leave() -> Result<ProTeamView, CatermError> {
    team_call("POST", "/team/leave", None)
}

// ---- Cloud Vault Sync ------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CloudVault {
    pub encrypted_blob: String,
    pub version: i64,
    pub checksum: String,
    pub updated_at: i64,
}

pub fn push_cloud_vault(encrypted_blob: &str, checksum: &str) -> Result<(), CatermError> {
    let conn = open_db()?;
    let body = json!({
        "encrypted_blob": encrypted_blob,
        "checksum": checksum,
        "version": 1,
    });
    let (status, value) = authed(&conn, "PUT", "/vault", Some(&body))?;
    if !(200..300).contains(&status) {
        return Err(api_error(status, &value));
    }
    Ok(())
}

pub fn pull_cloud_vault() -> Result<Option<CloudVault>, CatermError> {
    let conn = open_db()?;
    let (status, value) = authed(&conn, "GET", "/vault", None)?;
    if status == 404 {
        return Ok(None);
    }
    if !(200..300).contains(&status) {
        return Err(api_error(status, &value));
    }
    let vault: CloudVault = serde_json::from_value(value).map_err(|_| pro_err("BAD_RESPONSE"))?;
    Ok(Some(vault))
}

/// Integrates local and cloud zero-knowledge vault sync.
pub fn sync_vault() -> Result<bool, CatermError> {
    let st = status()?;
    if !st.signed_in {
        return Ok(false);
    }

    let has_cloud_sync = match &st.entitlement {
        Entitlement::Valid { features, .. } => features.iter().any(|f| f == "cloud_sync"),
        _ => false,
    };
    if !has_cloud_sync {
        return Ok(false);
    }

    let sync_key = crate::vault::get_active_sync_key()?;
    let local_blob = crate::backup::export_encrypted_backup_with_dek(&sync_key)?;

    let mut hasher = Sha256::new();
    hasher.update(local_blob.as_bytes());
    let local_checksum = hex::encode(hasher.finalize());

    let remote = pull_cloud_vault()?;

    match remote {
        Some(cloud) => {
            if cloud.checksum == local_checksum {
                // In sync
                Ok(true)
            } else {
                // Cloud exists with different content: import cloud backup into local
                if let Ok(count) = crate::backup::import_encrypted_backup_with_dek(
                    &cloud.encrypted_blob,
                    &sync_key,
                ) {
                    if count > 0 {
                        // Re-export merged local state and upload if needed
                        if let Ok(merged_blob) =
                            crate::backup::export_encrypted_backup_with_dek(&sync_key)
                        {
                            let mut merged_hasher = Sha256::new();
                            merged_hasher.update(merged_blob.as_bytes());
                            let merged_sum = hex::encode(merged_hasher.finalize());
                            if merged_sum != cloud.checksum {
                                push_cloud_vault(&merged_blob, &merged_sum)?;
                            }
                        }
                    }
                    Ok(true)
                } else {
                    // Fallback: upload local blob to cloud if cloud blob couldn't be decrypted with this sync_key
                    push_cloud_vault(&local_blob, &local_checksum)?;
                    Ok(true)
                }
            }
        }
        None => {
            // Cloud is empty: upload local blob
            push_cloud_vault(&local_blob, &local_checksum)?;
            Ok(true)
        }
    }
}

/// Body for `POST /licenses/deactivate`. Only a licence-key-only activation (empty refresh
/// token) frees its device slot this way; an account session signs out through `/auth/logout`.
fn key_deactivation_body(state: &StoredState, hwid: &str) -> Option<Value> {
    if !state.refresh_token.is_empty() {
        return None;
    }
    let key = state.license.as_ref()?.get("license_key")?.as_str()?;
    Some(json!({ "license_key": key, "device_id": hwid }))
}

/// Decides from the answer to `POST /licenses/deactivate` (`None` = server not reached) whether
/// the serial may be forgotten here. `Ok` = the slot is free: released now or earlier (GCC
/// answers 200 to both), or the server does not know the serial (its own JSON 404, not one from
/// a proxy). Any other answer is an error and the serial must be kept, or its slot would stay
/// taken with nothing left on this device to release it.
fn release_result(answer: Option<(u16, &Value)>) -> Result<(), CatermError> {
    match answer {
        Some((200..=299, body)) if body.is_object() => Ok(()),
        Some((404, body)) if body.get("error").is_some() => Ok(()),
        None | Some((500.., _)) => Err(pro_err("RELEASE_OFFLINE")),
        Some((status, _)) => Err(pro_err(format!("HTTP_{status}"))),
    }
}

/// "Release this device": frees the serial's device slot on the server, then forgets the serial
/// and token here. When the server cannot be reached or does not confirm, nothing is cleared and
/// the error says so (`RELEASE_OFFLINE`), so the user can try again online. An account session
/// of older builds, or a row without a serial, is only forgotten locally, without a request.
pub fn logout() -> Result<(), CatermError> {
    *PENDING.lock() = None;
    let conn = open_db()?;
    // HOLD(serial-v1): an account session of builds before 2.1.50 is only forgotten locally;
    // v2.1.50 never calls /auth/*. Before, an `else if !state.refresh_token.is_empty()` branch
    // revoked it on the server:
    let hwid = hwid();
    if let Some(state) = load_state(&conn)?
        && let Some(body) = key_deactivation_body(&state, hwid.as_deref().unwrap_or_default())
    {
        hwid?; // without the device id the server could not free this slot
        let answer = core_request("/licenses/deactivate", Some(&body)).ok();
        release_result(answer.as_ref().map(|(status, body)| (*status, body)))?;
        // {
        //     let _ = request(
        //         "POST",
        //         "/auth/logout",
        //         None,
        //         Some(&json!({ "refresh_token": state.refresh_token })),
        //     );
        // }
    }
    clear_local(&conn)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    /// Regression (C-2): an unsigned token plus a hand-edited license JSON in the local cache
    /// must never grant Pro. Only a server Ed25519 signature may.
    #[test]
    fn forged_unsigned_token_with_active_license_json_is_not_pro() {
        let forged_token = Some(("anything", "", 0u32));
        let forged_license = json!({ "status": "active", "entitled": true, "tier": "pro" });
        // The licence JSON is stored next to the token; it must play no part in the decision.
        let _ = &forged_license;
        let (ent, _) = evaluate(forged_token, public_key, "hwid", 0, 0);
        assert!(
            !matches!(ent, Entitlement::Valid { .. }),
            "forged cache granted Pro: {ent:?}"
        );
    }

    fn v2_token(hwid: &str, exp: i64, products: &[&str]) -> (String, String) {
        let payload =
            json!({ "v": 2, "lic_id": "l", "sku": products.first().copied().unwrap_or(""),
            "products": products, "tier": "lifetime", "features": ["pro"], "hwid": hwid,
            "max_devices": 1, "iat": 0, "exp": exp, "lic_exp": 0, "nonce": "n" })
            .to_string();
        let sig = STANDARD.encode(key().sign(payload.as_bytes()).to_bytes());
        (payload, sig)
    }

    fn test_key(_: u32) -> Option<VerifyingKey> {
        Some(key().verifying_key())
    }

    #[test]
    fn v2_token_for_caterm_is_pro() {
        let (p, s) = v2_token("dev", 1_000, &["CATERM"]);
        let (ent, _) = evaluate(Some((&p, &s, 1)), test_key, "dev", 0, 10);
        assert!(matches!(ent, Entitlement::Valid { .. }), "{ent:?}");
    }

    #[test]
    fn v2_all_access_founder_token_is_pro() {
        let (p, s) = v2_token("dev", 1_000, &["CATERM", "CAMARK", "CASHELL"]);
        let (ent, _) = evaluate(Some((&p, &s, 1)), test_key, "dev", 0, 10);
        assert!(matches!(ent, Entitlement::Valid { .. }), "{ent:?}");
    }

    #[test]
    fn v2_token_for_another_product_is_not_pro() {
        let (p, s) = v2_token("dev", 1_000, &["CASHELL"]);
        let (ent, _) = evaluate(Some((&p, &s, 1)), test_key, "dev", 0, 10);
        assert_eq!(
            ent,
            Entitlement::Invalid {
                reason: "OTHER_PRODUCT".into()
            }
        );
    }

    #[test]
    fn v2_token_with_tampered_products_is_not_pro() {
        let (p, s) = v2_token("dev", 1_000, &["CASHELL"]);
        let forged = p.replace("CASHELL", "CATERM");
        let (ent, _) = evaluate(Some((&forged, &s, 1)), test_key, "dev", 0, 10);
        assert!(!matches!(ent, Entitlement::Valid { .. }), "{ent:?}");
    }

    fn key() -> SigningKey {
        SigningKey::from_bytes(&[7u8; 32])
    }

    fn token(hwid: &str, exp: i64) -> (String, String) {
        let payload = json!({ "lic_id": "l", "account_id": "a", "hwid": hwid, "tier": "pro",
            "features": ["cloud_sync"], "iat": 0, "exp": exp, "nonce": "n" })
        .to_string();
        let sig = STANDARD.encode(key().sign(payload.as_bytes()).to_bytes());
        (payload, sig)
    }

    fn eval(payload: &str, sig: &str, hwid: &str, last_seen: i64, now: i64) -> (Entitlement, i64) {
        let vk = key().verifying_key();
        evaluate(
            Some((payload, sig, 1)),
            |v| (v == 1).then_some(vk),
            hwid,
            last_seen,
            now,
        )
    }

    #[test]
    fn valid_token_is_valid_and_ratchets_last_seen() {
        let (p, s) = token("dev", 2_000);
        let (ent, seen) = eval(&p, &s, "dev", 900, 1_000);
        assert!(matches!(
            ent,
            Entitlement::Valid {
                expires_at: 2_000,
                ..
            }
        ));
        assert_eq!(seen, 1_000);
    }

    #[test]
    fn expired_token_is_expired() {
        let (p, s) = token("dev", 2_000);
        assert_eq!(eval(&p, &s, "dev", 0, 2_000).0, Entitlement::Expired);
    }

    #[test]
    fn tampered_payload_is_invalid() {
        let (p, s) = token("dev", 2_000);
        let forged = p.replace("2000", "9999999999");
        assert_eq!(
            eval(&forged, &s, "dev", 0, 1_000).0,
            Entitlement::Invalid {
                reason: "BAD_SIGNATURE".into()
            }
        );
    }

    #[test]
    fn token_from_another_machine_is_invalid() {
        let (p, s) = token("other", 2_000);
        assert_eq!(
            eval(&p, &s, "dev", 0, 1_000).0,
            Entitlement::Invalid {
                reason: "OTHER_DEVICE".into()
            }
        );
    }

    #[test]
    fn clock_rolled_back_requires_revalidation() {
        let (p, s) = token("dev", 10_000);
        // Last seen at 5000, now claims 1000: far beyond NTP drift.
        let (ent, seen) = eval(&p, &s, "dev", 5_000, 1_000);
        assert_eq!(
            ent,
            Entitlement::RevalidationRequired {
                reason: "CLOCK_ROLLBACK".into()
            }
        );
        assert_eq!(seen, 5_000, "last_seen never moves backwards");
        // Small NTP corrections are tolerated.
        assert!(matches!(
            eval(&p, &s, "dev", 5_000, 4_900).0,
            Entitlement::Valid { .. }
        ));
    }

    #[test]
    fn unknown_key_version_is_invalid() {
        let (p, s) = token("dev", 2_000);
        let (ent, _) = evaluate(Some((&p, &s, 9)), |_| None, "dev", 0, 1_000);
        assert_eq!(
            ent,
            Entitlement::Invalid {
                reason: "KEY_NOT_CONFIGURED".into()
            }
        );
    }

    #[test]
    fn no_token_means_none() {
        assert_eq!(evaluate(None, |_| None, "dev", 0, 0).0, Entitlement::None);
    }

    #[test]
    fn server_error_codes_become_pro_errors() {
        let err = api_error(401, &json!({ "error": "INVALID_CREDENTIALS" }));
        assert_eq!(err.code(), "CAT-PRO-000");
        assert_eq!(err.to_string(), "pro: INVALID_CREDENTIALS");
        assert_eq!(api_error(502, &Value::Null).to_string(), "pro: HTTP_502");
    }

    #[test]
    fn member_token_carries_team_tier() {
        let payload = json!({ "lic_id": "owner-lic", "account_id": "m", "hwid": "dev", "tier": "team",
            "features": ["ai_hosted", "team_space"], "team_id": "t1", "iat": 0, "exp": 2_000, "nonce": "n" })
        .to_string();
        let sig = STANDARD.encode(key().sign(payload.as_bytes()).to_bytes());
        match eval(&payload, &sig, "dev", 0, 1_000).0 {
            Entitlement::Valid { tier, features, .. } => {
                assert_eq!(tier, "team");
                assert_eq!(features, vec!["ai_hosted", "team_space"]);
            }
            other => panic!("expected valid, got {other:?}"),
        }
    }

    #[test]
    fn team_view_parses_server_shape() {
        let body = json!({
            "owned": { "id": "t", "active": true,
                "members": [{ "account_id": "a", "email": "m@x.io", "name": "M", "joined_at": 1, "active_devices": 1 }],
                "invites": [{ "id": "i", "email": "n@x.io", "invited_at": 2, "expires_at": 3 }] },
            "can_invite": true, "max_members": 6, "membership": null,
            "invitations": [{ "id": "j", "owner": { "email": "o@x.io", "name": "" }, "invited_at": 4, "expires_at": 5 }]
        });
        let view: ProTeamView = serde_json::from_value(body).unwrap();
        assert_eq!(view.owned.as_ref().unwrap().members[0].active_devices, 1);
        assert_eq!(view.invitations[0].owner.email, "o@x.io");
        let out = serde_json::to_value(&view).unwrap();
        assert_eq!(out["maxMembers"], 6);
        assert_eq!(out["owned"]["members"][0]["activeDevices"], 1);
    }

    #[test]
    fn path_ids_are_restricted() {
        assert!(path_id("0b8f5a8e-1c2d-4e5f-8a9b-0c1d2e3f4a5b").is_ok());
        for bad in ["", "../account", "a/b", "a?b=c", "a b"] {
            assert!(path_id(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn core_device_limit_message_becomes_translatable_code() {
        let body = json!({ "success": false, "error": { "message": "maximum device limit reached (max 3 devices)" } });
        assert_eq!(
            core_error(400, &body).to_string(),
            pro_err("DEVICE_LIMIT_EXCEEDED").to_string()
        );
    }

    #[test]
    fn core_other_messages_pass_through() {
        let body = json!({ "success": false, "error": { "message": "license sudah kedaluwarsa" } });
        assert_eq!(
            core_error(400, &body).to_string(),
            pro_err("license sudah kedaluwarsa").to_string()
        );
    }

    fn stored(refresh_token: &str, license: Option<Value>) -> StoredState {
        StoredState {
            account: Value::Null,
            refresh_token: refresh_token.to_string(),
            license,
            token: None,
            last_seen: 0,
            last_sync_at: None,
        }
    }

    #[test]
    fn key_only_activation_is_released_on_server_at_sign_out() {
        let state = stored("", Some(json!({ "license_key": "CATM99-AAAAAA-9" })));
        let body = key_deactivation_body(&state, "hw-1").expect("key-only licence deactivates");
        assert_eq!(body["license_key"], "CATM99-AAAAAA-9");
        assert_eq!(body["device_id"], "hw-1");
    }

    #[test]
    fn account_session_never_calls_key_deactivation() {
        let state = stored(
            "refresh-token",
            Some(json!({ "license_key": "CATM99-AAAAAA-9" })),
        );
        assert!(key_deactivation_body(&state, "hw-1").is_none());
    }

    #[test]
    fn no_stored_key_means_nothing_to_deactivate() {
        assert!(key_deactivation_body(&stored("", None), "hw-1").is_none());
        assert!(
            key_deactivation_body(&stored("", Some(json!({ "tier": "pro" }))), "hw-1").is_none()
        );
    }

    #[test]
    fn release_clears_only_when_the_server_no_longer_holds_the_slot() {
        let ok = json!({ "success": true, "data": { "success": true } });
        assert!(release_result(Some((200, &ok))).is_ok());
        let unknown =
            json!({ "success": false, "error": { "message": "license tidak ditemukan" } });
        assert!(release_result(Some((404, &unknown))).is_ok());
    }

    #[test]
    fn release_keeps_the_serial_when_the_server_did_not_confirm() {
        let offline = "pro: RELEASE_OFFLINE";
        assert_eq!(release_result(None).unwrap_err().to_string(), offline);
        let failed = json!({ "success": false, "error": { "message": "gagal deaktivasi device" } });
        for status in [500, 502, 503, 530] {
            let err = release_result(Some((status, &failed))).unwrap_err();
            assert_eq!(err.to_string(), offline, "{status}");
        }
        // Not GCC's own answer (proxy or firewall page, body is not JSON), or refused.
        for status in [200, 403, 404, 429] {
            let err = release_result(Some((status, &Value::Null))).unwrap_err();
            assert_eq!(err.to_string(), format!("pro: HTTP_{status}"));
        }
    }

    #[test]
    fn serial_errors_become_translatable_codes() {
        let err = |status, message: &str| {
            serial_error(
                status,
                &json!({ "success": false, "error": { "message": message } }),
            )
            .to_string()
        };
        assert_eq!(
            err(404, "license tidak ditemukan"),
            "pro: LICENSE_NOT_FOUND"
        );
        assert_eq!(
            err(400, "license berstatus: revoked"),
            "pro: LICENSE_INACTIVE"
        );
        assert_eq!(
            err(400, "license sudah kedaluwarsa"),
            "pro: LICENSE_EXPIRED"
        );
        assert_eq!(
            err(400, "maximum device limit reached (max 1 devices)"),
            "pro: DEVICE_LIMIT_EXCEEDED"
        );
        assert_eq!(err(500, "database error"), "pro: HTTP_500");
    }

    // ---- Licence info shown in Settings (display only) ----

    #[test]
    fn stored_serial_licence_parses_for_display() {
        // Exactly what `license_view` stores, in this version and in v2.1.50 caches.
        let data = json!({ "plan_tier": "lifetime", "expires_at": null, "max_devices": 1 });
        let view = license_view("CATM99-AAAAAA-9", &data, true);
        let lic: ProLicense = serde_json::from_value(view).expect("lifetime serial parses");
        assert_eq!(
            (lic.status.as_str(), lic.tier.as_str()),
            ("active", "lifetime")
        );
        assert_eq!(lic.current_period_end, None);
        assert!(!lic.entitled);

        // Dated licence: GCC sends RFC 3339; account licences carried Unix seconds.
        for expires_at in [json!("2027-01-15T07:00:00+07:00"), json!(1_799_971_200)] {
            let data = json!({ "plan_tier": "annual", "expires_at": expires_at });
            let view = license_view("CATM99-AAAAAA-9", &data, true);
            let lic: ProLicense = serde_json::from_value(view).unwrap();
            assert_eq!(lic.current_period_end, Some(1_799_971_200));
        }

        // A server answer without a tier still shows the rest.
        let view = license_view("CATM99-AAAAAA-9", &json!({}), false);
        let lic: ProLicense = serde_json::from_value(view).unwrap();
        assert_eq!((lic.status.as_str(), lic.tier.as_str()), ("inactive", ""));
    }

    #[test]
    fn licence_info_never_grants_pro() {
        let conn = Connection::open_in_memory().unwrap();
        let mut forged = license_view("CATM99-AAAAAA-9", &json!({ "plan_tier": "lifetime" }), true);
        forged["entitled"] = json!(true);
        save_key_license(&conn, &forged, None).unwrap();
        let state = load_state(&conn).unwrap().unwrap();
        let lic: ProLicense = serde_json::from_value(state.license.unwrap()).unwrap();
        assert!(lic.entitled, "the forged value is shown as stored");
        let token = state
            .token
            .as_ref()
            .map(|(p, s, v)| (p.as_str(), s.as_str(), *v));
        let (ent, _) = evaluate(token, test_key, "dev", 0, 100);
        assert!(gate_entitlement(&ent).is_err(), "{ent:?}");
    }

    // ---- D4 renewal window (T2.1) and account-session hold (T1.3) ----

    fn valid_until(expires_at: i64) -> Entitlement {
        Entitlement::Valid {
            expires_at,
            tier: "lifetime".into(),
            features: vec!["pro".into()],
        }
    }

    fn serial_state() -> StoredState {
        stored("", Some(json!({ "license_key": "CATM99-AAAAAA-9" })))
    }

    const DAY: i64 = 86_400;

    #[test]
    fn serial_valid_for_more_than_7_days_needs_no_request() {
        let now = 1_800_000_000;
        let state = serial_state();
        for days_left in [30, 20, 8] {
            assert_eq!(
                sync_action(Some(&state), &valid_until(now + days_left * DAY), now),
                SyncAction::Fresh,
                "{days_left} days left"
            );
        }
        // One second outside the window is still fresh.
        assert_eq!(
            sync_action(Some(&state), &valid_until(now + 7 * DAY + 1), now),
            SyncAction::Fresh
        );
    }

    #[test]
    fn serial_in_last_7_days_renews() {
        let now = 1_800_000_000;
        let state = serial_state();
        for left in [7 * DAY, 3 * DAY, 60] {
            assert_eq!(
                sync_action(Some(&state), &valid_until(now + left), now),
                SyncAction::Renew,
                "{left}s left"
            );
        }
    }

    #[test]
    fn expired_or_rolled_back_serial_renews() {
        let state = serial_state();
        assert_eq!(
            sync_action(Some(&state), &Entitlement::Expired, 0),
            SyncAction::Renew
        );
        let rollback = Entitlement::RevalidationRequired {
            reason: "CLOCK_ROLLBACK".into(),
        };
        assert_eq!(sync_action(Some(&state), &rollback, 0), SyncAction::Renew);
        let copied = Entitlement::Invalid {
            reason: "OTHER_DEVICE".into(),
        };
        assert_eq!(sync_action(Some(&state), &copied, 0), SyncAction::Renew);
    }

    #[test]
    fn no_serial_revoked_serial_or_missing_key_makes_no_request() {
        assert_eq!(
            sync_action(None, &Entitlement::None, 0),
            SyncAction::Nothing
        );
        // Revoked / refunded / released earlier: key kept, token dropped.
        assert_eq!(
            sync_action(Some(&serial_state()), &Entitlement::None, 0),
            SyncAction::Nothing
        );
        // Builds without the public key can never verify what the server sends.
        let no_key = Entitlement::Invalid {
            reason: "KEY_NOT_CONFIGURED".into(),
        };
        assert_eq!(
            sync_action(Some(&serial_state()), &no_key, 0),
            SyncAction::Nothing
        );
        // A row without a serial has nothing to renew.
        assert_eq!(
            sync_action(Some(&stored("", None)), &Entitlement::Expired, 0),
            SyncAction::Nothing
        );
    }

    #[test]
    fn account_session_from_older_builds_is_dropped_not_sent_to_the_account_api() {
        let account = stored("refresh-token", Some(json!({ "tier": "pro" })));
        for ent in [
            valid_until(i64::MAX),
            Entitlement::Expired,
            Entitlement::None,
        ] {
            assert_eq!(
                sync_action(Some(&account), &ent, 0),
                SyncAction::DropAccountSession
            );
        }
    }

    #[test]
    fn hwid_is_stable_hex() {
        let a = hwid().unwrap();
        assert_eq!(a, hwid().unwrap());
        assert_eq!(a.len(), 64);
    }

    // ---- Backend Pro gate (blocker #1: enforcement outside the UI) ----

    #[test]
    fn pro_gate_allows_valid_signed_tokens() {
        // Account token (tier pro) and team member token (tier team) both pass.
        let (p, s) = token("dev", 2_000);
        let (ent, _) = eval(&p, &s, "dev", 0, 1_000);
        assert!(gate_entitlement(&ent).is_ok(), "{ent:?}");

        let team_payload = json!({ "lic_id": "owner-lic", "account_id": "m", "hwid": "dev",
            "tier": "team", "features": ["ai_hosted", "team_space"], "team_id": "t1",
            "iat": 0, "exp": 2_000, "nonce": "n" })
        .to_string();
        let team_sig = STANDARD.encode(key().sign(team_payload.as_bytes()).to_bytes());
        let (ent, _) = eval(&team_payload, &team_sig, "dev", 0, 1_000);
        assert!(gate_entitlement(&ent).is_ok(), "{ent:?}");

        // GCC License v2 lifetime key token (tier "lifetime", SKU CATERM) also passes.
        let (p, s) = v2_token("dev", 2_000, &["CATERM"]);
        let (ent, _) = eval(&p, &s, "dev", 0, 1_000);
        assert!(gate_entitlement(&ent).is_ok(), "{ent:?}");
    }

    #[test]
    fn pro_gate_denies_no_licence_expired_rollback_and_invalid() {
        let cases = [
            Entitlement::None,
            Entitlement::Expired,
            Entitlement::RevalidationRequired {
                reason: "CLOCK_ROLLBACK".into(),
            },
            Entitlement::Invalid {
                reason: "BAD_SIGNATURE".into(),
            },
            Entitlement::Invalid {
                reason: "OTHER_DEVICE".into(),
            },
        ];
        for ent in &cases {
            let Err(err) = gate_entitlement(ent) else {
                panic!("gate tertutup untuk {ent:?}");
            };
            assert_eq!(err.to_string(), "pro: PRO_REQUIRED", "{ent:?}");
            assert_eq!(err.code(), "CAT-PRO-000");
        }
    }

    #[test]
    fn pro_gate_denies_expired_and_rolled_back_tokens_end_to_end() {
        // Expired token (signed, right HWID) is denied.
        let (p, s) = token("dev", 2_000);
        let (ent, _) = eval(&p, &s, "dev", 0, 2_000);
        assert!(gate_entitlement(&ent).is_err(), "{ent:?}");

        // Clock rolled back past the 300s tolerance is denied even though exp is far away.
        let (p, s) = token("dev", 10_000);
        let (ent, _) = eval(&p, &s, "dev", 5_000, 1_000);
        assert!(gate_entitlement(&ent).is_err(), "{ent:?}");

        // Same token, honest clock: allowed (proves the denial came from expiry/rollback only).
        let (ent, _) = eval(&p, &s, "dev", 0, 1_000);
        assert!(gate_entitlement(&ent).is_ok(), "{ent:?}");
    }

    #[test]
    fn require_pro_fails_closed_without_a_licence() {
        let _data = crate::test_support::isolated_data_dir("pro_gate_free");
        let err = require_pro().expect_err("no licence must be denied");
        assert_eq!(err.to_string(), "pro: PRO_REQUIRED");
        assert!(!is_pro());
    }

    // Regression for C-2: a key that merely passes the old local mod-10 checksum must not grant
    // anything. With no signed-in account/server the call has to fail and Pro must stay off.
    #[test]
    fn a_checksum_valid_key_alone_never_grants_pro() {
        let _data = crate::test_support::isolated_data_dir("pro_forged_key");
        assert!(activate_license_key("CATM99-AAAAAA-9").is_err());
        assert!(!is_pro());
        assert!(activate_license_key("").is_err());
        assert!(activate_license_key("not-a-key").is_err());
    }

    // ---- License Regression Test Suite (T3 - Offline Verification) ----

    #[test]
    fn regression_token_expired_drops_to_expired_without_locking_data() {
        let (p, s) = v2_token("dev-hwid", 1_000_000, &["CATERM"]);
        // Before expiration: valid
        let (ent_before, seen_before) = eval(&p, &s, "dev-hwid", 500_000, 999_999);
        assert!(matches!(ent_before, Entitlement::Valid { .. }));
        assert_eq!(seen_before, 999_999);

        // At exact expiration: expired
        let (ent_exact, _) = eval(&p, &s, "dev-hwid", 999_999, 1_000_000);
        assert_eq!(ent_exact, Entitlement::Expired);

        // Past expiration: expired
        let (ent_after, _) = eval(&p, &s, "dev-hwid", 999_999, 1_000_001);
        assert_eq!(ent_after, Entitlement::Expired);
    }

    #[test]
    fn regression_hwid_mismatch_rejects_as_other_device() {
        let (p, s) = v2_token("host-alpha-uuid", 2_000_000, &["CATERM"]);
        // Evaluating on host-beta
        let (ent, _) = eval(&p, &s, "host-beta-uuid", 0, 1_000);
        assert_eq!(
            ent,
            Entitlement::Invalid {
                reason: "OTHER_DEVICE".into()
            }
        );
    }

    #[test]
    fn regression_sku_mismatch_rejects_other_products() {
        // Empty product list
        let (p_empty, s_empty) = v2_token("dev", 2_000_000, &[]);
        let (ent_empty, _) = eval(&p_empty, &s_empty, "dev", 0, 1_000);
        assert_eq!(
            ent_empty,
            Entitlement::Invalid {
                reason: "OTHER_PRODUCT".into()
            }
        );

        // Single other product (CAMARK)
        let (p_camark, s_camark) = v2_token("dev", 2_000_000, &["CAMARK"]);
        let (ent_camark, _) = eval(&p_camark, &s_camark, "dev", 0, 1_000);
        assert_eq!(
            ent_camark,
            Entitlement::Invalid {
                reason: "OTHER_PRODUCT".into()
            }
        );

        // Multiple other products (CASHELL + CAMARK) without CATERM
        let (p_other, s_other) = v2_token("dev", 2_000_000, &["CASHELL", "CAMARK"]);
        let (ent_other, _) = eval(&p_other, &s_other, "dev", 0, 1_000);
        assert_eq!(
            ent_other,
            Entitlement::Invalid {
                reason: "OTHER_PRODUCT".into()
            }
        );
    }

    #[test]
    fn regression_corrupted_signature_fails_closed() {
        let (p, s) = v2_token("dev", 2_000_000, &["CATERM"]);

        // 1. Bit-flipped signature
        let mut raw_sig = STANDARD.decode(&s).unwrap();
        raw_sig[0] ^= 0xFF;
        let corrupted_sig = STANDARD.encode(&raw_sig);
        let (ent1, _) = eval(&p, &corrupted_sig, "dev", 0, 1_000);
        assert_eq!(
            ent1,
            Entitlement::Invalid {
                reason: "BAD_SIGNATURE".into()
            }
        );

        // 2. Truncated signature (32 bytes)
        let truncated_sig = STANDARD.encode(&raw_sig[..32]);
        let (ent2, _) = eval(&p, &truncated_sig, "dev", 0, 1_000);
        assert_eq!(
            ent2,
            Entitlement::Invalid {
                reason: "BAD_SIGNATURE".into()
            }
        );

        // 3. Non-base64 garbage
        let (ent3, _) = eval(&p, "%%%NOT-BASE64%%%", "dev", 0, 1_000);
        assert_eq!(
            ent3,
            Entitlement::Invalid {
                reason: "BAD_SIGNATURE".into()
            }
        );

        // 4. Empty signature
        let (ent4, _) = eval(&p, "", "dev", 0, 1_000);
        assert_eq!(
            ent4,
            Entitlement::Invalid {
                reason: "BAD_SIGNATURE".into()
            }
        );
    }

    #[test]
    fn regression_clock_rollback_boundary_300s() {
        let (p, s) = v2_token("dev", 100_000, &["CATERM"]);
        let last_seen = 50_000;

        // Rollback of exactly 300s (allowed NTP drift)
        let (ent_allowed, seen_allowed) = eval(&p, &s, "dev", last_seen, last_seen - 300);
        assert!(matches!(ent_allowed, Entitlement::Valid { .. }));
        assert_eq!(seen_allowed, last_seen);

        // Rollback of 301s (exceeds 300s threshold)
        let (ent_rejected, seen_rejected) = eval(&p, &s, "dev", last_seen, last_seen - 301);
        assert_eq!(
            ent_rejected,
            Entitlement::RevalidationRequired {
                reason: "CLOCK_ROLLBACK".into()
            }
        );
        assert_eq!(seen_rejected, last_seen);

        // Extreme rollback: clock reset to epoch / year 1970
        let (ent_extreme, _) = eval(&p, &s, "dev", last_seen, 100);
        assert_eq!(
            ent_extreme,
            Entitlement::RevalidationRequired {
                reason: "CLOCK_ROLLBACK".into()
            }
        );
    }

    #[test]
    fn regression_offline_grace_14_days_lifecycle() {
        let iat = 1_763_600_000; // Activation time
        let grace_duration = 14 * 86_400; // 14 days in seconds = 1,209,600s
        let exp = iat + grace_duration;

        let (p, s) = v2_token("dev", exp, &["CATERM"]);

        // Day 0: newly activated
        let (ent_day0, seen0) = eval(&p, &s, "dev", 0, iat);
        assert!(matches!(ent_day0, Entitlement::Valid { .. }));
        assert_eq!(seen0, iat);

        // Day 7 offline: midway through grace period
        let (ent_day7, seen7) = eval(&p, &s, "dev", seen0, iat + 7 * 86_400);
        assert!(matches!(ent_day7, Entitlement::Valid { .. }));
        assert_eq!(seen7, iat + 7 * 86_400);

        // Day 13, 23 hours offline: 1 hour before expiry
        let (ent_day13, seen13) = eval(&p, &s, "dev", seen7, exp - 3600);
        assert!(matches!(ent_day13, Entitlement::Valid { .. }));
        assert_eq!(seen13, exp - 3600);

        // Day 14 exact: expiration threshold reached
        let (ent_day14, _) = eval(&p, &s, "dev", seen13, exp);
        assert_eq!(ent_day14, Entitlement::Expired);

        // Day 15: past 14-day offline grace limit
        let (ent_day15, _) = eval(&p, &s, "dev", seen13, exp + 86_400);
        assert_eq!(ent_day15, Entitlement::Expired);
    }

    #[test]
    fn regression_revocation_or_refund_removes_token_and_drops_to_free() {
        let conn = Connection::open_in_memory().expect("open in memory db");
        ensure_table(&conn).expect("create table");

        let (p, s) = v2_token("dev-revocation", 1_000_000, &["CATERM"]);
        let initial_token = SignedToken {
            payload: p.clone(),
            signature: s.clone(),
            key_version: 1,
        };
        let active_license = json!({
            "status": "active",
            "plan_tier": "lifetime",
            "expires_at": 1_000_000,
            "max_devices": 1,
        });

        // 1. Initial active activation
        save_key_license(&conn, &active_license, Some(&initial_token))
            .expect("save active license");
        let state = load_state(&conn)
            .expect("load state")
            .expect("state exists");
        assert!(state.token.is_some());
        let token_tuple = state
            .token
            .as_ref()
            .map(|(p, s, v)| (p.as_str(), s.as_str(), *v));
        let (ent, _) = evaluate(token_tuple, test_key, "dev-revocation", 0, 100);
        assert!(matches!(ent, Entitlement::Valid { .. }));

        // 2. Revocation or refund happens: server returns valid=false or device_registered=false.
        // refresh_license_key drops the token by calling save_key_license(conn, ..., None).
        let revoked_license = json!({
            "status": "revoked",
            "plan_tier": "lifetime",
            "expires_at": null,
            "max_devices": 1,
        });
        save_key_license(&conn, &revoked_license, None).expect("save revoked license");

        // 3. Verify state in DB has NO token
        let updated_state = load_state(&conn)
            .expect("load state")
            .expect("state exists");
        assert!(updated_state.token.is_none());
        assert_eq!(
            updated_state
                .license
                .as_ref()
                .and_then(|l| l.get("status"))
                .and_then(Value::as_str),
            Some("revoked")
        );

        // 4. Verify evaluate drops immediately to None (Free tier, data remains unlocked)
        let updated_token_tuple = updated_state
            .token
            .as_ref()
            .map(|(p, s, v)| (p.as_str(), s.as_str(), *v));
        let (revoked_ent, _) = evaluate(updated_token_tuple, test_key, "dev-revocation", 0, 100);
        assert_eq!(revoked_ent, Entitlement::None);
    }

    #[test]
    fn regression_core_error_device_limit_mapping() {
        let err_dev_limit = core_error(
            400,
            &json!({ "error": { "message": "Maximum device limit reached for this license" } }),
        );
        assert_eq!(
            err_dev_limit.to_string(),
            pro_err("DEVICE_LIMIT_EXCEEDED").to_string()
        );

        let err_not_found =
            core_error(404, &json!({ "error": { "message": "License not found" } }));
        assert_eq!(
            err_not_found.to_string(),
            pro_err("LICENSE_NOT_FOUND").to_string()
        );
    }

    #[test]
    fn mask_license_key_masks_secret_segment() {
        assert_eq!(mask_license_key(None), None);
        assert_eq!(mask_license_key(Some(&json!({ "status": "active" }))), None);
        assert_eq!(
            mask_license_key(Some(&json!({ "license_key": "CATM99-ABCDEF-9" }))),
            Some("CATM99-••••••-9".to_string())
        );
    }
}
