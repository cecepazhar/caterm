//! CATerm v2 core library. Pure Rust — no Tauri, no GUI toolkit, no WebView.
//! Every public function here must be callable and testable without a display server.

#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::todo,
    clippy::unimplemented
)]
#![cfg_attr(
    test,
    allow(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::indexing_slicing,
        clippy::todo,
        clippy::unimplemented
    )
)]

pub mod ai;
pub mod audit;
pub mod backup;
pub mod clock;
pub mod crash;
pub mod db;
pub mod ephemeral_store;
pub mod error;
pub mod feedback;
pub mod ftp;
pub mod groups;
pub mod investigations;
pub mod keys;
pub mod local_fs;
pub mod monitor;
pub mod network_audit;
pub mod paths;
pub mod prefs;
pub mod pro;
pub mod s3;
pub mod scheduler;
pub mod scp;
pub mod secret;
pub mod sftp;
pub mod snippets;
pub mod ssh;
pub mod store;
pub mod sync;
pub mod teams;
pub mod tls_audit;
pub mod totp;
pub mod totp_store;
pub mod tunnels;
pub mod vault;
pub mod vfs;
pub mod webdav;

pub use error::CatermError;
pub use vfs::{RemoteFileSystem, VfsBackend};

pub const CORE_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Test-only helpers shared across modules and integration tests.
#[doc(hidden)]
pub mod test_support {
    use parking_lot::{Mutex, MutexGuard};
    use std::ffi::OsString;
    use std::path::PathBuf;

    /// The `CATERM_DATA_DIR` env var and the unlocked-vault key are process-wide, and cargo
    /// runs tests in parallel threads. Tests touching either hold this lock, so one test can't
    /// swap the data directory or lock the vault underneath another.
    static GLOBAL_STATE: Mutex<()> = Mutex::new(());

    /// A throwaway data directory that `CATERM_DATA_DIR` points at for the lifetime of the
    /// value. Dropping it locks the vault, restores the previous env value and deletes the dir,
    /// so no test ever reads or writes the developer's real vault.
    pub struct IsolatedDataDir {
        pub path: PathBuf,
        previous: Option<OsString>,
        _guard: MutexGuard<'static, ()>,
    }

    /// # Infallible — test helper for isolating data dir.
    pub fn isolated_data_dir(label: &str) -> IsolatedDataDir {
        let guard = GLOBAL_STATE.lock();
        let path =
            std::env::temp_dir().join(format!("caterm_test_{label}_{}", uuid::Uuid::new_v4()));
        let _ = std::fs::create_dir_all(&path);
        let previous = std::env::var_os("CATERM_DATA_DIR");
        // SAFETY: tests that depend on CATERM_DATA_DIR hold GLOBAL_STATE (taken above), so no
        // other such test reads or writes the variable while it changes.
        #[allow(clippy::disallowed_methods)]
        unsafe {
            std::env::set_var("CATERM_DATA_DIR", &path);
        }
        IsolatedDataDir {
            path,
            previous,
            _guard: guard,
        }
    }

    impl Drop for IsolatedDataDir {
        fn drop(&mut self) {
            let _ = crate::vault::lock_vault();
            // SAFETY: still holding GLOBAL_STATE until this value (and its guard) is dropped.
            #[allow(clippy::disallowed_methods)]
            unsafe {
                match &self.previous {
                    Some(value) => std::env::set_var("CATERM_DATA_DIR", value),
                    None => std::env::remove_var("CATERM_DATA_DIR"),
                }
            }
            let _ = std::fs::remove_dir_all(&self.path);
        }
    }
}
