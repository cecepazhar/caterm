//! Tauri binding layer. Deliberately empty of business logic (K2-1): every
//! `#[tauri::command]` added here must do nothing but deserialize -> call
//! one `caterm_core` function -> serialize. No demo commands (anti-regresi T-19).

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

mod commands;
mod splash;
mod window;

#[cfg(feature = "pro")]
pub mod commands_pro_security {
    include!("commands/pro_security.rs");
}

use serde::Serialize;
use tauri::Emitter;

/// Which edition this binary is. The frontend is the same build in both and asks for it through
/// the `app_edition` command ("community" / "pro").
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Edition {
    Community,
    Pro,
}

/// Payload for the `ssh://output` event. One event per chunk the PTY reader thread produces.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct SshOutputEvent {
    session_id: String,
    data: String,
}

/// Payload for `ssh://closed`, emitted once when a PTY channel reaches EOF.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct SshClosedEvent {
    session_id: String,
    unexpected: bool,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct HostOsDetectedEvent {
    host_id: String,
    os: String,
}

/// Bridges `caterm_core`'s GUI-free event sink to Tauri's event bus. Registering this is what
/// switches PTY delivery from "frontend polls `ssh_read` 25x/second" to push — the core buffers
/// nothing once a sink exists, so bytes are delivered exactly once.
fn install_ssh_event_bridge(app: &tauri::AppHandle) {
    let handle = app.clone();
    caterm_core::ssh::set_event_sink(move |event| match event {
        caterm_core::ssh::SshEvent::Output { session_id, data } => {
            let _ = handle.emit("ssh://output", SshOutputEvent { session_id, data });
        }
        caterm_core::ssh::SshEvent::Closed {
            session_id,
            unexpected,
        } => {
            let _ = handle.emit(
                "ssh://closed",
                SshClosedEvent {
                    session_id,
                    unexpected,
                },
            );
        }
        caterm_core::ssh::SshEvent::OsDetected { host_id, os } => {
            let _ = handle.emit("host:os_detected", HostOsDetectedEvent { host_id, os });
        }
    });
}

/// `start` should be captured as close to `main()`'s first line as possible by the
/// caller, so the printed duration approximates true cold start (REQ-02). Prints
/// `CATERM_COLD_START_MS=<n>` once the backend considers itself ready (main window
/// built). This is a *backend-ready* proxy for now — Fase 0 has no frontend IPC yet
/// (K2-1) and no unlock screen (Fase 3), so it is not yet REQ-02's literal
/// "cold start -> jendela unlock". `T2-BOOT-06` evidence documents this scope honestly;
/// the harness will be repointed at a real frontend-ready signal once Fase 3 ships one.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    run_with_start(std::time::Instant::now());
}

/// Starts the app built from this repo: its own edition, its own context, no extra plugins.
pub fn run_with_start(start: std::time::Instant) {
    let edition = if cfg!(feature = "pro") {
        Edition::Pro
    } else {
        Edition::Community
    };
    // `disallowed_methods`: `tauri::generate_context!()` expands to code that calls
    // `std::process::exit` internally (Tauri's own codegen, not ours) — the lint attributes that
    // call to this statement's span.
    #[allow(clippy::disallowed_methods)]
    let context = tauri::generate_context!();
    run_with(start, edition, context, Vec::new());
}

