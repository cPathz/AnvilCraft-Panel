//! Runtime de instancias: la **única puerta** para arrancar, detener y
//! observar los procesos de los servidores.
//!
//! - La UI llega por `commands/server.rs` (una capa delgada sobre esto).
//! - Los módulos (p. ej. el Agent Bridge) usan `InstanceRuntime` y se
//!   suscriben a `InstanceEvent`. **No** tocan los procesos ni los
//!   `instance.json` por su cuenta.
//!
//! Garantías (ver `docs/AGENT_BRIDGE.md`, bugs B1-B5):
//! - Una instancia tiene como mucho **un** proceso: `start` sobre una que ya
//!   corre devuelve `AlreadyRunning` (B1).
//! - El fin de un proceso solo limpia **su propia** entrada (B1).
//! - `restart` espera a que el proceso termine antes de arrancar (B2).
//! - `stop` y `send_command` sin proceso devuelven `NotRunning` (B3).
//! - La consola se lee en hilos dedicados, no en tareas async (B5).

mod events;
pub mod helpers;
pub mod store;
pub mod usage;

pub use events::InstanceEvent;
pub use helpers::{HelperProcesses, HelperSpec};
pub use usage::ResourceUsage;
/// Tipos de datos que los módulos necesitan sin importar `models` directo.
pub use crate::models::{Instance, InstanceState};
/// Política de comandos para la IA (el bridge la usa sin importar `games`).
pub use crate::games::commands::{CommandPolicy, Decision as CommandDecision};
/// Cómo se comparte una instancia por internet (módulo Internet).
pub use crate::games::InternetProfile;

/// La política de comandos del juego de esta instancia. Cerrada si el juego
/// no definió la suya (`GameStrategy::command_policy`).
pub fn command_policy(instance: &Instance) -> &'static CommandPolicy {
    games::for_engine(&instance.loader).command_policy(instance)
}

/// Una línea de consola como la puede ver una IA: con los secretos del
/// juego tapados (código de setup, contraseña...). El bridge la usa en
/// `/logs` y en el stream.
pub fn redact_for_agent(instance: &Instance, line: &str) -> String {
    games::for_engine(&instance.loader).redact_for_agent(instance, line)
}

/// El log más reciente del server de esta instancia, si el juego escribe uno.
pub fn latest_log(instance: &Instance, instance_path: &Path) -> Option<PathBuf> {
    games::for_engine(&instance.loader).latest_log(instance_path)
}

/// Cómo compartir esta instancia por internet (plantilla del túnel, puerto y
/// si está protegida). `None` si su juego o motor no se comparte.
pub fn internet_profile(instance: &Instance, instance_path: &Path) -> Option<InternetProfile> {
    games::for_engine(&instance.loader).internet_profile(instance, instance_path)
}

/// `(jugadores, máximo)` según el log de esta ejecución, si el juego sabe contarlos.
pub fn player_count(instance: &Instance, log: &str) -> Option<(u32, u32)> {
    games::for_engine(&instance.loader).player_count(instance, log)
}

use std::collections::HashMap;
use std::fmt;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::Child;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use sysinfo::System;
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::broadcast;

use crate::games::log::ParsedLog;
use crate::games::{self, ConsoleProfile, GameStrategy};

/// Eventos guardados para suscriptores lentos antes de que pierdan líneas.
const EVENT_BUFFER: usize = 1024;
/// Cada cuánto se revisa si un proceso ya terminó (en `restart`).
const POLL_EVERY: Duration = Duration::from_millis(500);
/// La consola llega a la pantalla en paquetes: como mucho uno cada
/// `LOG_BATCH_EVERY` (o antes, si junta `LOG_BATCH_MAX` líneas). Línea por
/// línea, un server que genera un mundo (~30 000 líneas en 30 s) llenaba la
/// cola de mensajes de Windows (10 000 como máximo) y Windows **descartaba**
/// eventos sin aviso: la consola se congelaba y el aviso de "listo" nunca
/// llegaba a la pantalla (B8 en `docs/AGENT_BRIDGE.md`).
const LOG_BATCH_EVERY: Duration = Duration::from_millis(100);
const LOG_BATCH_MAX: usize = 500;
/// Lo que el panel agrega a la consola al matar un server por un error
/// fatal (en inglés, como el resto de la consola).
const FATAL_NOTICE: &str = "[AnvilCraft] The server reported a fatal error and was stopped (it was waiting on an error window nobody could see). See the lines above.";

