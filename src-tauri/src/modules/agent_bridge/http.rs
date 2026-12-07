//! La API HTTP del bridge: rutas, guardia de seguridad y handlers.
//! Contrato completo: `docs/AGENT_BRIDGE.md` §2.

use std::path::Path;
use std::time::Duration;

use axum::{
    extract::{Query, Request, State},
    http::{header, StatusCode},
    middleware::{self, Next},
    response::{
        sse::{Event, KeepAlive, Sse},
        IntoResponse, Response,
    },
    routing::{get, post},
    Json, Router,
};
use futures_util::stream::Stream;
use serde::{Deserialize, Serialize};
use sysinfo::{Pid, System};
use tauri::{AppHandle, Manager};
use tokio::sync::{broadcast::error::RecvError, watch};

use super::{config, token, Access, AgentBridge};
use crate::runtime::{
    self, store, CommandDecision as Decision, CommandPolicy, Instance, InstanceEvent, InstanceRuntime,
    InstanceState, RuntimeError,
};

/// Cuánto espera `/restart` a que el server termine de apagarse.
const RESTART_TIMEOUT: Duration = Duration::from_secs(90);

#[derive(Clone)]
struct HttpState {
    app: AppHandle,
    port: u16,
    shutdown: watch::Receiver<bool>,
}

pub fn router(app: AppHandle, port: u16, shutdown: watch::Receiver<bool>) -> Router {
    let state = HttpState {
        app,
        port,
        shutdown,
    };
    Router::new()
        .route("/instances", get(list_instances))
        .route("/status", get(get_status))
        .route("/start", post(post_start))
        .route("/stop", post(post_stop))
        .route("/restart", post(post_restart))
        .route("/cmd", post(post_cmd))
        .route("/logs", get(get_logs))
        .route("/logs/stream", get(get_logs_stream))
        .layer(middleware::from_fn_with_state(state.clone(), guard))
        .with_state(state)
}

// ────────────────────────────────────────────────────────────────────
// Errores
// ────────────────────────────────────────────────────────────────────

#[derive(Serialize)]
struct BridgeError {
    error: String,
    /// Código estable para que el agente sepa qué pasó sin interpretar el texto:
    /// `not_allowed`, `read_only`, `forbidden_command`, `approval_required`,
    /// `invalid_command`. Ausente en el resto de errores.
    #[serde(skip_serializing_if = "Option::is_none")]
    code: Option<&'static str>,
}

type Rejection = (StatusCode, Json<BridgeError>);

fn reject(status: StatusCode, msg: impl Into<String>) -> Rejection {
    (status, Json(BridgeError { error: msg.into(), code: None }))
}

fn reject_code(status: StatusCode, code: &'static str, msg: impl Into<String>) -> Rejection {
    (status, Json(BridgeError { error: msg.into(), code: Some(code) }))
}

/// Errores del runtime → HTTP. 409 = la acción no tiene sentido en el estado
/// actual (ya corre / no corre / instalando).
fn runtime_error(e: RuntimeError) -> Rejection {
    let status = match e {
        RuntimeError::NotFound(_) => StatusCode::NOT_FOUND,
        RuntimeError::AlreadyRunning | RuntimeError::NotRunning | RuntimeError::Installing => {
            StatusCode::CONFLICT
        }
        RuntimeError::Timeout(_) => StatusCode::GATEWAY_TIMEOUT,
        RuntimeError::ProgramNotFound(_) => StatusCode::INTERNAL_SERVER_ERROR,
        RuntimeError::Other(_) => StatusCode::INTERNAL_SERVER_ERROR,
    };
    reject(status, e.to_string())
}

// ────────────────────────────────────────────────────────────────────
// Guardia: Host + token (antes de cualquier handler)
// ────────────────────────────────────────────────────────────────────

