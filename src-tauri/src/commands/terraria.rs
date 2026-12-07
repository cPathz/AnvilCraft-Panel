//! Commands de la interfaz para Terraria (etapa 4 de `docs/MULTI_JUEGO.md`).
//! Capa delgada: lo que se instala, cómo se verifica y qué se valida lo
//! decide `games::terraria`.

use std::fs;
use std::path::{Path, PathBuf};

use chrono::Utc;
use slug::slugify;
use tauri::{Emitter, Manager};
use uuid::Uuid;

use crate::games::terraria::{self, install, mods, settings as tsettings, steamcmd, versions, workshop, DotnetInfo, Variant};
use crate::models::{GameSettings, Instance, InstanceEngine, InstanceInstallProgress, InstanceSettings, InstanceState};
use crate::runtime::{store, InstanceRuntime};
use crate::security;

/// Lo que muestra la interfaz de una instancia de Terraria (versiones y el
/// indicador de .NET que pidió Luis).
#[derive(serde::Serialize)]
pub struct TerrariaInfo {
    pub terraria_version: &'static str,
    pub tshock_version: &'static str,
    /// Versión del server oficial por defecto (la más nueva).
    pub official_version: &'static str,
    /// Versiones del server oficial que se pueden elegir, la más nueva primero.
    pub official_versions: Vec<&'static str>,
    /// El XNA que pide el server oficial (lo instala el juego).
    pub xna_installed: bool,
    pub dotnet: DotnetInfo,
    /// El .NET ya está bajado (crear otra instancia no lo vuelve a bajar).
    pub dotnet_installed: bool,
    /// tModLoader (etapa 5.3): su versión, la de Terraria que trae y su .NET.
    pub tmodloader_version: &'static str,
    pub tmodloader_terraria_version: &'static str,
    pub tmodloader_dotnet_version: &'static str,
}

#[tauri::command]
pub async fn get_terraria_info(app: tauri::AppHandle) -> Result<TerrariaInfo, String> {
    let app_data = app.path().app_data_dir().map_err(|e| e.to_string())?;
    Ok(TerrariaInfo {
        terraria_version: terraria::TERRARIA_VERSION,
        tshock_version: terraria::TSHOCK_VERSION,
        official_version: terraria::OFFICIAL_VERSION,
        official_versions: install::OFFICIAL_RELEASES.iter().map(|r| r.version).collect(),
        xna_installed: terraria::xna_installed(),
        dotnet: terraria::dotnet_info(),
        dotnet_installed: install::dotnet_dir(&app_data).join("host").join("fxr").is_dir(),
        tmodloader_version: terraria::TML_VERSION,
        tmodloader_terraria_version: terraria::TML_TERRARIA_VERSION,
        tmodloader_dotnet_version: terraria::TML_DOTNET_VERSION,
    })
}

/// El motor que pide la interfaz. Solo motores de Terraria; sin dato, TShock
/// (lo que se creaba antes de la etapa 5.1).
fn terraria_engine(engine: Option<&str>) -> Result<InstanceEngine, String> {
    match engine {
        None | Some("TShock") => Ok(InstanceEngine::TShock),
        Some("TerrariaOfficial") => Ok(InstanceEngine::TerrariaOfficial),
        Some("TModLoader") => Ok(InstanceEngine::TModLoader),
        Some(_) => Err("Unknown Terraria server type".into()),
    }
}

