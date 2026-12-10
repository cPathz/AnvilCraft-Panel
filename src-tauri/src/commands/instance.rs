use crate::games::minecraft::loaders::registry::LoaderRegistry;
use crate::games::minecraft::loaders::types::VersionMeta;
use crate::games::minecraft::settings::{self as mc_settings, MinecraftSettings};
use crate::games::minecraft::{addons, detect, properties};

use crate::models::{
    GameSettings, Instance, InstanceEngine, InstanceInstallProgress, InstanceSettings,
    InstanceState, Addon, AddonAnalysis, AddonInstallItem
};
use crate::runtime::InstanceRuntime;
use crate::security::{self, join_plain, ImportReset};
use chrono::Utc;
use slug::slugify;
use std::fs;
use std::io::{BufRead, BufReader, Write};
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use rayon::prelude::*;
use tauri::{Emitter, Manager, State};
use uuid::Uuid;

/// Look up a loader in the registry and run its `install`. Used by every
/// non-hybrid engine (Vanilla, the 4 Bukkit loaders, NeoForge, the 3 proxies,
/// and Fabric/Forge/Quilt). The 4 hybrids return an error from `create_instance`
/// before reaching here because their real install logic is a follow-up.
async fn dispatch_via_registry(
    app: &tauri::AppHandle,
    id: &str,
    target_dir: &Path,
    version_str: &str,
    custom_url: Option<&str>,
    accept_eula: bool,
    engine: InstanceEngine,
) -> Result<(), String> {
    let engine_for_err = engine.clone();
    let loader = match LoaderRegistry::global().by_engine(engine) {
        Some(l) => l,
        None => {
            return Err(format!(
                "{:?} loader missing from registry",
                engine_for_err
            ));
        }
    };
    let version_meta = VersionMeta {
        id: version_str.to_string(),
        build: None,
        url: None,
        display_name: version_str.to_string(),
        requires_mc_version: None,
    };
    loader
        .install(app, id, target_dir, &version_meta, custom_url, accept_eula)
        .await
}

fn get_instance_info(app: &tauri::AppHandle, id: &str) -> Result<(PathBuf, Instance), String> {
    let app_data = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let instances_dir = app_data.join("instances");

    if !instances_dir.exists() {
        return Err("Instances directory not found".to_string());
    }

    for entry in fs::read_dir(&instances_dir).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let json_path = entry.path().join("instance.json");
        if json_path.exists() {
            let content = fs::read_to_string(&json_path).map_err(|e| e.to_string())?;
            if let Ok(inst) = serde_json::from_str::<Instance>(&content) {
                if inst.id == id {
                    return Ok((entry.path(), inst));
                }
            }
        }
    }
    Err("Instance not found".to_string())
}

