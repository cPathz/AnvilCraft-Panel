//! Agent Bridge — API HTTP local para que un agente (IA) controle instancias.
//!
//! - **Se compila** solo con la feature `agent-bridge` (`npm run dev:bridge`).
//! - **Se activa** desde Ajustes → Integraciones. Apagado por defecto.
//! - **Por instancia:** el agente solo ve y controla las instancias que se
//!   permitieron una por una (lista propia del módulo, no en `instance.json`:
//!   un ZIP importado nunca trae el permiso).
//! - **Seguridad:** solo `127.0.0.1`, token obligatorio y header `Host`
//!   validado (bloquea DNS rebinding desde el navegador).
//!
//! Solo usa la API pública del núcleo (`runtime`, `settings`); lo verifica el
//! test de `modules/mod.rs`. Contrato y pruebas: `docs/AGENT_BRIDGE.md`.

mod http;
mod token;

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
use tokio::sync::watch;

use crate::settings::AppSettings;

pub const ID: &str = "agent_bridge";

/// Puerto por defecto. Fijo por ahora: el campo `port` de la configuración ya
/// existe para hacerlo configurable más adelante sin migrar nada.
pub const DEFAULT_PORT: u16 = 8765;

/// Al apagar: cuánto se espera a que terminen los pedidos en curso antes de
/// cortarlos a la fuerza.
const STOP_GRACE: Duration = Duration::from_secs(10);

// ────────────────────────────────────────────────────────────────────
// Configuración (sección `modules.agent_bridge` de settings.json)
// ────────────────────────────────────────────────────────────────────

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct BridgeConfig {
    pub enabled: bool,
    pub port: u16,
    /// Instancias permitidas → permiso. Las que no están aquí son invisibles
    /// para la IA.
    pub instances: BTreeMap<String, InstancePermission>,
}

impl Default for BridgeConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            port: DEFAULT_PORT,
            instances: BTreeMap::new(),
        }
    }
}

impl BridgeConfig {
    /// Modo estricto activado para esa instancia.
    pub fn strict(&self, instance_id: &str) -> bool {
        self.instances.get(instance_id).is_some_and(|p| p.strict)
    }

    /// El nivel de acceso de la IA a esa instancia (`None` = invisible).
    pub fn access(&self, instance_id: &str) -> Option<Access> {
        self.instances.get(instance_id).map(|p| p.access)
    }

    /// La IA puede al menos ver la instancia.
    pub fn allows(&self, instance_id: &str) -> bool {
        self.access(instance_id).is_some()
    }
}

/// Qué puede hacer la IA con una instancia (`docs/AGENT_MCP.md` §5).
/// El orden importa: `Read < Operator`.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Access {
    /// Ver estado y logs. Nada más. Nivel por defecto al permitir una instancia.
    Read,
    /// Además: iniciar/detener/reiniciar (con límites) y comandos según la
    /// política (`games/commands.rs`). `"control"` es el nombre viejo (etapa 2).
    #[serde(alias = "control")]
    Operator,
}

/// Permiso de la IA sobre una instancia.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(from = "PermissionRepr")]
pub struct InstancePermission {
    pub access: Access,
    /// La IA puede leer el chat de jugadores en los logs (D2: apagado).
    /// Se aplica en el paso 2 del diseño (logs estructurados).
    #[serde(default)]
    pub read_chat: bool,
    /// Modo estricto (D5: apagado): **todo** comando de la IA, incluso los
    /// "seguros", necesita aprobación del dueño en el panel.
    #[serde(default)]
    pub strict: bool,
}

impl InstancePermission {
    fn new(access: Access) -> Self {
        Self { access, read_chat: false, strict: false }
    }
}

/// Acepta el formato viejo (`"id": "control"`) y el nuevo (`"id": {"access": ...}`).
#[derive(Deserialize)]
#[serde(untagged)]
enum PermissionRepr {
    Legacy(Access),
    Full {
        access: Access,
        #[serde(default)]
        read_chat: bool,
        #[serde(default)]
        strict: bool,
    },
}

impl From<PermissionRepr> for InstancePermission {
    fn from(r: PermissionRepr) -> Self {
        match r {
            PermissionRepr::Legacy(access) => Self::new(access),
            PermissionRepr::Full { access, read_chat, strict } => Self { access, read_chat, strict },
        }
    }
}

fn config(app: &AppHandle) -> BridgeConfig {
    app.state::<AppSettings>().module(ID)
}

fn save_config(app: &AppHandle, cfg: &BridgeConfig) -> Result<(), String> {
    app.state::<AppSettings>().set_module(ID, cfg)
}

fn app_data(app: &AppHandle) -> Result<PathBuf, String> {
    app.path().app_data_dir().map_err(|e| e.to_string())
}

// ────────────────────────────────────────────────────────────────────
// Estado del módulo: servidor HTTP encendido o apagado
// ────────────────────────────────────────────────────────────────────

#[derive(Default)]
pub struct AgentBridge {
    server: Mutex<Option<RunningServer>>,
    token: Mutex<String>,
}

