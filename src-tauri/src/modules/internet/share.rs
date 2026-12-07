//! "Compartir por internet" en cada instancia (sub-etapa 2.3, TUNELES §8.4).
//!
//! - **Candado:** no se comparte una instancia sin protección (contraseña en
//!   Terraria; lista blanca + `online-mode` en Minecraft). Lo decide el juego
//!   (`runtime::internet_profile`), no la pantalla.
//! - **Un túnel por instancia**, creado por el panel hacia `127.0.0.1` y el
//!   puerto de la instancia; su id se guarda en `modules.internet.tunnels`.
//!   Si ya existe y apunta bien, se reusa (la dirección no cambia). Dejar de
//!   compartir lo **borra** (libera uno de los 4 puertos gratis).
//! - **El agente** corre solo mientras haya al menos una instancia compartida
//!   **encendida**: se revisa en cada cambio de estado del runtime.

use std::collections::BTreeSet;

use serde::Serialize;
use tauri::{AppHandle, Manager};
use tokio::sync::broadcast::error::RecvError;

use crate::runtime::{self, InstanceEvent, InstanceRuntime, InternetProfile};

use super::playit::api::{Api, ApiError, TunnelList};
use super::playit::{self as provider};
use super::{config, http, linked_api, paths, save_config, Internet};

/// ¿Tiene que correr el agente? Sí, si alguna instancia compartida está
/// encendida.
pub fn agent_should_run(enabled: bool, shared: &BTreeSet<String>, running: &[String]) -> bool {
    enabled && running.iter().any(|id| shared.contains(id))
}

/// ¿Se puede compartir con este perfil? **Privada** (por defecto): solo con
/// candado (contraseña / lista blanca). **Pública**: el dueño aceptó que entre
/// cualquiera con la dirección, pero el juego tiene que permitirlo
/// (`public_ok`: en Minecraft, `online-mode`).
pub fn allowed(profile: &InternetProfile, public: bool) -> bool {
    if public {
        profile.public_ok
    } else {
        profile.protected
    }
}

/// El candado: sin perfil (juego que no se comparte) o sin lo que pide su
/// modo (privada/pública), no.
pub fn check_can_share(profile: Option<InternetProfile>, public: bool) -> Result<InternetProfile, String> {
    let profile = profile.ok_or("This server cannot be shared on the internet yet")?;
    if allowed(&profile, public) {
        return Ok(profile);
    }
    Err(match (public, profile.lock) {
        (true, _) => "Turn on online-mode before sharing it publicly",
        (false, "password") => "Set a server password (or make it public) before sharing it",
        _ => "Turn on the whitelist and online-mode (or make it public) before sharing it",
    }
    .into())
}

/// Entre las compartidas que están **encendidas**, la primera que ya no cumple
/// su modo (alguien apagó la lista blanca, quitó la contraseña…). Si no se
/// pudo leer su perfil, también cuenta: ante la duda, no se comparte.
pub fn first_unprotected<'a>(running_shared: &'a [(String, Option<InternetProfile>, bool)]) -> Option<&'a str> {
    running_shared
        .iter()
        .find(|(_, profile, public)| !profile.is_some_and(|p| allowed(&p, *public)))
        .map(|(name, _, _)| name.as_str())
}

/// Cada cuánto se revisa el candado aunque nada cambie de estado (la lista
/// blanca se puede apagar con un comando, con el server encendido).
const RECHECK_EVERY: std::time::Duration = std::time::Duration::from_secs(15);

/// El túnel ya guardado sirve si sigue en la cuenta, es de este agente, de
/// la misma plantilla y apunta a `127.0.0.1:<puerto>`.
pub fn reusable_tunnel(
    list: &TunnelList,
    saved: Option<&str>,
    agent_id: &str,
    profile: &InternetProfile,
) -> Option<String> {
    let t = list.tunnels.iter().find(|t| Some(t.id.as_str()) == saved)?;
    let ok = t.agent_id.as_deref() == Some(agent_id)
        && t.tunnel_type.as_deref() == Some(profile.tunnel_type)
        && t.local_ip.as_deref() == Some("127.0.0.1")
        && t.local_port == Some(profile.port);
    ok.then(|| t.id.clone())
}

