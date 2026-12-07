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
//! En el proceso relanzado se devuelve `LD_PRELOAD` a su valor original para
//! que los procesos hijos (Java, TShock, playit) no la hereden.

/// Variable que marca que ya se relanzó. Su valor es el `LD_PRELOAD` que había
/// antes (vacío si no había), para restaurarlo.
pub const GUARD: &str = "ANVILCRAFT_WAYLAND_FIX";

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

/// Aplica el arreglo. En Linux puede no volver (reemplaza el proceso).
/// En otros sistemas no hace nada.
pub fn apply() {
    #[cfg(target_os = "linux")]
    linux::apply();
}

#[cfg(target_os = "linux")]
mod linux {
    use std::os::unix::process::CommandExt;
    use std::process::Command;

    pub fn apply() {
        // Proceso ya relanzado: devolver LD_PRELOAD a como estaba y seguir.
        if let Some(prev) = std::env::var_os(super::GUARD) {
            if prev.is_empty() {
                std::env::remove_var("LD_PRELOAD");
            } else {
                std::env::set_var("LD_PRELOAD", prev);
            }
            std::env::remove_var(super::GUARD);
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

    #[test]
    fn encuentra_la_ruta_de_debian_y_fedora() {
        let deb = "/usr/lib/x86_64-linux-gnu/libwayland-client.so.0";
        assert_eq!(run(BASE, &[deb]), Some(deb.to_string()));
        let fed = "/usr/lib64/libwayland-client.so.0";
        assert_eq!(run(BASE, &[fed]), Some(fed.to_string()));
    }
}
