use crate::download::{
    download_verified, install_dir_atomically, parse_sha256, unique_suffix, Expected, Limits,
};
use crate::models::InstanceInstallProgress;
use serde::Deserialize;
use std::fs;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter, Manager};

const ZULU_TARGET_VERSIONS: &[u8] = &[12, 13, 14];

#[derive(Deserialize, Debug, Clone, serde::Serialize)]
pub struct JavaRuntimeInfo {
    pub version: u8,
    pub is_downloaded: bool,
    pub path: Option<String>,
}

#[tauri::command]
pub async fn get_available_java_versions(app: AppHandle) -> Result<Vec<JavaRuntimeInfo>, String> {
    let app_data = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let runtimes_dir = app_data.join("runtimes").join("java");

    let versions = vec![8, 11, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26];
    let mut info = Vec::new();

    for v in versions {
        let v_dir = runtimes_dir.join(v.to_string());
        let mut is_downloaded = false;
        let mut java_path = None;

        if v_dir.exists() {
            // Find java.exe recursively in bin folders
            if let Some(path) = find_java_executable(&v_dir) {
                is_downloaded = true;
                java_path = Some(path.to_string_lossy().to_string());
            }
        }

        info.push(JavaRuntimeInfo {
            version: v,
            is_downloaded,
            path: java_path,
        });
    }

    Ok(info)
}

fn find_java_executable(dir: &Path) -> Option<PathBuf> {
    // Check common locations like bin/java.exe or just java.exe
    let exe_name = if cfg!(windows) { "java.exe" } else { "java" };

    // 1. Direct check in dir/bin
    let bin_path = dir.join("bin").join(exe_name);
    if bin_path.exists() {
        return Some(bin_path);
    }

    // 2. Recursive check (Adobeium ZIPs often have a nested folder like jdk8u412-b08-jre/)
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            if entry.path().is_dir() {
                if let Some(found) = find_java_executable(&entry.path()) {
                    return Some(found);
                }
            }
        }
    }

    None
}

// ── descargas verificadas ───────────────────────────────────────────
//
// Cada Java que baja el panel se verifica con el SHA-256 y el tamaño que
// publica su proveedor (Adoptium: `package.checksum`/`size` de su API
// `assets`; Azul: `sha256_hash`/`size` del detalle del paquete). Si no
// coincide, se borra y no se usa. El zip se extrae con las defensas de
// `crate::download` (sin rutas fuera, sin enlaces, con límites) en una
// carpeta temporal que solo reemplaza a la instalación si trae `java.exe`.
//
// El hash viene de la API del proveedor por HTTPS y el zip de otro host
// (GitHub / CDN de Azul): protege de descargas cortadas o corruptas y de un
// archivo alterado en el host de descarga; no de una API comprometida.

/// Hosts de los que se aceptan los zips (además, siempre HTTPS).
const ADOPTIUM_HOSTS: &[&str] = &["github.com"];

/// Formato del paquete de Java: Adoptium y Azul publican `.zip` para
/// Windows y `.tar.gz` para Linux y macOS.
const ARCHIVE_EXT: &str = if cfg!(windows) { ".zip" } else { ".tar.gz" };
const ZULU_HOSTS: &[&str] = &["cdn.azul.com"];

/// Azul publica el tamaño redondeado a la centena (visto 2026-11-22: 43015720
/// real, 43015700 en la API); Adoptium, exacto. El SHA-256 es exacto en los dos.
const ADOPTIUM_SIZE_TOLERANCE: u64 = 0;
const ZULU_SIZE_TOLERANCE: u64 = 4096;

/// Un JRE pesa ~40-60 MB y el JDK 16 ~190 MB: más de esto es sospechoso.
const MAX_DOWNLOAD: u64 = 500 * 1024 * 1024;

/// Límites al extraer (un JRE trae unos cientos de archivos y ~150 MB; el
/// JDK 16, ~1000 archivos y ~350 MB).
const JAVA_LIMITS: Limits = Limits {
    max_entries: 20_000,
    max_unpacked: 1024 * 1024 * 1024,
};

#[derive(Deserialize, Debug)]
struct AdoptiumAsset {
    binary: AdoptiumBinary,
}

