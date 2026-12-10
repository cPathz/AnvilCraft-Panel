//! Qué hacer si muere el proceso que dibuja la página (Linux).
//!
//! WebKitGTK dibuja la página en otro proceso (`WebKitWebProcess`). Si ese
//! proceso aborta (p. ej. `Could not create default EGL display:
//! EGL_BAD_PARAMETER. Aborting...`), la app seguía viva con la ventana en
//! blanco o sin ventana: el usuario no podía hacer nada y quedaba un proceso
//! `anvil-craft` colgado.
//!
//! Ahora:
//! - **Sin servidores corriendo:** la app se cierra por completo (código 1).
//! - **Con servidores corriendo:** se recarga la página (hasta
//!   [`MAX_RELOADS`] veces en [`WINDOW`]) para poder seguir manejándolos. Si
//!   sigue muriendo, se detienen los servidores en orden y la app se cierra.

use std::time::{Duration, Instant};

/// Ventana en la que se cuentan las caídas seguidas.
pub const WINDOW: Duration = Duration::from_secs(120);
/// Recargas permitidas dentro de `WINDOW` con servidores corriendo.
pub const MAX_RELOADS: u32 = 3;
/// Tiempo para que cada servidor se detenga solo antes de matarlo.
pub const STOP_TIMEOUT: Duration = Duration::from_secs(90);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrashAction {
    Exit,
    Reload,
    StopServersThenExit,
}

/// Registra una caída y devuelve cuántas hubo dentro de `WINDOW` (con esta).
pub fn record(history: &mut Vec<Instant>, now: Instant) -> u32 {
    history.retain(|t| now.saturating_duration_since(*t) < WINDOW);
    history.push(now);
    history.len() as u32
}

pub fn decide(servers_running: bool, recent_crashes: u32) -> CrashAction {
    if !servers_running {
        CrashAction::Exit
    } else if recent_crashes <= MAX_RELOADS {
        CrashAction::Reload
    } else {
        CrashAction::StopServersThenExit
    }
}

/// Conecta la vigilancia a la ventana principal. En otros sistemas no hace nada.
#[allow(unused_variables)]
pub fn watch(window: &tauri::WebviewWindow) {
    #[cfg(target_os = "linux")]
    linux::watch(window);
}

#[cfg(target_os = "linux")]
mod linux {
    use super::{decide, record, CrashAction, STOP_TIMEOUT};
    use crate::runtime::InstanceRuntime;
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::time::Instant;
    use tauri::{Manager, WebviewWindow};
    use webkit2gtk::{WebProcessTerminationReason, WebViewExt};

    pub fn watch(window: &WebviewWindow) {
        let app = window.app_handle().clone();
        let res = window.with_webview(move |wv| {
            let view = wv.inner();
            let history: Rc<RefCell<Vec<Instant>>> = Rc::default();
            view.connect_web_process_terminated(move |view, reason| {
                if reason == WebProcessTerminationReason::TerminatedByApi {
                    return;
                }
                let running = app.state::<InstanceRuntime>().running_ids();
                let n = record(&mut history.borrow_mut(), Instant::now());
                let action = decide(!running.is_empty(), n);
                eprintln!("[webview] murió el proceso de la página ({reason:?}), caída {n}: {action:?}");
                match action {
                    CrashAction::Exit => app.exit(1),
                    CrashAction::Reload => view.reload(),
                    CrashAction::StopServersThenExit => {
                        let rt = app.state::<InstanceRuntime>();
                        for id in &running {
                            let _ = rt.stop(id);
                        }
                        let app = app.clone();
                        tauri::async_runtime::spawn(async move {
                            let rt = app.state::<InstanceRuntime>();
                            for id in &running {
                                if !rt.wait_until_stopped(id, STOP_TIMEOUT).await {
                                    rt.kill(id);
                                }
                            }
                            app.exit(1);
                        });
                    }
                }
            });
        });
        if let Err(e) = res {
            eprintln!("[webview] no se pudo vigilar el proceso de la página: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sin_servidores_se_cierra_enseguida() {
        assert_eq!(decide(false, 1), CrashAction::Exit);
        assert_eq!(decide(false, 10), CrashAction::Exit);
    }

    #[test]
    fn con_servidores_recarga_y_despues_los_detiene() {
        for n in 1..=MAX_RELOADS {
            assert_eq!(decide(true, n), CrashAction::Reload);
        }
        assert_eq!(decide(true, MAX_RELOADS + 1), CrashAction::StopServersThenExit);
    }

    #[test]
    fn solo_cuentan_las_caidas_recientes() {
        let t0 = Instant::now();
        let mut h = Vec::new();
        assert_eq!(record(&mut h, t0), 1);
        assert_eq!(record(&mut h, t0 + Duration::from_secs(10)), 2);
        // Pasada la ventana, las viejas se olvidan.
        assert_eq!(record(&mut h, t0 + WINDOW + Duration::from_secs(11)), 1);
    }
}