async fn guard(State(s): State<HttpState>, req: Request, next: Next) -> Response {
    let headers = req.headers();

    // S4: los navegadores mandan `Origin`; los agentes no. Cualquier pedido
    // que venga de una página web se rechaza aunque no pueda leer la respuesta.
    if headers.contains_key(header::ORIGIN) {
        return reject(StatusCode::FORBIDDEN, "Browser requests are not allowed").into_response();
    }

    // Host: solo 127.0.0.1 / localhost. Una página web que apunte su dominio a
    // 127.0.0.1 (DNS rebinding) manda su propio dominio en Host → rechazada.
    let host_ok = headers
        .get(header::HOST)
        .and_then(|h| h.to_str().ok())
        .is_some_and(|h| host_allowed(h, s.port));
    if !host_ok {
        return reject(StatusCode::FORBIDDEN, "Host not allowed").into_response();
    }

    let expected = s.app.state::<AgentBridge>().token();
    if expected.is_empty() {
        // S3: sin token cargado no se atiende a nadie (fail-closed).
        return reject(StatusCode::SERVICE_UNAVAILABLE, "Bridge token not ready").into_response();
    }
    let given = headers
        .get(header::AUTHORIZATION)
        .and_then(|h| h.to_str().ok())
        .and_then(|h| h.strip_prefix("Bearer "));
    if !given.is_some_and(|g| token::matches(g, &expected)) {
        return reject(StatusCode::UNAUTHORIZED, "Missing or invalid token").into_response();
    }

    next.run(req).await
}

fn host_allowed(host: &str, port: u16) -> bool {
    host == format!("127.0.0.1:{port}") || host == format!("localhost:{port}")
}

/// La IA tiene al menos el nivel `min` sobre la instancia. Una instancia que
/// no existe tampoco está permitida: el agente no puede saber qué hay fuera de
/// su lista.
fn require_access(app: &AppHandle, id: &str, min: Access) -> Result<(), Rejection> {
    match config(app).access(id) {
        None => Err(reject_code(
            StatusCode::FORBIDDEN,
            "not_allowed",
            "Instance not enabled for agent control",
        )),
        Some(level) if level < min => Err(reject_code(
            StatusCode::FORBIDDEN,
            "read_only",
            "The agent only has read access to this instance",
        )),
        Some(_) => Ok(()),
    }
}

/// Decide si un comando de la IA se ejecuta, con la política **del juego de
/// la instancia** (`games/commands.rs`; un juego sin lista propia = cerrado).
/// Lo que no es "seguro" se rechaza: los prohibidos siempre; el resto hasta
/// que exista la aprobación en el panel (`docs/AGENT_MCP.md` §8), así el
/// sistema queda cerrado por defecto mientras tanto. En **modo estricto**
/// (D5) también los "seguros" necesitan aprobación.
fn check_command_policy(policy: &CommandPolicy, command: &str, strict: bool) -> Result<(), Rejection> {
    match policy.classify(command) {
        Decision::Allow if strict => Err(reject_code(
            StatusCode::FORBIDDEN,
            "approval_required",
            "Strict mode is on for this instance: every command needs the owner's approval in the AnvilCraft panel.",
        )),
        Decision::Allow => Ok(()),
        Decision::Forbidden { root } => Err(reject_code(
            StatusCode::FORBIDDEN,
            "forbidden_command",
            format!("The command '{root}' can never be run by an agent. The owner can run it from the panel console."),
        )),
        Decision::NeedsApproval { root } => Err(reject_code(
            StatusCode::FORBIDDEN,
            "approval_required",
            format!("The command '{root}' needs the owner's approval in the AnvilCraft panel."),
        )),
        Decision::Invalid { reason } => Err(reject_code(StatusCode::BAD_REQUEST, "invalid_command", reason)),
    }
}

// ────────────────────────────────────────────────────────────────────
// Tipos de request / response
// ────────────────────────────────────────────────────────────────────

#[derive(Deserialize, Default)]
struct InstanceQuery {
    #[serde(default)]
    instance_id: Option<String>,
}

