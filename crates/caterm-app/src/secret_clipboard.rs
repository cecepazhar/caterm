//! Copies Vault secrets to the clipboard without passing them through the WebView, keeps them out
//! of clipboard history and cloud clipboard, and clears them again after [`CLEAR_AFTER`].

use std::time::Duration;

/// How long a copied secret stays on the clipboard.
pub const CLEAR_AFTER: Duration = Duration::from_secs(30);

#[cfg(any(target_os = "windows", target_os = "macos"))]
mod native {
    use parking_lot::Mutex;

    /// The secret this app put on the clipboard, until it is cleared.
    static COPIED: Mutex<Option<String>> = Mutex::new(None);

    fn set_excluded(text: &str) -> Result<(), arboard::Error> {
        let mut clipboard = arboard::Clipboard::new()?;
        #[cfg(target_os = "windows")]
        {
            use arboard::SetExtWindows;
            clipboard
                .set()
                .exclude_from_monitoring()
                .exclude_from_cloud()
                .exclude_from_history()
                .text(text)
        }
        #[cfg(target_os = "macos")]
        {
            use arboard::SetExtApple;
            clipboard.set().exclude_from_history().text(text)
        }
    }

    /// Returns whether the secret is on the clipboard.
    pub fn copy(secret: &str) -> bool {
        // Remembered first, so a copy that lands is always one that gets cleared.
        *COPIED.lock() = Some(secret.to_string());
        let copied = set_excluded(secret).is_ok();
        if !copied {
            COPIED.lock().take();
        }
        copied
    }

    /// Clears the clipboard if it still holds `secret` (any copied secret when `None`). Something
    /// the user copied since then is left alone.
    pub fn clear(secret: Option<&str>) {
        let mut copied = COPIED.lock();
        if secret.is_some() && copied.as_deref() != secret {
            return;
        }
        let Some(ours) = copied.take() else { return };
        if let Ok(mut clipboard) = arboard::Clipboard::new()
            && clipboard.get_text().is_ok_and(|current| current == ours)
        {
            let _ = clipboard.clear();
        }
    }
}

/// Copies `secret` and schedules the clean-up. Gives the secret back where there is no native
/// clipboard support (Linux, Android) or it failed, for the WebView to copy instead.
pub fn copy(secret: String) -> Option<String> {
    #[cfg(any(target_os = "windows", target_os = "macos"))]
    if native::copy(&secret) {
        std::thread::spawn(move || {
            std::thread::sleep(CLEAR_AFTER);
            native::clear(Some(&secret));
        });
        return None;
    }
    Some(secret)
}

/// Clears a copied secret that is still on the clipboard. Called when the app exits.
pub fn clear_now() {
    #[cfg(any(target_os = "windows", target_os = "macos"))]
    native::clear(None);
}

#[cfg(all(test, any(target_os = "windows", target_os = "macos")))]
mod tests {
    use super::native;

    fn text() -> Option<String> {
        arboard::Clipboard::new().ok()?.get_text().ok()
    }

    #[test]
    #[ignore = "overwrites the clipboard of whoever runs it"]
    fn clears_its_own_secret_and_nothing_else() {
        assert!(native::copy("first-secret"));
        assert_eq!(text().as_deref(), Some("first-secret"));

        // The timer of an earlier copy must not clear a newer one.
        assert!(native::copy("second-secret"));
        native::clear(Some("first-secret"));
        assert_eq!(text().as_deref(), Some("second-secret"));
        native::clear(Some("second-secret"));
        assert_eq!(text().filter(|t| !t.is_empty()), None);

        // Something the user copied in the meantime stays.
        assert!(native::copy("third-secret"));
        if let Ok(mut clipboard) = arboard::Clipboard::new() {
            let _ = clipboard.set_text("the user's own text");
        }
        native::clear(None);
        assert_eq!(text().as_deref(), Some("the user's own text"));
    }
}
