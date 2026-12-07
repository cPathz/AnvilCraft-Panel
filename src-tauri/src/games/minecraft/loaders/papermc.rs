//! Cliente de la API v3 de PaperMC (`fill.papermc.io`), compartido por
//! Paper, Folia, Velocity y Waterfall.
//!
//! La v2 (`api.papermc.io/v2`) se apagó el 2026-07-01 y responde HTTP 410.
//! Diferencias que importan:
//! - `GET /v3/projects/{p}/versions` → lista de versiones (más nueva primero),
//!   cada una con sus `builds`. Las que no tienen builds se descartan.
//! - `GET /v3/projects/{p}/versions/{v}/builds` → lista de builds con
//!   `channel` (STABLE/BETA/ALPHA) y `downloads["server:default"]`, que ya
//!   trae la URL final, el tamaño y el SHA-256.
//!
//! Lo que llega de la API se valida antes de usarlo: el nombre del archivo
//! es un nombre simple (no puede escapar de la carpeta de la instancia), la
//! URL es `https://` de un host de PaperMC y el SHA-256 tiene la forma
//! correcta. El que descarga verifica el hash con `common::verify_sha256`.

use serde_json::Value;

use crate::games::minecraft::loaders::types::DownloadInfo;
use crate::security::is_plain_file_name;

const API: &str = "https://fill.papermc.io/v3/projects";

/// Proyectos de PaperMC que usa el panel.
const PROJECTS: &[&str] = &["paper", "folia", "velocity", "waterfall"];

/// Un build concreto, listo para descargar y verificar.
#[derive(Debug, Clone)]
pub struct PaperBuild {
    pub download: DownloadInfo,
    pub sha256: String,
    pub build: u64,
    pub channel: String,
}

/// Versiones de un proyecto, más nueva primero, solo las que tienen builds.
pub async fn list_versions(project: &str) -> Result<Vec<String>, String> {
    check_project(project)?;
    let json = get_json(&format!("{API}/{project}/versions")).await?;
    parse_versions(&json)
}

/// El build más nuevo del canal STABLE para esa versión. Si la versión
/// todavía no tiene builds estables (recién salida), el más nuevo de
/// cualquier canal, como hacía la v2.
pub async fn latest_build(project: &str, mc_version: &str) -> Result<PaperBuild, String> {
    check_project(project)?;
    if !is_safe_segment(mc_version) {
        return Err(format!("Invalid version: {mc_version:?}"));
    }
    let json = get_json(&format!("{API}/{project}/versions/{mc_version}/builds")).await?;
    pick_build(&json)
}

/// Una versión tal como va en la URL: letras, números, `.`, `-`, `_`, `+`.
/// Evita que un valor con `/`, `..` o `?` cambie la ruta pedida.
pub fn is_safe_segment(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s != "."
        && s != ".."
        && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '+'))
}

fn check_project(project: &str) -> Result<(), String> {
    if PROJECTS.contains(&project) {
        Ok(())
    } else {
        Err(format!("Unknown PaperMC project: {project:?}"))
    }
}

async fn get_json(url: &str) -> Result<Value, String> {
    let client = reqwest::Client::builder()
        .user_agent(concat!("AnvilCraft/", env!("CARGO_PKG_VERSION")))
        .timeout(std::time::Duration::from_secs(30))
        .build()
        .map_err(|e| e.to_string())?;
    let resp = client
        .get(url)
        .header("Accept", "application/json")
        .send()
        .await
        .map_err(|e| format!("PaperMC request failed: {e}"))?;
    let status = resp.status();
    let body = resp
        .text()
        .await
        .map_err(|e| format!("PaperMC response unreadable: {e}"))?;
    let json: Value = serde_json::from_str(&body).map_err(|e| {
        format!("PaperMC returned HTTP {status} and invalid JSON ({e})")
    })?;
    if !status.is_success() {
        // La API explica el error en `message` (p. ej. "version_not_found").
        let msg = json["message"].as_str().unwrap_or("no message");
        return Err(format!("PaperMC returned HTTP {status}: {msg}"));
    }
    Ok(json)
}

/// `{"versions":[{"version":{"id":"26.3",...},"builds":[1,2]}, ...]}`
pub fn parse_versions(json: &Value) -> Result<Vec<String>, String> {
    let list = json["versions"]
        .as_array()
        .ok_or("PaperMC: response has no `versions` list")?;
    Ok(list
        .iter()
        .filter(|v| v["builds"].as_array().is_some_and(|b| !b.is_empty()))
        .filter_map(|v| v["version"]["id"].as_str())
        .filter(|id| is_safe_segment(id))
        .map(str::to_string)
        .collect())
}

/// Elige el build de una lista `[{"id":257,"channel":"STABLE","downloads":{...}}, ...]`.
pub fn pick_build(json: &Value) -> Result<PaperBuild, String> {
    let builds = json.as_array().ok_or("PaperMC: builds response is not a list")?;
    let newest = |stable_only: bool| {
        builds
            .iter()
            .filter(|b| !stable_only || b["channel"] == "STABLE")
            .filter(|b| b["id"].as_u64().is_some())
            .max_by_key(|b| b["id"].as_u64())
    };
    let build = newest(true)
        .or_else(|| newest(false))
        .ok_or("PaperMC: no builds for this version")?;

    let dl = &build["downloads"]["server:default"];
    let name = dl["name"].as_str().ok_or("PaperMC: build has no file name")?;
    let url = dl["url"].as_str().ok_or("PaperMC: build has no download URL")?;
    let sha256 = dl["checksums"]["sha256"]
        .as_str()
        .ok_or("PaperMC: build has no SHA-256")?
        .to_ascii_lowercase();

    if !is_plain_file_name(name) || !name.ends_with(".jar") {
        return Err(format!("PaperMC: unsafe file name {name:?}"));
    }
    if !is_papermc_https(url) {
        return Err(format!("PaperMC: unexpected download URL {url:?}"));
    }
    if sha256.len() != 64 || !sha256.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err("PaperMC: malformed SHA-256".to_string());
    }

    Ok(PaperBuild {
        download: DownloadInfo {
            url: url.to_string(),
            filename: name.to_string(),
            size: dl["size"].as_u64(),
        },
        sha256,
        build: build["id"].as_u64().unwrap_or_default(),
        channel: build["channel"].as_str().unwrap_or("?").to_string(),
    })
}