#[derive(Deserialize)]
struct IdBody {
    id: String,
}

#[derive(Deserialize)]
struct CmdBody {
    id: String,
    command: String,
}

#[derive(Deserialize)]
struct LogsQuery {
    instance_id: String,
    #[serde(default = "default_lines")]
    lines: usize,
}

fn default_lines() -> usize {
    100
}

#[derive(Serialize)]
struct InstanceInfo {
    id: String,
    name: String,
    loader: String,
    state: String,
    port: u16,
    /// Nivel de acceso del agente: `read` u `operator`.
    access: Access,
}

#[derive(Serialize)]
struct GlobalStatus {
    running_count: u32,
    total_count: u32,
}

#[derive(Serialize)]
struct StatusInfo {
    state: String,
    pid: Option<u32>,
    uptime_sec: Option<u64>,
    mem_mb: Option<u64>,
    players_online: u32,
    players_max: u32,
}

// ────────────────────────────────────────────────────────────────────
// Helpers
// ────────────────────────────────────────────────────────────────────

fn runtime(app: &AppHandle) -> tauri::State<'_, InstanceRuntime> {
    app.state::<InstanceRuntime>()
}

/// Solo las instancias permitidas, con su carpeta.
fn allowed_instances(app: &AppHandle) -> Result<Vec<(Instance, std::path::PathBuf)>, Rejection> {
    let dir = runtime(app).instances_dir().map_err(runtime_error)?;
    let cfg = config(app);
    Ok(store::list(&dir)
        .into_iter()
        .filter(|(inst, _)| cfg.allows(&inst.id))
        .collect())
}

fn find_allowed(app: &AppHandle, id: &str) -> Result<(Instance, std::path::PathBuf), Rejection> {
    require_access(app, id, Access::Read)?;
    let dir = runtime(app).instances_dir().map_err(runtime_error)?;
    store::find(&dir, id).ok_or_else(|| reject(StatusCode::NOT_FOUND, format!("Instance not found: {id}")))
}

fn state_to_string(s: &InstanceState) -> String {
    format!("{s:?}") // Installing, Stopped, Starting, Running, Stopping, Error
}

/// Nombre estable del loader (el mismo que en `instance.json`).
fn loader_to_string<T: Serialize>(loader: &T) -> String {
    serde_json::to_value(loader)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_else(|| "Unknown".to_string())
}

/// La última respuesta a "quién está" en el log gana (cada juego sabe
/// leerla: `runtime::player_count`). Sin log o sin respuesta: (0, 0).
fn read_latest_player_count(instance: &Instance, instance_path: &Path) -> (u32, u32) {
    runtime::latest_log(instance, instance_path)
        .and_then(|log| std::fs::read_to_string(log).ok())
        .and_then(|c| runtime::player_count(instance, &c))
        .unwrap_or((0, 0))
}

fn memory_mb(pid: u32) -> Option<u64> {
    let sys = System::new_all();
    Some(sys.process(Pid::from_u32(pid))?.memory() / (1024 * 1024))
}

/// Las últimas `n` líneas del log del server, **con los secretos tapados**
/// (lo lee una IA).
fn read_last_n_lines(instance: &Instance, instance_path: &Path, n: usize) -> Vec<String> {
    let Some(content) = runtime::latest_log(instance, instance_path)
        .and_then(|log| std::fs::read_to_string(log).ok())
    else {
        return Vec::new();
    };
    let all: Vec<&str> = content.lines().collect();
    all[all.len().saturating_sub(n)..]
        .iter()
        .map(|s| runtime::redact_for_agent(instance, s))
        .collect()
}

// ────────────────────────────────────────────────────────────────────
// Handlers
// ────────────────────────────────────────────────────────────────────