/// Crea una instancia de Terraria (TShock, oficial o tModLoader) y la instala en segundo
/// plano: todo se baja **verificado** (`games::terraria::install`).
/// Devuelve el id enseguida; el avance llega por `install-progress`.
#[tauri::command]
pub async fn create_terraria_instance(
    app: tauri::AppHandle,
    name: String,
    icon: String,
    settings: serde_json::Value,
    engine: Option<String>,
) -> Result<String, String> {
    let name = name.trim().to_string();
    if name.is_empty() || name.chars().count() > 64 || name.chars().any(char::is_control) {
        return Err("Invalid instance name".into());
    }
    let engine = terraria_engine(engine.as_deref())?;
    let variant = Variant::of(&engine).ok_or("Not a Terraria engine")?;
    // Siempre la más nueva: Steam actualiza el juego solo y no deja volver a
    // versiones recientes (etapa 5.2). Para pasar a otra: subir de versión.
    let version = variant.terraria_version().to_string();
    // Ajustes con el tipo de Terraria y validados antes de crear nada.
    let settings = InstanceSettings::from_value(&engine, settings)?;
    tsettings::of(&settings)
        .ok_or_else(|| "Not Terraria settings".to_string())?
        .validate()?;

    let app_data = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let instances_dir = app_data.join("instances");
    fs::create_dir_all(&instances_dir).map_err(|e| e.to_string())?;
    let (slug, instance_path) = free_slug(&instances_dir, &name);
    fs::create_dir_all(instance_path.join("server")).map_err(|e| e.to_string())?;

    let id = Uuid::new_v4().to_string();
    let mut icon = icon;
    security::sanitize_icon(&mut icon, &id);
    let instance = Instance {
        id: id.clone(),
        name,
        icon,
        loader: engine.clone(),
        version: version.clone(),
        path: slug,
        date_created: Utc::now(),
        last_played: None,
        state: InstanceState::Installing,
        settings,
        // `build`: la versión de TShock o de tModLoader; el oficial no tiene otra.
        build: match variant {
            Variant::TShock => Some(terraria::TSHOCK_VERSION.to_string()),
            Variant::TModLoader => Some(terraria::TML_VERSION.to_string()),
            Variant::Official => None,
        },
    };
    let json = serde_json::to_string_pretty(&instance).map_err(|e| e.to_string())?;
    fs::write(instance_path.join("instance.json"), json).map_err(|e| e.to_string())?;
    let _ = app.emit("instance-update", ());

    spawn_install(app, id.clone(), engine, version, app_data, instance_path);
    Ok(id)
}

/// Una carpeta libre en `instances/` para ese nombre (`isla`, `isla-1`...).
fn free_slug(instances_dir: &Path, name: &str) -> (String, PathBuf) {
    let base = Some(slugify(name)).filter(|s| !s.is_empty()).unwrap_or_else(|| "terraria".into());
    let mut slug = base.clone();
    let mut n = 1;
    while instances_dir.join(&slug).exists() {
        slug = format!("{base}-{n}");
        n += 1;
    }
    let path = instances_dir.join(&slug);
    (slug, path)
}

/// Instala en segundo plano, con progreso, lo que pide el motor (TShock:
/// .NET si falta y TShock; oficial: su zip) y deja la instancia en
/// `Stopped` (con o sin error, como los loaders de Minecraft: si falló, el
/// arranque lo explica). También lo usa importar.
pub fn spawn_install(
    app: tauri::AppHandle,
    id: String,
    engine: InstanceEngine,
    version: String,
    app_data: PathBuf,
    instance_path: PathBuf,
) {
    tauri::async_runtime::spawn(async move {
        let emit = |step: String, progress: u64, downloaded: u64, total: Option<u64>| {
            let _ = app.emit(
                "install-progress",
                InstanceInstallProgress { id: id.clone(), step, progress, total_size: total, downloaded },
            );
        };
        // TShock: .NET ocupa 0-50 % de la barra y TShock 50-100 %.
        let fase_de = |desde: u64, ancho: u64, que: String| {
            let emit = &emit;
            move |p: install::Progress| {
                let pct = if p.total > 0 { p.downloaded * ancho / p.total } else { 0 };

                let step = match p.step {
                    "download" => format!("Downloading {que}..."),
                    "verify" => format!("Verifying {que}..."),
                    _ => format!("Extracting {que}..."),
                };
                emit(step, desde + pct, p.downloaded, Some(p.total));
            }
        };
        let fase = |desde: u64, que: String| fase_de(desde, 50, que);
        let mut p_dotnet = fase(0, format!(".NET {}", terraria::DOTNET_VERSION));
        let mut p_tshock = fase(50, format!("TShock {}", terraria::TSHOCK_VERSION));
        let mut p_dotnet8 = fase(0, format!(".NET {}", terraria::TML_DOTNET_VERSION));
        let mut p_tml = fase(50, format!("tModLoader {}", terraria::TML_VERSION));
        // El oficial es una sola descarga: ocupa la barra entera.
        let mut p_oficial = fase_de(0, 100, format!("Terraria server {version}"));

        let result = async {
            match Variant::of(&engine) {
                Some(Variant::TShock) => {
                    install::ensure_dotnet(&app_data, &mut p_dotnet).await?;
                    install::install_tshock(&app_data, &instance_path, &mut p_tshock).await
                }
                Some(Variant::Official) => install::install_official(&app_data, &instance_path, &version, &mut p_oficial).await,
                Some(Variant::TModLoader) => {
                    install::ensure_dotnet8(&app_data, &mut p_dotnet8).await?;
                    install::install_tmodloader(&app_data, &instance_path, &mut p_tml).await
                }
                None => Err("Not a Terraria engine".to_string()),
            }
        }
        .await;

        if let Some(instances_dir) = instance_path.parent() {
            let _ = store::set_state(instances_dir, &id, InstanceState::Stopped);
        }
        let _ = app.emit("instance-update", ());
        match result {
            Ok(()) => emit("Done".into(), 100, 0, None),
            Err(e) => emit(format!("Error: {e}"), 0, 0, None),
        }
    });
}