// ────────────────────────────────────────────────────────────────────
// Errores
// ────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq)]
pub enum RuntimeError {
    NotFound(String),
    AlreadyRunning,
    NotRunning,
    Installing,
    Timeout(Duration),
    /// El programa del server (por ejemplo `java`) no existe o no está en el PATH.
    ProgramNotFound(String),
    Other(String),
}

impl fmt::Display for RuntimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound(id) => write!(f, "Instance not found: {id}"),
            Self::AlreadyRunning => write!(f, "Instance is already running"),
            Self::NotRunning => write!(f, "Instance is not running"),
            Self::Installing => write!(
                f,
                "Instance is still installing. Please wait until it finishes before starting the server."
            ),
            Self::Timeout(d) => write!(f, "Server did not stop within {}s", d.as_secs()),
            // La UI reconoce este prefijo para mostrar un aviso traducido.
            Self::ProgramNotFound(p) => write!(f, "Program not found: {p}"),
            Self::Other(msg) => write!(f, "{msg}"),
        }
    }
}

impl From<RuntimeError> for String {
    fn from(e: RuntimeError) -> Self {
        e.to_string()
    }
}

// ────────────────────────────────────────────────────────────────────
// Runtime
// ────────────────────────────────────────────────────────────────────

pub struct ProcessInfo {
    pub pid: u32,
    pub uptime: Duration,
}

struct RunningProcess {
    child: Child,
    pid: u32,
    started_at: Instant,
    /// Cómo es la consola de este proceso (lo dice el juego al arrancar).
    console: ConsoleProfile,
    /// Ya avisó que está listo.
    ready: bool,
    /// Pidieron detenerlo antes de que estuviera listo y el juego exige
    /// esperar (`stop_when_ready`): el comando se manda al llegar a listo.
    stop_pending: bool,
    /// El server avisó un error fatal (`ConsoleProfile::fatal_markers`) y se
    /// lo mató: al terminar queda en `Error`, no en `Stopped`.
    fatal: bool,
}

impl RunningProcess {
    fn is_alive(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }
}

pub struct InstanceRuntime {
    app: AppHandle,
    procs: Mutex<HashMap<String, RunningProcess>>,
    events: broadcast::Sender<InstanceEvent>,
    /// Programas auxiliares de los módulos (agentes de túnel). Ver `helpers.rs`.
    helpers: HelperProcesses,
    /// RAM y CPU de cada server (solo lectura). Ver `usage.rs`.
    usage: usage::UsageMeter,
}

impl InstanceRuntime {
    pub fn new(app: AppHandle) -> Self {
        let (events, _) = broadcast::channel(EVENT_BUFFER);
        Self {
            app,
            procs: Mutex::new(HashMap::new()),
            events,
            helpers: HelperProcesses::new(),
            usage: usage::UsageMeter::new(),
        }
    }

    // ── consultas ──────────────────────────────────────────────────

    pub fn instances_dir(&self) -> Result<PathBuf, RuntimeError> {
        self.app
            .path()
            .app_data_dir()
            .map(|d| d.join("instances"))
            .map_err(|e| RuntimeError::Other(e.to_string()))
    }

    pub fn is_running(&self, id: &str) -> bool {
        self.lock().get_mut(id).is_some_and(RunningProcess::is_alive)
    }

    pub fn running_ids(&self) -> Vec<String> {
        self.lock()
            .iter_mut()
            .filter_map(|(id, p)| p.is_alive().then(|| id.clone()))
            .collect()
    }

    pub fn process_info(&self, id: &str) -> Option<ProcessInfo> {
        let mut procs = self.lock();
        let p = procs.get_mut(id)?;
        if !p.is_alive() {
            return None;
        }
        Some(ProcessInfo {
            pid: p.pid,
            uptime: p.started_at.elapsed(),
        })
    }

    /// RAM y CPU que usa el server de `id` ahora (con sus procesos hijos).
    /// `None` si no corre. El PID se toma y el lock se suelta antes de medir.
    pub fn usage(&self, id: &str) -> Option<ResourceUsage> {
        let pid = self.process_info(id)?.pid;
        self.usage.sample(pid)
    }

    /// Los procesos auxiliares (agentes de túnel de los módulos).
    pub fn helpers(&self) -> &HelperProcesses {
        &self.helpers
    }