async fn list_instances(State(s): State<HttpState>) -> Result<Json<Vec<InstanceInfo>>, Rejection> {
    let cfg = config(&s.app);
    let mut instances: Vec<Instance> = allowed_instances(&s.app)?.into_iter().map(|(i, _)| i).collect();
    instances.sort_by_key(|i| i.name.to_lowercase());
    Ok(Json(
        instances
            .into_iter()
            .map(|i| InstanceInfo {
                access: cfg.access(&i.id).unwrap_or(Access::Read),
                port: i.settings.port,
                loader: loader_to_string(&i.loader),
                state: state_to_string(&i.state),
                id: i.id,
                name: i.name,
            })
            .collect(),
    ))
}

async fn get_status(
    State(s): State<HttpState>,
    Query(q): Query<InstanceQuery>,
) -> Result<Json<serde_json::Value>, Rejection> {
    // Sin id → resumen de las instancias permitidas.
    let Some(id) = q.instance_id else {
        let instances = allowed_instances(&s.app)?;
        let running = instances
            .iter()
            .filter(|(i, _)| i.state == InstanceState::Running)
            .count() as u32;
        return Ok(Json(serde_json::json!(GlobalStatus {
            running_count: running,
            total_count: instances.len() as u32,
        })));
    };

    let (instance, path) = find_allowed(&s.app, &id)?;
    let info = runtime(&s.app).process_info(&id);
    let pid = info.as_ref().map(|i| i.pid);
    let (players_online, players_max) = read_latest_player_count(&instance, &path);
    Ok(Json(serde_json::json!(StatusInfo {
        state: state_to_string(&instance.state),
        pid,
        uptime_sec: info.map(|i| i.uptime.as_secs()),
        mem_mb: pid.and_then(memory_mb),
        players_online,
        players_max,
    })))
}

async fn post_start(
    State(s): State<HttpState>,
    Json(body): Json<IdBody>,
) -> Result<Json<serde_json::Value>, Rejection> {
    require_access(&s.app, &body.id, Access::Operator)?;
    runtime(&s.app).start(&body.id).map_err(runtime_error)?;
    Ok(Json(serde_json::json!({ "ok": true })))
}

async fn post_stop(
    State(s): State<HttpState>,
    Json(body): Json<IdBody>,
) -> Result<Json<serde_json::Value>, Rejection> {
    require_access(&s.app, &body.id, Access::Operator)?;
    runtime(&s.app).stop(&body.id).map_err(runtime_error)?;
    Ok(Json(serde_json::json!({ "ok": true })))
}

async fn post_restart(
    State(s): State<HttpState>,
    Json(body): Json<IdBody>,
) -> Result<Json<serde_json::Value>, Rejection> {
    require_access(&s.app, &body.id, Access::Operator)?;
    runtime(&s.app)
        .restart(&body.id, RESTART_TIMEOUT)
        .await
        .map_err(runtime_error)?;
    Ok(Json(serde_json::json!({ "ok": true })))
}

async fn post_cmd(
    State(s): State<HttpState>,
    Json(body): Json<CmdBody>,
) -> Result<Json<serde_json::Value>, Rejection> {
    require_access(&s.app, &body.id, Access::Operator)?;
    let (instance, _) = find_allowed(&s.app, &body.id)?;
    check_command_policy(
        runtime::command_policy(&instance),
        &body.command,
        config(&s.app).strict(&body.id),
    )?;
    runtime(&s.app)
        .send_command(&body.id, &body.command)
        .map_err(runtime_error)?;
    Ok(Json(serde_json::json!({ "ok": true })))
}

async fn get_logs(
    State(s): State<HttpState>,
    Query(q): Query<LogsQuery>,
) -> Result<Json<Vec<String>>, Rejection> {
    let (instance, path) = find_allowed(&s.app, &q.instance_id)?;
    Ok(Json(read_last_n_lines(&instance, &path, q.lines)))
}

