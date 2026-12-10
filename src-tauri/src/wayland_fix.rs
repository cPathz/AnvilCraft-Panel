//! Arreglo de la ventana en blanco del AppImage en Wayland.
//!
//! El AppImage se compila en Ubuntu 22.04 y linuxdeploy mete dentro su
//! `libwayland-client.so.0`. En distros con Mesa nueva (Arch, CachyOS,
//! Fedora reciente) esa copia vieja no se entiende con el Mesa del sistema:
//! WebKitGTK falla con `EGL_BAD_PARAMETER` y la ventana sale en blanco.
//!
//! Nota: el AppRun del AppImage pone `GDK_BACKEND=x11`, así que la ventana va
//! por XWayland, pero WebKit igual carga libwayland y falla.
//!
//! El arreglo (probado a mano en CachyOS) es cargar primero la
//! `libwayland-client` del sistema con `LD_PRELOAD`. Como `LD_PRELOAD` solo
//! se lee al arrancar un proceso, la app se vuelve a ejecutar a sí misma una
//! vez con la variable puesta. Se hace al inicio de `main`, antes de crear
//! hilos, así que no hay estado que perder.
//!
//! No se toca el AppImage al compilar: así la firma del actualizador sigue
//! valiendo para el archivo que se publica.
//!
//! `LD_PRELOAD` se **deja puesta** en el proceso relanzado: WebKit arranca sus
//! propios procesos (`WebKitWebProcess`, que es el que dibuja la página) y
//! tienen que heredarla. En la 0.2.2 se quitaba enseguida, así que esos
//! procesos cargaban otra vez la `libwayland` vieja (`EGL_BAD_PARAMETER`).
//! A los programas que lanza la app (Java, playit, `xdg-open`) se les
//! devuelve el valor original con [`child_env_fixes`] (vía `host_env::clean`).
//!
//! ## Composición por GPU apagada (`WEBKIT_DISABLE_COMPOSITING_MODE=1`)
//!
//! En GPUs Intel viejas (Haswell, driver `crocus`) la composición acelerada de
//! WebKit deja la ventana en blanco **sin ningún error**: no hay forma de
//! detectarlo antes de crear la ventana. Por eso en Linux se apaga siempre al
//! arrancar, salvo que el usuario ya haya puesto esa variable (se respeta su
//! valor) o pida la GPU con `ANVILCRAFT_GPU_COMPOSITING=1`. Costo: la página se
//! compone por CPU; para un panel no se nota.

/// Variable que marca que ya se relanzó. Su valor es el `LD_PRELOAD` que había
/// antes (vacío si no había), para devolvérselo a los programas que lanza la app.
pub const GUARD: &str = "ANVILCRAFT_WAYLAND_FIX";

/// Variable de WebKitGTK que apaga la composición por GPU.
pub const COMPOSITING_VAR: &str = "WEBKIT_DISABLE_COMPOSITING_MODE";

/// Con `=1`, la app no apaga la composición por GPU.
pub const GPU_OPT_IN: &str = "ANVILCRAFT_GPU_COMPOSITING";

/// La app puso `COMPOSITING_VAR` (para no pasársela a sus programas hijos).
static SET_COMPOSITING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Rutas donde las distros ponen la `libwayland-client` del sistema.
pub const SYSTEM_LIBWAYLAND: &[&str] = &[
    "/usr/lib/libwayland-client.so.0",                    // Arch, CachyOS, Manjaro
    "/usr/lib64/libwayland-client.so.0",                  // Fedora, openSUSE
    "/usr/lib/x86_64-linux-gnu/libwayland-client.so.0",   // Debian, Ubuntu, Mint
    "/lib/x86_64-linux-gnu/libwayland-client.so.0",
    "/usr/lib/aarch64-linux-gnu/libwayland-client.so.0",
];

