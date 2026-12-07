//! Internet — compartir una instancia con jugadores de internet por un
//! **proveedor** de túneles (`docs/TUNELES.md` §8).
//!
//! - **Se compila** solo con la feature del proveedor (`internet-playit`).
//! - **Se configura una vez por PC** (Ajustes → Internet: proveedor y
//!   cuenta) y en cada instancia solo se **activa o desactiva** "Compartir
//!   por internet", que empieza **apagado** (decisiones de Luis, §8.6).
//! - Su configuración va en `settings.json` (`modules.internet`); los
//!   secretos, en un archivo por proveedor; nada en `instance.json`.
//! - Solo usa la API pública del núcleo (`runtime`, `settings`, `download`);
//!   lo verifica el test de `modules/mod.rs`.
//!
//! Estado (sub-etapas de §8.7): **2.1** motor de playit; **2.2** Ajustes →
//! Internet (interruptor, vincular / desvincular, cuenta y túneles);
//! **2.3** "Compartir" en cada instancia (`share.rs`).
// Partes de la API de playit que todavía no usa ninguna pantalla
// (`tunnels_enable`, puertos UDP): las usan los tests.
#![allow(dead_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::runtime::InstanceRuntime;
use crate::settings::AppSettings;

pub mod playit;
pub mod share;

use playit::api::{Api, ClaimSetup, API_BASE};
use playit::PlayitPaths;

pub const ID: &str = "internet";
/// Único proveedor por ahora (§8.1).
pub const PROVIDER_PLAYIT: &str = "playit";

/// Sección `modules.internet` de `settings.json`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct InternetConfig {
    /// Interruptor del módulo en Ajustes. Apagado por defecto.
    pub enabled: bool,
    /// Proveedor elegido (hoy solo `"playit"`).
    pub provider: Option<String>,
    /// Instancias con "Compartir por internet" encendido.
    pub shared: BTreeSet<String>,
    /// Instancia → id de su túnel en el proveedor (no es secreto).
    pub tunnels: BTreeMap<String, String>,
    /// Instancias que el dueño marcó **públicas**: se comparten sin candado
    /// (contraseña / lista blanca). Las demás son privadas (por defecto).
    pub public: BTreeSet<String>,
}

// ────────────────────────────────────────────────────────────────────
// Vínculo en curso (una sola vez por PC)
// ────────────────────────────────────────────────────────────────────

/// En qué va el vínculo, para la pantalla.
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum LinkState {
    /// El navegador todavía no abrió la página.
    WaitingVisit,
    /// La página está abierta: falta aprobar.
    WaitingApproval,
    /// Aprobado: el panel está pidiendo la clave.
    Finishing,
    Failed,
}

impl LinkState {
    fn from_claim(s: &ClaimSetup) -> Option<Self> {
        match s {
            ClaimSetup::WaitingForUserVisit => Some(LinkState::WaitingVisit),
            ClaimSetup::WaitingForUser => Some(LinkState::WaitingApproval),
            ClaimSetup::Accepted => Some(LinkState::Finishing),
            ClaimSetup::Rejected => Some(LinkState::Failed),
            ClaimSetup::Other(_) => None,
        }
    }
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct LinkingView {
    /// La página de playit donde el usuario aprueba (lleva el código: no se
    /// escribe en ningún log).
    pub url: String,
    pub state: LinkState,
    pub error: Option<String>,
}

struct Linking {
    /// Cada vínculo nuevo tiene otro número: un vínculo viejo (cancelado)
    /// nunca pisa el estado del nuevo.
    id: u64,
    view: LinkingView,
    task: Option<tauri::async_runtime::JoinHandle<()>>,
}

/// Estado del módulo en memoria.
#[derive(Default)]
pub struct Internet {
    linking: Mutex<Option<Linking>>,
    next_id: Mutex<u64>,
    /// Compartir / dejar de compartir, de a uno (dos clics no crean dos túneles).
    share_lock: tokio::sync::Mutex<()>,
    /// Por qué no arrancó el agente la última vez (para la pantalla).
    agent_error: Mutex<Option<String>>,
}

impl Internet {
    fn lock(&self) -> std::sync::MutexGuard<'_, Option<Linking>> {
        self.linking.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn agent_error(&self) -> Option<String> {
        self.agent_error.lock().unwrap_or_else(|p| p.into_inner()).clone()
    }