async fn get_logs_stream(
    State(s): State<HttpState>,
    Query(q): Query<LogsQuery>,
) -> Result<Sse<impl Stream<Item = Result<Event, axum::Error>>>, Rejection> {
    // Con la instancia: sus ajustes dicen qué tapar (p. ej. la contraseña).
    let (mut instance, _) = find_allowed(&s.app, &q.instance_id)?;

    let mut events = runtime(&s.app).subscribe();
    let mut shutdown = s.shutdown.clone();
    let app = s.app.clone();
    let target = q.instance_id;

    let stream = async_stream::stream! {
        loop {
            // Termina si se apaga el módulo (si no, el stream mantendría la
            // conexión abierta aunque el puerto ya esté cerrado).
            let next = tokio::select! {
                _ = shutdown.changed() => None,
                msg = events.recv() => Some(msg),
            };
            let Some(msg) = next else { break };
            match msg {
                Ok(InstanceEvent::Log { id, line }) if id == target => {
                    // Si quitan el permiso a la instancia, se corta el stream.
                    if !config(&app).allows(&target) {
                        break;
                    }
                    let payload = serde_json::json!({
                        // Lo ve una IA: secretos tapados.
                        "line": runtime::redact_for_agent(&instance, &line.raw),
                        "level": line.level,
                        "timestamp": line.timestamp,
                        "plugin": line.plugin,
                    });
                    yield Ok(Event::default().data(payload.to_string()));
                }
                // Al cambiar de estado (p. ej. un nuevo arranque) se releen
                // los ajustes: si cambió la contraseña, se tapa la nueva.
                Ok(InstanceEvent::StateChanged { id, .. }) if id == target => {
                    if let Ok((fresca, _)) = find_allowed(&app, &target) {
                        instance = fresca;
                    }
                }
                Ok(_) | Err(RecvError::Lagged(_)) => continue,
                Err(RecvError::Closed) => break,
            }
        }
    };
    Ok(Sse::new(stream).keep_alive(KeepAlive::default()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_solo_localhost_con_el_puerto() {
        assert!(host_allowed("127.0.0.1:8765", 8765));
        assert!(host_allowed("localhost:8765", 8765));
        assert!(!host_allowed("127.0.0.1:9999", 8765));
        assert!(!host_allowed("evil.example:8765", 8765));
        assert!(!host_allowed("127.0.0.1", 8765));
    }

    fn code(r: Result<(), Rejection>) -> Option<&'static str> {
        r.err().and_then(|(_, Json(e))| e.code)
    }

    // Una política de juguete: las listas reales se prueban en cada juego
    // (`games/<juego>/commands.rs`); aquí solo cómo responde el bridge.
    const PRUEBA: &CommandPolicy = &CommandPolicy {
        safe_roots: &["list", "say"],
        safe_subcommands: &[],
        forbidden_roots: &["op"],
    };

    #[test]
    fn modo_estricto_pide_aprobacion_hasta_para_lo_seguro() {
        assert!(check_command_policy(PRUEBA, "list", false).is_ok());
        assert_eq!(code(check_command_policy(PRUEBA, "list", true)), Some("approval_required"));
        assert_eq!(code(check_command_policy(PRUEBA, "say hola", true)), Some("approval_required"));
        // Lo prohibido sigue prohibido, con o sin estricto.
        assert_eq!(code(check_command_policy(PRUEBA, "op x", true)), Some("forbidden_command"));
        assert_eq!(code(check_command_policy(PRUEBA, "op x", false)), Some("forbidden_command"));
        assert_eq!(code(check_command_policy(PRUEBA, "kick x", false)), Some("approval_required"));
    }

    #[test]
    fn juego_sin_politica_no_ejecuta_nada() {
        let cerrada = &CommandPolicy::CLOSED;
        for c in ["list", "say hola", "save", "exit"] {
            assert_eq!(code(check_command_policy(cerrada, c, false)), Some("approval_required"), "{c}");
        }
        assert_eq!(code(check_command_policy(cerrada, "a\nb", false)), Some("invalid_command"));
    }

}