#[derive(Deserialize, Debug)]
struct AdoptiumRelease {
    binaries: Vec<AdoptiumBinary>,
}

#[derive(Deserialize, Debug)]
struct AdoptiumBinary {
    image_type: String,
    os: String,
    architecture: String,
    jvm_impl: String,
    package: Option<AdoptiumPackage>,
}

#[derive(Deserialize, Debug)]
struct AdoptiumPackage {
    link: String,
    name: String,
    size: u64,
    checksum: Option<String>,
}

fn target_os_arch(mac_name: &str) -> (&'static str, &'static str) {
    let os = if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "macos") {
        if mac_name == "mac" { "mac" } else { "macos" }
    } else {
        "linux"
    };
    let arch = if cfg!(target_arch = "x86_64") { "x64" } else { "aarch64" };
    (os, arch)
}

/// Qué pedirle a Adoptium: (URL de la API, tipo de imagen). Java 16 no
/// tiene JRE en Temurin: se usa el JDK 16.0.2+7.
fn adoptium_query(version: u8, os: &str, arch: &str) -> (String, &'static str) {
    if version == 16 {
        (
            format!("https://api.adoptium.net/v3/assets/release_name/eclipse/jdk-16.0.2%2B7?architecture={arch}&image_type=jdk&os={os}&jvm_impl=hotspot"),
            "jdk",
        )
    } else {
        (
            format!("https://api.adoptium.net/v3/assets/latest/{version}/hotspot?architecture={arch}&image_type=jre&os={os}&vendor=eclipse"),
            "jre",
        )
    }
}

/// Lo esperado de una descarga, validado: HTTPS, host permitido, tamaño
/// razonable y SHA-256 bien formado.
fn checked_expected(url: &str, size: u64, size_tolerance: u64, sha256: &str, hosts: &[&str]) -> Result<Expected, String> {
    let parsed = reqwest::Url::parse(url).map_err(|_| format!("Invalid download URL: {url}"))?;
    if parsed.scheme() != "https" || !parsed.host_str().is_some_and(|h| hosts.contains(&h)) {
        return Err(format!("Download URL not allowed: {url}"));
    }
    if size == 0 || size > MAX_DOWNLOAD {
        return Err(format!("Unexpected download size: {size}"));
    }
    Ok(Expected {
        url: url.to_string(),
        size,
        size_tolerance,
        sha256: parse_sha256(sha256)?,
    })
}

/// Elige el zip correcto de la respuesta de Adoptium (lista de `assets` o
/// un `release`) y devuelve lo esperado. Sin checksum, no hay descarga.
fn adoptium_expected(body: &str, image_type: &str, os: &str, arch: &str, ext: &str) -> Result<Expected, String> {
    let binaries: Vec<AdoptiumBinary> = match serde_json::from_str::<Vec<AdoptiumAsset>>(body) {
        Ok(list) => list.into_iter().map(|a| a.binary).collect(),
        Err(_) => serde_json::from_str::<AdoptiumRelease>(body)
            .map_err(|e| format!("Failed to parse Adoptium response: {e}"))?
            .binaries,
    };
    let pkg = binaries
        .into_iter()
        .filter(|b| b.image_type == image_type && b.os == os && b.architecture == arch && b.jvm_impl == "hotspot")
        .filter_map(|b| b.package)
        .find(|p| p.name.ends_with(ext) && p.link.ends_with(&p.name))
        .ok_or("Adoptium has no matching Java package")?;
    let checksum = pkg.checksum.as_deref().ok_or("Adoptium did not publish a checksum: not downloaded")?;
    checked_expected(&pkg.link, pkg.size, ADOPTIUM_SIZE_TOLERANCE, checksum, ADOPTIUM_HOSTS)
}

