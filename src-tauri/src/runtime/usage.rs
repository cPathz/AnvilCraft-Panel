//! Cuánta RAM y CPU usa un server mientras corre (el medidor discreto de la
//! pantalla de la instancia). Solo **lee**: no limita ni cambia nada.
//!
//! - Suma el proceso del server **y sus hijos**: el `java` de Oracle en el
//!   PATH es un intermediario que arranca el Java real como hijo (aprendizaje
//!   del 2026-11-21 en `AGENTS.md`); medir solo el PID daría casi cero.
//! - La CPU es la de toda la PC (como el Administrador de tareas): 100 % =
//!   todos los núcleos llenos. Se calcula entre una lectura y la anterior,
//!   así que la primera da 0.
//! - Tiene su propio lock, nunca el de los procesos (regla de `runtime`).
//! - En Linux, `sysinfo` lista también cada **hilo** como si fuera un proceso
//!   hijo, con la memoria de todo el proceso. Sumarlos multiplicaba la RAM por
//!   la cantidad de hilos (un Java de 1.5 GB salía como ~72 GB). Los hilos no
//!   se piden y, si aparecen, no se cuentan.

use std::collections::HashMap;
use std::sync::Mutex;

use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};

/// Lo que se muestra.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
pub struct ResourceUsage {
    /// Memoria en uso (working set), en MB.
    pub ram_mb: u64,
    /// Porcentaje de la CPU de toda la PC (0-100).
    pub cpu_percent: f32,
}

pub struct UsageMeter {
    sys: Mutex<System>,
}

impl UsageMeter {
    pub fn new() -> Self {
        Self { sys: Mutex::new(System::new()) }
    }

    /// Mide el proceso `pid` y sus descendientes. `None` si ya no existe.
    pub fn sample(&self, pid: u32) -> Option<ResourceUsage> {
        let mut sys = self.sys.lock().unwrap_or_else(|e| e.into_inner());
        sys.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing().with_memory().with_cpu().without_tasks(),
        );
        let procs: Vec<Proc> = sys
            .processes()
            .iter()
            .map(|(p, info)| Proc {
                pid: p.as_u32(),
                parent: info.parent().map(Pid::as_u32),
                memory: info.memory(),
                cpu: info.cpu_usage(),
                is_thread: info.thread_kind().is_some(),
            })
            .collect();
        let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1);
        tree_usage(&procs, pid, cores)
    }
}

impl Default for UsageMeter {
    fn default() -> Self {
        Self::new()
    }
}

/// Un proceso tal como lo ve `tree_usage` (separado de sysinfo para probarlo).
#[derive(Debug, Clone, Copy)]
struct Proc {
    pid: u32,
    parent: Option<u32>,
    /// Bytes.
    memory: u64,
    /// Porcentaje de **un** núcleo (sysinfo: puede pasar de 100).
    cpu: f32,
    /// Es un hilo (Linux), no un proceso: su memoria y CPU ya están en el
    /// proceso dueño.
    is_thread: bool,
}

/// Suma `root` y todos sus descendientes. La CPU se pasa a porcentaje de la
/// PC entera y se topa en 100. Un ciclo en los padres (PIDs reciclados) no
/// lo cuelga: cada proceso se cuenta una vez.
fn tree_usage(procs: &[Proc], root: u32, cores: usize) -> Option<ResourceUsage> {
    let by_pid: HashMap<u32, &Proc> = procs.iter().map(|p| (p.pid, p)).collect();
    by_pid.get(&root)?;
    let mut children: HashMap<u32, Vec<u32>> = HashMap::new();
    for p in procs.iter().filter(|p| !p.is_thread) {
        if let Some(parent) = p.parent {
            children.entry(parent).or_default().push(p.pid);
        }
    }
    let mut seen = std::collections::HashSet::new();
    let mut stack = vec![root];
    let (mut memory, mut cpu) = (0u64, 0f32);
    while let Some(pid) = stack.pop() {
        if !seen.insert(pid) {
            continue;
        }
        if let Some(p) = by_pid.get(&pid) {
            memory += p.memory;
            cpu += p.cpu;
        }
        if let Some(c) = children.get(&pid) {
            stack.extend(c);
        }
    }
    Some(ResourceUsage {
        ram_mb: memory / (1024 * 1024),
        cpu_percent: (cpu / cores.max(1) as f32).clamp(0.0, 100.0),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const MB: u64 = 1024 * 1024;

    fn p(pid: u32, parent: Option<u32>, mb: u64, cpu: f32) -> Proc {
        Proc { pid, parent, memory: mb * MB, cpu, is_thread: false }
    }

    fn hilo(pid: u32, dueno: u32, mb: u64, cpu: f32) -> Proc {
        Proc { pid, parent: Some(dueno), memory: mb * MB, cpu, is_thread: true }
    }

    /// Linux: los hilos del Java salen como "hijos" con la memoria de todo el
    /// proceso. No se suman (antes: 1.5 GB x 48 hilos = ~72 GB).
    #[test]
    fn no_suma_los_hilos_como_procesos() {
        let mut procs = vec![p(1, None, 900, 0.0), p(10, Some(1), 1500, 80.0)];
        for i in 0..48 {
            procs.push(hilo(100 + i, 10, 1500, 2.0));
        }
        procs.push(p(11, Some(10), 20, 0.0)); // un hijo de verdad sí cuenta
        let u = tree_usage(&procs, 10, 4).unwrap();
        assert_eq!(u.ram_mb, 1520);
        assert!((u.cpu_percent - 20.0).abs() < 0.01, "{}", u.cpu_percent);
    }

    /// El `java` de Oracle (intermediario) + el Java real como hijo: cuenta
    /// los dos. Los hermanos y el padre del server no.
    #[test]
    fn suma_el_server_y_sus_hijos() {
        let procs = [
            p(1, None, 900, 50.0),       // el panel
            p(10, Some(1), 5, 0.0),      // javapath\java.exe
            p(11, Some(10), 2000, 160.0), // el Java real
            p(12, Some(11), 10, 0.0),    // un nieto
            p(20, Some(1), 300, 25.0),   // otro server: no
        ];
        let u = tree_usage(&procs, 10, 8).unwrap();
        assert_eq!(u.ram_mb, 2015);
        assert!((u.cpu_percent - 20.0).abs() < 0.01, "160 % de un núcleo en 8 = 20 % de la PC: {}", u.cpu_percent);
    }

    #[test]
    fn un_server_que_ya_no_existe_no_da_nada() {
        assert_eq!(tree_usage(&[p(1, None, 10, 0.0)], 99, 4), None);
    }

    #[test]
    fn la_cpu_se_topa_y_un_ciclo_no_cuelga() {
        // PIDs reciclados: 5 es padre de 6 y 6 de 5.
        let procs = [p(5, Some(6), 100, 900.0), p(6, Some(5), 100, 900.0), p(7, Some(7), 1, 0.0)];
        let u = tree_usage(&procs, 5, 4).unwrap();
        assert_eq!(u.ram_mb, 200, "cada uno una vez");
        assert_eq!(u.cpu_percent, 100.0);
        assert_eq!(tree_usage(&procs, 7, 0).unwrap().ram_mb, 1, "padre de sí mismo, 0 núcleos");
    }

    /// Con un proceso de verdad (este test): da algo de RAM.
    #[test]
    fn mide_un_proceso_real() {
        let m = UsageMeter::new();
        let u = m.sample(std::process::id()).expect("este proceso existe");
        assert!(u.ram_mb > 0);
        assert!((0.0..=100.0).contains(&u.cpu_percent));
    }
}