    /// Recibe todos los eventos de todas las instancias desde ahora.
    pub fn subscribe(&self) -> broadcast::Receiver<InstanceEvent> {
        self.events.subscribe()
    }

    // ── acciones ───────────────────────────────────────────────────

    pub fn start(&self, id: &str) -> Result<(), RuntimeError> {
        let dir = self.instances_dir()?;
        let (instance, path) =
            store::find(&dir, id).ok_or_else(|| RuntimeError::NotFound(id.to_string()))?;
        if instance.state == InstanceState::Installing {
            return Err(RuntimeError::Installing);
        }

        let mut procs = self.lock();
        if let Some(existing) = procs.get_mut(id) {
            if existing.is_alive() {
                return Err(RuntimeError::AlreadyRunning);
            }
            procs.remove(id); // entrada de un proceso que ya terminó
        }

        let game = games::for_engine(&instance.loader);
        let console = game.console(&instance);
        let mut cmd = game.build_command(&instance, &path).map_err(RuntimeError::Other)?;
        crate::host_env::clean(&mut cmd);
        let program = cmd.get_program().to_string_lossy().into_owned();
        let mut child = cmd.spawn().map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                RuntimeError::ProgramNotFound(program.clone())
            } else {
                RuntimeError::Other(e.to_string())
            }
        })?;
        let pid = child.id();
        let stdout = child.stdout.take();
        let stderr = child.stderr.take();

        // Registrar ANTES de lanzar los lectores: si el proceso muere al
        // instante, el lector ya encuentra su entrada para limpiarla.
        procs.insert(
            id.to_string(),
            RunningProcess {
                child,
                pid,
                started_at: Instant::now(),
                console: console.clone(),
                ready: false,
                stop_pending: false,
                fatal: false,
            },
        );
        drop(procs);

        self.set_state(id, InstanceState::Starting);
        if let Some(out) = stdout {
            self.spawn_reader(id, pid, out, game, Some(console));
        }
        if let Some(err) = stderr {
            self.spawn_reader(id, pid, err, game, None);
        }
        Ok(())
    }

    /// Pide un apagado limpio con el comando que dice el juego (`stop`,
    /// `end`, `exit`...). No espera.
    ///
    /// Si el juego pide esperar (`stop_when_ready`) y todavía no está listo,
    /// queda pendiente: se manda al llegar a listo (`on_ready`). Así TShock
    /// no se cuelga con un `exit` a mitad del arranque.
    pub fn stop(&self, id: &str) -> Result<(), RuntimeError> {
        let deferred = {
            let mut procs = self.lock();
            match procs.get_mut(id) {
                Some(p) if !stop_now(&p.console, p.ready) => {
                    // Vivo: queda pendiente. Muerto: sigue el camino de
                    // siempre (NotRunning y limpieza del estado).
                    let vivo = p.is_alive();
                    p.stop_pending = vivo;
                    vivo
                }
                _ => false,
            }
        }; // el lock se suelta aquí
        if deferred {
            self.set_state(id, InstanceState::Stopping);
            return Ok(());
        }
        match self.write_stdin(id, None) {
            Err(RuntimeError::NotRunning) => {
                // El instance.json puede haber quedado en Running si la app se
                // cerró de golpe: lo corregimos, pero avisamos que no corría.
                self.reset_stale_state(id);
                Err(RuntimeError::NotRunning)
            }
            other => other,
        }
    }

    /// Detiene, **espera** a que el proceso termine y vuelve a arrancar.
    /// Si no estaba corriendo, solo arranca.
    pub async fn restart(&self, id: &str, timeout: Duration) -> Result<(), RuntimeError> {
        match self.stop(id) {
            Ok(()) => {
                if !self.wait_until_stopped(id, timeout).await {
                    return Err(RuntimeError::Timeout(timeout));
                }
            }
            Err(RuntimeError::NotRunning) => {}
            Err(e) => return Err(e),
        }
        self.start(id)
    }

    pub async fn wait_until_stopped(&self, id: &str, timeout: Duration) -> bool {
        let since = Instant::now();
        while self.is_running(id) {
            if since.elapsed() >= timeout {
                return false;
            }
            tokio::time::sleep(POLL_EVERY).await;
        }
        true
    }

    pub fn send_command(&self, id: &str, command: &str) -> Result<(), RuntimeError> {
        self.write_stdin(id, Some(command))
    }

    /// Mata el proceso a la fuerza y cualquier proceso huérfano del juego
    /// (p. ej. `java`) que esté corriendo dentro de la carpeta de la instancia.
    pub fn kill(&self, id: &str) {
        let taken = self.lock().remove(id); // el lock se suelta en esta línea
        let mut console = None;
        if let Some(mut p) = taken {
            let _ = p.child.kill();
            let _ = p.child.wait();
            console = Some(p.console);
        }
        if let Some((inst, path)) = self.instances_dir().ok().and_then(|d| store::find(&d, id)) {
            let console =
                console.unwrap_or_else(|| games::for_engine(&inst.loader).console(&inst));
            kill_game_processes_inside(&path, &console);
        }
        self.set_state(id, InstanceState::Stopped);
    }

    // ── internos ───────────────────────────────────────────────────

    fn lock(&self) -> MutexGuard<'_, HashMap<String, RunningProcess>> {
        // Un panic con el lock tomado no debe dejar el panel sin servidores.
        // Regla: nunca esperar ni hacer E/S lenta con este lock tomado.
        self.procs.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Escribe una línea en la consola del proceso, en la codificación que
    /// pide el juego. `None` = el comando de apagado del juego.
    fn write_stdin(&self, id: &str, line: Option<&str>) -> Result<(), RuntimeError> {
        let mut procs = self.lock();
        let Some(p) = procs.get_mut(id) else {
            return Err(RuntimeError::NotRunning);
        };
        if !p.is_alive() {
            return Err(RuntimeError::NotRunning);
        }
        let stdin = p
            .child
            .stdin
            .as_mut()
            .ok_or_else(|| RuntimeError::Other("Server console is closed".into()))?;
        let bytes = p
            .console
            .stdin_encoding
            .encode_line(line.unwrap_or(p.console.stop_command));
        stdin
            .write_all(&bytes)
            .and_then(|()| stdin.flush())
            .map_err(|e| RuntimeError::Other(e.to_string()))
    }

    /// El proceso `pid` avisó que está listo. Si había un apagado pendiente,
    /// lo manda ahora en vez de marcarlo Running.
    fn on_ready(&self, id: &str, pid: u32) {
        let pending = {
            let mut procs = self.lock();
            match procs.get_mut(id) {
                Some(p) if p.pid == pid => {
                    p.ready = true;
                    std::mem::take(&mut p.stop_pending)
                }
                _ => return, // ya no es nuestra entrada
            }
        }; // el lock se suelta antes de escribir
        if pending {
            let _ = self.write_stdin(id, None);
        } else {
            self.set_state(id, InstanceState::Running);
            for cmd in self.ready_commands(id) {
                let _ = self.write_stdin(id, Some(&cmd));
            }
        }
    }

    /// Lo que el juego quiere mandar por consola al quedar listo.
    fn ready_commands(&self, id: &str) -> Vec<String> {
        self.instances_dir()
            .ok()
            .and_then(|d| store::find(&d, id))
            .map(|(inst, _)| games::for_engine(&inst.loader).on_ready_commands(&inst))
            .unwrap_or_default()
    }

    fn set_state(&self, id: &str, state: InstanceState) {
        if let Ok(dir) = self.instances_dir() {
            let _ = store::set_state(&dir, id, state.clone());
        }
        let _ = self.events.send(InstanceEvent::StateChanged {
            id: id.to_string(),
            state,
        });
        let _ = self.app.emit("instance-update", ());
    }

    fn reset_stale_state(&self, id: &str) {
        let Some((inst, _)) = self.instances_dir().ok().and_then(|d| store::find(&d, id)) else {
            return;
        };
        if matches!(
            inst.state,
            InstanceState::Running | InstanceState::Starting | InstanceState::Stopping
        ) {
            self.lock().remove(id);
            self.set_state(id, InstanceState::Stopped);
        }
    }

    /// El proceso `pid` avisó un error fatal y se va a quedar esperando
    /// (tModLoader abre una ventana que nadie ve). Se lo mata: `kill` solo
    /// pide al sistema que lo termine, no espera, así que puede ir con el
    /// lock tomado. La limpieza la hace `on_process_exit` cuando la consola
    /// se cierra. Devuelve si lo mató (era nuestra entrada).
    fn on_fatal(&self, id: &str, pid: u32) -> bool {
        let mut procs = self.lock();
        match procs.get_mut(id) {
            Some(p) if p.pid == pid => {
                p.fatal = true;
                let _ = p.child.kill();
                true
            }
            _ => false,
        }
    }

    /// La consola del proceso `pid` se cerró. Espera (sin tener el lock
    /// tomado) a que el proceso termine de verdad y recién ahí limpia su
    /// entrada; si ya hay otro proceso registrado para la instancia, no lo
    /// toca. Corre en el hilo del lector, así que puede esperar.
    ///
    /// Si terminó sin error fatal, antes de marcarlo "Detenido" el juego
    /// puede hacer su trabajo de cierre (`after_clean_stop`: la copia de los
    /// mundos de Terraria); su aviso va a la consola por `notice`. Mientras
    /// tanto sigue en "Deteniendo": no se puede arrancar a medias.
    fn on_process_exit(&self, id: &str, pid: u32, someone_joined: bool, notice: impl Fn(ParsedLog)) {
        let fatal = loop {
            {
                let mut procs = self.lock();
                match procs.get_mut(id) {
                    Some(p) if p.pid == pid => {
                        if p.is_alive() {
                            // stdout cerrado pero el proceso sigue: no lo
                            // soltamos (quedaría huérfano). Reintentar.
                        } else {
                            break procs.remove(id).is_some_and(|p| p.fatal);
                        }
                    }
                    _ => return, // ya no es nuestra entrada (kill, otro start)
                }
            } // el lock se suelta aquí, antes de dormir
            std::thread::sleep(POLL_EVERY);
        };
        if !fatal {
            if let Some((inst, path)) = self.instances_dir().ok().and_then(|d| store::find(&d, id)) {
                if let Some(text) = games::for_engine(&inst.loader).after_clean_stop(&inst, &path, someone_joined) {
                    notice(ParsedLog::plain(&text));
                }
            }
        }
        self.set_state(id, if fatal { InstanceState::Error } else { InstanceState::Stopped });
    }

    /// Lee la consola en un hilo propio: es E/S bloqueante y dentro de una
    /// tarea async frenaba el resto de tareas (B5).
    ///
    /// `ready_detection`: `Some(consola)` para stdout (detecta Running /
    /// Stopping con las marcas del juego y avisa al terminar); `None` para
    /// stderr (solo reenvía).
    fn spawn_reader<R: Read + Send + 'static>(
        &self,
        id: &str,
        pid: u32,
        stream: R,
        game: &'static dyn GameStrategy,
        ready_detection: Option<ConsoleProfile>,
    ) {
        let app = self.app.clone();
        let events = self.events.clone();
        let id = id.to_string();

        // La pantalla recibe paquetes desde un hilo aparte; el lector nunca
        // espera por ella. El canal se cierra cuando termina el lector, y
        // entonces el hilo manda lo que quede y termina.
        let (to_screen, batched) = std::sync::mpsc::channel();
        {
            let app = app.clone();
            let id = id.clone();
            std::thread::spawn(move || {
                batch_lines(batched, LOG_BATCH_EVERY, LOG_BATCH_MAX, |lines| {
                    let _ = app.emit("server-logs", (id.clone(), lines));
                });
            });
        }

        std::thread::spawn(move || {
            let mut running = false;
            let mut someone_joined = false; // para after_clean_stop
            for_each_line(stream, |raw| {
                if ready_detection.is_some() && !someone_joined && game.is_player_join(raw) {
                    someone_joined = true;
                }
                let line = game.parse_line(raw);
                let _ = to_screen.send(line.clone());
                let _ = events.send(InstanceEvent::Log {
                    id: id.clone(),
                    line,
                });

                let Some(console) = ready_detection.as_ref() else { return };
                let lower = raw.to_lowercase();
                let runtime = app.state::<InstanceRuntime>();
                if console.is_fatal_line(&lower) {
                    if runtime.on_fatal(&id, pid) {
                        let aviso = ParsedLog::plain(FATAL_NOTICE);
                        let _ = to_screen.send(aviso.clone());
                        let _ = events.send(InstanceEvent::Log { id: id.clone(), line: aviso });
                    }
                    return;
                }
                if !running && console.is_ready_line(&lower) {
                    running = true;
                    runtime.on_ready(&id, pid);
                } else if running && console.is_stopping_line(&lower) {
                    runtime.set_state(&id, InstanceState::Stopping);
                }
            });
            if ready_detection.is_some() {
                app.state::<InstanceRuntime>().on_process_exit(&id, pid, someone_joined, |line| {
                    let _ = to_screen.send(line.clone());
                    let _ = events.send(InstanceEvent::Log { id: id.clone(), line });
                });
            }
        });
    }
}