/// Descarga `expected` (verificada) y la deja instalada en
/// `<runtimes>/java/<dir_name>`. Temporales en `<runtimes>/.tmp-java/`
/// (fuera de `runtimes/java/`, donde se buscan los `java.exe`), que se
/// borran pase lo que pase. Sin Tauri: se prueba con un servidor local.
async fn fetch_and_install(
    client: &reqwest::Client,
    expected: &Expected,
    runtimes: &Path,
    dir_name: &str,
    on_progress: &mut (dyn FnMut(u64, u64) + Send),
    on_extract: &mut (dyn FnMut() + Send),
) -> Result<PathBuf, String> {
    let version_dir = runtimes.join("java").join(dir_name);
    let work = runtimes.join(".tmp-java");
    let ext = if expected.url.ends_with(".tar.gz") { "tar.gz" } else { "zip" };
    let zip_path = work.join(format!("{dir_name}-{}.{ext}", unique_suffix()));
    let installed = async {
        download_verified(client, expected, &zip_path, on_progress).await?;
        on_extract();
        let (zip2, work2, dir2) = (zip_path.clone(), work.clone(), version_dir.clone());
        tokio::task::spawn_blocking(move || {
            install_dir_atomically(&zip2, &work2, &dir2, JAVA_LIMITS, |p| find_java_executable(p).is_some())
        })
        .await
        .map_err(|e| e.to_string())?
    }
    .await;
    let _ = fs::remove_file(&zip_path);
    let _ = fs::remove_dir(&work); // solo si quedó vacía
    installed?;
    find_java_executable(&version_dir).ok_or_else(|| "Java executable not found after extraction".to_string())
}

/// `fetch_and_install` con la barra de progreso de la app.
async fn install_verified_runtime(
    app: &AppHandle,
    id: &str,
    label: &str,
    expected: Expected,
    dir_name: &str,
) -> Result<String, String> {
    let runtimes = app.path().app_data_dir().map_err(|e| e.to_string())?.join("runtimes");
    let emit = |step: String, progress: u64, downloaded: u64| {
        let _ = app.emit(
            "install-progress",
            InstanceInstallProgress {
                id: id.to_string(),
                step,
                progress,
                total_size: Some(expected.size),
                downloaded,
            },
        );
    };
    emit(format!("Downloading {label}..."), 0, 0);
    let mut on_progress = |got: u64, total: u64| {
        emit(format!("Downloading {label}..."), (got * 100 / total.max(1)).min(100), got);
    };
    let mut on_extract = || emit(format!("Extracting {label} (verified)..."), 100, expected.size);
    let client = reqwest::Client::new();
    let path = fetch_and_install(&client, &expected, &runtimes, dir_name, &mut on_progress, &mut on_extract).await?;
    emit("Done".into(), 100, expected.size);
    Ok(path.to_string_lossy().to_string())
}

#[tauri::command]
pub async fn download_java_runtime(app: AppHandle, version: u8) -> Result<String, String> {
    let expected = adoptium_resolve(&reqwest::Client::new(), version).await?;
    install_verified_runtime(
        &app,
        &format!("java-download-{version}"),
        &format!("Java {version}"),
        expected,
        &version.to_string(),
    )
    .await
}

/// Pregunta a Adoptium qué zip bajar para `version`, con su SHA-256.
async fn adoptium_resolve(client: &reqwest::Client, version: u8) -> Result<Expected, String> {
    let (os, arch) = target_os_arch("mac");
    let (api_url, image_type) = adoptium_query(version, os, arch);
    let response = client
        .get(&api_url)
        .send()
        .await
        .map_err(|e| format!("Adoptium API request failed: {e}"))?;
    if !response.status().is_success() {
        return Err(format!("Adoptium API returned error: {}", response.status()));
    }
    let body = response.text().await.map_err(|e| e.to_string())?;
    adoptium_expected(&body, image_type, os, arch, ARCHIVE_EXT)
}

#[derive(Deserialize, Debug, Clone, serde::Serialize)]
pub struct ZuluRuntimeInfo {
    pub version: u8,
    pub is_downloaded: bool,
    pub path: Option<String>,
}

#[derive(Deserialize, Debug)]
struct ZuluPackage {
    download_url: String,
    name: String,
    package_uuid: String,
}

/// Detalle de un paquete de Azul (`/metadata/v1/zulu/packages/<uuid>`).
#[derive(Deserialize, Debug, Clone)]
struct ZuluPackageDetail {
    download_url: String,
    name: String,
    sha256_hash: Option<String>,
    size: Option<u64>,
}