/// Guarda los permisos de Viaje de TShock por grupo y, si el server está
/// encendido, los aplica **en vivo** por la consola (TShock los guarda en su
/// base al instante, probado). Apagado, se aplican al próximo arranque
/// (`on_ready_commands`). Devuelve si se aplicaron en vivo.
///
/// Es del panel (el dueño), no del bridge: la IA sigue sin poder usar `group`.
#[tauri::command]
pub async fn set_terraria_tshock_journey(
    app: tauri::AppHandle,
    runtime: tauri::State<'_, InstanceRuntime>,
    instance_id: String,
    groups: std::collections::BTreeMap<String, Vec<String>>,
) -> Result<bool, String> {
    let instances_dir = app.path().app_data_dir().map_err(|e| e.to_string())?.join("instances");
    let (mut inst, path) = store::find(&instances_dir, &instance_id).ok_or("Instance not found")?;
    if Variant::of(&inst.loader) != Some(Variant::TShock) {
        return Err("TShock journey permissions only apply to TShock servers".into());
    }
    let GameSettings::Terraria(t) = &mut inst.settings.game else {
        return Err("Not a Terraria instance".into());
    };
    t.tshock_journey = groups;
    t.validate()?;
    let commands = t.tshock_journey_commands();
    let json = serde_json::to_string_pretty(&inst).map_err(|e| e.to_string())?;
    fs::write(path.join("instance.json"), json).map_err(|e| e.to_string())?;

    if !runtime.is_running(&instance_id) || commands.is_empty() {
        return Ok(false);
    }
    for c in &commands {
        runtime.send_command(&instance_id, c).map_err(|e| e.to_string())?;
    }
    Ok(true)
}

/// Busca una instancia **oficial** de Terraria que no esté corriendo ni
/// instalándose: cambiar de versión o restaurar mundos con el server
/// prendido rompería el mundo.
fn stopped_official(
    app: &tauri::AppHandle,
    runtime: &InstanceRuntime,
    instance_id: &str,
) -> Result<(Instance, PathBuf, PathBuf), String> {
    let app_data = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let instances_dir = app_data.join("instances");
    let (inst, path) = store::find(&instances_dir, instance_id).ok_or("Instance not found")?;
    if Variant::of(&inst.loader) != Some(Variant::Official) {
        return Err("Only the official Terraria server can change version".into());
    }
    if runtime.is_running(instance_id) || inst.state != InstanceState::Stopped {
        return Err("Stop the server first".into());
    }
    Ok((inst, path, app_data))
}

/// Cambia la versión de un server oficial: copia los mundos
/// (`backups/terraria-<versión>-<fecha>`), cambia la versión y reinstala
/// el programa (los mundos se conservan). Solo **sube** (§4 de
/// `TERRARIA_TIPOS.md`); para volver se restaura una copia. Devuelve el
/// nombre de la copia.
#[tauri::command]
pub async fn change_terraria_version(
    app: tauri::AppHandle,
    runtime: tauri::State<'_, InstanceRuntime>,
    instance_id: String,
    version: String,
) -> Result<String, String> {
    let (mut inst, path, app_data) = stopped_official(&app, &runtime, &instance_id)?;
    versions::check_upgrade(&inst.version, &version)?;
    let backup = versions::backup_worlds(&path, &inst.version, Utc::now())?;
    set_version_and_reinstall(app, &mut inst, &path, app_data, version)?;
    Ok(backup)
}

