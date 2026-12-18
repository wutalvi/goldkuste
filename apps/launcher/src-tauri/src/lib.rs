mod engine_reuse;
mod automatic_registration;
mod installation_verification;
mod scan_controller;
mod deep_scan;
mod quick_scan;
mod known_folders;
mod drive_discovery;
mod engine_registry;
mod installed_engine;
mod installation_manager;
mod package_installer;
mod download_manager;
mod release_manager;
mod engine_detection;
mod process_manager;
mod runtime;
mod compatibility;
mod integrity;
mod configuration;
mod user_profiles;
mod installation;
mod cpu_profile;
mod hardware;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            hardware::get_hardware_info,
            cpu_profile::get_cpu_capabilities,
            installation::validate_installation,
            configuration::load_launcher_config,
            configuration::save_launcher_config,
            configuration::save_installation_paths,
            configuration::set_launch_preferences,
            configuration::supports_runtime_controls,
            configuration::supports_optimization_profiles,
            configuration::supports_vendor_experiments,
            configuration::set_vendor_experiments,
            user_profiles::list_user_profiles,
            user_profiles::read_graphics_settings,
            user_profiles::save_graphics_settings,
            user_profiles::read_runtime_diagnostics,
            user_profiles::analyze_runtime_telemetry,
            integrity::verify_engine_integrity,
            compatibility::check_build_compatibility,
            runtime::check_runtime_dependencies,
            process_manager::get_engine_status,
            process_manager::read_launcher_startup_log,
            process_manager::launch_engine,
            release_manager::get_latest_engine_release,
            release_manager::get_withdrawn_versions,
            download_manager::download_engine_package,
            download_manager::cancel_engine_download,
            installation_manager::install_latest_engine,
            installation_manager::is_engine_installing,
            installed_engine::get_installed_engine,
            engine_registry::get_engine_registry,
            drive_discovery::get_scan_drives,
            known_folders::get_scan_locations,
            quick_scan::scan_engines_quick,
            deep_scan::scan_engines_deep,
            scan_controller::cancel_engine_scan,
            scan_controller::get_engine_scan_status,
            installation_verification::verify_discovered_installations,
            automatic_registration::auto_register_engines,
            engine_reuse::resolve_existing_engine,
            engine_reuse::select_registered_engine,
            engine_registry::register_current_engine
        ])
        .run(tauri::generate_context!())
        .expect("error while running Goldkuste Launcher");
}