#[tauri::command]
pub async fn get_available_zulu_versions(app: AppHandle) -> Result<Vec<ZuluRuntimeInfo>, String> {
    let app_data = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let runtimes_dir = app_data.join("runtimes").join("java");

    let mut info = Vec::new();

    for &v in ZULU_TARGET_VERSIONS {
        let v_dir = runtimes_dir.join(format!("zulu-{}", v));
        let mut is_downloaded = false;
        let mut java_path = None;

        if v_dir.exists() {
            if let Some(path) = find_java_executable(&v_dir) {
                is_downloaded = true;
                java_path = Some(path.to_string_lossy().to_string());
            }
        }

        info.push(ZuluRuntimeInfo {
            version: v,
            is_downloaded,
            path: java_path,
        });
    }

    Ok(info)
}

/// Elige el paquete de la lista de Azul: el más nuevo sin JavaFX (pesa de
/// más); si solo hay con JavaFX, el primero.
fn zulu_pick(packages: &[ZuluPackage]) -> Option<&ZuluPackage> {
    packages
        .iter()
        .find(|p| !p.name.contains("-fx-"))
        .or_else(|| packages.first())
}

/// URL del detalle de un paquete (trae `sha256_hash` y `size`). El id va
/// en la URL: solo se aceptan hex y guiones.
fn zulu_detail_url(package_uuid: &str) -> Result<String, String> {
    if package_uuid.is_empty()
        || package_uuid.len() > 64
        || !package_uuid.chars().all(|c| c.is_ascii_hexdigit() || c == '-')
    {
        return Err("Invalid Zulu package id".into());
    }
    Ok(format!("https://api.azul.com/metadata/v1/zulu/packages/{package_uuid}"))
}

/// Lo esperado del paquete elegido, según su detalle. El detalle tiene que
/// ser del mismo paquete (mismo nombre y URL) y traer hash y tamaño.
fn zulu_expected(chosen: &ZuluPackage, detail: &ZuluPackageDetail, ext: &str) -> Result<Expected, String> {
    if detail.name != chosen.name || detail.download_url != chosen.download_url {
        return Err("Zulu package details do not match the chosen package".into());
    }
    if !detail.name.ends_with(ext) || !detail.download_url.ends_with(&detail.name) {
        return Err(format!("Zulu package is not a {ext} file"));
    }
    let sha = detail.sha256_hash.as_deref().ok_or("Azul did not publish a checksum: not downloaded")?;
    let size = detail.size.ok_or("Azul did not publish the size: not downloaded")?;
    checked_expected(&detail.download_url, size, ZULU_SIZE_TOLERANCE, sha, ZULU_HOSTS)
}

#[tauri::command]
pub async fn download_zulu_runtime(app: AppHandle, version: u8) -> Result<String, String> {
    if !ZULU_TARGET_VERSIONS.contains(&version) {
        return Err(format!("Zulu version {} is not available", version));
    }
    let expected = zulu_resolve(&reqwest::Client::new(), version).await?;
    install_verified_runtime(
        &app,
        &format!("zulu-download-{version}"),
        &format!("Zulu Java {version}"),
        expected,
        &format!("zulu-{version}"),
    )
    .await
}

/// Pregunta a Azul qué zip bajar para `version` y su detalle (SHA-256 y tamaño).
async fn zulu_resolve(client: &reqwest::Client, version: u8) -> Result<Expected, String> {
    let (os, arch) = target_os_arch("macos");
    let api_url = format!(
        "https://api.azul.com/metadata/v1/zulu/packages?java_version={}&os={}&arch={}&archive_type={}&java_package_type=jre&release_status=ga&availability_types=available",
        version, os, arch, ARCHIVE_EXT.trim_start_matches('.')
    );

    let response = client
        .get(&api_url)
        .send()
        .await
        .map_err(|e| format!("Zulu API request failed: {}", e))?;
    if !response.status().is_success() {
        return Err(format!("Zulu API returned error: {}", response.status()));
    }
    let packages: Vec<ZuluPackage> = response
        .json()
        .await
        .map_err(|e| format!("Failed to parse Zulu response: {}", e))?;
    let pkg = zulu_pick(&packages).ok_or_else(|| format!("No Zulu package found for version {}", version))?;

    let response = client
        .get(zulu_detail_url(&pkg.package_uuid)?)
        .send()
        .await
        .map_err(|e| format!("Zulu API request failed: {}", e))?;
    if !response.status().is_success() {
        return Err(format!("Zulu API returned error: {}", response.status()));
    }
    let detail: ZuluPackageDetail = response
        .json()
        .await
        .map_err(|e| format!("Failed to parse Zulu response: {}", e))?;
    zulu_expected(pkg, &detail, ARCHIVE_EXT)
}