    fn set_agent_error(&self, e: Option<String>) {
        *self.agent_error.lock().unwrap_or_else(|p| p.into_inner()) = e;
    }

    fn view(&self) -> Option<LinkingView> {
        self.lock().as_ref().map(|l| l.view.clone())
    }

    /// Empieza un vínculo nuevo (cancela el anterior). Devuelve su número.
    fn begin(&self, url: String) -> u64 {
        let id = {
            let mut n = self.next_id.lock().unwrap_or_else(|p| p.into_inner());
            *n += 1;
            *n
        };
        let old = self.lock().replace(Linking {
            id,
            view: LinkingView { url, state: LinkState::WaitingVisit, error: None },
            task: None,
        });
        if let Some(t) = old.and_then(|l| l.task) {
            t.abort();
        }
        id
    }

    fn set_task(&self, id: u64, task: tauri::async_runtime::JoinHandle<()>) {
        match self.lock().as_mut() {
            Some(l) if l.id == id => l.task = Some(task),
            _ => task.abort(), // ya lo cancelaron
        }
    }

    /// Actualiza el estado del vínculo `id` (si sigue siendo el actual).
    fn update(&self, id: u64, state: LinkState, error: Option<String>) {
        if let Some(l) = self.lock().as_mut().filter(|l| l.id == id) {
            l.view.state = state;
            l.view.error = error;
        }
    }

    /// Terminó bien: ya no hay vínculo en curso.
    fn finish(&self, id: u64) {
        let mut g = self.lock();
        if g.as_ref().is_some_and(|l| l.id == id) {
            *g = None;
        }
    }