/// ¿Se puede mandar el comando de apagado ya? Sí, salvo que el juego pida
/// esperar a estar listo y todavía no lo esté.
fn stop_now(console: &ConsoleProfile, ready: bool) -> bool {
    ready || !console.stop_when_ready
}

/// Llama a `on_line` con cada línea de `stream` (sin `\r\n`) hasta EOF o un
/// error de E/S. Una línea que no es UTF-8 válido (consola de Windows) se
/// entrega con caracteres de reemplazo: **no corta la lectura**.
fn for_each_line<R: Read>(stream: R, mut on_line: impl FnMut(&str)) {
    let mut reader = BufReader::new(stream);
    let mut buf = Vec::new();
    loop {
        buf.clear();
        match reader.read_until(b'\n', &mut buf) {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
        let raw = String::from_utf8_lossy(&buf);
        on_line(raw.trim_end_matches(['\r', '\n']));
    }
}

/// Junta lo que llega por `rx` y llama a `emit` con paquetes en orden: el
/// primero de cada paquete espera como mucho `every`, y un paquete nunca
/// pasa de `max`. Al cerrarse el canal manda lo pendiente y termina. Así
/// una línea suelta (p. ej. "listo" y después silencio) llega igual a
/// tiempo, y una avalancha se convierte en pocos eventos.
fn batch_lines<T>(rx: std::sync::mpsc::Receiver<T>, every: Duration, max: usize, mut emit: impl FnMut(Vec<T>)) {
    use std::sync::mpsc::RecvTimeoutError;
    // Espera bloqueante al primero: sin líneas no hay nada que mandar.
    while let Ok(first) = rx.recv() {
        let deadline = Instant::now() + every;
        let mut batch = vec![first];
        let mut closed = false;
        while batch.len() < max {
            let left = deadline.saturating_duration_since(Instant::now());
            match rx.recv_timeout(left) {
                Ok(item) => batch.push(item),
                Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => {
                    closed = true;
                    break;
                }
            }
        }
        emit(batch);
        if closed {
            return;
        }
    }
}

/// Mata cualquier proceso **del juego** (según `console.process_names`)
/// cuyo directorio de trabajo o argumentos estén dentro de `instance_path`.
/// Compara por componentes de ruta, no por texto: matar `survival` no toca
/// `survival-2`.
fn kill_game_processes_inside(instance_path: &Path, console: &ConsoleProfile) {
    let sys = System::new_all();
    for process in sys.processes().values() {
        if !console.owns_process(&process.name().to_string_lossy()) {
            continue;
        }
        let in_cwd = process.cwd().is_some_and(|p| p.starts_with(instance_path));
        let in_args = process
            .cmd()
            .iter()
            .any(|a| is_inside(&a.to_string_lossy(), instance_path));
        if in_cwd || in_args {
            process.kill();
        }
    }
}

/// `arg` es una ruta dentro de `root` (acepta el prefijo `@` de los args de Forge).
fn is_inside(arg: &str, root: &Path) -> bool {
    Path::new(arg.trim_start_matches('@')).starts_with(root)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Etapa 1 (`docs/MULTI_JUEGO.md`): el runtime no sabe de ningún juego en
    /// particular; todo lo pide por el contrato `GameStrategy`.
    #[test]
    fn el_runtime_no_conoce_juegos_concretos() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join("runtime");
        // Armados así para no detectarse a sí mismos.
        let agujas = [concat!("mine", "craft"), concat!("terr", "aria"), concat!("tsh", "ock")];
        let mut violaciones = Vec::new();
        for entrada in std::fs::read_dir(&dir).unwrap() {
            let ruta = entrada.unwrap().path();
            if ruta.extension().is_some_and(|e| e == "rs") {
                let texto = std::fs::read_to_string(&ruta).unwrap();
                for (n, linea) in texto.lines().enumerate() {
                    let codigo = linea.split("//").next().unwrap_or("");
                    if agujas.iter().any(|a| codigo.to_lowercase().contains(a)) {
                        violaciones.push(format!("{}:{}", ruta.display(), n + 1));
                    }
                }
            }
        }
        assert!(violaciones.is_empty(), "El runtime usa un juego concreto: {violaciones:?}");
    }

    #[test]
    fn una_linea_no_utf8_no_corta_la_lectura() {
        // \xE9 = "é" en la codificación de Windows (cp1252), inválido en UTF-8.
        let consola: &[u8] = b"[INFO] Starting\r\n[INFO] Caf\xE9 listo\nDone (1s)!\n";
        let mut lineas = Vec::new();
        for_each_line(consola, |l| lineas.push(l.to_string()));
        assert_eq!(lineas.len(), 3);
        assert_eq!(lineas[0], "[INFO] Starting");
        assert!(lineas[1].starts_with("[INFO] Caf"));
        assert_eq!(lineas[2], "Done (1s)!");
    }

    /// B8: una avalancha (30 000 líneas, como al generar un mundo de
    /// Terraria) se manda en pocos paquetes, sin perder ni desordenar nada.
    #[test]
    fn una_avalancha_de_lineas_llega_en_pocos_paquetes() {
        let (tx, rx) = std::sync::mpsc::channel();
        for i in 0..30_000 {
            tx.send(i).unwrap();
        }
        drop(tx);
        let mut paquetes = Vec::new();
        batch_lines(rx, Duration::from_secs(5), 500, |p| paquetes.push(p));
        assert_eq!(paquetes.len(), 60, "500 por paquete");
        assert!(paquetes.iter().all(|p| p.len() <= 500));
        let todas: Vec<i32> = paquetes.into_iter().flatten().collect();
        assert_eq!(todas, (0..30_000).collect::<Vec<_>>());
    }

    /// Una línea suelta (p. ej. "Server started" y después silencio) no se
    /// queda esperando compañía: sale cuando vence la ventana.
    #[test]
    fn una_linea_suelta_llega_a_tiempo() {
        let (tx, rx) = std::sync::mpsc::channel();
        let (llegó, avisos) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            batch_lines(rx, Duration::from_millis(100), 500, |p| {
                llegó.send((Instant::now(), p)).unwrap();
            });
        });
        let enviada = Instant::now();
        tx.send("server started").unwrap();
        // El canal sigue abierto: solo la ventana puede soltar el paquete.
        let (cuando, p) = avisos.recv_timeout(Duration::from_secs(2)).expect("no llegó");
        assert_eq!(p, vec!["server started"]);
        assert!(cuando - enviada < Duration::from_millis(600), "tardó {:?}", cuando - enviada);
        drop(tx);
    }

    /// Al terminar el proceso (canal cerrado) se manda lo pendiente.
    #[test]
    fn al_cerrar_se_manda_lo_pendiente() {
        let (tx, rx) = std::sync::mpsc::channel();
        tx.send(1).unwrap();
        tx.send(2).unwrap();
        drop(tx);
        let mut paquetes = Vec::new();
        batch_lines(rx, Duration::from_secs(60), 500, |p| paquetes.push(p));
        assert_eq!(paquetes, vec![vec![1, 2]]);
    }

    #[test]
    fn kill_no_confunde_carpetas_parecidas() {
        let root = Path::new(r"C:\i\survival");
        assert!(is_inside(r"C:\i\survival\data\server.jar", root));
        assert!(is_inside(r"@C:\i\survival\libraries\win_args.txt", root));
        assert!(!is_inside(r"C:\i\survival-2\data\server.jar", root));
        assert!(!is_inside("nogui", root));
    }

    #[test]
    fn mensajes_de_error() {
        assert_eq!(String::from(RuntimeError::AlreadyRunning), "Instance is already running");
        assert_eq!(
            RuntimeError::Timeout(Duration::from_secs(90)).to_string(),
            "Server did not stop within 90s"
        );
    }

    #[test]
    fn apagado_diferido_solo_si_el_juego_lo_pide() {
        let mut c = crate::games::ConsoleProfile {
            ready_markers: &[],
            stopping_markers: &[],
            stop_command: "x",
            stdin_encoding: crate::games::StdinEncoding::Utf8,
            process_names: &[],
            stop_when_ready: false,
            fatal_markers: &[],
        };
        // Sin pedirlo (Minecraft): siempre de inmediato, como antes.
        assert!(stop_now(&c, false) && stop_now(&c, true));
        // Pidiéndolo (TShock): solo una vez listo.
        c.stop_when_ready = true;
        assert!(!stop_now(&c, false));
        assert!(stop_now(&c, true));
    }
}