#[tauri::command]
pub async fn create_instance(
    app: tauri::AppHandle,
    name: String,
    loader: String,
    version: String,
    icon: String,
    custom_download_url: Option<String>,
    accept_eula: bool,
) -> Result<String, String> {
    // 1. Resolve AppData path
    let app_data_dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let instances_dir = app_data_dir.join("instances");

    if !instances_dir.exists() {
        fs::create_dir_all(&instances_dir).map_err(|e| e.to_string())?;
    }

    // 1b. Motor: solo los de Minecraft (Terraria se crea por su propio
    // camino). Uno desconocido es un error, nunca Vanilla (D1).
    let engine = match loader.as_str() {
        "Fabric" => InstanceEngine::Fabric,
        "Forge" => InstanceEngine::Forge,
        "NeoForge" => InstanceEngine::NeoForge,
        "Paper" => InstanceEngine::Paper,
        "Spigot" => InstanceEngine::Spigot,
        "Purpur" => InstanceEngine::Purpur,
        "Folia" => InstanceEngine::Folia,
        "Velocity" => InstanceEngine::Velocity,
        "Waterfall" => InstanceEngine::Waterfall,
        "Quilt" => InstanceEngine::Quilt,
        "BungeeCord" => InstanceEngine::BungeeCord,
        "Mohist" => InstanceEngine::Mohist,
        "Arclight" => InstanceEngine::Arclight,
        "Banner" => InstanceEngine::Banner,
        "Magma" => InstanceEngine::Magma,
        "Vanilla" => InstanceEngine::Vanilla,
        other => return Err(format!("Unknown Minecraft server type: {other:?}")),
    };

    // 2. Generate Slug
    let mut slug = slugify(&name);
    let id = Uuid::new_v4().to_string();

    // 3. Handle duplicates
    let mut instance_path = instances_dir.join(&slug);
    let mut counter = 1;
    while instance_path.exists() {
        slug = format!("{}-{}", slugify(&name), counter);
        instance_path = instances_dir.join(&slug);
        counter += 1;
    }

    // 4. Create Dir
    fs::create_dir_all(&instance_path).map_err(|e| e.to_string())?;
    fs::create_dir_all(instance_path.join(".minecraft")).map_err(|e| e.to_string())?;


    // 5.5 Pre-create mods/ and plugins/ folders based on the loader's
    // capabilities, so the user can drop addons in from minute 1 — even
    // before the install finishes downloading the server jar. Done in the
    // synchronous part of create_instance (NOT after install), so the
    // folders exist immediately.
    if let Some(loader) = crate::games::minecraft::loaders::registry::LoaderRegistry::global().by_engine(engine.clone()) {
        let caps = loader.capabilities();
        let mc_dir = instance_path.join(".minecraft");
        if caps.supports_mods {
            let _ = fs::create_dir_all(mc_dir.join("mods"));
        }
        if caps.supports_plugins {
            let _ = fs::create_dir_all(mc_dir.join("plugins"));
        }
    }

    // Calculate build (simplified)
    let build = if let Some(url) = &custom_download_url {
        url.split('/').last().and_then(|f| {
            if f.ends_with(".jar") {
                f.trim_end_matches(".jar")
                    .split('-')
                    .last()
                    .map(|s| s.to_string())
            } else {
                None
            }
        })
    } else {
        None
    };

    let instance = Instance {
        id: id.clone(),
        name,
        icon,
        loader: engine,
        version: version.clone(),
        path: slug,
        date_created: Utc::now(),
        last_played: None,
        // Mark the instance as `Installing` from the moment the JSON is on
        // disk. This gates the Start button (and `start_instance` rejects it
        // with a clear error) until the background install finishes. Without
        // this, a user could click Start while the installer is still writing
        // the server jar, producing a "Missing required library" boot error.
        state: InstanceState::Installing,
        settings: InstanceSettings::default(),
        build,
    };

    // 6. Save JSON
    let json_path = instance_path.join("instance.json");
    let json_content = serde_json::to_string_pretty(&instance).map_err(|e| e.to_string())?;
    fs::write(json_path, json_content).map_err(|e| e.to_string())?;

    // 6.5 handle EULA (moved to background install for Vanilla/Paper)
    // For local imports we still handle it here if it's not a background task

    // 7. Background Install
    let app_handle = app.clone();
    let instance_id = id.clone();
    let instance_version = version.clone();
    let instance_path_clone = instance_path.clone();
    let loader_engine = instance.loader.clone();
    let custom_url_clone = custom_download_url.clone();
    let accept_eula_clone = accept_eula;

    tauri::async_runtime::spawn(async move {
        let _ = app_handle.emit(
            "install-progress",
            InstanceInstallProgress {
                id: instance_id.clone(),
                step: "Creating files...".into(),
                progress: 10,
                total_size: None,
                downloaded: 0,
            },
        );
        std::thread::sleep(std::time::Duration::from_millis(500));

        let result = match loader_engine {
            // Step 5 stub: hybrids are registered (UI shows them) but their
            // install paths are not yet implemented. The registry returns an
            // error from each stub install().
            InstanceEngine::Mohist
            | InstanceEngine::Arclight
            | InstanceEngine::Banner
            | InstanceEngine::Magma => Err(format!(
                "{:?} is not yet supported by the new loader system",
                loader_engine
            )),
            // Step 7 collapse: Vanilla, the 4 Bukkit loaders, NeoForge, the
            // 3 proxies, and Fabric/Forge/Quilt all route through the
            // registry. The per-category branching from Steps 1-4 is gone —
            // the registry's `by_engine` lookup is the single source of truth.
            _ => {
                dispatch_via_registry(
                    &app_handle,
                    &instance_id,
                    &instance_path_clone,
                    &instance_version,
                    custom_url_clone.as_deref(),
                    accept_eula_clone,
                    loader_engine,
                )
                .await
            }
        };


        // On the success path, the loader itself flipped the state to
        // `Stopped` and emitted `instance-update` from inside `install()`
        // (see `loaders::common::finalize_install`) right before its final
        // "Done" emit. That keeps the modal's 100% and the button refresh
        // in the same instant.
        //
        // On the error path, no loader reached that point (either it
        // returned an error or, for hybrid stubs, there is no loader at
        // all). We still need to flip the state so the button isn't
        // stuck on "Installing..." forever, and emit the error event.
        if let Err(e) = result {
            // Loader errored before reaching its success path (or there was no
            // loader at all — e.g. hybrid stubs). Still need to flip the state
            // so the button isn't stuck on "Installing..." forever.
            crate::games::minecraft::loaders::common::finalize_install(
                &app_handle,
                &instance_id,
                &instance_path_clone,
            );
            let _ = app_handle.emit(
                "install-progress",
                InstanceInstallProgress {
                    id: instance_id,
                    step: format!("Error: {}", e),
                    progress: 0,
                    total_size: None,
                    downloaded: 0,
                },
            );
        }
    });

    Ok(id)
}

#[tauri::command]
pub async fn read_instances(
    app: tauri::AppHandle,
    runtime: State<'_, InstanceRuntime>,
) -> Result<Vec<Instance>, String> {
    let app_data = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let instances_dir = app_data.join("instances");

    if !instances_dir.exists() {
        return Ok(Vec::new());
    }

    let mut instances = Vec::new();

    for entry in fs::read_dir(instances_dir).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        if entry.path().is_dir() {
            let json_path = entry.path().join("instance.json");
            if json_path.exists() {
                if let Ok(content) = fs::read_to_string(json_path) {
                    if let Ok(mut instance) = serde_json::from_str::<Instance>(&content) {
                        // Sync state
                        if !runtime.is_running(&instance.id) {
                            if instance.state == InstanceState::Running
                                || instance.state == InstanceState::Starting
                                || instance.state == InstanceState::Stopping
                            {
                                instance.state = InstanceState::Stopped;
                            }
                        }
                        instances.push(instance);
                    }
                }
            }
        }
    }

    instances.sort_by(|a, b| b.date_created.cmp(&a.date_created));
    Ok(instances)
}

#[tauri::command]
pub async fn delete_instance(
    app: tauri::AppHandle,
    runtime: State<'_, InstanceRuntime>,
    id: String,
) -> Result<(), String> {
    // 0. Resolve Instance Path First
    let (target_path, _) = get_instance_info(&app, &id)?;

    // 1. Matar el proceso registrado y cualquier java huérfano de la carpeta
    runtime.kill(&id);

    // 3. A la Papelera, no borrado definitivo (D-C4 de docs/COPIAS_MUNDOS.md):
    //    un borrado por error se recupera, con mundos y copias.
    if target_path.exists() {
        // Retry logic for Windows file locks
        let mut attempts = 0;
        while attempts < 3 {
            match to_recycle_bin(&target_path) {
                Ok(_) => break,
                Err(e) => {
                    if attempts == 2 {
                        return Err(format!("Failed to delete after 3 attempts: {}", e));
                    }
                    std::thread::sleep(std::time::Duration::from_millis(500));
                }
            }
            attempts += 1;
        }
    }
    Ok(())
}

