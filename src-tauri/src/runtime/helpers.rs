//! **Procesos auxiliares**: programas que no son servers de juego pero que
//! el panel tiene que correr, como el agente de un túnel (`playitd.exe`,
//! `frpc.exe`; `docs/TUNELES.md` §8.3). Los módulos los arrancan por aquí,
//! así nadie guarda un `Child` por fuera del runtime (regla de `AGENTS.md`).
//!
//! Reglas:
//! - Solo se corre un programa por **ruta absoluta** a un archivo que existe:
//!   nunca un nombre suelto que Windows busque en el PATH.
//! - Sin ventana, sin stdin; la salida va a un log (o a ningún lado). Los
//!   secretos **no** van en los argumentos (cualquiera los ve): van en un
//!   archivo que el programa lee.
//! - **En Windows** cada proceso entra en un "job" con
//!   `KILL_ON_JOB_CLOSE`: si el panel se cierra, aunque sea de golpe, Windows
//!   los mata. Un túnel nunca queda abierto sin el panel.
//! - **En Linux** se arrancan con `PR_SET_PDEATHSIG = SIGKILL` desde un hilo
//!   propio que vive lo que el panel (la señal llega cuando muere el *hilo*
//!   que creó el proceso, no el proceso entero: por eso no puede ser un hilo
//!   de tokio que se recicle).
//! - Nunca se espera ni se mata con el lock tomado (lección B6).

use std::collections::HashMap;
use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, MutexGuard};

/// Qué correr.
#[derive(Debug, Clone)]
pub struct HelperSpec {
    /// Ruta **absoluta** al ejecutable.
    pub program: PathBuf,
    pub args: Vec<OsString>,
    /// Carpeta de trabajo (debe existir).
    pub cwd: PathBuf,
    pub env: Vec<(OsString, OsString)>,
    /// Si hay, stdout y stderr se agregan a este archivo.
    pub log: Option<PathBuf>,
}

impl HelperSpec {
    pub fn new(program: impl Into<PathBuf>, cwd: impl Into<PathBuf>) -> Self {
        Self { program: program.into(), args: Vec::new(), cwd: cwd.into(), env: Vec::new(), log: None }
    }

    pub fn arg(mut self, a: impl Into<OsString>) -> Self {
        self.args.push(a.into());
        self
    }

    pub fn log_to(mut self, path: impl Into<PathBuf>) -> Self {
        self.log = Some(path.into());
        self
    }
}

/// Nombre de un auxiliar: `modulo.algo`, solo letras, números, `.`, `-` y
/// `_`, hasta 64. Así un nombre no puede confundirse con nada más.
pub fn is_valid_helper_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
}

/// Los auxiliares que corren ahora.
pub struct HelperProcesses {
    procs: Mutex<HashMap<String, Child>>,
    #[cfg(windows)]
    job: Option<job::Job>,
}

impl Default for HelperProcesses {
    fn default() -> Self {
        Self::new()
    }
}

