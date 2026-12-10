// Learn more about Tauri commands at https://tauri.app/develop/calling-rust/

use std::sync::Mutex;
use tauri::{Emitter, Manager};

pub mod commands;
pub mod download;
mod version;
pub mod games;
pub mod models;
pub mod runtime;
pub mod security;
pub mod settings;
pub mod modules;
pub mod host_env;
pub mod webview_guard;
pub mod wayland_fix;


use notify::{Watcher, RecursiveMode, Event};
use models::AddonWatcherState;
use runtime::InstanceRuntime;
use settings::AppSettings;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .setup(|app| {
            // Única puerta para arrancar/detener/observar servidores (ver runtime/mod.rs)
            app.manage(InstanceRuntime::new(app.app_handle().clone()));
            
            // Setup Addon Watcher
            let app_handle = app.app_handle().clone();
            
            // Forzar el título correcto desde Rust
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.set_title(&format!("AnvilCraft Panel v.{} (beta)", env!("CARGO_PKG_VERSION")));
                // Linux: si muere el proceso de la página, no quedar colgada.
                webview_guard::watch(&window);
            }

            let app_data = app_handle.path().app_data_dir().unwrap();
            // Ajustes de la app (por ahora, la configuración de los módulos)
            app.manage(AppSettings::load(&app_data));
            let instances_dir = app_data.join("instances");
            
            if instances_dir.exists() {
                let mut watcher = notify::recommended_watcher(move |res: notify::Result<Event>| {
                    match res {
                        Ok(event) => {
                            for path in event.paths {
                                let p_str = path.to_string_lossy();
                                if (p_str.contains("mods") || p_str.contains("plugins")) && 
                                   (p_str.ends_with(".jar") || p_str.ends_with(".disabled") || p_str.contains("addons_cache.json")) {
                                    let _ = app_handle.emit("addons-changed", ());
                                    break;
                                }
                            }
                        }
                        Err(_) => {}
                    }
                }).unwrap();
                
                let _ = watcher.watch(&instances_dir, RecursiveMode::Recursive);
                app.manage(AddonWatcherState(Mutex::new(Some(watcher))));
            } else {
                app.manage(AddonWatcherState(Mutex::new(None)));
            }

            // Módulos opcionales (ver modules/mod.rs). Arrancan solo los activados.
            modules::init(app.app_handle());

            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let app = window.app_handle();
                let has_running_tasks = !app.state::<InstanceRuntime>().running_ids().is_empty();

                if has_running_tasks {
                    // Prevent close
                    api.prevent_close();
                    // Notify frontend
                    let _ = app.emit("app-close-forbidden", ());
                    // Optional: Bring window to front
                    let _ = window.set_focus();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            // Instance
            commands::instance::create_instance,
            commands::terraria::create_terraria_instance,
            commands::terraria::set_terraria_tshock_journey,
            commands::terraria::change_terraria_version,
            commands::terraria::list_terraria_backups,
            commands::terraria::restore_terraria_backup,
            commands::terraria::list_tml_mods,
            commands::terraria::set_tml_mods,
            commands::terraria::open_tml_mods_folder,
            commands::terraria::tml_workshop_status,
            commands::terraria::tml_workshop_details,
            commands::terraria::tml_workshop_install,
            commands::terraria::tml_workshop_update,
            commands::terraria::get_terraria_info,
            commands::instance::read_instances,
            commands::instance::delete_instance,
            commands::instance::update_instance_icon,
            commands::instance::update_instance_name,
            commands::instance::update_instance_version,
            commands::instance::save_instance_settings,
            commands::instance::get_instance_port,
            commands::instance::open_instances_folder,
            commands::instance::detect_minecraft_version,
            commands::instance::create_instance_from_path,
            commands::instance::get_instance_max_players,
            commands::instance::get_instance_addons_type,
            commands::instance::get_instance_addons,
            commands::instance::open_instance_addons_folder,
            commands::instance::analyze_instance_addons,
            commands::instance::install_instance_addons,
            commands::instance::toggle_instance_addon,
            commands::instance::delete_instance_addon,
            commands::instance::export_instance,
            commands::instance::import_instance,
            // Server
            commands::server::start_instance,
            commands::server::stop_instance,
            commands::server::kill_instance,
            commands::server::send_command,
            commands::server::get_instance_usage,
            // Módulos opcionales
            modules::available_modules,
            #[cfg(feature = "agent-bridge")]
            modules::agent_bridge::agent_bridge_status,
            #[cfg(feature = "agent-bridge")]
            modules::agent_bridge::agent_bridge_set_enabled,
            #[cfg(feature = "agent-bridge")]
            modules::agent_bridge::agent_bridge_set_access,
            #[cfg(feature = "agent-bridge")]
            modules::agent_bridge::agent_bridge_token,
            #[cfg(feature = "agent-bridge")]
            modules::agent_bridge::agent_bridge_regenerate_token,
            #[cfg(feature = "internet-playit")]
            modules::internet::internet_status,
            #[cfg(feature = "internet-playit")]
            modules::internet::internet_set_enabled,
            #[cfg(feature = "internet-playit")]
            modules::internet::internet_link_start,
            #[cfg(feature = "internet-playit")]
            modules::internet::internet_link_cancel,
            #[cfg(feature = "internet-playit")]
            modules::internet::internet_unlink,
            #[cfg(feature = "internet-playit")]
            modules::internet::internet_account,
            #[cfg(feature = "internet-playit")]
            modules::internet::internet_instance,
            #[cfg(feature = "internet-playit")]
            modules::internet::internet_set_shared,
            #[cfg(feature = "internet-playit")]
            modules::internet::internet_set_public,
            // Versions
            commands::versions::get_minecraft_versions,
            commands::versions::get_project_versions,
            commands::versions::get_neoforge_versions,
            commands::versions::get_neoforge_mc_versions,
            // CurseForge / Modpack Importer
            commands::curseforge::import_curseforge_zip,
            // System
            commands::system::get_system_memory,
            commands::system::get_java_version,
            commands::system::get_distribution_channel,
            // Dev
            commands::dev::import_minecraft_data,
            commands::dev::get_data_stats,
            // Java
            commands::java::get_available_java_versions,
            commands::java::download_java_runtime,
            commands::java::get_available_zulu_versions,
            commands::java::download_zulu_runtime,
            // Version
            commands::version::get_app_version,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