/// Manda una carpeta a la Papelera de Windows (se puede restaurar desde
/// ahí). Fuera de Windows, se borra.
#[cfg(windows)]
pub fn to_recycle_bin(path: &Path) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::Shell::{
        SHFileOperationW, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, FO_DELETE, SHFILEOPSTRUCTW,
    };
    // La Papelera necesita una ruta completa y normal (sin `\\?\`).
    let abs = std::path::absolute(path).map_err(|e| e.to_string())?;
    let text = abs.to_string_lossy();
    let plain = text.strip_prefix(r"\\?\").unwrap_or(&text);
    // Lista de rutas terminada en doble nulo.
    let mut from: Vec<u16> = std::ffi::OsStr::new(plain).encode_wide().collect();
    from.extend([0, 0]);
    let mut op = SHFILEOPSTRUCTW {
        hwnd: std::ptr::null_mut(),
        wFunc: FO_DELETE,
        pFrom: from.as_ptr(),
        pTo: std::ptr::null(),
        fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_NOERRORUI | FOF_SILENT) as u16,
        fAnyOperationsAborted: 0,
        hNameMappings: std::ptr::null_mut(),
        lpszProgressTitle: std::ptr::null(),
    };
    // SAFETY: `op` y `from` viven hasta que la llamada termina.
    let code = unsafe { SHFileOperationW(&mut op) };
    if code != 0 || op.fAnyOperationsAborted != 0 || path.exists() {
        return Err(format!("Could not move the folder to the Recycle Bin (code {code})"));
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn to_recycle_bin(path: &Path) -> Result<(), String> {
    fs::remove_dir_all(path).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn update_instance_name(
    app: tauri::AppHandle,
    id: String,
    name: String,
) -> Result<(), String> {
    if name.trim().len() > 30 {
        return Err("Name too long".to_string());
    }
    let (instance_path, mut inst) = get_instance_info(&app, &id)?;
    
    inst.name = name.clone();
    let json_path = instance_path.join("instance.json");
    let new_json = serde_json::to_string_pretty(&inst).map_err(|e| e.to_string())?;
    fs::write(json_path, new_json).map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub async fn update_instance_icon(
    app: tauri::AppHandle,
    id: String,
    icon: String,
) -> Result<(), String> {
    let (instance_path, mut inst) = get_instance_info(&app, &id)?;

    inst.icon = icon.clone();
    let json_path = instance_path.join("instance.json");
    let new_json = serde_json::to_string_pretty(&inst).map_err(|e| e.to_string())?;
    fs::write(json_path, new_json).map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub async fn update_instance_version(
    app: tauri::AppHandle,
    id: String,
    version: String,
    build: Option<String>,
    loader: Option<String>,
) -> Result<(), String> {
    let (instance_path, mut inst) = get_instance_info(&app, &id)?;

    inst.version = version;
    if build.is_some() {
        inst.build = build;
    }
    if let Some(l) = loader {
        inst.loader = match l.as_str() {
            "Fabric" => InstanceEngine::Fabric,
            "Forge" => InstanceEngine::Forge,
            "Paper" => InstanceEngine::Paper,
            "Spigot" => InstanceEngine::Spigot,
            "Purpur" => InstanceEngine::Purpur,
            "Folia" => InstanceEngine::Folia,
            "Velocity" => InstanceEngine::Velocity,
            "Waterfall" => InstanceEngine::Waterfall,
            "NeoForge" => InstanceEngine::NeoForge,
            "Quilt" => InstanceEngine::Quilt,
            _ => InstanceEngine::Vanilla,
        };
    }
    let json_path = instance_path.join("instance.json");
    let new_json = serde_json::to_string_pretty(&inst).map_err(|e| e.to_string())?;
    fs::write(json_path, new_json).map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub async fn get_instance_addons_type(app: tauri::AppHandle, id: String) -> Result<String, String> {
    let (instance_path, _) = get_instance_info(&app, &id)?;
    Ok(addons::addons_kind(&instance_path).to_string())
}

#[tauri::command]
pub async fn get_instance_addons(app: tauri::AppHandle, id: String, force_scan: bool) -> Result<Vec<Addon>, String> {
    let (instance_path, _) = get_instance_info(&app, &id)?;
    addons::scan_addons(
        &addons::addons_dir(&instance_path),
        &addons::cache_path(&instance_path),
        force_scan,
    )
}

#[tauri::command]
pub async fn save_instance_settings(
    instance_id: String,
    settings: serde_json::Value,
    app: tauri::AppHandle,
) -> Result<(), String> {
    let (instance_path, mut inst) = get_instance_info(&app, &instance_id)?;

    // Los ajustes se leen con el tipo del juego de ESTA instancia (D1): la
    // interfaz no puede mandarle ajustes de otro juego.
    let settings = InstanceSettings::from_value(&inst.loader, settings)?;
    if let GameSettings::Terraria(t) = &settings.game {
        t.validate()?;
    }
    inst.settings = settings;
    let json_path = instance_path.join("instance.json");
    let new_json = serde_json::to_string_pretty(&inst).map_err(|e| e.to_string())?;
    fs::write(json_path, new_json).map_err(|e| e.to_string())?;

    match &inst.settings.game {
        GameSettings::Minecraft(_) => properties::sync_server_properties(
            &properties::server_properties_path(&instance_path),
            inst.settings.port,
        )?,
        // Terraria: el `serverconfig.txt` se regenera en cada arranque.
        GameSettings::Terraria(_) => {}
    }

    Ok(())
}

#[tauri::command]
pub async fn get_instance_max_players(app: tauri::AppHandle, id: String) -> Result<u16, String> {
    let (instance_path, inst) = get_instance_info(&app, &id)?;
    if let GameSettings::Terraria(t) = &inst.settings.game {
        return Ok(t.max_players);
    }
    let props = properties::server_properties_path(&instance_path);
    Ok(properties::read_property(&props, "max-players")
        .and_then(|v| v.parse::<u16>().ok())
        .unwrap_or(20)) // Default if not found
}

#[tauri::command]
pub async fn get_instance_port(app: tauri::AppHandle, id: String) -> Result<u16, String> {
    let (instance_path, inst) = get_instance_info(&app, &id)?;
    if let GameSettings::Terraria(_) = &inst.settings.game {
        return Ok(inst.settings.port);
    }
    let props = properties::server_properties_path(&instance_path);
    Ok(properties::read_property(&props, "server-port")
        .and_then(|v| v.parse::<u16>().ok())
        .unwrap_or(inst.settings.port))
}

#[tauri::command]
pub async fn open_instances_folder(app: tauri::AppHandle, slug: Option<String>) -> Result<(), String> {
    let app_data = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let slug_val = slug.unwrap_or_default();
    let instance_root = app_data.join("instances").join(slug_val);
    let dot_minecraft = instance_root.join(".minecraft");

    let path = if dot_minecraft.exists() {
        dot_minecraft
    } else {
        instance_root
    };

    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer")
            .arg(path)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    #[cfg(target_os = "linux")]
    {
        crate::host_env::clean(&mut std::process::Command::new("xdg-open"))
            .arg(path)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(path)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
pub async fn detect_minecraft_version(path: String) -> Result<String, String> {
    detect::minecraft_version(Path::new(&path))
}

#[tauri::command]
pub async fn create_instance_from_path(
    app: tauri::AppHandle,
    name: String,
    icon: String,
    source_path: String,
    is_file: bool,
    version: String,
    accept_eula: bool,
) -> Result<String, String> {
    let app_data_dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let instances_dir = app_data_dir.join("instances");

    if !instances_dir.exists() {
        fs::create_dir_all(&instances_dir).map_err(|e| e.to_string())?;
    }

    let mut slug = slugify(&name);
    let id = Uuid::new_v4().to_string();

    let mut instance_path = instances_dir.join(&slug);
    let mut counter = 1;
    while instance_path.exists() {
        slug = format!("{}-{}", slugify(&name), counter);
        instance_path = instances_dir.join(&slug);
        counter += 1;
    }

    fs::create_dir_all(&instance_path).map_err(|e| e.to_string())?;
    let dot_minecraft = instance_path.join(".minecraft");
    fs::create_dir_all(&dot_minecraft).map_err(|e| e.to_string())?;

    let mut jar_file = "server.jar".to_string();
    let source = Path::new(&source_path);
    let filename = source.file_name().unwrap_or_default().to_string_lossy();
    let is_installer = filename.contains("-installer");

    if is_file {
        if is_installer {
            // Copy installer to .minecraft
            let installer_dest = dot_minecraft.join(&*filename);
            fs::copy(source, &installer_dest).map_err(|e| e.to_string())?;

            // Background Installation
            let app_handle = app.clone();
            let instance_id = id.clone();
            let working_dir = dot_minecraft.clone();
            let installer_filename = filename.to_string();
            let instance_path_clone = instance_path.clone();
            let instance_path_json = instance_path.join("instance.json");
            tauri::async_runtime::spawn(async move {
                let _ = app_handle.emit(
                    "install-progress",
                    InstanceInstallProgress {
                        id: instance_id.clone(),
                        step: "Ejecutando instalador Forge...".into(),
                        progress: 20,
                        total_size: None,
                        downloaded: 0,
                    },
                );

                // El Java portátil de la app primero (antes era `java` del PATH,
                // que en Linux sin Java del sistema no existe).
                let java = crate::commands::java::find_any_java_executable(&app_handle)
                    .unwrap_or_else(|| std::path::PathBuf::from("java"));
                let mut cmd = std::process::Command::new(&java);
                crate::host_env::clean(&mut cmd);
                cmd.arg("-jar")
                    .arg(&installer_filename)
                    .arg("--installServer")
                    .current_dir(&working_dir)
                    .stdout(std::process::Stdio::piped())
                    .stderr(std::process::Stdio::piped());

                #[cfg(windows)]
                cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW

                let child = cmd.spawn();

                match child {
                    Ok(mut child) => {
                        let stdout = child.stdout.take().unwrap();
                        let reader = BufReader::new(stdout);
                        let mut current_progress = 20;
                        let install_log_path = instance_path_clone.join("install.log");
                        let mut install_log = fs::File::create(&install_log_path).ok();
                        let mut last_emit = std::time::Instant::now();
                        let mut line_count = 0;

                        // Stream output to the UI
                        for line in reader.lines() {
                            if let Ok(l) = line {
                                line_count += 1;
                                let trimmed = l.trim();
                                if !trimmed.is_empty() {
                                    // Write to permanent log file
                                    if let Some(ref mut file) = install_log {
                                        let _ = writeln!(file, "{}", trimmed);
                                    }

                                    // Pseudo-progress: increment slightly up to 85%
                                    // Slow down increments to avoid reaching 85 too fast
                                    if line_count % 10 == 0 && current_progress < 85 {
                                        current_progress += 1;
                                    }

                                    // Throttle UI emissions: Every 200ms or for critical lines
                                    let is_critical = trimmed.contains("Patching")
                                        || trimmed.contains("Downloading")
                                        || trimmed.contains("Extracting")
                                        || trimmed.contains("Success")
                                        || trimmed.contains("Error")
                                        || trimmed.contains("Fail");

                                    if is_critical || last_emit.elapsed().as_millis() > 200 {
                                        let _ = app_handle.emit(
                                            "install-progress",
                                            InstanceInstallProgress {
                                                id: instance_id.clone(),
                                                step: trimmed.to_string(),
                                                progress: current_progress,
                                                total_size: None,
                                                downloaded: 0,
                                            },
                                        );
                                        last_emit = std::time::Instant::now();
                                    }
                                }
                            }
                        }

                        // Wait for completion
                        match child.wait() {
                            Ok(status) if status.success() => {
                                let _ = app_handle.emit(
                                    "install-progress",
                                    InstanceInstallProgress {
                                        id: instance_id.clone(),
                                        step: "Instalación completada, configurando...".into(),
                                        progress: 90,
                                        total_size: None,
                                        downloaded: 0,
                                    },
                                );

                                // Try to find the server jar or set up the bootstrapper
                                let mut final_jar = "server.jar".to_string();
                                if let Ok(entries) = fs::read_dir(&working_dir) {
                                    for entry in entries.flatten() {
                                        let name = entry.file_name().to_string_lossy().to_string();
                                        if (name.contains("forge") || name.contains("neoforge"))
                                            && name.ends_with(".jar")
                                            && !name.contains("installer")
                                        {
                                            final_jar = name;
                                            break;
                                        }
                                    }
                                }

                                // Update instance.json with detected jar
                                if let Ok(content) = fs::read_to_string(&instance_path_json) {
                                    if let Ok(mut inst) = serde_json::from_str::<Instance>(&content)
                                    {
                                        if let Some(mc) = mc_settings::of_mut(&mut inst.settings) {
                                            mc.jar_file = final_jar;
                                        }
                                        inst.loader =
                                            if installer_filename.to_lowercase().contains("neo") {
                                                InstanceEngine::NeoForge
                                            } else {
                                                InstanceEngine::Forge
                                            };
                                        if let Ok(new_json) = serde_json::to_string_pretty(&inst) {
                                            let _ = fs::write(&instance_path_json, new_json);
                                        }
                                    }
                                }

                                // Cleanup installer and log
                                let _ = fs::remove_file(working_dir.join(&installer_filename));
                                let _ = fs::remove_file(&install_log_path);

                                let _ = app_handle.emit(
                                    "install-progress",
                                    InstanceInstallProgress {
                                        id: instance_id,
                                        step: "Done".into(),
                                        progress: 100,
                                        total_size: None,
                                        downloaded: 0,
                                    },
                                );
                            }
                            Ok(status) => {
                                let _ = app_handle.emit(
                                    "install-progress",
                                    InstanceInstallProgress {
                                        id: instance_id,
                                        step: format!(
                                            "El instalador falló con código: {:?}",
                                            status.code()
                                        ),
                                        progress: 0,
                                        total_size: None,
                                        downloaded: 0,
                                    },
                                );
                            }
                            Err(e) => {
                                let _ = app_handle.emit(
                                    "install-progress",
                                    InstanceInstallProgress {
                                        id: instance_id,
                                        step: format!("Error al esperar al instalador: {}", e),
                                        progress: 0,
                                        total_size: None,
                                        downloaded: 0,
                                    },
                                );
                            }
                        }
                    }
                    Err(e) => {
                        let _ = app_handle.emit(
                            "install-progress",
                            InstanceInstallProgress {
                                id: instance_id,
                                step: format!("Error al iniciar el instalador: {}", e),
                                progress: 0,
                                total_size: None,
                                downloaded: 0,
                            },
                        );
                    }
                }
            });
        } else {
            // Normal JAR
            let dest = dot_minecraft.join("server.jar");
            fs::copy(source, dest).map_err(|e| e.to_string())?;
        }
    } else {
        // Copy Directory contents
        let options = fs_extra::dir::CopyOptions::new().content_only(true);
        fs_extra::dir::copy(source, &dot_minecraft, &options).map_err(|e| e.to_string())?;

        // Try to find if there is a jar already
        if let Ok(entries) = fs::read_dir(&dot_minecraft) {
            for entry in entries.flatten() {
                if let Some(ext) = entry.path().extension() {
                    if ext == "jar" {
                        jar_file = entry.file_name().to_string_lossy().to_string();
                        break;
                    }
                }
            }
        }
    }

    let instance = Instance {
        id: id.clone(),
        name,
        icon,
        loader: InstanceEngine::Vanilla, // Initially vanilla, updated in BG if Forge
        version: version
            .replace("Forge/NeoForge Installer (", "")
            .replace(")", ""),
        path: slug,
        date_created: Utc::now(),
        last_played: None,
        state: InstanceState::Stopped,
        settings: InstanceSettings::minecraft(MinecraftSettings {
            jar_file,
            ..MinecraftSettings::default()
        }),
        build: None,
    };

    let json_path = instance_path.join("instance.json");
    let json_content = serde_json::to_string_pretty(&instance).map_err(|e| e.to_string())?;
    fs::write(json_path, json_content).map_err(|e| e.to_string())?;

    // handle EULA for local imports
    if accept_eula {
        properties::write_eula_txt(instance_path.join(".minecraft").join("eula.txt"), true)?;
    }

    Ok(id)
}

#[tauri::command]
pub async fn open_instance_addons_folder(app: tauri::AppHandle, id: String) -> Result<(), String> {
    let (instance_path, _) = get_instance_info(&app, &id)?;
    // Crea plugins/ si no hay mods/ ni plugins/.
    let target = addons::addons_dir_or_create(&instance_path)?;

    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer")
            .arg(target)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    #[cfg(target_os = "linux")]
    {
        crate::host_env::clean(&mut std::process::Command::new("xdg-open"))
            .arg(target)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(target)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
pub async fn analyze_instance_addons(
    app: tauri::AppHandle,
    id: String,
    source_paths: Vec<String>,
) -> Result<Vec<AddonAnalysis>, String> {
    let (instance_folder, _) = get_instance_info(&app, &id)?;

    // 2. Get current addons list for comparison (USING CACHE)
    let existing_addons = addons::scan_addons(
        &addons::addons_dir(&instance_folder),
        &addons::cache_path(&instance_folder),
        false,
    )?;

    // 3. Analyze each source path (IN PARALLEL)
    let mut batch_seen: Vec<Addon> = Vec::new();
    
    // First, extract metadata for all sources in parallel
    let source_metas: Vec<(String, Option<Addon>)> = source_paths.par_iter()
        .map(|p: &String| (p.clone(), addons::extract_addon_metadata(&PathBuf::from(p))))
        .collect();

    let mut results = Vec::new();
    for (path_str, metadata) in source_metas {
        let source_path = PathBuf::from(&path_str);
        if metadata.is_none() {
            results.push(AddonAnalysis {
                source_path: path_str.clone(),
                name: source_path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string(),
                version: "N/A".into(),
                status: "invalid".into(),
                existing_filename: None,
                old_version: None,
                size: 0,
                last_modified: 0,
                platform: "Unknown".into(),
            });
            continue;
        }

        let meta = metadata.unwrap();
        let mut status = "valid".to_string();
        let mut existing_filename = None;
        let mut old_version = None;

        // A. Check for duplicates/updates within current selection (intra-batch)
        let mut found_in_batch = false;
        for seen in &batch_seen {
            if seen.name == meta.name {
                existing_filename = Some(seen.file_name.clone());
                old_version = Some(seen.version.clone());
                status = if seen.version == meta.version && seen.size == meta.size { "duplicate_selection".into() } else { "update_selection".into() };
                found_in_batch = true;
                break;
            }
        }

        if !found_in_batch {
            // B. Check for duplicates/updates against existing files on disk
            for existing in &existing_addons {
                if existing.name == meta.name {
                    existing_filename = Some(existing.file_name.clone());
                    old_version = Some(existing.version.clone());

                    if existing.version == meta.version
                        && existing.size == meta.size
                        && existing.last_modified == meta.last_modified
                    {
                        status = "duplicate".into();
                    } else {
                        status = "update".into();
                    }
                    break;
                }
            }
        }

        batch_seen.push(meta.clone());

        results.push(AddonAnalysis {
            source_path: path_str,
            name: meta.name,
            version: meta.version,
            status,
            existing_filename,
            old_version,
            size: meta.size,
            last_modified: meta.last_modified,
            platform: meta.platform,
        });
    }

    Ok(results)
}

#[tauri::command]
pub async fn install_instance_addons(
    app: tauri::AppHandle,
    id: String,
    items: Vec<AddonInstallItem>,
) -> Result<(), String> {
    let (instance_folder, _) = get_instance_info(&app, &id)?;
    let target_dir = addons::addons_dir_or_create(&instance_folder)?;

    // 2. Process items
    for item in items {
        if item.action == "skip" {
            continue;
        }

        let source = Path::new(&item.source_path);
        if !source.exists() {
            continue;
        }

        // Handle replacement
        if let Some(existing) = item.existing_filename {
            let old_file = join_plain(&target_dir, &existing)?;
            if old_file.exists() {
                fs::remove_file(old_file).map_err(|e| e.to_string())?;
            }
        }

        let file_name = source.file_name().ok_or("Invalid filename")?;
        let dest_path = target_dir.join(file_name);

        fs::copy(source, dest_path).map_err(|e| e.to_string())?;
    }

    Ok(())
}

#[tauri::command]
pub async fn toggle_instance_addon(
    app: tauri::AppHandle,
    id: String,
    file_name: String,
    enabled: bool,
) -> Result<(), String> {
    // Safety check: Is server running?
    if app.state::<InstanceRuntime>().is_running(&id) {
        return Err("No se puede gestionar complementos mientras el servidor está encendido".to_string());
    }

    let (instance_folder, _) = get_instance_info(&app, &id)?;
    let target_dir = addons::addons_dir(&instance_folder);

    let source_path = join_plain(&target_dir, &file_name)?;
    if !source_path.exists() {
        return Err("File not found".to_string());
    }

    let new_name = addons::toggled_name(&file_name, enabled);

    if new_name != file_name {
        fs::rename(source_path, target_dir.join(new_name)).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
pub async fn delete_instance_addon(
    app: tauri::AppHandle,
    id: String,
    file_name: String,
    delete_folder: bool,
) -> Result<(), String> {
    // Safety check: Is server running?
    if app.state::<InstanceRuntime>().is_running(&id) {
        return Err("No se puede eliminar complementos mientras el servidor está encendido".to_string());
    }

    let (instance_folder, _) = get_instance_info(&app, &id)?;
    let target_dir = addons::addons_dir(&instance_folder);

    let file_path = join_plain(&target_dir, &file_name)?;
    if file_path.exists() {
        // 1. Detect possible folder before deleting the file (to have metadata if needed)
        if delete_folder {
            let addon_meta = addons::extract_addon_metadata(&file_path);
            let folder_names = vec![
                file_name.replace(".jar", "").replace(".disabled", "").replace(".bkp", "").replace(".bak", "").replace(".old", "").replace(".off", ""),
                addon_meta.map(|m| m.name).unwrap_or_default(),
            ];

            for f_name in folder_names {
                // El nombre puede venir del plugin.yml DENTRO del jar: un jar
                // malicioso con `name: ../../..` borraría fuera de la instancia.
                let Ok(possible_dir) = join_plain(&target_dir, &f_name) else { continue };
                if possible_dir.exists() && possible_dir.is_dir() {
                    let _ = fs::remove_dir_all(possible_dir);
                    break;
                }
            }
        }

        // 2. Delete the file
        fs::remove_file(file_path).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
pub async fn export_instance(
    app: tauri::AppHandle,
    id: String,
    destination: String,
    include_metadata: bool,
) -> Result<String, String> {
    let app_data = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let instances_dir = app_data.join("instances");

    // Find the instance folder
    let mut instance_root = PathBuf::new();
    let mut is_terraria = false;

    for entry in fs::read_dir(&instances_dir).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let json_path = entry.path().join("instance.json");
        if json_path.exists() {
            let content = fs::read_to_string(&json_path).map_err(|e| e.to_string())?;
            if let Ok(inst) = serde_json::from_str::<Instance>(&content) {
                if inst.id == id {
                    instance_root = entry.path();
                    is_terraria = crate::games::game_id(&inst.loader) == crate::games::GameId::Terraria;
                    break;
                }
            }
        }
    }

    if !instance_root.exists() {
        return Err("Instance not found".to_string());
    }

    // Terraria se exporta siempre con `instance.json`: sin él, importar lo
    // tomaría como Minecraft.
    let include_metadata = include_metadata || is_terraria;

    // Determine source directory
    let source_dir = if include_metadata {
        instance_root.clone()
    } else {
        instance_root.join(".minecraft")
    };

    if !source_dir.exists() {
        return Err("Source directory does not exist".to_string());
    }

    // ── SCAN: calcular bytes totales para progreso preciso basado en datos reales ──
    fn collect_files_with_sizes(dir: &Path) -> Vec<(PathBuf, u64)> {
        let mut files = Vec::new();
        if let Ok(entries) = fs::read_dir(dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    files.extend(collect_files_with_sizes(&path));
                } else if !security::is_secret_file(&path) {
                    let size = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
                    files.push((path, size));
                }
            }
        }
        files
    }

    let all_files = collect_files_with_sizes(&source_dir);
    let total_bytes: u64 = all_files.iter().map(|(_, s)| s).sum();
    let total_files = all_files.len() as u64;

    // Emit initial progress
    let _ = app.emit(
        "export-progress",
        serde_json::json!({
            "progress": 0,
            "total_bytes": total_bytes,
            "step": "starting"
        }),
    );

    // ── BUILD ZIP ──────────────────────────────────────────────────────────────
    // FASES:
    //   0% → 90% = bytes escritos al ZIP (packing)
    //   90% → 95% = zip_writer.finish() escribe el central directory al disco
    //   95% → 100% = verificación de integridad entrada por entrada
    let dest_path = PathBuf::from(&destination);
    let zip_file =
        fs::File::create(&dest_path).map_err(|e| format!("Cannot create file: {}", e))?;
    let mut zip_writer = zip::ZipWriter::new(zip_file);
    let options =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);

    // Recursive file walker — progreso basado en BYTES reales
    fn add_directory_to_zip(
        zip_writer: &mut zip::ZipWriter<fs::File>,
        base_path: &Path,
        current_path: &Path,
        options: zip::write::SimpleFileOptions,
        app: &tauri::AppHandle,
        processed_bytes: &mut u64,
        total_bytes: u64,
    ) -> Result<(), String> {
        let mut entries: Vec<_> = fs::read_dir(current_path)
            .map_err(|e| format!("Cannot read directory {:?}: {}", current_path, e))?
            .filter_map(|e| e.ok())
            .collect();
        entries.sort_by_key(|e| e.path());

        for entry in entries {
            let path = entry.path();
            let relative = path
                .strip_prefix(base_path)
                .map_err(|e| e.to_string())?
                .to_string_lossy()
                .replace('\\', "/");

            // El código de setup de TShock nunca sale de la PC.
            if security::is_secret_file(&path) {
                continue;
            }
            if path.is_dir() {
                let _ = zip_writer.add_directory(format!("{}/", relative), options);
                add_directory_to_zip(zip_writer, base_path, &path, options, app, processed_bytes, total_bytes)?;
            } else {
                let file_size = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);

                zip_writer
                    .start_file(&relative, options)
                    .map_err(|e| format!("Cannot add file '{}': {}", relative, e))?;
                let mut f = fs::File::open(&path)
                    .map_err(|e| format!("Cannot open file {:?}: {}", path, e))?;
                std::io::copy(&mut f, zip_writer)
                    .map_err(|e| format!("Cannot write file '{}': {}", relative, e))?;

                *processed_bytes += file_size;

                // Fase 1: 0% → 90% proporcional a bytes escritos
                let packing_progress = if total_bytes > 0 {
                    ((*processed_bytes as f64 / total_bytes as f64) * 90.0) as u64
                } else {
                    0
                };

                let _ = app.emit(
                    "export-progress",
                    serde_json::json!({
                        "progress": packing_progress,
                        "total_bytes": total_bytes,
                        "step": "packing"
                    }),
                );
            }
        }
        Ok(())
    }

    let mut processed_bytes: u64 = 0;
    add_directory_to_zip(
        &mut zip_writer,
        &source_dir,
        &source_dir,
        options,
        &app,
        &mut processed_bytes,
        total_bytes,
    )?;

    // Fase 2: 90% → 95% — flush del ZIP central directory al disco
    // zip_writer.finish() es la operación que realmente sella el archivo.
    // La barra NO debe llegar a 100% antes de que este paso complete.
    let _ = app.emit(
        "export-progress",
        serde_json::json!({
            "progress": 90,
            "total_bytes": total_bytes,
            "step": "flushing"
        }),
    );
    zip_writer.finish().map_err(|e| e.to_string())?;

    // Fase 3: 95% → 100% — verificación de integridad entrada por entrada
    let _ = app.emit(
        "export-progress",
        serde_json::json!({
            "progress": 95,
            "total_bytes": total_bytes,
            "step": "verifying"
        }),
    );

    let verify_file = fs::File::open(&dest_path)
        .map_err(|e| format!("Cannot open ZIP for verification: {}", e))?;
    let mut verify_archive = zip::ZipArchive::new(verify_file)
        .map_err(|e| format!("ZIP verification failed (corrupt archive): {}", e))?;

    let verify_total = verify_archive.len();
    for i in 0..verify_total {
        let entry = verify_archive
            .by_index(i)
            .map_err(|e| format!("ZIP entry {} is corrupt: {}", i, e))?;
        let _ = entry.name();

        // 95% + fracción del 5% restante por entradas verificadas
        let verify_progress = 95 + ((i as u64 + 1) * 5) / (verify_total.max(1) as u64);
        let _ = app.emit(
            "export-progress",
            serde_json::json!({
                "progress": verify_progress,
                "total_bytes": total_bytes,
                "step": "verifying"
            }),
        );
    }

    let _ = app.emit(
        "export-progress",
        serde_json::json!({
            "progress": 100,
            "total_bytes": total_bytes,
            "step": "done"
        }),
    );

    // Sanity log
    let _ = total_files; // silence unused warning
    Ok(dest_path.to_string_lossy().to_string())
}

/// Resultado de importar: el id nuevo y qué se reseteó por seguridad
/// (ver `security::sanitize_imported_settings`).
#[derive(serde::Serialize)]
pub struct ImportResult {
    id: String,
    reset: Vec<ImportReset>,
}

#[tauri::command]
pub async fn import_instance(
    app: tauri::AppHandle,
    zip_path: String,
) -> Result<ImportResult, String> {
    use std::io::Read;
    use chrono::Utc;
    use slug::slugify;
    use uuid::Uuid;

    let app_data = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let instances_dir = app_data.join("instances");

    if !instances_dir.exists() {
        fs::create_dir_all(&instances_dir).map_err(|e| e.to_string())?;
    }

    let file = fs::File::open(&zip_path).map_err(|e| format!("Cannot open zip: {}", e))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| format!("Invalid zip archive: {}", e))?;

    // Determine if it's a full export (has instance.json at root)
    let mut has_instance_json = false;
    let mut instance_json_content = String::new();
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
        if entry.name() == "instance.json" {
            has_instance_json = true;
            entry.read_to_string(&mut instance_json_content).map_err(|e| e.to_string())?;
            break;
        }
    }

    let new_id = Uuid::new_v4().to_string();
    
    let mut inst = if has_instance_json {
        let mut parsed: Instance = serde_json::from_str(&instance_json_content)
            .map_err(|e| format!("Invalid instance.json: {}", e))?;
        parsed.id = new_id.clone();
        parsed.name = format!("{} (Imported)", parsed.name);
        // Un estado "Running"/"Installing" heredado dejaría la instancia trabada.
        parsed.state = InstanceState::Stopped;
        parsed.last_played = None;
        parsed
    } else {
        Instance {
            id: new_id.clone(),
            name: "Imported Server".to_string(),
            version: "1.20.4".to_string(),
            loader: InstanceEngine::Vanilla,
            date_created: Utc::now(),
            icon: String::from("vanilla"),
            path: String::from(""), 
            last_played: None,
            state: InstanceState::Stopped,
            build: None,
            settings: InstanceSettings::minecraft(MinecraftSettings {
                min_ram: 2048,
                ..MinecraftSettings::default()
            }),
        }
    };

    // Seguridad: el ZIP no decide qué programa se ejecuta en esta PC.
    // Cada juego limpia sus propios ajustes (el `match` obliga a pensarlo
    // cuando haya otro juego).
    let mut reset = match &mut inst.settings.game {
        GameSettings::Minecraft(mc) => security::sanitize_imported_settings(mc, &app_data.join("runtimes")),
        GameSettings::Terraria(t) => security::sanitize_imported_terraria(t),
    };
    // Ícono: solo imágenes de la app (ni nombres sueltos como "vanilla", que salen
    // rotos, ni URLs de internet). Si no, uno al azar que sí existe.
    security::sanitize_icon(&mut inst.icon, &inst.id);

    let slug = slugify(&inst.name);
    inst.path = slug.clone();
    let target_dir = instances_dir.join(&slug);

    let final_target_dir = if target_dir.exists() && fs::read_dir(&target_dir).map(|mut d| d.next().is_some()).unwrap_or(false) {
        let unique_slug = format!("{}-{}", slug, &new_id[0..6]);
        inst.path = unique_slug.clone();
        instances_dir.join(unique_slug)
    } else {
        target_dir
    };

    fs::create_dir_all(&final_target_dir).map_err(|e| e.to_string())?;

    let dot_minecraft_dir = final_target_dir.join(".minecraft");
    if !has_instance_json {
        fs::create_dir_all(&dot_minecraft_dir).map_err(|e| e.to_string())?;
    }

    let total_files = archive.len();
    let mut processed = 0;

    let _ = app.emit("import-progress", serde_json::json!({
        "progress": 0,
        "total": total_files,
        "step": "starting"
    }));

    for i in 0..archive.len() {
        let mut file = archive.by_index(i).map_err(|e| e.to_string())?;
        let outpath = match file.enclosed_name() {
            Some(path) => {
                if has_instance_json {
                    final_target_dir.join(path)
                } else {
                    dot_minecraft_dir.join(path)
                }
            },
            None => continue,
        };

        if file.name().ends_with('/') {
            fs::create_dir_all(&outpath).map_err(|e| e.to_string())?;
        } else {
            if let Some(p) = outpath.parent() {
                if !p.exists() {
                    fs::create_dir_all(p).map_err(|e| e.to_string())?;
                }
            }
            if file.name() != "instance.json" || !has_instance_json {
                let mut outfile = fs::File::create(&outpath).map_err(|e| e.to_string())?;
                std::io::copy(&mut file, &mut outfile).map_err(|e| e.to_string())?;
            }
        }
        
        processed += 1;
        let progress = if total_files > 0 { (processed * 100) / total_files } else { 0 };
        let _ = app.emit("import-progress", serde_json::json!({
            "progress": progress,
            "total": total_files,
            "step": "extracting"
        }));
    }

    // Terraria: el programa que trajo el ZIP no se usa. Se reinstala desde
    // la descarga verificada (se conservan mundos, datos de TShock y plugins).
    let reinstall = crate::games::game_id(&inst.loader) == crate::games::GameId::Terraria;
    if reinstall {
        inst.state = InstanceState::Installing;
    }
    // tModLoader: los mods del ZIP son código de quien lo armó. Se quedan,
    // pero apagados y con el aviso de riesgo otra vez (antes de que se pueda
    // arrancar nada).
    if inst.loader == InstanceEngine::TModLoader {
        let mods = crate::games::terraria::workshop::quarantine_imported(&final_target_dir)?;
        if !mods.is_empty() {
            reset.push(security::ImportReset::TmlMods { removed: mods });
        }
    }

    // Write the new instance.json
    let new_json_content = serde_json::to_string_pretty(&inst).map_err(|e| e.to_string())?;
    fs::write(final_target_dir.join("instance.json"), new_json_content).map_err(|e| e.to_string())?;
    if reinstall {
        crate::commands::terraria::spawn_install(app.clone(), inst.id.clone(), inst.loader.clone(), inst.version.clone(), app_data.clone(), final_target_dir.clone());

    }

    let _ = app.emit("import-progress", serde_json::json!({
        "progress": 100,
        "total": total_files,
        "step": "done"
    }));

    Ok(ImportResult { id: inst.id, reset })
}

#[cfg(test)]
mod papelera_tests {
    use super::*;

    /// Deja una carpeta de prueba en la Papelera **de verdad**: por eso va
    /// aparte. `cargo test --lib papelera -- --ignored`
    #[cfg(windows)]
    #[test]
    #[ignore]
    fn la_carpeta_va_a_la_papelera() {
        let d = std::env::temp_dir().join(format!("anvilcraft-prueba-papelera-{}", std::process::id()));
        fs::create_dir_all(d.join("server").join("worlds")).unwrap();
        fs::write(d.join("server").join("worlds").join("Mundo.wld"), b"x").unwrap();
        to_recycle_bin(&d).unwrap();
        assert!(!d.exists());
        assert!(to_recycle_bin(&d).is_err(), "lo que no existe no se puede mover");
    }
}