impl HelperProcesses {
    pub fn new() -> Self {
        Self {
            procs: Mutex::new(HashMap::new()),
            #[cfg(windows)]
            job: job::Job::new().ok(),
        }
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<String, Child>> {
        self.procs.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Arranca `spec` con el nombre `name`. Error si ya corre uno con ese
    /// nombre, si el nombre o la ruta no son válidos, o si no arranca.
    /// Devuelve el PID.
    pub fn start(&self, name: &str, spec: &HelperSpec) -> Result<u32, String> {
        if !is_valid_helper_name(name) {
            return Err(format!("Invalid helper name: {name:?}"));
        }
        if !spec.program.is_absolute() || !spec.program.is_file() {
            return Err(format!("Helper program not found (absolute path required): {}", spec.program.display()));
        }
        if !spec.cwd.is_dir() {
            return Err(format!("Helper working folder not found: {}", spec.cwd.display()));
        }
        // Fail-closed: sin job, un auxiliar podría sobrevivir al panel.
        #[cfg(windows)]
        let job = self.job.as_ref().ok_or("Could not create the Windows job for helper processes")?;

        let (out, err) = match &spec.log {
            Some(path) => {
                if let Some(dir) = path.parent() {
                    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
                }
                let f = OpenOptions::new().create(true).append(true).open(path).map_err(|e| e.to_string())?;
                let f2 = f.try_clone().map_err(|e| e.to_string())?;
                (Stdio::from(f), Stdio::from(f2))
            }
            None => (Stdio::null(), Stdio::null()),
        };

        let mut procs = self.lock();
        if let Some(existing) = procs.get_mut(name) {
            if matches!(existing.try_wait(), Ok(None)) {
                return Err(format!("Helper {name} is already running"));
            }
            procs.remove(name); // terminó: se reemplaza
        }
        let mut cmd = Command::new(&spec.program);
        crate::host_env::clean(&mut cmd);
        cmd.args(&spec.args).current_dir(&spec.cwd).envs(spec.env.iter().cloned());
        cmd.stdin(Stdio::null()).stdout(out).stderr(err);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        #[cfg(target_os = "linux")]
        let spawned = linux_spawn::spawn(cmd);
        #[cfg(not(target_os = "linux"))]
        let spawned = cmd.spawn();
        let mut child = spawned.map_err(|e| format!("Could not start helper {name}: {e}"))?;
        #[cfg(windows)]
        if let Err(e) = job.assign(&child) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(e);
        }
        let pid = child.id();
        procs.insert(name.to_string(), child);
        Ok(pid)
    }

    pub fn is_running(&self, name: &str) -> bool {
        self.lock().get_mut(name).is_some_and(|c| matches!(c.try_wait(), Ok(None)))
    }

    pub fn pid(&self, name: &str) -> Option<u32> {
        let mut procs = self.lock();
        let c = procs.get_mut(name)?;
        matches!(c.try_wait(), Ok(None)).then(|| c.id())
    }

    /// Detiene (mata) el auxiliar. Devuelve si había uno con ese nombre.
    /// Un cierre ordenado, si el programa lo tiene (p. ej. el `stop` del
    /// canal local de playit), lo pide el módulo antes de llamar a esto.
    pub fn stop(&self, name: &str) -> bool {
        let child = self.lock().remove(name); // se suelta el lock aquí
        match child {
            Some(mut c) => {
                let _ = c.kill();
                let _ = c.wait();
                true
            }
            None => false,
        }
    }

    /// Detiene todos (al cerrar el panel).
    pub fn stop_all(&self) {
        let all: Vec<Child> = self.lock().drain().map(|(_, c)| c).collect();
        for mut c in all {
            let _ = c.kill();
            let _ = c.wait();
        }
    }

}

impl Drop for HelperProcesses {
    fn drop(&mut self) {
        self.stop_all();
    }
}

/// Linux: arranque con `PR_SET_PDEATHSIG` desde un hilo que nunca termina.
#[cfg(target_os = "linux")]
mod linux_spawn {
    use std::io;
    use std::os::unix::process::CommandExt;
    use std::process::{Child, Command};
    use std::sync::mpsc::{channel, Sender};
    use std::sync::{Mutex, OnceLock};

    type Job = (Command, Sender<io::Result<Child>>);

    fn spawner() -> &'static Mutex<Sender<Job>> {
        static TX: OnceLock<Mutex<Sender<Job>>> = OnceLock::new();
        TX.get_or_init(|| {
            let (tx, rx) = channel::<Job>();
            std::thread::Builder::new()
                .name("helper-spawner".into())
                .spawn(move || {
                    for (mut cmd, reply) in rx {
                        let _ = reply.send(spawn_here(&mut cmd));
                    }
                })
                .expect("helper-spawner thread");
            Mutex::new(tx)
        })
    }

    fn spawn_here(cmd: &mut Command) -> io::Result<Child> {
        let parent = std::process::id() as libc::pid_t;
        // SAFETY: entre fork y exec solo se llaman prctl y getppid, que son
        // seguras en ese momento (async-signal-safe).
        unsafe {
            cmd.pre_exec(move || {
                if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL as libc::c_ulong, 0, 0, 0) != 0 {
                    return Err(io::Error::last_os_error());
                }
                // El panel murió antes del prctl: no arrancar huérfano.
                if libc::getppid() != parent {
                    return Err(io::Error::other("panel exited before the helper started"));
                }
                Ok(())
            });
        }
        cmd.spawn()
    }

    pub fn spawn(cmd: Command) -> io::Result<Child> {
        let (tx, rx) = channel();
        spawner()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .send((cmd, tx))
            .map_err(|_| io::Error::other("helper spawner is gone"))?;
        rx.recv().map_err(|_| io::Error::other("helper spawner is gone"))?
    }
}