/// Las copias de los mundos de una instancia, la más nueva primero.
#[tauri::command]
pub async fn list_terraria_backups(app: tauri::AppHandle, instance_id: String) -> Result<Vec<versions::Backup>, String> {
    let instances_dir = app.path().app_data_dir().map_err(|e| e.to_string())?.join("instances");
    let (inst, path) = store::find(&instances_dir, &instance_id).ok_or("Instance not found")?;
    if Variant::of(&inst.loader).is_none() {
        return Err("Not a Terraria instance".into());
    }
    Ok(versions::list_backups(&path))
}

/// Restaura una copia: guarda primero los mundos actuales en otra copia,
/// deja los de la copia y vuelve el server a la versión de la copia
/// (reinstalando si cambia). Devuelve el nombre de la copia de lo que había.
#[tauri::command]
pub async fn restore_terraria_backup(
    app: tauri::AppHandle,
    runtime: tauri::State<'_, InstanceRuntime>,
    instance_id: String,
    backup: String,
) -> Result<String, String> {
    let app_data = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let (mut inst, path) = store::find(&app_data.join("instances"), &instance_id).ok_or("Instance not found")?;
    let variant = Variant::of(&inst.loader).ok_or("Not a Terraria instance")?;
    if runtime.is_running(&instance_id) || inst.state != InstanceState::Stopped {
        return Err("Stop the server first".into());
    }
    // El Oficial puede volver a cualquier versión de su lista (reinstala);
    // TShock y tModLoader traen una sola versión: solo copias de esa.
    let own = variant.terraria_version();
    let usable = |v: &str| match variant {
        Variant::Official => install::official_release(v).is_some(),
        _ => v == own,
    };
    let current = if variant == Variant::Official { inst.version.clone() } else { own.to_string() };
    let (version, safety) = versions::restore_backup(&path, &backup, &current, Utc::now(), usable)?;
    if variant == Variant::Official && version != inst.version {
        set_version_and_reinstall(app, &mut inst, &path, app_data, version)?;
    }
    Ok(safety)
}

/// Guarda la versión nueva en `instance.json`, marca la instancia como
/// instalándose (no se puede arrancar a medias) y reinstala en segundo plano.
fn set_version_and_reinstall(
    app: tauri::AppHandle,
    inst: &mut Instance,
    path: &Path,
    app_data: PathBuf,
    version: String,
) -> Result<(), String> {
    inst.version = version.clone();
    inst.state = InstanceState::Installing;
    let json = serde_json::to_string_pretty(&*inst).map_err(|e| e.to_string())?;
    fs::write(path.join("instance.json"), json).map_err(|e| e.to_string())?;
    let _ = app.emit("instance-update", ());
    spawn_install(app, inst.id.clone(), inst.loader.clone(), version, app_data, path.to_path_buf());
    Ok(())
}

/// Una instancia de tModLoader y su carpeta.
fn tml_instance(app: &tauri::AppHandle, instance_id: &str) -> Result<PathBuf, String> {
    let instances_dir = app.path().app_data_dir().map_err(|e| e.to_string())?.join("instances");
    let (inst, path) = store::find(&instances_dir, instance_id).ok_or("Instance not found")?;
    if Variant::of(&inst.loader) != Some(Variant::TModLoader) {
        return Err("Mods only apply to tModLoader servers".into());
    }
    Ok(path)
}

/// Los mods de la carpeta de una instancia de tModLoader y cuáles están activos.
#[tauri::command]
pub async fn list_tml_mods(app: tauri::AppHandle, instance_id: String) -> Result<Vec<mods::TmlMod>, String> {
    Ok(mods::list(&tml_instance(&app, &instance_id)?))
}

/// Guarda qué mods quedan activos (rige desde el próximo arranque).
#[tauri::command]
pub async fn set_tml_mods(app: tauri::AppHandle, instance_id: String, enabled: Vec<String>) -> Result<(), String> {
    mods::set_enabled(&tml_instance(&app, &instance_id)?, &enabled)
}

/// Abre en el Explorador la carpeta de mods (la crea si no existe).
#[tauri::command]
pub async fn open_tml_mods_folder(app: tauri::AppHandle, instance_id: String) -> Result<(), String> {
    let dir = mods::mods_dir(&tml_instance(&app, &instance_id)?);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    #[cfg(target_os = "windows")]
    std::process::Command::new("explorer").arg(&dir).spawn().map_err(|e| e.to_string())?;
    Ok(())
}

