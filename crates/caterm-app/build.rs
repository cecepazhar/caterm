// Every #[tauri::command] registered in `invoke_handler!` (src/lib.rs) must be listed here too
// — Tauri v2 only auto-generates the `allow-<command>`/`deny-<command>` permissions that
// `capabilities/default.json` references for commands named in this list.
//
// A command missing from this list still compiles and still registers: it fails only at
// runtime, as `Command <name> not allowed by ACL`, and only on the code path that calls it.
// `caterm-core/tests/arch.rs::tauri_command_registry_build_script_and_acl_agree` keeps this
// list, the invoke handler, and capabilities/default.json in lockstep so that can't recur.
const COMMANDS: &[&str] = &[
    // Splash (called from the main window's boot sequence, lib/boot.ts)
    "splash_ready",
    "splash_step",
    // Edition ("pro" / "community")
    "app_edition",
    // Hosts
    "list_hosts",
    "save_host",
    "test_host_connection",
    "delete_host",
    // Groups
    "list_groups",
    "save_group",
    "delete_group",
    // Teams
    "list_teams",
    "save_team",
    "delete_team",
    // Investigations
    "list_investigations",
    "save_investigation",
    "delete_investigation",
    // Snippets
    "list_snippets",
    "save_snippet",
    "delete_snippet",
    // 2FA / TOTP Authenticator
    "list_totp_entries",
    "save_totp_entry",
    "delete_totp_entry",
    "generate_current_totp",
    // Scheduled Tasks & Automation (REQ-38)
    // HOLD(scheduler): not registered in v2.1.50, see lib.rs.
    // HOLD(scheduler) "list_scheduled_tasks",
    // HOLD(scheduler) "save_scheduled_task",
    // HOLD(scheduler) "delete_scheduled_task",
    // HOLD(scheduler) "trigger_task_run_now",
    // HOLD(scheduler) "get_task_execution_logs",
    // Port forwarding
    "list_tunnels",
    "save_tunnel",
    "delete_tunnel",
    "start_tunnel",
    "stop_tunnel",
    // Monitoring
    "poll_active_metrics",
    // SFTP / remote files
    "list_remote_dir",
    "vfs_list_files",
    "read_remote_file",
    "vfs_read_file",
    "write_remote_file",
    "vfs_write_file",
    "mkdir_remote_dir",
    "vfs_create_dir",
    "delete_remote_file",
    "vfs_delete_file",
    "sftp_stat",
    "sftp_chmod",
    "sftp_upload",
    "sftp_download",
    "sftp_cancel",
    "sftp_rename",
    "sftp_copy",
    "search_remote_files",
    "sftp_compress",
    "sftp_extract",
    "plan_sync",
    "execute_sync",
    "start_watch",
    "stop_watch",
    "list_watches",
    "calculate_remote_checksum",
    "calculate_local_checksum",
    "compare_file_checksums",
    // Local FS
    "local_list_dir",
    "local_stat",
    "local_mkdir",
    "local_delete",
    "local_rename",
    "local_read_file",
    "local_write_file",
    // Window control
    "window_minimize",
    "window_maximize",
    "window_close",
    "window_start_dragging",
    "open_external_url",
    // Backup & restore
    "export_encrypted_backup",
    "import_encrypted_backup",
    // SSH keys
    "list_keys",
    "generate_key",
    "import_key",
    "delete_key",
    "deploy_public_key",
    // Vault
    "validate_vault_password",
    "is_vault_initialized",
    "reset_vault",
    "lock_vault",
    "change_master_password",
    // Audit
    "get_command_logs",
    // SSH terminal
    "ssh_connect",
    "ssh_write",
    "ssh_read",
    "ssh_resize",
    "ssh_disconnect",
    "ssh_clear_host_key",
    "detect_host_os",
    "run_network_security_audit",
    "run_server_benchmark",
    "run_network_speed_test",
    "run_qos_audit",
    "run_mesh_latency_matrix",
    "run_pmtud_probe",
    "run_subnet_sweep",
    "run_threat_watchdog",
    "run_tls_audit",
    // AI / Prompt Studio
    "get_ai_settings",
    "save_ai_settings",
    "ai_generate_plan",
    "ai_chat",
    "ai_execute_step",
    "ai_get_providers",
    "ai_save_provider",
    "ai_delete_provider",
    "ai_get_routing_matrix",
    "ai_save_routing_rule",
    "ai_get_personas",
    "ai_save_persona",
    "ai_delete_persona",
    "ai_get_habits",
    "ai_search_habits",
    "ai_toggle_habit_pin",
    "ai_delete_habit",
    "ai_dispatch_task",
    "ai_get_skills",
    "ai_save_skill",
    "ai_delete_skill",
    "ai_dispatch_task_with_skill",
    // System / Performance
    "get_performance_prefs",
    "set_performance_prefs",
    // CATerm Pro. HOLD(serial-v1): v2.1.50 sells serial numbers only, so the account, Cloud
    // Sync, Team, trial and hosted-AI usage commands are commented out here, in lib.rs and
    // removed from capabilities/default.json (JSON has no comments). Restore all three together.
    "pro_status",
    "pro_server_available",
    // HOLD(serial-v1) "pro_register",
    // HOLD(serial-v1) "pro_resend_verification",
    // HOLD(serial-v1) "pro_forgot_password",
    // HOLD(serial-v1) "pro_login",
    // HOLD(serial-v1) "pro_commit_pending",
    "pro_sync",
    // HOLD(serial-v1) "pro_sync_vault",
    // HOLD(serial-v1) "pro_start_trial",
    // HOLD(serial-v1) "pro_account",
    // HOLD(serial-v1) "pro_revoke_device",
    "pro_logout",
    "pro_activate_license",
    // HOLD(serial-v1) "pro_team",
    // HOLD(serial-v1) "pro_team_invite",
    // HOLD(serial-v1) "pro_team_cancel_invite",
    // HOLD(serial-v1) "pro_team_remove_member",
    // HOLD(serial-v1) "pro_team_accept",
    // HOLD(serial-v1) "pro_team_decline",
    // HOLD(serial-v1) "pro_team_leave",
    // Feedback
    "submit_feedback",
    // Pro AI usage + crash reporting
    // HOLD(serial-v1) "pro_ai_usage",
    "get_pending_crash_report",
    "submit_crash_report",
    "dismiss_crash_report",
    // CATerm Pro Security Suite (src/commands/pro_security.rs). invoke_handler! registers these
    // only with `--features pro`; the permissions are generated in both editions so that
    // capabilities/default.json stays one file. In a Community build the commands simply do
    // not exist, and each one also checks the licence itself (require_pro).
    "pro_blast_shield_check",
    "pro_paste_sentinel_check",
    "pro_laptop_posture_scan",
    "pro_integrity_create_baseline",
    "pro_integrity_verify",
    "pro_ephemeral_key_create",
    "pro_ephemeral_keys_list",
    "pro_ephemeral_key_revoke",
    "pro_jump_proxy_probe",
    "pro_docker_probe_scan",
    "pro_session_audit_verify",
];

fn main() {
    println!("cargo:rerun-if-changed=icons/icon.ico");
    println!("cargo:rerun-if-changed=tauri.conf.json");
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(tauri_build::AppManifest::new().commands(COMMANDS)),
    )
    .expect("gagal menjalankan tauri-build");
}
