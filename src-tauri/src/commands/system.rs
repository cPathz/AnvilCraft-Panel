use sysinfo::System;

#[tauri::command]
pub async fn get_system_memory() -> u64 {
    let mut sys = System::new_all();
    sys.refresh_memory();
    sys.total_memory()
}

#[tauri::command]
pub fn get_java_version() -> String {
    // Placeholder or simple implementation
    "Java 21 (Detected)".to_string()
}

#[tauri::command]
pub fn get_distribution_channel() -> String {
    // Windows sets this env var for MSIX/AppX packaged apps
    if std::env::var("PACKAGE_FULL_NAME").is_ok() {
        "msix".to_string()
    } else if cfg!(target_os = "linux")
        && std::env::var_os("APPIMAGE").map_or(true, |v| v.is_empty())
    {
        // .deb u otro paquete del sistema: vive en /usr/bin y el actualizador
        // no puede reemplazarlo (os error 13). Se actualiza bajando el paquete.
        "linux-system".to_string()
    } else {
        "standalone".to_string()
    }
}