/// Nombre del túnel en playit: "AnvilCraft - <instancia>", solo con letras,
/// números, espacios, `-` y `_`, hasta 48 caracteres.
pub fn tunnel_name(instance_name: &str) -> String {
    let clean: String = instance_name
        .chars()
        .map(|c| if c.is_whitespace() { ' ' } else { c })
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '_'))
        .collect();
    let clean = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    if clean.is_empty() {
        "AnvilCraft".into()
    } else {
        format!("AnvilCraft - {clean}").chars().take(48).collect()
    }
}

/// Prende o apaga el agente según las instancias compartidas encendidas.
/// Un error al prender se guarda para la pantalla (nunca trae la clave).
pub fn sync_agent(app: &AppHandle) {
    let cfg = config(app);
    let rt = app.state::<InstanceRuntime>();
    let module = app.state::<Internet>();
    let helpers = rt.helpers();
    let running = rt.running_ids();
    if agent_should_run(cfg.enabled, &cfg.shared, &running) {
        // El candado se vuelve a revisar siempre, no solo al encender Compartir.
        let running_shared: Vec<_> = running
            .iter()
            .filter(|id| cfg.shared.contains(*id))
            .map(|id| match instance_and_profile(app, id) {
                Ok((inst, profile)) => (inst.name, profile, cfg.public.contains(id)),
                Err(_) => (id.clone(), None, false),
            })
            .collect();
        if let Some(name) = first_unprotected(&running_shared) {
            provider::stop_agent(helpers);
            module.set_agent_error(Some(format!(
                "Sharing paused: \"{name}\" no longer meets its mode (private needs the whitelist or password; public needs online-mode)."
            )));
            return;
        }
        if helpers.is_running(provider::HELPER_NAME) {
            module.set_agent_error(None);
            return;
        }
        let r = paths(app).and_then(|p| provider::start_agent(helpers, &p));
        module.set_agent_error(r.err());
    } else {
        provider::stop_agent(helpers);
    }
}

/// Escucha al runtime: cada vez que una instancia cambia de estado, revisa
/// si el agente tiene que correr.
pub fn watch(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let mut rx = app.state::<InstanceRuntime>().subscribe();
        let mut recheck = tokio::time::interval(RECHECK_EVERY);
        loop {
            tokio::select! {
                ev = rx.recv() => match ev {
                    Ok(InstanceEvent::StateChanged { .. }) | Err(RecvError::Lagged(_)) => sync_agent(&app),
                    Ok(_) => {}
                    Err(RecvError::Closed) => break,
                },
                _ = recheck.tick() => {
                    // Si se está encendiendo/apagando Compartir, esa operación
                    // termina con su propio `sync_agent`: no se interrumpe.
                    let module = app.state::<Internet>();
                    let free = module.share_lock.try_lock().is_ok();
                    if free {
                        sync_agent(&app);
                    }
                }
            }
        }
    });
}

#[derive(Serialize, Debug, Default)]
pub struct InstanceShare {
    module_enabled: bool,
    linked: bool,
    shared: bool,
    /// El juego se puede compartir (Terraria; Minecraft que no sea proxy).
    shareable: bool,
    tunnel_type: Option<&'static str>,
    port: Option<u16>,
    protected: bool,
    /// `password` o `whitelist`.
    lock: Option<&'static str>,
    /// El dueño la marcó pública (se comparte sin candado).
    public: bool,
    /// El juego permite abrirla al público (Minecraft: `online-mode`).
    public_ok: bool,
    /// Cumple lo que pide su modo: se puede compartir.
    allowed: bool,
    server_running: bool,
    agent_running: bool,
    agent_error: Option<String>,
    /// Dirección pública (`host:puerto`), cuando playit ya la asignó.
    address: Option<String>,
    /// Registro SRV (Minecraft).
    srv: Option<String>,
    tunnel_active: Option<bool>,
    tunnel_disabled_reason: Option<String>,
    /// El túnel apunta a otro puerto que el de la instancia.
    port_mismatch: bool,
    tunnel_error: Option<String>,
}

fn instance_and_profile(app: &AppHandle, id: &str) -> Result<(runtime::Instance, Option<InternetProfile>), String> {
    let dir = app.state::<InstanceRuntime>().instances_dir().map_err(|e| e.to_string())?;
    let (inst, path) = runtime::store::find(&dir, id).ok_or("Instance not found")?;
    let profile = runtime::internet_profile(&inst, &path);
    Ok((inst, profile))
}