/// Decide si hay que relanzar y con qué `LD_PRELOAD`.
///
/// `env` lee una variable de entorno; `exists` dice si un archivo existe.
/// Separado así para poder probarlo en cualquier sistema.
pub fn plan(env: impl Fn(&str) -> Option<String>, exists: impl Fn(&str) -> bool) -> Option<String> {
    // Solo dentro de un AppImage: el .deb usa las bibliotecas del sistema.
    if env("APPIMAGE").map_or(true, |v| v.is_empty()) {
        return None;
    }
    // Ya relanzado: nunca dos veces.
    if env(GUARD).is_some() {
        return None;
    }
    // Solo en una sesión Wayland. OJO: no mirar GDK_BACKEND, porque el AppRun
    // del AppImage (plugin GTK de linuxdeploy) pone siempre GDK_BACKEND=x11 y
    // el fallo de EGL ocurre igual (WebKit usa Wayland/EGL por su cuenta).
    let wayland = env("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty())
        || env("XDG_SESSION_TYPE").is_some_and(|v| v.eq_ignore_ascii_case("wayland"));
    if !wayland {
        return None;
    }
    let lib = SYSTEM_LIBWAYLAND.iter().copied().find(|p| exists(p))?;
    match env("LD_PRELOAD") {
        Some(prev) if prev.split([':', ' ']).any(|p| p == lib) => None,
        Some(prev) if !prev.trim().is_empty() => Some(format!("{lib}:{prev}")),
        _ => Some(lib.to_string()),
    }
}

/// ¿Hay que apagar la composición por GPU? (solo se llama en Linux)
pub fn compositing_plan(env: impl Fn(&str) -> Option<String>) -> bool {
    // El usuario ya decidió (con el valor que sea): no tocar.
    if env(COMPOSITING_VAR).is_some() {
        return false;
    }
    env(GPU_OPT_IN).as_deref() != Some("1")
}

/// La app puso `WEBKIT_DISABLE_COMPOSITING_MODE` al arrancar.
pub fn we_set_compositing() -> bool {
    SET_COMPOSITING.load(std::sync::atomic::Ordering::Relaxed)
}

/// Cambios de entorno para los programas que lanza la app: devolver el
/// `LD_PRELOAD` original (guardado en `GUARD`) y no pasar los ajustes de
/// WebKit. `(variable, None)` = quitarla.
pub fn child_env_fixes(env: impl Fn(&str) -> Option<String>, we_set_compositing: bool) -> Vec<(String, Option<String>)> {
    let mut out = Vec::new();
    if let Some(prev) = env(GUARD) {
        let prev = prev.trim().to_string();
        out.push(("LD_PRELOAD".to_string(), (!prev.is_empty()).then_some(prev)));
        out.push((GUARD.to_string(), None));
    }
    if we_set_compositing {
        out.push((COMPOSITING_VAR.to_string(), None));
    }
    out
}

/// Aplica los arreglos. En Linux puede no volver (reemplaza el proceso).
/// Va al inicio de `main`, antes de crear hilos y la ventana.
/// En otros sistemas no hace nada.
pub fn apply() {
    #[cfg(target_os = "linux")]
    {
        linux::relaunch_if_needed();
        linux::disable_compositing_if_needed();
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use std::os::unix::process::CommandExt;
    use std::process::Command;

    pub fn relaunch_if_needed() {
        // Proceso ya relanzado: LD_PRELOAD se queda (la necesitan los procesos
        // de WebKit). A los programas propios se les quita en host_env::clean.
        if std::env::var_os(super::GUARD).is_some() {
            return;
        }

        let env = |k: &str| std::env::var(k).ok();
        let exists = |p: &str| std::path::Path::new(p).is_file();
        let Some(preload) = super::plan(env, exists) else {
            return;
        };

        let prev = std::env::var_os("LD_PRELOAD").unwrap_or_default();
        let mut args = std::env::args_os();
        let mut cmd = Command::new("/proc/self/exe");
        if let Some(arg0) = args.next() {
            cmd.arg0(arg0);
        }
        // exec() conserva el PID: el runtime del AppImage sigue esperando a
        // este mismo proceso y no desmonta la imagen.
        let err = cmd
            .args(args)
            .env("LD_PRELOAD", preload)
            .env(super::GUARD, prev)
            .exec();
        // Si exec falla, seguimos como siempre (puede salir en blanco, pero
        // no peor que antes).
        eprintln!("[wayland_fix] no se pudo relanzar con LD_PRELOAD: {err}");
    }

    pub fn disable_compositing_if_needed() {
        if !super::compositing_plan(|k| std::env::var(k).ok()) {
            return;
        }
        // Seguro: todavía no hay otros hilos (inicio de main).
        std::env::set_var(super::COMPOSITING_VAR, "1");
        super::SET_COMPOSITING.store(true, std::sync::atomic::Ordering::Relaxed);
        eprintln!(
            "[linux] {}=1 (ventana en blanco con GPUs viejas); para usar la GPU: {}=1",
            super::COMPOSITING_VAR,
            super::GPU_OPT_IN
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    const ARCH: &str = "/usr/lib/libwayland-client.so.0";

    fn run(vars: &[(&str, &str)], libs: &[&str]) -> Option<String> {
        let map: HashMap<String, String> =
            vars.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        plan(|k| map.get(k).cloned(), |p| libs.contains(&p))
    }

    const BASE: &[(&str, &str)] = &[("APPIMAGE", "/home/u/AnvilCraft.AppImage"), ("WAYLAND_DISPLAY", "wayland-0")];

    #[test]
    fn appimage_en_wayland_relanza_con_la_lib_del_sistema() {
        assert_eq!(run(BASE, &[ARCH]), Some(ARCH.to_string()));
    }

    #[test]
    fn respeta_un_ld_preload_previo() {
        let mut v = BASE.to_vec();
        v.push(("LD_PRELOAD", "/opt/x.so"));
        assert_eq!(run(&v, &[ARCH]), Some(format!("{ARCH}:/opt/x.so")));
    }

    #[test]
    fn no_relanza_si_ya_esta_precargada() {
        let mut v = BASE.to_vec();
        v.push(("LD_PRELOAD", ARCH));
        assert_eq!(run(&v, &[ARCH]), None);
    }

    #[test]
    fn no_relanza_fuera_de_appimage() {
        assert_eq!(run(&[("WAYLAND_DISPLAY", "wayland-0")], &[ARCH]), None);
        assert_eq!(run(&[("APPIMAGE", ""), ("WAYLAND_DISPLAY", "wayland-0")], &[ARCH]), None);
    }

    #[test]
    fn no_relanza_en_una_sesion_x11() {
        assert_eq!(run(&[("APPIMAGE", "/a.AppImage")], &[ARCH]), None);
        assert_eq!(run(&[("APPIMAGE", "/a.AppImage"), ("XDG_SESSION_TYPE", "x11")], &[ARCH]), None);
    }

    #[test]
    fn relanza_aunque_el_apprun_ponga_gdk_backend_x11() {
        // El AppRun del AppImage exporta GDK_BACKEND=x11 siempre.
        let mut v = BASE.to_vec();
        v.push(("GDK_BACKEND", "x11"));
        assert_eq!(run(&v, &[ARCH]), Some(ARCH.to_string()));
        let v = [("APPIMAGE", "/a.AppImage"), ("XDG_SESSION_TYPE", "wayland"), ("GDK_BACKEND", "x11")];
        assert_eq!(run(&v, &[ARCH]), Some(ARCH.to_string()));
    }

    #[test]
    fn nunca_relanza_dos_veces() {
        let mut v = BASE.to_vec();
        v.push((GUARD, ""));
        assert_eq!(run(&v, &[ARCH]), None);
    }

    #[test]
    fn sin_lib_del_sistema_no_hace_nada() {
        assert_eq!(run(BASE, &[]), None);
    }

    fn env_de(vars: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let map: HashMap<String, String> = vars.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        move |k| map.get(k).cloned()
    }

    #[test]
    fn apaga_la_composicion_por_defecto() {
        assert!(compositing_plan(env_de(&[])));
        assert!(compositing_plan(env_de(&[(GPU_OPT_IN, "0")])));
    }

    #[test]
    fn respeta_lo_que_puso_el_usuario() {
        assert!(!compositing_plan(env_de(&[(COMPOSITING_VAR, "0")])));
        assert!(!compositing_plan(env_de(&[(COMPOSITING_VAR, "1")])));
        assert!(!compositing_plan(env_de(&[(COMPOSITING_VAR, "")])));
        assert!(!compositing_plan(env_de(&[(GPU_OPT_IN, "1")])));
    }

    #[test]
    fn los_hijos_recuperan_el_ld_preload_original() {
        // Sin LD_PRELOAD previo: se les quita.
        let r = child_env_fixes(env_de(&[(GUARD, ""), ("LD_PRELOAD", ARCH)]), false);
        assert_eq!(r, vec![("LD_PRELOAD".to_string(), None), (GUARD.to_string(), None)]);
        // Con uno previo: se les devuelve ese.
        let r = child_env_fixes(env_de(&[(GUARD, "/opt/x.so"), ("LD_PRELOAD", "/usr/lib/libwayland-client.so.0:/opt/x.so")]), false);
        assert_eq!(r, vec![("LD_PRELOAD".to_string(), Some("/opt/x.so".to_string())), (GUARD.to_string(), None)]);
    }

    #[test]
    fn los_hijos_no_heredan_el_ajuste_de_webkit_que_puso_la_app() {
        let r = child_env_fixes(env_de(&[]), true);
        assert_eq!(r, vec![(COMPOSITING_VAR.to_string(), None)]);
        // Si lo puso el usuario, se respeta y se hereda.
        assert!(child_env_fixes(env_de(&[(COMPOSITING_VAR, "1")]), false).is_empty());
    }

    #[test]
    fn sin_relanzar_no_toca_ld_preload_de_los_hijos() {
        assert!(child_env_fixes(env_de(&[("LD_PRELOAD", "/opt/x.so")]), false).is_empty());
    }

    #[test]
    fn encuentra_la_ruta_de_debian_y_fedora() {
        let deb = "/usr/lib/x86_64-linux-gnu/libwayland-client.so.0";
        assert_eq!(run(BASE, &[deb]), Some(deb.to_string()));
        let fed = "/usr/lib64/libwayland-client.so.0";
        assert_eq!(run(BASE, &[fed]), Some(fed.to_string()));
    }
}
