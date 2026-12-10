use crate::models::{InstanceInstallProgress, InstanceState};
use chrono::Local;
use futures_util::StreamExt;
use std::fs;
use std::io::Write;
use tauri::Emitter;

/// Stream a URL to a local file, emitting `install-progress` events as bytes
/// land. Used by every loader that needs to fetch a JAR.
pub async fn download_file(
    app: &tauri::AppHandle,
    url: &str,
    path: &std::path::Path,
    id: &str,
    known_size: Option<u64>,
    log_path: Option<&std::path::Path>,
) -> Result<(), String> {
    let client = reqwest::Client::builder()
        .user_agent("AnvilCraft/1.0")
        .timeout(std::time::Duration::from_secs(300))
        .build()
        .map_err(|e| e.to_string())?;

    println!("[DEBUG] Downloading: {}", url);
    let mut log_file = log_path.and_then(|p| {
        fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(p)
            .ok()
    });

    if let Some(ref mut f) = log_file {
        let _ = writeln!(
            f,
            "[{}] Starting download: {}",
            Local::now().format("%H:%M:%S"),
            url
        );
    }

    let _ = app.emit(
        "install-progress",
        InstanceInstallProgress {
            id: id.to_string(),
            step: format!("Connecting: {}", url),
            progress: 0,
            total_size: known_size,
            downloaded: 0,
        },
    );

    let response = client
        .get(url)
        .send()
        .await
        .map_err(|e| e.to_string())?
        .error_for_status()
        .map_err(|e| e.to_string())?;

    // Intermediate event: the TCP/TLS handshake is done and the server
    // accepted the request. Without this, a slow first chunk would leave
    // the UI stuck on "Connecting: …" with no feedback.
    let total_size = response.content_length().or(known_size).filter(|&s| s > 0);
    let _ = app.emit(
        "install-progress",
        InstanceInstallProgress {
            id: id.to_string(),
            step: format!("Connected. Streaming {} bytes…", total_size.unwrap_or(0)),
            progress: 0,
            total_size,
            downloaded: 0,
        },
    );
    if let Some(ref mut f) = log_file {
        let _ = writeln!(
            f,
            "[{}] HTTP {} — {} bytes expected",
            Local::now().format("%H:%M:%S"),
            response.status(),
            total_size.unwrap_or(0)
        );
    }

    let mut file = fs::File::create(path).map_err(|e| e.to_string())?;
    let mut downloaded: u64 = 0;
    let mut stream = response.bytes_stream();
    eprintln!("[download_file] Stream created, beginning to poll for chunks…");

    let mut last_emit = std::time::Instant::now();
    let mut last_progress = 0;
    let mut last_logged_mb = 0;
    let mut chunks_received: u64 = 0;

    // Read timeout: if no chunk arrives in 45s, abort with a clear error
    // instead of letting the body stream hang forever.
    let read_timeout = std::time::Duration::from_secs(45);

    loop {
        let item = match tokio::time::timeout(read_timeout, stream.next()).await {
            Ok(Some(item)) => item,
            Ok(None) => break, // stream ended cleanly
            Err(_) => {
                return Err(format!(
                    "Read timeout: no chunk received in {}s (downloaded {} bytes)",
                    read_timeout.as_secs(),
                    downloaded
                ));
            }
        };
        let chunk = item.map_err(|e| format!("Stream error: {}", e))?;
        file.write_all(&chunk).map_err(|e| e.to_string())?;
        downloaded += chunk.len() as u64;
        chunks_received += 1;
        if chunks_received == 1 || chunks_received % 50 == 0 {
            eprintln!("[download_file] Chunk #{}: {} bytes (total {})", chunks_received, chunk.len(), downloaded);
        }

        let current_mb = downloaded / (1024 * 1024);
        let mut progress = 0;
        let mut is_finished = false;

        if let Some(size) = total_size {
            progress = (downloaded as f64 / size as f64 * 100.0) as u64;
            is_finished = downloaded == size;
        }

        if current_mb > last_logged_mb || is_finished {
            last_logged_mb = current_mb;
            if let Some(ref mut f) = log_file {
                let _ = writeln!(
                    f,
                    "[{}] Progress: {}% ({} bytes)",
                    Local::now().format("%H:%M:%S"),
                    progress,
                    downloaded
                );
            }
        }

        if progress > last_progress || last_emit.elapsed().as_millis() > 50 || is_finished {
            last_progress = progress;
            last_emit = std::time::Instant::now();

            let _ = app.emit(
                "install-progress",
                InstanceInstallProgress {
                    id: id.to_string(),
                    step: format!("Downloading..."),
                    progress,
                    total_size,
                    downloaded,
                },
            );
        }
    }

    if let Some(ref mut f) = log_file {
        let _ = writeln!(
            f,
            "[{}] Download finished.",
            Local::now().format("%H:%M:%S")
        );
    }

    let _ = app.emit(
        "install-progress",
        InstanceInstallProgress {
            id: id.to_string(),
            step: "Finalizing download...".into(),
            progress: 100,
            total_size: total_size,
            downloaded,
        },
    );

    Ok(())
}