#[cfg(windows)]
mod job {
    //! Un "job object" de Windows con `KILL_ON_JOB_CLOSE`: cuando se cierra
    //! su handle (lo cierra Windows al terminar el panel, de la forma que
    //! sea), mata todos los procesos que tiene adentro.
    use std::os::windows::io::AsRawHandle;
    use std::process::Child;

    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation, SetInformationJobObject,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    };

    /// El handle se guarda como número para que el tipo sea `Send + Sync`.
    pub struct Job(isize);

    impl Job {
        pub fn new() -> Result<Self, String> {
            // SAFETY: llamadas a la API de Windows con punteros válidos o nulos.
            unsafe {
                let h = CreateJobObjectW(std::ptr::null(), std::ptr::null());
                if h.is_null() {
                    return Err("CreateJobObjectW failed".into());
                }
                let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
                info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
                let ok = SetInformationJobObject(
                    h,
                    JobObjectExtendedLimitInformation,
                    std::ptr::addr_of!(info).cast(),
                    std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
                );
                if ok == 0 {
                    CloseHandle(h);
                    return Err("SetInformationJobObject failed".into());
                }
                Ok(Self(h as isize))
            }
        }

        pub fn assign(&self, child: &Child) -> Result<(), String> {
            // SAFETY: el handle del job es válido mientras viva `self`; el del
            // proceso, mientras viva `child`.
            let ok = unsafe { AssignProcessToJobObject(self.0 as _, child.as_raw_handle() as _) };
            if ok == 0 {
                Err(format!("Could not put the helper in the Windows job ({})", std::io::Error::last_os_error()))
            } else {
                Ok(())
            }
        }
    }

    impl Drop for Job {
        fn drop(&mut self) {
            // SAFETY: handle propio, se cierra una sola vez.
            unsafe {
                CloseHandle(self.0 as _);
            }
        }
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    /// Un programa de Windows que dura ~`segundos` y no abre nada más.
    fn ping(segundos: u32) -> HelperSpec {
        let sys = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
        HelperSpec::new(sys.join("System32").join("PING.EXE"), std::env::temp_dir())
            .arg("-n")
            .arg((segundos + 1).to_string())
            .arg("127.0.0.1")
    }

    fn vivo(pid: u32) -> bool {
        let mut s = sysinfo::System::new();
        let p = sysinfo::Pid::from_u32(pid);
        s.refresh_processes(sysinfo::ProcessesToUpdate::Some(&[p]), true);
        s.process(p).is_some()
    }

    fn espera_muerte(pid: u32) -> bool {
        let t = Instant::now();
        while t.elapsed() < Duration::from_secs(5) {
            if !vivo(pid) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        false
    }

    #[test]
    fn arranca_no_duplica_y_detiene() {
        let h = HelperProcesses::new();
        let pid = h.start("prueba.ping", &ping(30)).unwrap();
        assert!(h.is_running("prueba.ping"));
        assert_eq!(h.pid("prueba.ping"), Some(pid));
        assert!(h.start("prueba.ping", &ping(30)).unwrap_err().contains("already running"));
        // `stop` mata: no espera a que el programa termine solo (30 s).
        let t = Instant::now();
        assert!(h.stop("prueba.ping"));
        assert!(t.elapsed() < Duration::from_secs(5), "stop tardó {:?}", t.elapsed());
        assert!(!h.is_running("prueba.ping"));
        assert!(espera_muerte(pid));
        assert!(!h.stop("prueba.ping"), "ya no hay nada que detener");
        // Después de detenerlo se puede volver a arrancar.
        let pid2 = h.start("prueba.ping", &ping(30)).unwrap();
        h.stop_all();
        assert!(espera_muerte(pid2));
    }

    #[test]
    fn solo_rutas_absolutas_y_nombres_validos() {
        let h = HelperProcesses::new();
        let mut por_nombre = ping(1);
        por_nombre.program = PathBuf::from("PING.EXE"); // lo buscaría en el PATH
        assert!(h.start("prueba.x", &por_nombre).is_err());
        let mut no_existe = ping(1);
        no_existe.program = std::env::temp_dir().join("no-existe-anvilcraft.exe");
        assert!(h.start("prueba.x", &no_existe).is_err());
        for malo in ["", "con espacio", "a/b", "..\\x", &"x".repeat(65)] {
            assert!(h.start(malo, &ping(1)).is_err(), "{malo:?}");
        }
        assert!(!h.is_running("prueba.x"));
    }

    #[test]
    fn la_salida_va_al_log() {
        let dir = std::env::temp_dir().join(format!("anvilcraft-helper-log-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let spec = ping(1).log_to(dir.join("sub").join("ping.log"));
        let h = HelperProcesses::new();
        h.start("prueba.log", &spec).unwrap();
        let t = Instant::now();
        while h.is_running("prueba.log") && t.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(100));
        }
        let log = fs::read(spec.log.as_ref().unwrap()).unwrap();
        assert!(log.windows(9).any(|w| w == b"127.0.0.1"), "el log no tiene la salida");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn al_soltar_el_panel_mueren_los_auxiliares() {
        let h = HelperProcesses::new();
        let pid = h.start("prueba.drop", &ping(30)).unwrap();
        drop(h);
        assert!(espera_muerte(pid));
    }

    #[test]
    fn si_el_panel_se_cae_windows_mata_a_los_auxiliares() {
        // Sin pasar por `stop` ni por `Drop`: solo se cierra el job, como
        // cuando Windows termina el panel de golpe. Prueba que cada auxiliar
        // de verdad quedó adentro del job.
        let mut h = HelperProcesses::new();
        let pid = h.start("prueba.caida", &ping(30)).unwrap();
        drop(h.job.take());
        assert!(espera_muerte(pid));
    }

    /// No es una prueba por sí sola: la corre `matar_al_panel_de_golpe_...`
    /// en otro proceso. Arranca un auxiliar, avisa su PID y se queda esperando.
    #[test]
    #[ignore]
    fn hijo_que_hace_de_panel() {
        let h = HelperProcesses::new();
        let pid = h.start("prueba.hijo", &ping(60)).unwrap();
        println!("PID_AUXILIAR={pid}");
        std::thread::sleep(Duration::from_secs(60));
    }

    #[test]
    fn matar_al_panel_de_golpe_mata_a_sus_auxiliares() {
        // Lo más parecido a que el panel se caiga: otro proceso (este mismo
        // ejecutable de tests) arranca un auxiliar y se le mata con
        // TerminateProcess, sin que corra ningún código suyo de limpieza.
        use std::io::{BufRead, BufReader};
        let exe = std::env::current_exe().unwrap();
        let mut panel = Command::new(exe)
            .args(["--ignored", "--exact", "runtime::helpers::tests::hijo_que_hace_de_panel", "--nocapture"])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let mut pid = None;
        for linea in BufReader::new(panel.stdout.take().unwrap()).lines() {
            let linea = linea.unwrap();
            if let Some(n) = linea.strip_prefix("PID_AUXILIAR=") {
                pid = Some(n.trim().parse::<u32>().unwrap());
                break;
            }
        }
        let pid = pid.expect("el hijo no arrancó el auxiliar");
        assert!(vivo(pid));
        panel.kill().unwrap(); // TerminateProcess: de golpe
        let _ = panel.wait();
        assert!(espera_muerte(pid), "el auxiliar sobrevivió al panel");
    }

    #[test]
    fn cerrar_el_job_mata_al_proceso_aunque_nadie_lo_detenga() {
        // Lo que pasa si el panel se cae de golpe: Windows cierra el handle
        // del job y mata lo que tiene adentro, sin pasar por `stop`.
        let job = job::Job::new().unwrap();
        let spec = ping(30);
        let mut child = Command::new(&spec.program).args(&spec.args).stdout(Stdio::null()).spawn().unwrap();
        job.assign(&child).unwrap();
        let pid = child.id();
        drop(job);
        assert!(espera_muerte(pid));
        let _ = child.wait();
    }
}