struct RunningServer {
    port: u16,
    shutdown: watch::Sender<bool>,
    task: tauri::async_runtime::JoinHandle<()>,
}

impl AgentBridge {
    fn running_port(&self) -> Option<u16> {
        self.server.lock().unwrap_or_else(|p| p.into_inner()).as_ref().map(|s| s.port)
    }

    fn token(&self) -> String {
        self.token.lock().unwrap_or_else(|p| p.into_inner()).clone()
    }

    fn set_token(&self, t: String) {
        *self.token.lock().unwrap_or_else(|p| p.into_inner()) = t;
    }
}

/// Registra el módulo y, si estaba activado, abre el puerto.
pub fn init(app: &AppHandle) {
    app.manage(AgentBridge::default());
    if config(app).enabled {
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            if let Err(e) = start(&app).await {
                eprintln!("[agent_bridge] no se pudo iniciar: {e}");
            }
        });
    }
}

async fn start(app: &AppHandle) -> Result<(), String> {
    let module = app.state::<AgentBridge>();
    if module.running_port().is_some() {
        return Ok(());
    }
    let cfg = config(app);
    module.set_token(token::load_or_create(&app_data(app)?)?);

    let listener = bind_local(cfg.port).map_err(|e| format!("Could not open port {}: {e}", cfg.port))?;
    let (shutdown, mut on_shutdown) = watch::channel(false);
    let router = http::router(app.clone(), cfg.port, shutdown.subscribe());

    let task = tauri::async_runtime::spawn(async move {
        let _ = axum::serve(listener, router)
            .with_graceful_shutdown(async move {
                let _ = on_shutdown.changed().await;
            })
            .await;
    });
    *module.server.lock().unwrap_or_else(|p| p.into_inner()) = Some(RunningServer {
        port: cfg.port,
        shutdown,
        task,
    });
    eprintln!("[agent_bridge] escuchando en http://127.0.0.1:{}", cfg.port);
    Ok(())
}

/// Abre `127.0.0.1:<port>` con un socket **no heredable**.
///
/// `tokio::net::TcpListener::bind` (mio 1.1) crea el socket en Windows con
/// `socket()` a secas, que es **heredable**: cada server o agente que el panel
/// arranca después (Java, TShock, playitd) se queda con una copia. Al apagar
/// el bridge, el panel cierra la suya pero el puerto sigue escuchando en el
/// hijo, que nunca atiende: los pedidos se cuelgan y al volver a prender sale
/// "no se pudo abrir el puerto" (visto el 2026-11-26). El de `std` usa
/// `WSA_FLAG_NO_HANDLE_INHERIT`. Test: `el_puerto_se_libera_aunque_haya_hijos`.
fn bind_local(port: u16) -> std::io::Result<tokio::net::TcpListener> {
    let std_listener = std::net::TcpListener::bind(("127.0.0.1", port))?;
    std_listener.set_nonblocking(true)?;
    tokio::net::TcpListener::from_std(std_listener)
}

/// Cierra el puerto, corta los streams de log abiertos y **espera** a que el
/// servidor termine (máximo `STOP_GRACE`; después lo corta a la fuerza).
async fn stop(app: &AppHandle) {
    let module = app.state::<AgentBridge>();
    let taken = module.server.lock().unwrap_or_else(|p| p.into_inner()).take();
    if let Some(server) = taken {
        let _ = server.shutdown.send(true);
        let mut task = server.task;
        if tokio::time::timeout(STOP_GRACE, &mut task).await.is_err() {
            task.abort();
        }
        eprintln!("[agent_bridge] detenido");
    }
}

/// Corta **todas** las conexiones abiertas (incluidos streams de log) y vuelve
/// a abrir el puerto si estaba abierto. Se usa al regenerar el token o quitar
/// el permiso a una instancia: nadie sigue recibiendo datos con un acceso que
/// ya no vale.
async fn reset_connections(app: &AppHandle) -> Result<(), String> {
    if app.state::<AgentBridge>().running_port().is_some() {
        stop(app).await;
        start(app).await?;
    }
    Ok(())
}

// ────────────────────────────────────────────────────────────────────
// Commands para la UI (Ajustes → Integraciones y ajustes de instancia)
// ────────────────────────────────────────────────────────────────────

#[derive(Serialize)]
pub struct BridgeStatus {
    enabled: bool,
    running: bool,
    port: u16,
    /// id de instancia → permiso (las que no aparecen son invisibles para la IA).
    instances: BTreeMap<String, InstancePermission>,
}

fn status(app: &AppHandle) -> BridgeStatus {
    let cfg = config(app);
    BridgeStatus {
        enabled: cfg.enabled,
        running: app.state::<AgentBridge>().running_port().is_some(),
        port: cfg.port,
        instances: cfg.instances,
    }
}

#[tauri::command]
pub async fn agent_bridge_status(app: AppHandle) -> BridgeStatus {
    status(&app)
}

