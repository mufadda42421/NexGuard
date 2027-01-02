// Prevents an additional console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use nexguard_lib::app::AppState;
use nexguard_lib::commands;

fn main() {
    let state = match AppState::initialize() {
        Ok(s) => s,
        Err(e) => {
            eprintln!("NexGuard could not start: {e}");
            std::process::exit(1);
        }
    };
    state.spawn_embedded_enforcer();
    state.spawn_background_tasks();

    tauri::Builder::default()
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            commands::get_platform,
            commands::needs_setup,
            commands::setup_parent,
            commands::login,
            commands::logout,
            commands::authenticate,
            commands::change_password,
            commands::start_child_session,
            commands::parent_lock,
            commands::family_summary,
            commands::list_children,
            commands::create_child,
            commands::update_child,
            commands::delete_child,
            commands::assign_child_to_device,
            commands::set_daily_weekly,
            commands::set_limit,
            commands::list_limits,
            commands::delete_limit,
            commands::set_bedtime,
            commands::list_apps,
            commands::refresh_apps,
            commands::set_app_category,
            commands::set_app_rule,
            commands::remove_app_rule,
            commands::list_app_rules,
            commands::grant_app_access,
            commands::revoke_app_access,
            commands::list_website_rules,
            commands::set_website_rule,
            commands::delete_website_rule,
            commands::set_website_exception,
            commands::get_web_settings,
            commands::set_web_switches,
            commands::set_category_filter,
            commands::sync_website_filter,
            commands::list_schedules,
            commands::create_schedule,
            commands::update_schedule,
            commands::delete_schedule,
            commands::list_homework_profiles,
            commands::create_homework_profile,
            commands::update_homework_profile,
            commands::delete_homework_profile,
            commands::start_homework,
            commands::stop_homework,
            commands::activity_report,
            commands::recent_activity,
            commands::list_requests,
            commands::approve_request,
            commands::deny_request,
            commands::adjust_time_bank,
            commands::list_notifications,
            commands::mark_notification_read,
            commands::mark_all_notifications_read,
            commands::unread_count,
            commands::list_devices,
            commands::rename_device,
            commands::set_device_protection,
            commands::pairing_key,
            commands::get_service_health,
            commands::install_service,
            commands::start_service,
            commands::stop_service,
            commands::uninstall_service,
            commands::harden_data_dir,
            commands::list_audit,
            commands::list_settings,
            commands::update_setting,
            commands::child_home,
            commands::create_request,
        ])
        .run(tauri::generate_context!())
        .expect("error while running NexGuard");
}