/// Lo que muestra la pestaña Internet de una instancia. Pregunta a playit
/// por el túnel solo si la instancia está compartida (al abrir la pestaña o
/// con Actualizar; nunca en bucle).
pub async fn view(app: &AppHandle, id: &str) -> Result<InstanceShare, String> {
    let cfg = config(app);
    let (_, profile) = instance_and_profile(app, id)?;
    let rt = app.state::<InstanceRuntime>();
    let public = cfg.public.contains(id);
    let mut v = InstanceShare {
        public,
        public_ok: profile.is_some_and(|p| p.public_ok),
        allowed: profile.is_some_and(|p| allowed(&p, public)),
        module_enabled: cfg.enabled,
        linked: paths(app).is_ok_and(|p| provider::read_secret(&p.secret()).is_some()),
        shared: cfg.shared.contains(id),
        shareable: profile.is_some(),
        tunnel_type: profile.map(|p| p.tunnel_type),
        port: profile.map(|p| p.port),
        protected: profile.is_some_and(|p| p.protected),
        lock: profile.map(|p| p.lock),
        server_running: rt.is_running(id),
        agent_running: rt.helpers().is_running(provider::HELPER_NAME),
        agent_error: app.state::<Internet>().agent_error(),
        ..Default::default()
    };
    if let (true, true, Some(tid)) = (v.shared, v.linked, cfg.tunnels.get(id)) {
        match linked_api(app)?.tunnels_list().await {
            Ok(list) => match list.tunnels.into_iter().find(|t| &t.id == tid) {
                Some(t) => {
                    v.address = t.host.as_ref().zip(t.port).map(|(h, p)| format!("{h}:{p}"));
                    v.srv = t.srv;
                    v.tunnel_active = Some(t.active);
                    v.tunnel_disabled_reason = t.disabled_reason;
                    v.port_mismatch = v.port.is_some() && t.local_port != v.port;
                }
                None => v.tunnel_error = Some("tunnel_missing".into()),
            },
            Err(e) => v.tunnel_error = Some(e.to_string()),
        }
    }
    Ok(v)
}

/// Enciende o apaga "Compartir por internet" en una instancia.
pub async fn set_shared(app: &AppHandle, id: &str, shared: bool) -> Result<InstanceShare, String> {
    let module = app.state::<Internet>();
    let _one_at_a_time = module.share_lock.lock().await;
    if shared {
        share_on(app, id).await?;
    } else {
        share_off(app, id).await?;
    }
    sync_agent(app);
    view(app, id).await
}

/// Marca la instancia como pública o privada. Si queda compartida sin
/// cumplir su nuevo modo, `sync_agent` pausa el agente (no se borra el túnel:
/// al volver a cumplir, la dirección sigue siendo la misma).
pub async fn set_public(app: &AppHandle, id: &str, public: bool) -> Result<InstanceShare, String> {
    {
        let module = app.state::<Internet>();
        let _one_at_a_time = module.share_lock.lock().await;
        instance_and_profile(app, id)?;
        let mut cfg = config(app);
        if public {
            cfg.public.insert(id.to_string());
        } else {
            cfg.public.remove(id);
        }
        save_config(app, &cfg)?;
    }
    sync_agent(app);
    view(app, id).await
}

async fn share_on(app: &AppHandle, id: &str) -> Result<(), String> {
    let cfg = config(app);
    if !cfg.enabled {
        return Err("Internet is turned off in Settings".into());
    }
    let api = linked_api(app)?;
    let (inst, profile) = instance_and_profile(app, id)?;
    let profile = check_can_share(profile, cfg.public.contains(id))?;
    // El agente verificado tiene que estar antes de crear nada.
    provider::ensure_agent(&http(), &paths(app)?, &mut |_, _| {}).await?;
    let rd = api.rundata().await.map_err(|e| e.to_string())?;
    if rd.agent_type != "self-managed" {
        return Err("This playit link cannot create tunnels: unlink and link again".into());
    }
    let list = api.tunnels_list().await.map_err(|e| e.to_string())?;
    let saved = cfg.tunnels.get(id).cloned();
    let tunnel_id = match reusable_tunnel(&list, saved.as_deref(), &rd.agent_id, &profile) {
        Some(t) => t,
        None => {
            // El guardado ya no sirve (otro puerto, borrado en la web…).
            if let Some(old) = saved.filter(|s| list.tunnels.iter().any(|t| &t.id == s)) {
                let _ = api.tunnels_delete(&old).await;
            }
            create_tunnel(app, &api, &rd.agent_id, &profile, &tunnel_name(&inst.name)).await?
        }
    };
    let mut cfg = config(app);
    cfg.shared.insert(id.to_string());
    cfg.tunnels.insert(id.to_string(), tunnel_id);
    save_config(app, &cfg)
}