#[tauri::command]
pub async fn agent_bridge_set_enabled(app: AppHandle, enabled: bool) -> Result<BridgeStatus, String> {
    let mut cfg = config(&app);
    cfg.enabled = enabled;
    save_config(&app, &cfg)?;
    if enabled {
        if let Err(e) = start(&app).await {
            // No dejar guardado "encendido" si el puerto no se pudo abrir.
            cfg.enabled = false;
            save_config(&app, &cfg)?;
            return Err(e);
        }
    } else {
        stop(&app).await;
    }
    Ok(status(&app))
}

/// Cambia el nivel de acceso de la IA a una instancia. `access: null` = sin
/// acceso (invisible). Conserva `read_chat` al cambiar entre niveles.
#[tauri::command]
pub async fn agent_bridge_set_access(
    app: AppHandle,
    id: String,
    access: Option<Access>,
) -> Result<BridgeStatus, String> {
    let mut cfg = config(&app);
    match access {
        Some(access) => {
            cfg.instances
                .entry(id)
                .and_modify(|p| p.access = access)
                .or_insert_with(|| InstancePermission::new(access));
            save_config(&app, &cfg)?;
        }
        None => {
            if cfg.instances.remove(&id).is_some() {
                save_config(&app, &cfg)?;
                reset_connections(&app).await?; // S2: corta streams de esa instancia ya
            }
        }
    }
    Ok(status(&app))
}

/// Para el botón "Copiar token" de Ajustes.
#[tauri::command]
pub async fn agent_bridge_token(app: AppHandle) -> Result<String, String> {
    token::load_or_create(&app_data(&app)?)
}

#[tauri::command]
pub async fn agent_bridge_regenerate_token(app: AppHandle) -> Result<(), String> {
    let t = token::regenerate(&app_data(&app)?)?;
    app.state::<AgentBridge>().set_token(t);
    reset_connections(&app).await // S1: nadie sigue conectado con el token viejo
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_por_defecto_apagada_y_sin_instancias() {
        let cfg = BridgeConfig::default();
        assert!(!cfg.enabled);
        assert_eq!(cfg.port, DEFAULT_PORT);
        assert!(!cfg.allows("cualquiera"));
    }

    #[test]
    fn config_parcial_completa_con_defaults() {
        let cfg: BridgeConfig =
            serde_json::from_str(r#"{"enabled":true,"instances":{"abc":"control"}}"#).unwrap();
        assert!(cfg.enabled);
        assert_eq!(cfg.port, DEFAULT_PORT);
        assert!(cfg.allows("abc"));
        assert!(!cfg.allows("otra"));
    }

    #[test]
    fn formato_viejo_control_pasa_a_operador() {
        let cfg: BridgeConfig =
            serde_json::from_str(r#"{"instances":{"abc":"control"}}"#).unwrap();
        assert_eq!(cfg.access("abc"), Some(Access::Operator));
        assert!(!cfg.instances["abc"].read_chat);
    }

    #[test]
    fn formato_nuevo_con_nivel_y_chat() {
        let cfg: BridgeConfig = serde_json::from_str(
            r#"{"instances":{"a":{"access":"read"},"b":{"access":"operator","read_chat":true}}}"#,
        )
        .unwrap();
        assert_eq!(cfg.access("a"), Some(Access::Read));
        assert!(!cfg.instances["a"].read_chat);
        assert_eq!(cfg.access("b"), Some(Access::Operator));
        assert!(cfg.instances["b"].read_chat);
        assert!(Access::Read < Access::Operator);
        // Se guarda siempre en el formato nuevo.
        let json = serde_json::to_string(&cfg.instances["a"]).unwrap();
        assert_eq!(json, r#"{"access":"read","read_chat":false,"strict":false}"#);
        assert!(!cfg.strict("a"));
    }

    #[test]
    fn modo_estricto_se_lee_y_por_defecto_esta_apagado() {
        let cfg: BridgeConfig = serde_json::from_str(
            r#"{"instances":{"a":{"access":"operator","strict":true},"b":"control"}}"#,
        )
        .unwrap();
        assert!(cfg.strict("a"));
        assert!(!cfg.strict("b"));
        assert!(!cfg.strict("no-existe"));
    }

    /// El caso real: puerto abierto → el panel arranca un server (proceso hijo
    /// con handles heredados, como hace `std::process::Command` en Windows) →
    /// se apaga el bridge → hay que poder volver a abrir el mismo puerto
    /// mientras el hijo sigue vivo.
    #[tokio::test]
    async fn el_puerto_se_libera_aunque_haya_hijos() {
        let listener = bind_local(0).unwrap();
        let port = listener.local_addr().unwrap().port();
        let mut hijo = std::process::Command::new("cmd")
            .args(["/c", "ping -n 30 127.0.0.1 >nul"])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap();
        drop(listener);
        let otra_vez = bind_local(port);
        let _ = hijo.kill();
        let _ = hijo.wait();
        assert!(otra_vez.is_ok(), "el hijo se quedó con el puerto: {:?}", otra_vez.err());
    }

    #[test]
    fn nivel_desconocido_no_se_acepta() {
        assert!(serde_json::from_str::<BridgeConfig>(r#"{"instances":{"a":"admin"}}"#).is_err());
    }
}