/// `https://<algo>.papermc.io/...` o `https://papermc.io/...`, sin usuario
/// ni puerto raro.
fn is_papermc_https(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else { return false };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    !host.contains(['@', ':']) && (host == "papermc.io" || host.ends_with(".papermc.io"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const SHA: &str = "64a5bd44910cb982b2648e9a35036cc95a6de4d561e15812aecf5411f84f7b01";

    fn build(id: u64, channel: &str, name: &str, url: &str, sha: &str) -> Value {
        json!({
            "id": id, "channel": channel,
            "downloads": {"server:default": {
                "name": name, "url": url, "size": 55305512,
                "checksums": {"sha256": sha}
            }}
        })
    }

    fn ok(id: u64, channel: &str) -> Value {
        let name = format!("paper-26.3-{id}.jar");
        let url = format!("https://fill-data.papermc.io/v1/objects/{SHA}/{name}");
        build(id, channel, &name, &url, SHA)
    }

    #[test]
    fn elige_el_estable_mas_nuevo_aunque_haya_alpha_mas_nuevo() {
        let b = pick_build(&json!([ok(3, "ALPHA"), ok(257, "STABLE"), ok(256, "STABLE"), ok(300, "BETA")])).unwrap();
        assert_eq!(b.build, 257);
        assert_eq!(b.channel, "STABLE");
        assert_eq!(b.download.filename, "paper-26.3-257.jar");
        assert_eq!(b.download.size, Some(55305512));
        assert_eq!(b.sha256, SHA);
    }

    #[test]
    fn sin_estables_usa_el_mas_nuevo_de_cualquier_canal() {
        let b = pick_build(&json!([ok(48, "BETA"), ok(50, "BETA"), ok(49, "ALPHA")])).unwrap();
        assert_eq!(b.build, 50);
    }

    #[test]
    fn lista_vacia_o_respuesta_de_error_da_error() {
        assert!(pick_build(&json!([])).is_err());
        assert!(pick_build(&json!({"ok": false, "error": "sunset"})).is_err());
    }

    #[test]
    fn rechaza_nombres_que_escapan_de_la_instancia() {
        let url = format!("https://fill-data.papermc.io/v1/objects/{SHA}/x.jar");
        for name in ["../evil.jar", "..\\evil.jar", "C:evil.jar", "sub/evil.jar", "evil.exe", ""] {
            let err = pick_build(&json!([build(1, "STABLE", name, &url, SHA)])).unwrap_err();
            assert!(err.contains("unsafe file name"), "{name:?} -> {err}");
        }
    }

    #[test]
    fn rechaza_urls_que_no_son_de_papermc_por_https() {
        for url in [
            "http://fill-data.papermc.io/x.jar",
            "https://evil.com/x.jar",
            "https://papermc.io.evil.com/x.jar",
            "https://evilpapermc.io/x.jar",
            "https://user@evil.com@fill-data.papermc.io/x.jar",
            "https://fill-data.papermc.io:8443/x.jar",
            "file:///C:/x.jar",
        ] {
            let err = pick_build(&json!([build(1, "STABLE", "a.jar", url, SHA)])).unwrap_err();
            assert!(err.contains("unexpected download URL"), "{url:?} -> {err}");
        }
    }

    #[test]
    fn rechaza_sha256_mal_formado() {
        let url = "https://fill-data.papermc.io/a.jar";
        for sha in ["", "abc", &"g".repeat(64), &"a".repeat(63)] {
            let err = pick_build(&json!([build(1, "STABLE", "a.jar", url, sha)])).unwrap_err();
            assert!(err.contains("SHA-256"), "{sha:?} -> {err}");
        }
    }

    #[test]
    fn versiones_en_orden_y_sin_las_que_no_tienen_builds() {
        let j = json!({"versions": [
            {"version": {"id": "26.3"}, "builds": [256, 257]},
            {"version": {"id": "26.3-rc-3"}, "builds": []},
            {"version": {"id": "../x"}, "builds": [1]},
            {"version": {"id": "1.21.11"}, "builds": [1]}
        ]});
        assert_eq!(parse_versions(&j).unwrap(), ["26.3", "1.21.11"]);
    }

    #[test]
    fn segmentos_de_version_seguros() {
        for ok in ["26.3", "1.21.11", "4.3.2-SNAPSHOT", "1.20.1+build"] {
            assert!(is_safe_segment(ok), "{ok}");
        }
        for bad in ["", ".", "..", "../26.3", "26.3/builds", "26.3?x=1", "26 3", "26.3#", "a\\b"] {
            assert!(!is_safe_segment(bad), "{bad:?}");
        }
    }

    #[tokio::test]
    async fn proyecto_o_version_invalidos_no_llegan_a_la_red() {
        assert!(latest_build("purpur", "26.3").await.unwrap_err().contains("Unknown PaperMC project"));
        assert!(latest_build("paper", "../../x").await.unwrap_err().contains("Invalid version"));
        assert!(list_versions("../paper").await.unwrap_err().contains("Unknown PaperMC project"));
    }
}