/// Find a Java executable to use for running installer JARs (NeoForge/Forge).
/// Searches in this order:
///   1. App's Java runtimes directory: {app_data_dir}/runtimes/java/{ver}/bin/java.exe
///   2. Recursive search inside app's runtimes (for nested folder structures
///      like Adoptium's jdk8u412-b08-jre/bin/java.exe)
///   3. System PATH (java.exe in any PATH directory)
///
/// Returns None if no Java executable can be found anywhere.
pub fn find_any_java_executable(app: &tauri::AppHandle) -> Option<std::path::PathBuf> {
    // 1+2. App's Java installations
    if let Ok(app_data) = app.path().app_data_dir() {
        let java_dir = app_data.join("runtimes").join("java");
        if let Some(found) = find_java_executable(&java_dir) {
            return Some(found);
        }
    }

    // 3. System PATH
    find_java_in_path()
}

fn find_java_in_path() -> Option<std::path::PathBuf> {
    let exe = if cfg!(windows) { "java.exe" } else { "java" };
    let Ok(path_var) = std::env::var("PATH") else {
        return None;
    };
    for dir in std::env::split_paths(&path_var) {
        let candidate = dir.join(exe);
        if candidate.exists() {
            return Some(candidate);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::download::tests::{servidor, sha, sin_restos, tmp, zip_con};

    const SHA_A: &str = "e15ee1e54a5a3b38027a09cedfa87bc3348d7dd3ce50866dd3d9671d7fffc6c1";
    const LINK: &str = "https://github.com/adoptium/temurin21-binaries/releases/download/jdk-21.0.13.1%2B2/OpenJDK21U-jre_x64_windows_hotspot_21.0.13.1_2.zip";
    const NAME: &str = "OpenJDK21U-jre_x64_windows_hotspot_21.0.13.1_2.zip";

    /// Respuesta de `assets/latest` con la forma real (recortada).
    fn assets(image: &str, link: &str, name: &str, size: u64, checksum: Option<&str>) -> String {
        let checksum = checksum.map(|c| format!("\"checksum\":\"{c}\",")).unwrap_or_default();
        format!(
            r#"[{{"binary":{{"architecture":"x64","image_type":"{image}","jvm_impl":"hotspot","os":"windows",
               "installer":{{"link":"https://github.com/x.msi","name":"x.msi","size":1,"checksum":"{SHA_A}"}},
               "package":{{{checksum}"link":"{link}","name":"{name}","size":{size},"download_count":1}}}},
               "release_name":"jdk-21.0.13.1+2"}}]"#
        )
    }

    #[test]
    fn adoptium_toma_el_zip_con_su_checksum() {
        let e = adoptium_expected(&assets("jre", LINK, NAME, 49_108_427, Some(SHA_A)), "jre", "windows", "x64", ".zip").unwrap();
        assert_eq!(e, Expected { url: LINK.into(), size: 49_108_427, sha256: SHA_A.into(), size_tolerance: 0 });
        // Checksum en mayúsculas: se normaliza.
        let e = adoptium_expected(&assets("jre", LINK, NAME, 10, Some(&SHA_A.to_uppercase())), "jre", "windows", "x64", ".zip").unwrap();
        assert_eq!(e.sha256, SHA_A);
    }

    #[test]
    fn adoptium_release_de_java_16() {
        let body = format!(
            r#"{{"release_name":"jdk-16.0.2+7","binaries":[
                {{"architecture":"x64","image_type":"jre","jvm_impl":"hotspot","os":"windows","package":{{"link":"https://github.com/a/jre.zip","name":"jre.zip","size":5,"checksum":"{SHA_A}"}}}},
                {{"architecture":"x64","image_type":"jdk","jvm_impl":"openj9","os":"windows","package":{{"link":"https://github.com/a/j9.zip","name":"j9.zip","size":5,"checksum":"{SHA_A}"}}}},
                {{"architecture":"x64","image_type":"jdk","jvm_impl":"hotspot","os":"windows","package":{{"link":"https://github.com/a/jdk.zip","name":"jdk.zip","size":7,"checksum":"{SHA_A}"}}}}]}}"#
        );
        let e = adoptium_expected(&body, "jdk", "windows", "x64", ".zip").unwrap();
        assert_eq!(e.url, "https://github.com/a/jdk.zip");
        assert_eq!(e.size, 7);
        assert_eq!(adoptium_query(16, "windows", "x64").1, "jdk");
        assert_eq!(adoptium_query(21, "windows", "x64").1, "jre");
    }

    #[test]
    fn adoptium_rechaza_lo_que_no_se_puede_verificar() {
        let casos = [
            // Sin checksum: no se baja.
            (assets("jre", LINK, NAME, 10, None), "checksum"),
            // Checksum mal formado.
            (assets("jre", LINK, NAME, 10, Some("abc")), "SHA-256"),
            // Host que no es GitHub, o sin HTTPS.
            (assets("jre", "https://evil.example/OpenJDK.zip", "OpenJDK.zip", 10, Some(SHA_A)), "not allowed"),
            (assets("jre", "http://github.com/OpenJDK.zip", "OpenJDK.zip", 10, Some(SHA_A)), "not allowed"),
            (assets("jre", "https://github.com.evil.example/OpenJDK.zip", "OpenJDK.zip", 10, Some(SHA_A)), "not allowed"),
            // Tamaño absurdo.
            (assets("jre", LINK, NAME, 0, Some(SHA_A)), "size"),
            (assets("jre", LINK, NAME, MAX_DOWNLOAD + 1, Some(SHA_A)), "size"),
            // No es zip, o el nombre no es el del link, o no es la imagen pedida.
            (assets("jre", "https://github.com/x.msi", "x.msi", 10, Some(SHA_A)), "no matching"),
            (assets("jre", LINK, "otro.zip", 10, Some(SHA_A)), "no matching"),
            (assets("jdk", LINK, NAME, 10, Some(SHA_A)), "no matching"),
            ("[]".to_string(), "no matching"),
            ("no es json".to_string(), "parse"),
        ];
        for (body, motivo) in casos {
            let e = adoptium_expected(&body, "jre", "windows", "x64", ".zip").unwrap_err();
            assert!(e.contains(motivo), "{motivo}: {e}");
        }
    }

    fn zulu(name: &str, url: &str) -> ZuluPackage {
        ZuluPackage { download_url: url.into(), name: name.into(), package_uuid: "24037006-dfd3-4ae4-be80-3fb5010652ac".into() }
    }

    #[test]
    fn zulu_elige_sin_javafx_y_verifica_el_detalle() {
        let fx = zulu("zulu13-ca-fx-jre13-win_x64.zip", "https://cdn.azul.com/zulu/bin/zulu13-ca-fx-jre13-win_x64.zip");
        let jre = zulu("zulu13-ca-jre13-win_x64.zip", "https://cdn.azul.com/zulu/bin/zulu13-ca-jre13-win_x64.zip");
        let lista = vec![zulu(&fx.name, &fx.download_url), zulu(&jre.name, &jre.download_url)];
        assert_eq!(zulu_pick(&lista).unwrap().name, jre.name);
        assert_eq!(zulu_pick(&lista[..1]).unwrap().name, fx.name);
        assert!(zulu_pick(&[]).is_none());

        let detalle = ZuluPackageDetail {
            download_url: jre.download_url.clone(),
            name: jre.name.clone(),
            sha256_hash: Some(SHA_A.into()),
            size: Some(77_244_900),
        };
        let e = zulu_expected(&jre, &detalle, ".zip").unwrap();
        // Azul redondea el tamaño a la centena: hace falta tolerancia.
        assert!(e.size_tolerance >= 100, "{}", e.size_tolerance);
        assert_eq!(e, Expected { url: jre.download_url.clone(), size: 77_244_900, sha256: SHA_A.into(), size_tolerance: ZULU_SIZE_TOLERANCE });

        let malos = [
            (ZuluPackageDetail { sha256_hash: None, ..detalle.clone() }, "checksum"),
            (ZuluPackageDetail { size: None, ..detalle.clone() }, "size"),
            (ZuluPackageDetail { sha256_hash: Some("xyz".into()), ..detalle.clone() }, "SHA-256"),
            (ZuluPackageDetail { name: fx.name.clone(), ..detalle.clone() }, "do not match"),
            (ZuluPackageDetail { download_url: fx.download_url.clone(), ..detalle.clone() }, "do not match"),
        ];
        for (d, motivo) in malos {
            let e = zulu_expected(&jre, &d, ".zip").unwrap_err();
            assert!(e.contains(motivo), "{motivo}: {e}");
        }
        // Host que no es el CDN de Azul (lista y detalle de acuerdo).
        let otro = zulu("z.zip", "https://evil.example/z.zip");
        let d = ZuluPackageDetail { download_url: otro.download_url.clone(), name: otro.name.clone(), ..detalle.clone() };
        assert!(zulu_expected(&otro, &d, ".zip").unwrap_err().contains("not allowed"));
    }

    #[test]
    fn zulu_id_del_paquete_no_inyecta_la_url() {
        assert!(zulu_detail_url("24037006-dfd3-4ae4-be80-3fb5010652ac").unwrap().ends_with("/packages/24037006-dfd3-4ae4-be80-3fb5010652ac"));
        for malo in ["", "../x", "a/b", "abc?x=1", "abc#", "g123", &"a".repeat(65)] {
            assert!(zulu_detail_url(malo).is_err(), "{malo:?}");
        }
    }

    /// Prueba real, con red: pregunta a Adoptium y a Azul, baja, verifica e
    /// instala en una carpeta temporal (el mismo camino que el botón de
    /// Ajustes, sin la barra de progreso) y corre `java -version`.
    ///
    /// `cargo test --lib descarga_real_de_java -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn descarga_real_de_java() {
        let d = tmp("java-real");
        let runtimes = d.join("runtimes");
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let client = reqwest::Client::new();
        for (nombre, dir) in [("Temurin 21", "21"), ("Temurin 16 (JDK)", "16"), ("Zulu 13", "zulu-13")] {
            let e = rt
                .block_on(async {
                    match dir {
                        "21" => adoptium_resolve(&client, 21).await,
                        "16" => adoptium_resolve(&client, 16).await,
                        _ => zulu_resolve(&client, 13).await,
                    }
                })
                .unwrap();
            println!("{nombre}: {} ({} bytes, sha256 {})", e.url, e.size, e.sha256);
            let mut nada = |_: u64, _: u64| {};
            let mut extraer = || {};
            let inicio = std::time::Instant::now();
            let java = rt.block_on(fetch_and_install(&client, &e, &runtimes, dir, &mut nada, &mut extraer)).unwrap();
            let out = std::process::Command::new(&java).arg("-version").output().unwrap();
            let version = String::from_utf8_lossy(&out.stderr);
            println!("  -> {} en {:?}
  {}", java.display(), inicio.elapsed(), version.lines().next().unwrap_or(""));
            assert!(out.status.success());

            // El mismo zip con un hash cambiado: no se instala y lo de antes queda.
            let mut malo = e.clone();
            malo.sha256 = sha(b"no es este");
            let err = rt.block_on(fetch_and_install(&client, &malo, &runtimes, dir, &mut nada, &mut extraer)).unwrap_err();
            println!("  hash cambiado -> {err}");
            assert!(err.contains("failed verification"));
            assert!(java.is_file(), "la instalación buena sigue ahí");
            assert!(!runtimes.join(".tmp-java").exists());
        }
        let _ = fs::remove_dir_all(d);
    }

    /// Descarga e instalación completas contra un servidor HTTP local.
    #[test]
    fn instala_java_verificado_y_no_deja_restos() {
        let d = tmp("java");
        let runtimes = d.join("runtimes");
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let client = reqwest::Client::new();
        let mut nada = |_: u64, _: u64| {};
        let mut extraer = || {};
        let java_exe = if cfg!(windows) { "java.exe" } else { "java" };

        let zip_bueno = d.join("bueno.zip");
        zip_con(&zip_bueno, &[(&format!("jdk-21-jre/bin/{java_exe}"), b"java nuevo"), ("jdk-21-jre/release", b"21")]);
        let bytes = fs::read(&zip_bueno).unwrap();
        let bueno = Expected { url: servidor(bytes.clone(), Some(bytes.len())), size: bytes.len() as u64, sha256: sha(&bytes), size_tolerance: 0 };

        // Instalación vieja que un intento fallido no debe tocar.
        let viejo = runtimes.join("java").join("21").join("bin").join(java_exe);
        fs::create_dir_all(viejo.parent().unwrap()).unwrap();
        fs::write(&viejo, b"java viejo").unwrap();

        // 1. Hash distinto: error, la vieja intacta, sin temporales.
        let malo = Expected { sha256: sha(b"otro"), ..bueno.clone() };
        let e = rt.block_on(fetch_and_install(&client, &malo, &runtimes, "21", &mut nada, &mut extraer)).unwrap_err();
        assert!(e.contains("failed verification"), "{e}");
        assert_eq!(fs::read(&viejo).unwrap(), b"java viejo");
        assert!(!runtimes.join(".tmp-java").exists(), "temporales borrados");

        // 2. Zip verificado pero sin java: error, la vieja intacta.
        zip_con(&d.join("sin.zip"), &[("jdk/README", b"x")]);
        let sin = fs::read(d.join("sin.zip")).unwrap();
        let sin_java = Expected { url: servidor(sin.clone(), Some(sin.len())), size: sin.len() as u64, sha256: sha(&sin), size_tolerance: 0 };
        let e = rt.block_on(fetch_and_install(&client, &sin_java, &runtimes, "21", &mut nada, &mut extraer)).unwrap_err();
        assert!(e.contains("expected layout"), "{e}");
        assert_eq!(fs::read(&viejo).unwrap(), b"java viejo");
        assert!(!runtimes.join(".tmp-java").exists());

        // 3. Zip verificado con una ruta peligrosa: error, nada fuera.
        zip_con(&d.join("slip.zip"), &[(&format!("jdk/bin/{java_exe}"), b"x"), ("../../fuera.txt", b"x")]);
        let slip = fs::read(d.join("slip.zip")).unwrap();
        let con_slip = Expected { url: servidor(slip.clone(), Some(slip.len())), size: slip.len() as u64, sha256: sha(&slip), size_tolerance: 0 };
        assert!(rt.block_on(fetch_and_install(&client, &con_slip, &runtimes, "21", &mut nada, &mut extraer)).is_err());
        assert!(!d.join("fuera.txt").exists() && !runtimes.join("fuera.txt").exists());
        assert_eq!(fs::read(&viejo).unwrap(), b"java viejo");

        // 4. Correcto: reemplaza la vieja y devuelve el java nuevo.
        let mut avisos = 0;
        let mut contar = || avisos += 1;
        let p = rt.block_on(fetch_and_install(&client, &bueno, &runtimes, "21", &mut nada, &mut contar)).unwrap();
        assert_eq!(fs::read(&p).unwrap(), b"java nuevo");
        assert!(p.starts_with(runtimes.join("java").join("21")));
        assert!(!viejo.exists(), "lo viejo se reemplazó entero");
        assert_eq!(avisos, 1);
        assert!(!runtimes.join(".tmp-java").exists());
        assert!(sin_restos(&runtimes.join("java")));
        let _ = fs::remove_dir_all(d);
    }

    /// En Linux/macOS Adoptium solo publica `.tar.gz`: se elige ese y no el
    /// `.zip` (que no existe para Linux). Antes, el filtro de `.zip` hacía
    /// fallar la descarga de Java en Linux sin bajar nada.
    #[test]
    fn adoptium_elige_tar_gz_en_linux() {
        let body = format!(
            r#"[{{"binary":{{"architecture":"x64","image_type":"jre","jvm_impl":"hotspot","os":"linux",
            "package":{{"link":"https://github.com/a/OpenJDK21U-jre_x64_linux.tar.gz","name":"OpenJDK21U-jre_x64_linux.tar.gz","size":50,"checksum":"{SHA_A}"}}}}}}]"#
        );
        let e = adoptium_expected(&body, "jre", "linux", "x64", ".tar.gz").unwrap();
        assert!(e.url.ends_with(".tar.gz"));
        assert!(adoptium_expected(&body, "jre", "linux", "x64", ".zip").unwrap_err().contains("no matching"));
        assert_eq!(ARCHIVE_EXT, if cfg!(windows) { ".zip" } else { ".tar.gz" });
    }
}