/// Cuánto se espera, como mucho, a que un agente nuevo se conecte.
const FIRST_CONNECT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(60);

/// Crea el túnel. Un agente recién vinculado que **nunca se conectó** no
/// puede tener túneles: playit responde `AgentVersionTooOld` hasta que
/// `playitd` se conecta una vez (probado 2026-11-24 con la cuenta de Luis:
/// a los 5 s de prender el agente, el mismo pedido funcionó). En ese caso se
/// prende el agente y se reintenta; `sync_agent` lo vuelve a apagar después
/// si ninguna instancia compartida está encendida.
async fn create_tunnel(
    app: &AppHandle,
    api: &Api,
    agent_id: &str,
    profile: &InternetProfile,
    name: &str,
) -> Result<String, String> {
    let deadline = std::time::Instant::now() + FIRST_CONNECT_TIMEOUT;
    loop {
        match api.tunnels_create(agent_id, profile.tunnel_type, profile.port, name).await {
            Ok(id) => return Ok(id),
            Err(ApiError::Fail(m)) if m == "AgentVersionTooOld" && std::time::Instant::now() < deadline => {
                let rt = app.state::<InstanceRuntime>();
                if !rt.helpers().is_running(provider::HELPER_NAME) {
                    provider::start_agent(rt.helpers(), &paths(app)?)?;
                }
                tokio::time::sleep(std::time::Duration::from_secs(3)).await;
            }
            Err(e) => return Err(e.to_string()),
        }
    }
}

async fn share_off(app: &AppHandle, id: &str) -> Result<(), String> {
    let mut cfg = config(app);
    cfg.shared.remove(id);
    let tunnel = cfg.tunnels.remove(id);
    save_config(app, &cfg)?;
    if let (Some(t), Ok(api)) = (tunnel, linked_api(app)) {
        delete_tunnel(&api, &t).await?;
    }
    Ok(())
}

/// Borra un túnel; si playit dice que ya no existe, está bien.
pub async fn delete_tunnel(api: &Api, tunnel_id: &str) -> Result<(), String> {
    match api.tunnels_delete(tunnel_id).await {
        Ok(()) => Ok(()),
        Err(ApiError::Fail(m)) if m == "TunnelNotFound" => Ok(()),
        Err(e) => Err(format!("Sharing is off, but the tunnel could not be deleted in playit: {e}")),
    }
}