    fn cancel(&self) {
        let old = self.lock().take();
        if let Some(t) = old.and_then(|l| l.task) {
            t.abort();
        }
    }
}

// ────────────────────────────────────────────────────────────────────
// Ayudas
// ────────────────────────────────────────────────────────────────────

fn config(app: &AppHandle) -> InternetConfig {
    app.state::<AppSettings>().module(ID)
}

fn save_config(app: &AppHandle, cfg: &InternetConfig) -> Result<(), String> {
    app.state::<AppSettings>().set_module(ID, cfg)
}

fn paths(app: &AppHandle) -> Result<PlayitPaths, String> {
    let dir: PathBuf = app.path().app_data_dir().map_err(|e| e.to_string())?;
    Ok(PlayitPaths::new(&dir))
}

fn http() -> reqwest::Client {
    reqwest::Client::builder().timeout(Duration::from_secs(20)).build().unwrap_or_default()
}

/// La API de playit con la clave de esta PC, o error si no está vinculada.
fn linked_api(app: &AppHandle) -> Result<Api, String> {
    let key = playit::read_secret(&paths(app)?.secret()).ok_or("playit is not linked on this PC")?;
    Ok(Api::new(http(), API_BASE, Some(key)))
}

/// Registra el módulo y escucha al runtime: el agente se prende solo
/// mientras una instancia compartida esté encendida (`share.rs`).
pub fn init(app: &AppHandle) {
    app.manage(Internet::default());
    share::watch(app);
}

// ────────────────────────────────────────────────────────────────────
// Commands para Ajustes → Internet
// ────────────────────────────────────────────────────────────────────

#[derive(Serialize, Debug, PartialEq)]
pub struct InternetStatus {
    enabled: bool,
    provider: Option<String>,
    /// Hay clave de playit guardada en esta PC.
    linked: bool,
    linking: Option<LinkingView>,
    agent_running: bool,
}

fn status(app: &AppHandle) -> InternetStatus {
    let cfg = config(app);
    InternetStatus {
        enabled: cfg.enabled,
        provider: cfg.provider,
        linked: paths(app).is_ok_and(|p| playit::read_secret(&p.secret()).is_some()),
        linking: app.state::<Internet>().view(),
        agent_running: app.state::<InstanceRuntime>().helpers().is_running(playit::HELPER_NAME),
    }
}

#[tauri::command]
pub async fn internet_status(app: AppHandle) -> InternetStatus {
    status(&app)
}

/// Prende o apaga el módulo. Apagar corta un vínculo en curso y para el
/// agente, pero **no** borra la clave (para eso está Desvincular).
#[tauri::command]
pub async fn internet_set_enabled(app: AppHandle, enabled: bool) -> Result<InternetStatus, String> {
    let mut cfg = config(&app);
    cfg.enabled = enabled;
    if enabled && cfg.provider.is_none() {
        cfg.provider = Some(PROVIDER_PLAYIT.to_string());
    }
    save_config(&app, &cfg)?;
    if !enabled {
        app.state::<Internet>().cancel();
    }
    share::sync_agent(&app);
    Ok(status(&app))
}

/// Empieza a vincular la cuenta de playit. Devuelve el estado con la URL que
/// la pantalla abre en el navegador; el panel espera la aprobación en
/// segundo plano.
#[tauri::command]
pub async fn internet_link_start(app: AppHandle) -> Result<InternetStatus, String> {
    if !config(&app).enabled {
        return Err("Internet is turned off in Settings".into());
    }
    let secret = paths(&app)?.secret();
    let code = playit::new_claim_code();
    let url = playit::claim_url(&code)?;
    let module = app.state::<Internet>();
    let id = module.begin(url);
    let handle = app.clone();
    let task = tauri::async_runtime::spawn(async move {
        let api = Api::new(http(), API_BASE, None);
        let on_app = handle.clone();
        let mut on_status = move |s: &ClaimSetup| {
            if let Some(st) = LinkState::from_claim(s) {
                on_app.state::<Internet>().update(id, st, None);
            }
        };
        let r = playit::link_account(
            &api,
            &code,
            &secret,
            playit::CLAIM_POLL,
            playit::CLAIM_TIMEOUT,
            &mut on_status,
        )
        .await;
        let module = handle.state::<Internet>();
        match r {
            Ok(()) => module.finish(id),
            Err(e) => module.update(id, LinkState::Failed, Some(e)),
        }
    });
    module.set_task(id, task);
    Ok(status(&app))
}

#[tauri::command]
pub async fn internet_link_cancel(app: AppHandle) -> InternetStatus {
    app.state::<Internet>().cancel();
    status(&app)
}

/// Desvincula esta PC: para el agente y borra la clave. El agente sigue en
/// la cuenta de playit hasta que el usuario lo borre en la web (la pantalla
/// lo dice).
#[tauri::command]
pub async fn internet_unlink(app: AppHandle) -> Result<InternetStatus, String> {
    app.state::<Internet>().cancel();
    playit::stop_agent(app.state::<InstanceRuntime>().helpers());
    share::delete_all_tunnels(&app).await;
    playit::remove_secret(&paths(&app)?.secret())?;
    let mut cfg = config(&app);
    cfg.shared.clear();
    cfg.tunnels.clear();
    save_config(&app, &cfg)?;
    Ok(status(&app))
}

#[derive(Serialize, Debug)]
pub struct TunnelView {
    id: String,
    name: Option<String>,
    tunnel_type: Option<String>,
    active: bool,
    disabled_reason: Option<String>,
    /// `host:puerto` público, cuando playit ya lo asignó.
    address: Option<String>,
    local_port: Option<u16>,
}

#[derive(Serialize, Debug)]
pub struct AccountView {
    agent_type: String,
    account_status: String,
    tcp_allowed: u32,
    tcp_used: u32,
    udp_allowed: u32,
    udp_used: u32,
    tunnels: Vec<TunnelView>,
}

/// Lo que playit dice de la cuenta: tipo de agente, estado de la cuenta,
/// túneles usados / permitidos y los túneles de este agente. Se pide al
/// abrir Ajustes o con el botón Actualizar, nunca en bucle (§9.7).
#[tauri::command]
pub async fn internet_account(app: AppHandle) -> Result<AccountView, String> {
    let api = linked_api(&app)?;
    let rd = api.rundata().await.map_err(|e| e.to_string())?;
    let list = api.tunnels_list().await.map_err(|e| e.to_string())?;
    Ok(AccountView {
        agent_type: rd.agent_type,
        account_status: rd.account_status,
        tcp_allowed: list.tcp.allowed,
        tcp_used: list.tcp.claimed,
        udp_allowed: list.udp.allowed,
        udp_used: list.udp.claimed,
        tunnels: list
            .tunnels
            .into_iter()
            .map(|t| TunnelView {
                address: t.host.as_ref().zip(t.port).map(|(h, p)| format!("{h}:{p}")),
                id: t.id,
                name: t.name,
                tunnel_type: t.tunnel_type,
                active: t.active,
                disabled_reason: t.disabled_reason,
                local_port: t.local_port,
            })
            .collect(),
    })
}

// ────────────────────────────────────────────────────────────────────
// Commands para la pestaña Internet de cada instancia
// ────────────────────────────────────────────────────────────────────

#[tauri::command]
pub async fn internet_instance(app: AppHandle, instance_id: String) -> Result<share::InstanceShare, String> {
    share::view(&app, &instance_id).await
}

#[tauri::command]
pub async fn internet_set_shared(
    app: AppHandle,
    instance_id: String,
    shared: bool,
) -> Result<share::InstanceShare, String> {
    share::set_shared(&app, &instance_id, shared).await
}

#[tauri::command]
pub async fn internet_set_public(
    app: AppHandle,
    instance_id: String,
    public: bool,
) -> Result<share::InstanceShare, String> {
    share::set_public(&app, &instance_id, public).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn configuracion_apagada_por_defecto() {
        let c = InternetConfig::default();
        assert!(!c.enabled);
        assert_eq!(c.provider, None);
        assert!(c.shared.is_empty(), "Compartir empieza apagado en cada instancia");
        assert!(c.public.is_empty(), "toda instancia empieza privada");
    }

    #[test]
    fn estados_del_vinculo() {
        assert_eq!(LinkState::from_claim(&ClaimSetup::WaitingForUserVisit), Some(LinkState::WaitingVisit));
        assert_eq!(LinkState::from_claim(&ClaimSetup::WaitingForUser), Some(LinkState::WaitingApproval));
        assert_eq!(LinkState::from_claim(&ClaimSetup::Accepted), Some(LinkState::Finishing));
        assert_eq!(LinkState::from_claim(&ClaimSetup::Rejected), Some(LinkState::Failed));
        assert_eq!(LinkState::from_claim(&ClaimSetup::Other("Nuevo".into())), None);
    }

    #[test]
    fn un_vinculo_cancelado_no_pisa_al_nuevo() {
        let m = Internet::default();
        let viejo = m.begin("https://playit.gg/claim/aaaaaaaaaa".into());
        let nuevo = m.begin("https://playit.gg/claim/bbbbbbbbbb".into());
        assert_ne!(viejo, nuevo);
        // El viejo termina tarde (error o éxito): no toca el estado del nuevo.
        m.update(viejo, LinkState::Failed, Some("tarde".into()));
        m.finish(viejo);
        let v = m.view().unwrap();
        assert_eq!(v.url, "https://playit.gg/claim/bbbbbbbbbb");
        assert_eq!(v.state, LinkState::WaitingVisit);
        assert_eq!(v.error, None);
        m.update(nuevo, LinkState::WaitingApproval, None);
        assert_eq!(m.view().unwrap().state, LinkState::WaitingApproval);
        m.finish(nuevo);
        assert_eq!(m.view(), None);
        // Cancelar sin vínculo no falla.
        m.cancel();
    }
}