// ── mods desde Steam Workshop (etapa 5.4) ─────────────────────────────

/// Una instancia de tModLoader, su carpeta, AppData y si está prendida (o
/// instalándose).
fn tml_instance_full(
    app: &tauri::AppHandle,
    runtime: &InstanceRuntime,
    instance_id: &str,
) -> Result<(PathBuf, PathBuf, bool), String> {
    let app_data = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let (inst, path) = store::find(&app_data.join("instances"), instance_id).ok_or("Instance not found")?;
    if Variant::of(&inst.loader) != Some(Variant::TModLoader) {
        return Err("Mods only apply to tModLoader servers".into());
    }
    let busy = runtime.is_running(instance_id) || inst.state != InstanceState::Stopped;
    Ok((path, app_data, busy))
}

/// Lo que la pestaña Mods necesita saber de Workshop.
#[derive(serde::Serialize)]
pub struct WorkshopStatus {
    /// SteamCMD ya está (si no, la primera instalación lo baja: avisar).
    pub steamcmd_installed: bool,
    pub steamcmd_first_mb: u64,
    /// Ya marcó "Entiendo el riesgo" en esta instancia (D-T10).
    pub risk_accepted: bool,
    /// Nombre del mod → número de Workshop (los que bajó el panel).
    pub mods: std::collections::BTreeMap<String, String>,
}

#[tauri::command]
pub async fn tml_workshop_status(app: tauri::AppHandle, instance_id: String) -> Result<WorkshopStatus, String> {
    let path = tml_instance(&app, &instance_id)?;
    let app_data = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let rec = workshop::load_record(&path);
    Ok(WorkshopStatus {
        steamcmd_installed: steamcmd::is_installed(&app_data),
        steamcmd_first_mb: steamcmd::FIRST_RUN_MB,
        risk_accepted: rec.risk_accepted,
        mods: rec.mods,
    })
}

/// Los datos de Steam de lo que pegó el usuario (antes de bajar nada).
#[tauri::command]
pub async fn tml_workshop_details(input: String) -> Result<workshop::ItemDetails, String> {
    let id = workshop::parse_item_id(&input).ok_or("WORKSHOP_BAD_LINK")?;
    workshop::fetch_details(id).await
}

#[derive(serde::Serialize)]
pub struct WorkshopInstallResult {
    pub installed: workshop::Installed,
    /// Lo que la página de Workshop marca como necesario y no está
    /// instalado (para ofrecer "Bajar también").
    pub required: Vec<workshop::ItemDetails>,
}

/// Baja un mod de Workshop con SteamCMD y lo pone en la carpeta de mods.
/// La primera vez en la instancia exige `accept_risk` (D-T10). Con el
/// server prendido solo se agregan mods nuevos (no se reemplaza uno en uso).
#[tauri::command]
pub async fn tml_workshop_install(
    app: tauri::AppHandle,
    runtime: tauri::State<'_, InstanceRuntime>,
    instance_id: String,
    input: String,
    accept_risk: bool,
) -> Result<WorkshopInstallResult, String> {
    let (path, app_data, busy) = tml_instance_full(&app, &runtime, &instance_id)?;
    let id = workshop::parse_item_id(&input).ok_or("WORKSHOP_BAD_LINK")?;
    let mut rec = workshop::load_record(&path);
    if !rec.risk_accepted {
        if !accept_risk {
            return Err("WORKSHOP_RISK_NOT_ACCEPTED".into());
        }
        rec.risk_accepted = true;
        workshop::save_record(&path, &rec)?;
    }
    workshop::fetch_details(id).await?;
    let item = steamcmd::download_item(&app_data, id).await?;
    // La descarga puede tardar minutos: el estado del server y el registro
    // se vuelven a leer ahora, no los de antes.
    let (_, _, busy_now) = tml_instance_full(&app, &runtime, &instance_id)?;
    let name = workshop::read_tmod_info(&workshop::pick_tmod(&item, terraria::TML_VERSION)?)?.name;
    let mut rec = workshop::load_record(&path);
    if workshop::name_taken(&path, &rec, &name, id) {
        return Err(format!("WORKSHOP_NAME_TAKEN:{name}"));
    }
    let installed = workshop::install_from_download(&path, &item, terraria::TML_VERSION, !(busy || busy_now), true)?;
    rec.mods.insert(installed.info.name.clone(), id.to_string());
    workshop::save_record(&path, &rec)?;

    let mut required = Vec::new();
    if !installed.missing.is_empty() {
        for rid in workshop::fetch_required_items(id).await {
            if rec.mods.values().any(|v| *v == rid.to_string()) {
                continue;
            }
            // Cada número de la página se revisa con la API: que sea de tModLoader.
            if let Ok(d) = workshop::fetch_details(rid).await {
                required.push(d);
            }
        }
    }
    Ok(WorkshopInstallResult { installed, required })
}

