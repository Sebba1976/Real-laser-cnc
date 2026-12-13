#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod commands;
mod updater;
use tauri::Manager;

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(updater::UpdateState::default())
        .manage(commands::AppState::default())
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let window = window.clone();
                tauri::async_runtime::spawn(async move {
                    commands::shutdown(&window.state::<commands::AppState>()).await;
                    let _ = window.destroy();
                });
            }
        })
        .invoke_handler(tauri::generate_handler![
            updater::check_for_updates,
            updater::install_update,
            commands::list_serial_ports,
            commands::default_profile,
            commands::starter_catalog,
            commands::profile_from_starter,
            commands::laser_preset_from_starter,
            commands::machine_status,
            commands::connect_machine,
            commands::disconnect_machine,
            commands::home_square,
            commands::read_controller_settings,
            commands::profile_from_controller_settings,
            commands::laser_assist,
            commands::jog_machine,
            commands::probe_z,
            commands::start_stream,
            commands::realtime_control,
            commands::send_mdi,
            commands::preview_job,
            commands::preflight_job,
            commands::set_simulator_limit,
            commands::parse_vectors,
            commands::import_vector_file,
            commands::load_profile,
            commands::save_profile,
            commands::update_calibration,
            commands::export_gcode,
            commands::list_laser_presets,
            commands::save_laser_preset,
            commands::delete_laser_preset,
            commands::import_laser_library,
            commands::export_laser_library,
            commands::apply_laser_preset
        ])
        .run(tauri::generate_context!())
        .expect("failed to start desktop shell");
}