/// Al desvincular: borra los túneles de AnvilCraft mientras todavía hay
/// clave (lo que falle queda en la web de playit).
pub async fn delete_all_tunnels(app: &AppHandle) {
    let cfg = config(app);
    if let Ok(api) = linked_api(app) {
        for t in cfg.tunnels.values() {
            let _ = delete_tunnel(&api, t).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::internet::playit::api::{Ports, Tunnel};

    fn tunel(id: &str, agente: &str, tipo: &str, puerto: u16) -> Tunnel {
        Tunnel {
            id: id.into(),
            name: None,
            tunnel_type: Some(tipo.into()),
            port_type: "tcp".into(),
            active: true,
            disabled_reason: None,
            alloc_status: "allocated".into(),
            host: Some("x.tun.ply.gg".into()),
            port: Some(5000),
            srv: None,
            agent_id: Some(agente.into()),
            local_ip: Some("127.0.0.1".into()),
            local_port: Some(puerto),
        }
    }

    const TERRARIA: InternetProfile =
        InternetProfile { tunnel_type: "terraria", port: 7777, protected: true, lock: "password", public_ok: true };

    #[test]
    fn el_agente_corre_solo_con_una_compartida_encendida() {
        let compartidas: BTreeSet<String> = ["a".to_string()].into();
        assert!(agent_should_run(true, &compartidas, &["a".into(), "b".into()]));
        assert!(!agent_should_run(true, &compartidas, &["b".into()]), "la compartida está apagada");
        assert!(!agent_should_run(true, &BTreeSet::new(), &["a".into()]), "nadie comparte");
        assert!(!agent_should_run(false, &compartidas, &["a".into()]), "módulo apagado");
    }

    #[test]
    fn el_tunel_guardado_se_reusa_solo_si_apunta_bien() {
        let lista = |t: Tunnel| TunnelList { tunnels: vec![t], tcp: Ports::default(), udp: Ports::default() };
        let bueno = lista(tunel("t1", "ag", "terraria", 7777));
        assert_eq!(reusable_tunnel(&bueno, Some("t1"), "ag", &TERRARIA), Some("t1".into()));
        assert_eq!(reusable_tunnel(&bueno, None, "ag", &TERRARIA), None, "sin guardado se crea");
        assert_eq!(reusable_tunnel(&bueno, Some("otro"), "ag", &TERRARIA), None, "borrado en la web");
        assert_eq!(reusable_tunnel(&bueno, Some("t1"), "otro-agente", &TERRARIA), None);
        let otro_puerto = lista(tunel("t1", "ag", "terraria", 7778));
        assert_eq!(reusable_tunnel(&otro_puerto, Some("t1"), "ag", &TERRARIA), None, "cambió el puerto");
        let otro_juego = lista(tunel("t1", "ag", "minecraft-java", 7777));
        assert_eq!(reusable_tunnel(&otro_juego, Some("t1"), "ag", &TERRARIA), None);
        let mut afuera = tunel("t1", "ag", "terraria", 7777);
        afuera.local_ip = Some("192.168.1.5".into());
        assert_eq!(reusable_tunnel(&lista(afuera), Some("t1"), "ag", &TERRARIA), None, "solo hacia esta PC");
    }

    #[test]
    fn sin_candado_no_se_comparte() {
        assert!(check_can_share(None, false).is_err());
        assert!(check_can_share(None, true).is_err(), "pública no salta un juego que no se comparte");
        let sin = InternetProfile { protected: false, ..TERRARIA };
        assert!(check_can_share(Some(sin), false).unwrap_err().contains("password"));
        let mc = InternetProfile { tunnel_type: "minecraft-java", port: 25565, protected: false, lock: "whitelist", public_ok: true };
        assert!(check_can_share(Some(mc), false).unwrap_err().contains("whitelist"));
        assert_eq!(check_can_share(Some(TERRARIA), false), Ok(TERRARIA));
    }

    #[test]
    fn publica_se_comparte_sin_candado_pero_nunca_sin_online_mode() {
        let sin = InternetProfile { protected: false, ..TERRARIA };
        assert_eq!(check_can_share(Some(sin), true), Ok(sin), "Terraria pública sin contraseña");
        let mc = InternetProfile { tunnel_type: "minecraft-java", port: 25565, protected: false, lock: "whitelist", public_ok: true };
        assert_eq!(check_can_share(Some(mc), true), Ok(mc), "Minecraft pública sin lista blanca");
        let pirata = InternetProfile { public_ok: false, ..mc };
        assert!(check_can_share(Some(pirata), true).unwrap_err().contains("online-mode"));
        assert!(check_can_share(Some(pirata), false).is_err());
    }

    #[test]
    fn el_candado_se_revisa_en_las_encendidas() {
        let sin = InternetProfile { protected: false, ..TERRARIA };
        let ok = |n: &str, p: Option<InternetProfile>, public: bool| (n.to_string(), p, public);
        assert_eq!(first_unprotected(&[ok("a", Some(TERRARIA), false), ok("b", Some(sin), true)]), None);
        assert_eq!(first_unprotected(&[ok("a", Some(TERRARIA), false), ok("b", Some(sin), false)]), Some("b"), "privada que perdió la contraseña");
        assert_eq!(first_unprotected(&[ok("x", None, true)]), Some("x"), "sin perfil no se comparte, aunque sea pública");
        assert_eq!(first_unprotected(&[]), None);
    }

    #[test]
    fn nombre_del_tunel() {
        assert_eq!(tunnel_name("Mi Mundo"), "AnvilCraft - Mi Mundo");
        assert_eq!(tunnel_name("  InstZen\n\"<x>\" "), "AnvilCraft - InstZen x");
        assert_eq!(tunnel_name("☺☺"), "AnvilCraft");
        assert!(tunnel_name(&"a".repeat(200)).chars().count() <= 48);
    }
}