#[derive(serde::Serialize)]
pub struct WorkshopUpdateResult {
    pub updated: Vec<String>,
    pub failed: Vec<String>,
    /// La copia de los mundos hecha antes de reemplazar (si hubo cambios).
    pub backup: Option<String>,
}

/// Vuelve a bajar los mods de Workshop y reemplaza los que cambiaron. Solo
/// con el server **apagado** y copiando antes los mundos (D-T8): un mod
/// nuevo puede romper un mundo. No cambia cuáles están activos.
#[tauri::command]
pub async fn tml_workshop_update(
    app: tauri::AppHandle,
    runtime: tauri::State<'_, InstanceRuntime>,
    instance_id: String,
) -> Result<WorkshopUpdateResult, String> {
    let (path, app_data, busy) = tml_instance_full(&app, &runtime, &instance_id)?;
    if busy {
        return Err("Stop the server first".into());
    }
    let rec = workshop::load_record(&path);
    let mut changed = Vec::new();
    let mut failed = Vec::new();
    for (name, id) in &rec.mods {
        let Ok(id) = id.parse::<u64>() else { continue };
        let result = async {
            // Que Steam no lo haya bloqueado (p. ej. por malware) desde que se instaló.
            workshop::fetch_details(id).await?;
            let item = steamcmd::download_item(&app_data, id).await?;
            let src = workshop::pick_tmod(&item, terraria::TML_VERSION)?;
            // El autor puede cambiar lo que hay en su enlace: si ahora es otro
            // mod, no se instala como "actualización".
            let inside = workshop::read_tmod_info(&src)?.name;
            if inside != *name {
                return Err(format!("the Workshop item now contains a different mod ({inside})"));
            }
            let now = crate::download::sha256_file(&src)?;
            let current = security::join_plain(&mods::mods_dir(&path), &format!("{name}.tmod"))
                .ok()
                .and_then(|p| crate::download::sha256_file(&p).ok());
            Ok::<_, String>((current.as_deref() != Some(now.as_str())).then_some(item))
        }
        .await;
        match result {
            Ok(Some(item)) => changed.push((name.clone(), item)),
            Ok(None) => {}
            Err(e) => failed.push(format!("{name}: {e}")),
        }
    }
    let mut out = WorkshopUpdateResult { updated: Vec::new(), failed, backup: None };
    if changed.is_empty() {
        return Ok(out);
    }
    // Las descargas pueden tardar: si mientras tanto se prendió el server, no
    // se reemplaza nada.
    if tml_instance_full(&app, &runtime, &instance_id)?.2 {
        return Err("Stop the server first".into());
    }
    out.backup = Some(versions::backup_worlds(&path, terraria::TML_TERRARIA_VERSION, Utc::now())?);
    for (name, item) in changed {
        match workshop::install_from_download(&path, &item, terraria::TML_VERSION, true, false) {
            Ok(_) => out.updated.push(name),
            Err(e) => out.failed.push(format!("{name}: {e}")),
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solo_motores_de_terraria() {
        assert_eq!(terraria_engine(None), Ok(InstanceEngine::TShock), "sin dato, como antes");
        assert_eq!(terraria_engine(Some("TShock")), Ok(InstanceEngine::TShock));
        assert_eq!(terraria_engine(Some("TerrariaOfficial")), Ok(InstanceEngine::TerrariaOfficial));
        assert_eq!(terraria_engine(Some("TModLoader")), Ok(InstanceEngine::TModLoader));
        for malo in ["Paper", "Vanilla", "terrariaofficial", "", "../x"] {
            assert!(terraria_engine(Some(malo)).is_err(), "{malo:?}");
        }
    }

}