/// Comprueba que el archivo descargado tenga el SHA-256 publicado. Si no
/// coincide, **borra el archivo** (no debe quedar un jar alterado o
/// incompleto que después se ejecute) y devuelve error.
pub fn verify_sha256(path: &std::path::Path, expected: &str) -> Result<(), String> {
    use sha2::{Digest, Sha256};
    use std::io::Read;

    let mut file = fs::File::open(path).map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    drop(file);
    let actual: String = hasher.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if actual.eq_ignore_ascii_case(expected.trim()) {
        Ok(())
    } else {
        let _ = fs::remove_file(path);
        Err(format!(
            "SHA-256 mismatch for {}: expected {}, got {}. The file was deleted.",
            path.file_name().unwrap_or_default().to_string_lossy(),
            expected.trim(),
            actual
        ))
    }
}

/// Mark the install as finished (success or failure) by flipping the
/// instance state from `Installing` to `Stopped` and emitting the
/// `instance-update` event so `+layout.svelte`'s listener re-fetches
/// the instance list and the `InstanceDetail`'s $derived clears the
/// "Installing..." spinner. The state flip is idempotent: calling this
/// multiple times for the same instance is safe.
///
/// **Order matters**: when called from a loader's success path, invoke
/// it *immediately before* the final `install-progress` emit with
/// `step: "Done"`. That way the modal's 100% and the state flip
/// happen in the same instant, leaving no gap where the UI shows
/// "Done" but the button still reads "Installing...".
pub fn finalize_install(app: &tauri::AppHandle, id: &str, target_dir: &std::path::Path) {
    use crate::runtime::store;
    use tauri::Emitter;

    // `target_dir` is the per-instance folder; its parent is the
    // `instances/` dir that `store::set_state` needs to scan.
    if let Some(instances_dir) = target_dir.parent() {
        let _ = store::set_state(instances_dir, id, InstanceState::Stopped);
    }
    let _ = app.emit("instance-update", ());
}

#[cfg(test)]
mod tests {
    use super::verify_sha256;
    use std::fs;

    // SHA-256 de "hola" (sin salto de línea).
    const HOLA: &str = "b221d9dbb083a7f33428d7c2a3c3198ae925614d70210e28716ccaa7cd4ddb79";

    fn archivo(nombre: &str) -> std::path::PathBuf {
        let p = std::env::temp_dir().join(format!("anvilcraft-sha-{nombre}-{}", std::process::id()));
        fs::write(&p, b"hola").unwrap();
        p
    }

    #[test]
    fn hash_correcto_deja_el_archivo() {
        let p = archivo("ok");
        verify_sha256(&p, HOLA).unwrap();
        verify_sha256(&p, &HOLA.to_uppercase()).unwrap();
        assert!(p.exists());
        let _ = fs::remove_file(&p);
    }

    #[test]
    fn hash_distinto_borra_el_archivo_y_da_error() {
        let p = archivo("mal");
        let err = verify_sha256(&p, &"0".repeat(64)).unwrap_err();
        assert!(err.contains("SHA-256 mismatch"), "{err}");
        assert!(!p.exists(), "el archivo alterado no debe quedar en disco");
    }

    #[test]
    fn hash_vacio_no_pasa() {
        let p = archivo("vacio");
        assert!(verify_sha256(&p, "").is_err());
        assert!(!p.exists());
    }
}