/// Extension point for an app crate outside this repo (docs/adr-0001-pro-extension-point.md):
/// the same app, plus `plugins`.
///
/// `context` has to come from `tauri::generate_context!()` in the *calling* crate. The ACL is
/// resolved into the context at compile time, so a plugin this crate does not know about is only
/// callable (`plugin:<name>|<command>`) when the caller's own capabilities grant it.
///
/// Plugins are initialized before the `setup` hook below runs: a plugin's own setup must not
/// touch the data directory (on Android its path is only set in that hook) or expect the main
/// window. A plugin that reuses the name of a built-in one replaces it.
pub fn run_with(
    start: std::time::Instant,
    edition: Edition,
    context: tauri::Context,
    plugins: Vec<Box<dyn tauri::plugin::Plugin<tauri::Wry>>>,
) {
    #[cfg(target_os = "linux")]
    {
        // Set GLib prgname and application name so Wayland/X11 compositors
        // (GNOME Shell, Mutter, KDE KWin) match the window to caterm.desktop / CATerm.desktop
        webkit2gtk::glib::set_prgname(Some("caterm"));
        webkit2gtk::glib::set_application_name("CATerm");
    }

    // As early as possible, before any other thread can panic: opt-in, local-first crash
    // reporting (caterm-crash-reporting-spec-v1.md). Zero telemetry by default — this only
    // ever writes a scrubbed dump to disk; nothing is sent until the user reviews and approves
    // it on the next launch (see commands::get_pending_crash_report).
    caterm_core::crash::install_panic_hook();

    // Unrecoverable: if the Tauri runtime itself fails to start, the process has no
    // useful state to continue in. This is the one sanctioned exception to the
    // zero-panic policy (REQ-04) outside #[cfg(test)] — see ledger-v2.md KA-05.
    #[allow(clippy::expect_used)]
    let builder = tauri::Builder::default()
        .manage(edition)
        .plugin(tauri_plugin_process::init())
        // The frontend imports @tauri-apps/plugin-dialog (native save/open dialogs on the
        // Command Logs CSV export and the Snippets import/export) and @tauri-apps/plugin-fs
        // (writeTextFile/readTextFile against the path the user picked in that dialog). Neither
        // plugin was registered here (C-17) even though caterm-app already depended on
        // tauri-plugin-dialog, and tauri-plugin-fs wasn't even a dependency — both features
        // silently failed with a "plugin not found" error at the call site.
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init());

    #[cfg(desktop)]
    let builder = builder.plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
        use tauri::Manager;
        if let Some(w) = app.get_webview_window("main") {
            let _ = w.unminimize();
            let _ = w.show();
            let _ = w.set_focus();
        }
    }));

    let builder = plugins
        .into_iter()
        .fold(builder, |builder, plugin| builder.plugin_boxed(plugin));

    #[allow(clippy::expect_used)]
    builder
        // splash.html selesai dimuat -> baru tampilkan jendela splash (tidak ada kilatan kosong).
        .on_page_load(|webview, payload| {
            if matches!(payload.event(), tauri::webview::PageLoadEvent::Finished)
                && webview.label() == splash::LABEL
            {
                use tauri::Manager;
                splash::page_loaded(webview.app_handle());
            }
        })
        .setup(move |app| {
            #[cfg(target_os = "android")]
            {
                use tauri::Manager;
                if let Ok(app_data) = app.path().app_data_dir() {
                    let _ = caterm_core::paths::set_custom_data_dir(app_data);
                }
            }
            window::create_main_window(app, splash::create(app))?;
            install_ssh_event_bridge(app.handle());

            // Desktop only: the updater has no mobile implementation (see Dockerfile.android).
            #[cfg(desktop)]
            app.handle()
                .plugin(tauri_plugin_updater::Builder::new().build())?;

            #[cfg(target_os = "linux")]
            {
                // Fix for non-Debian distros (Fedora/Arch/RHEL): tauri-plugin-updater hardcodes
                // /etc/ssl/certs/ca-certificates.crt which doesn't exist on Fedora. Sanitize it
                // so child shells (Local Terminal) don't inherit a poisoned SSL_CERT_FILE.
                if let Ok(cert) = std::env::var("SSL_CERT_FILE")
                    && !std::path::Path::new(&cert).exists()
                {
                    let valid_ca = [
                        "/etc/pki/ca-trust/extracted/pem/tls-ca-bundle.pem",
                        "/etc/pki/tls/cert.pem",
                        "/etc/ssl/ca-bundle.pem",
                        "/etc/ssl/cert.pem",
                    ]
                    .into_iter()
                    .find(|p| std::path::Path::new(p).exists());

                    if let Some(valid) = valid_ca {
                        unsafe {
                            std::env::set_var("SSL_CERT_FILE", valid);
                        }
                    } else {
                        unsafe {
                            std::env::remove_var("SSL_CERT_FILE");
                        }
                    }
                }
            }

            #[cfg(target_os = "linux")]
            {
                use tauri::Manager;
                if let Some(window) = app.get_webview_window("main") {
                    window
                        .with_webview(|webview| {
                            use webkit2gtk::{SettingsExt, WebViewExt};
                            let inner = webview.inner();
                            if let Some(settings) = inner.settings() {
                                let enable_gpu = caterm_core::prefs::load_performance_prefs()
                                    .map(|p| p.gpu_acceleration)
                                    .unwrap_or(false);
                                settings.set_enable_webgl(enable_gpu);
                            }
                        })
                        .ok();
                }
            }

            println!("CATERM_COLD_START_MS={}", start.elapsed().as_millis());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::splash_ready,
            commands::splash_step,
            commands::app_edition,
            commands::list_hosts,
            commands::save_host,
            commands::test_host_connection,
            commands::delete_host,
            commands::list_groups,
            commands::save_group,
            commands::delete_group,
            commands::list_teams,
            commands::save_team,
            commands::delete_team,
            commands::list_investigations,
            commands::save_investigation,
            commands::delete_investigation,
            commands::list_snippets,
            commands::save_snippet,
            commands::delete_snippet,
            commands::list_totp_entries,
            commands::save_totp_entry,
            commands::delete_totp_entry,
            commands::generate_current_totp,
            // HOLD(scheduler): scheduled tasks never ran: the runner logged success without executing anything.
            // HOLD(scheduler) commands::list_scheduled_tasks,
            // HOLD(scheduler) commands::save_scheduled_task,
            // HOLD(scheduler) commands::delete_scheduled_task,
            // HOLD(scheduler) commands::trigger_task_run_now,
            // HOLD(scheduler) commands::get_task_execution_logs,
            commands::list_tunnels,
            commands::save_tunnel,
            commands::delete_tunnel,
            commands::start_tunnel,
            commands::stop_tunnel,
            commands::poll_active_metrics,
            commands::list_remote_dir,
            commands::vfs_list_files,
            commands::search_remote_files,
            commands::read_remote_file,
            commands::vfs_read_file,
            commands::write_remote_file,
            commands::vfs_write_file,
            commands::mkdir_remote_dir,
            commands::vfs_create_dir,
            commands::delete_remote_file,
            commands::vfs_delete_file,
            commands::sftp_stat,
            commands::sftp_chmod,
            commands::sftp_upload,
            commands::sftp_download,
            commands::sftp_cancel,
            commands::sftp_rename,
            commands::sftp_copy,
            commands::sftp_compress,
            commands::sftp_extract,
            commands::calculate_remote_checksum,
            commands::calculate_local_checksum,
            commands::compare_file_checksums,
            commands::local_list_dir,
            commands::local_stat,
            commands::local_mkdir,
            commands::local_delete,
            commands::local_rename,
            commands::local_read_file,
            commands::local_write_file,
            commands::export_encrypted_backup,
            commands::import_encrypted_backup,
            commands::list_keys,
            commands::generate_key,
            commands::import_key,
            commands::delete_key,
            commands::deploy_public_key,
            commands::validate_vault_password,
            commands::is_vault_initialized,
            commands::reset_vault,
            commands::lock_vault,
            commands::change_master_password,
            commands::get_command_logs,
            commands::ssh_connect,
            commands::ssh_write,
            commands::ssh_read,
            commands::ssh_resize,
            commands::ssh_disconnect,
            commands::ssh_clear_host_key,
            commands::detect_host_os,
            commands::run_network_security_audit,
            commands::run_server_benchmark,
            commands::run_network_speed_test,
            commands::run_qos_audit,
            commands::run_mesh_latency_matrix,
            commands::run_pmtud_probe,
            commands::run_subnet_sweep,
            commands::run_threat_watchdog,
            commands::run_tls_audit,
            commands::get_ai_settings,
            commands::save_ai_settings,
            commands::ai_generate_plan,
            commands::ai_chat,
            commands::ai_execute_step,
            commands::ai_get_providers,
            commands::ai_save_provider,
            commands::ai_delete_provider,
            commands::ai_get_routing_matrix,
            commands::ai_save_routing_rule,
            commands::ai_get_personas,
            commands::ai_save_persona,
            commands::ai_delete_persona,
            commands::ai_get_habits,
            commands::ai_search_habits,
            commands::ai_toggle_habit_pin,
            commands::ai_delete_habit,
            commands::ai_dispatch_task,
            commands::ai_get_skills,
            commands::ai_save_skill,
            commands::ai_delete_skill,
            commands::ai_dispatch_task_with_skill,
            commands::plan_sync,
            commands::execute_sync,
            commands::start_watch,
            commands::stop_watch,
            commands::list_watches,
            commands::window_minimize,
            commands::window_maximize,
            commands::window_close,
            commands::window_start_dragging,
            commands::open_external_url,
            commands::get_performance_prefs,
            commands::set_performance_prefs,
            // ---- CATerm Pro ------------------------------------------------------------------
            // v2.1.50 sells serial numbers only: no account, subscription, Cloud Sync, Team,
            // trial or hosted-AI quota screen. Active: pro_status, pro_server_available
            // (activation form only), pro_activate_license, pro_sync (renews the serial token),
            // pro_logout (releases this device). The 17 commands marked HOLD(serial-v1) are
            // kept, not deleted; restore them here, in build.rs COMMANDS and in
            // capabilities/default.json together (arch test keeps the three in step).
            commands::pro_status,
            commands::pro_server_available,
            // HOLD(serial-v1) commands::pro_register,
            // HOLD(serial-v1) commands::pro_resend_verification,
            // HOLD(serial-v1) commands::pro_forgot_password,
            // HOLD(serial-v1) commands::pro_login,
            // HOLD(serial-v1) commands::pro_commit_pending,
            commands::pro_sync,
            // HOLD(serial-v1) commands::pro_sync_vault,
            // HOLD(serial-v1) commands::pro_start_trial,
            // HOLD(serial-v1) commands::pro_account,
            // HOLD(serial-v1) commands::pro_revoke_device,
            commands::pro_logout,
            commands::pro_activate_license,
            // HOLD(serial-v1) commands::pro_team,
            // HOLD(serial-v1) commands::pro_team_invite,
            // HOLD(serial-v1) commands::pro_team_cancel_invite,
            // HOLD(serial-v1) commands::pro_team_remove_member,
            // HOLD(serial-v1) commands::pro_team_accept,
            // HOLD(serial-v1) commands::pro_team_decline,
            // HOLD(serial-v1) commands::pro_team_leave,
            // HOLD(serial-v1) commands::pro_ai_usage,
            commands::get_pending_crash_report,
            commands::submit_crash_report,
            commands::dismiss_crash_report,
            commands::submit_feedback,
            #[cfg(feature = "pro")]
            commands_pro_security::pro_blast_shield_check,
            #[cfg(feature = "pro")]
            commands_pro_security::pro_paste_sentinel_check,
            #[cfg(feature = "pro")]
            commands_pro_security::pro_laptop_posture_scan,
            #[cfg(feature = "pro")]
            commands_pro_security::pro_integrity_create_baseline,
            #[cfg(feature = "pro")]
            commands_pro_security::pro_integrity_verify,
            #[cfg(feature = "pro")]
            commands_pro_security::pro_ephemeral_key_create,
            #[cfg(feature = "pro")]
            commands_pro_security::pro_ephemeral_keys_list,
            #[cfg(feature = "pro")]
            commands_pro_security::pro_ephemeral_key_revoke,
            #[cfg(feature = "pro")]
            commands_pro_security::pro_jump_proxy_probe,
            #[cfg(feature = "pro")]
            commands_pro_security::pro_docker_probe_scan,
            #[cfg(feature = "pro")]
            commands_pro_security::pro_session_audit_verify,
        ])
        .build(context)
        .expect("error while building tauri application")
        .run(|_app_handle, event| {
            if let tauri::RunEvent::Exit = event {
                // Ensure all SSH child processes and PTY sessions are gracefully closed
                // when the application shuts down or receives an exit signal.
                let _ = caterm_core::ssh::disconnect_all();
            }
        });
}
