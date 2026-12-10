//! Entorno limpio para los programas que lanza la app desde un AppImage.
//!
//! El AppRun del AppImage antepone sus carpetas internas (`$APPDIR/...`) a
//! `LD_LIBRARY_PATH`, `PATH`, `XDG_DATA_DIRS`, y pone `GTK_PATH`,
//! `GIO_MODULE_DIR`, etc. Todo proceso hijo hereda eso: Java, playit o el
//! explorador de archivos (`xdg-open`) terminan cargando las bibliotecas de
//! Ubuntu 22.04 que trae el AppImage en vez de las del sistema, y pueden
//! fallar o no abrir.
//!
//! `clean` quita de cada variable las rutas que apuntan dentro de `$APPDIR`.
//! Además (en todo Linux) les devuelve el `LD_PRELOAD` original y no les pasa
//! el ajuste de WebKit que pone la app al arrancar (ver `wayland_fix`).
//! En Windows no cambia nada.

use std::process::Command;

/// Cambios a aplicar: `(variable, Some(valor nuevo))` o `(variable, None)`
/// para quitarla. Solo toca variables que tengan alguna ruta dentro de `appdir`.
pub fn plan(vars: impl IntoIterator<Item = (String, String)>, appdir: &str) -> Vec<(String, Option<String>)> {
    let appdir = appdir.trim_end_matches('/');
    // Una raíz vacía o "/" lo borraría todo: no hacer nada.
    if appdir.is_empty() {
        return Vec::new();
    }
    let inside = |p: &str| p == appdir || p.starts_with(&format!("{appdir}/"));
    let mut out = Vec::new();
    for (key, value) in vars {
        let parts: Vec<&str> = value.split(':').collect();
        if !parts.iter().any(|p| inside(p)) {
            continue;
        }
        let kept: Vec<&str> = parts.into_iter().filter(|p| !inside(p) && !p.is_empty()).collect();
        if kept.is_empty() {
            out.push((key, None));
        } else {
            out.push((key, Some(kept.join(":"))));
        }
    }
    out.sort();
    out
}

/// Limpia el entorno de `cmd` si la app corre como AppImage.
pub fn clean(cmd: &mut Command) -> &mut Command {
    if !cfg!(target_os = "linux") {
        return cmd;
    }
    let env = |k: &str| std::env::var(k).ok();
    for (key, value) in crate::wayland_fix::child_env_fixes(env, crate::wayland_fix::we_set_compositing()) {
        match value {
            Some(v) => cmd.env(key, v),
            None => cmd.env_remove(key),
        };
    }
    let Some(appdir) = std::env::var("APPDIR").ok().filter(|_| std::env::var_os("APPIMAGE").is_some()) else {
        return cmd;
    };
    let vars = std::env::vars_os().filter_map(|(k, v)| Some((k.into_string().ok()?, v.into_string().ok()?)));
    for (key, value) in plan(vars, &appdir) {
        match value {
            Some(v) => cmd.env(key, v),
            None => cmd.env_remove(key),
        };
    }
    cmd
}

#[cfg(test)]
mod tests {
    use super::*;

    const APPDIR: &str = "/tmp/.mount_AnvilCabc123";

    fn run(vars: &[(&str, &str)], appdir: &str) -> Vec<(String, Option<String>)> {
        plan(vars.iter().map(|(k, v)| (k.to_string(), v.to_string())), appdir)
    }

    #[test]
    fn quita_las_rutas_del_appimage_y_deja_las_del_sistema() {
        let r = run(
            &[
                ("LD_LIBRARY_PATH", "/tmp/.mount_AnvilCabc123/usr/lib:/tmp/.mount_AnvilCabc123/usr/lib/x86_64-linux-gnu"),
                ("PATH", "/tmp/.mount_AnvilCabc123/usr/bin:/usr/local/bin:/usr/bin"),
                ("XDG_DATA_DIRS", "/tmp/.mount_AnvilCabc123/usr/share:/usr/local/share:/usr/share"),
                ("GTK_PATH", "/tmp/.mount_AnvilCabc123/usr/lib/gtk-3.0"),
                ("APPDIR", APPDIR),
            ],
            APPDIR,
        );
        assert_eq!(
            r,
            vec![
                ("APPDIR".into(), None),
                ("GTK_PATH".into(), None),
                ("LD_LIBRARY_PATH".into(), None),
                ("PATH".into(), Some("/usr/local/bin:/usr/bin".into())),
                ("XDG_DATA_DIRS".into(), Some("/usr/local/share:/usr/share".into())),
            ]
        );
    }

    #[test]
    fn no_toca_variables_ajenas() {
        let r = run(
            &[
                ("DISPLAY", ":0"),
                ("HOME", "/home/u"),
                ("APPIMAGE", "/home/u/AnvilCraft.AppImage"),
                ("JAVA_HOME", "/usr/lib/jvm/default"),
                ("WAYLAND_DISPLAY", "wayland-0"),
            ],
            APPDIR,
        );
        assert!(r.is_empty(), "{r:?}");
    }

    #[test]
    fn no_confunde_carpetas_con_el_mismo_prefijo() {
        let r = run(&[("PATH", "/tmp/.mount_AnvilCabc123x/bin:/usr/bin")], APPDIR);
        assert!(r.is_empty());
    }

    #[test]
    fn appdir_vacio_o_raiz_no_borra_nada() {
        assert!(run(&[("PATH", "/usr/bin")], "").is_empty());
        assert!(run(&[("PATH", "/usr/bin")], "/").is_empty());
    }

    #[test]
    fn acepta_appdir_con_barra_final() {
        let r = run(&[("PATH", "/tmp/.mount_AnvilCabc123/usr/bin:/usr/bin")], "/tmp/.mount_AnvilCabc123/");
        assert_eq!(r, vec![("PATH".into(), Some("/usr/bin".into()))]);
    }
}
