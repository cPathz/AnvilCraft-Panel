//! Eventos que publica el runtime. Cualquier módulo se suscribe con
//! `InstanceRuntime::subscribe()` en vez de engancharse al código de los
//! procesos.

use crate::models::InstanceState;
use crate::games::log::ParsedLog;

#[derive(Debug, Clone)]
pub enum InstanceEvent {
    /// Una línea de stdout/stderr del servidor, ya parseada.
    Log { id: String, line: ParsedLog },
    /// La instancia cambió de estado (Starting, Running, Stopping, Stopped...).
    StateChanged { id: String, state: InstanceState },
}
