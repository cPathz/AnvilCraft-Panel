//! Pruebas del proveedor playit. Las de la API usan un **servidor HTTP falso**
//! en 127.0.0.1 que responde como playit (formato del código oficial
//! v2.0.2). La prueba real (`--ignored`) usa el agente de desarrollo de
//! TUNELES §7.4b.

use super::api::*;
use super::*;
use std::io::{BufRead, BufReader, Read, Write};
use std::sync::{Arc, Mutex};

const CLAVE: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

fn tmp(nombre: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("anvil-playit-{nombre}-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&d).unwrap();
    d
}

#[derive(Debug, Clone)]
struct Pedido {
    ruta: String,
    auth: Option<String>,
    cuerpo: serde_json::Value,
}

/// Servidor falso: responde en orden las `respuestas` (código HTTP, cuerpo);
/// la última se repite. Anota cada pedido.
fn servidor(respuestas: Vec<(u16, String)>) -> (String, Arc<Mutex<Vec<Pedido>>>) {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", l.local_addr().unwrap());
    let pedidos = Arc::new(Mutex::new(Vec::new()));
    let anotados = pedidos.clone();
    std::thread::spawn(move || {
        let mut i = 0;
        for c in l.incoming().flatten() {
            let mut r = BufReader::new(c);
            let mut linea = String::new();
            r.read_line(&mut linea).unwrap();
            let ruta = linea.split_whitespace().nth(1).unwrap_or("").to_string();
            let (mut largo, mut auth) = (0usize, None);
            loop {
                linea.clear();
                if r.read_line(&mut linea).map_or(true, |n| n <= 2) {
                    break;
                }
                let (k, v) = linea.split_once(':').unwrap_or(("", ""));
                match k.to_ascii_lowercase().as_str() {
                    "content-length" => largo = v.trim().parse().unwrap_or(0),
                    "authorization" => auth = Some(v.trim().to_string()),
                    _ => {}
                }
            }
            let mut cuerpo = vec![0u8; largo];
            r.read_exact(&mut cuerpo).unwrap();
            anotados.lock().unwrap().push(Pedido {
                ruta,
                auth,
                cuerpo: serde_json::from_slice(&cuerpo).unwrap_or(serde_json::Value::Null),
            });
            let (codigo, texto) = respuestas[i.min(respuestas.len() - 1)].clone();
            i += 1;
            let mut c = r.into_inner();
            let _ = write!(
                c,
                "HTTP/1.1 {codigo} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{texto}",
                texto.len()
            );
        }
    });
    (base, pedidos)
}

fn ok(data: serde_json::Value) -> (u16, String) {
    (200, serde_json::json!({ "status": "success", "data": data }).to_string())
}
fn fail(motivo: &str) -> (u16, String) {
    (400, serde_json::json!({ "status": "fail", "data": motivo }).to_string())
}

fn api(base: &str, clave: Option<&str>) -> Api {
    Api::new(reqwest::Client::new(), base, clave.map(str::to_string))
}

const RAPIDO: Duration = Duration::from_millis(20);
const PLAZO: Duration = Duration::from_secs(10);

#[tokio::test]
async fn vincular_espera_la_aprobacion_y_guarda_la_clave() {
    let (base, pedidos) = servidor(vec![
        ok("WaitingForUserVisit".into()),
        ok("WaitingForUserVisit".into()),
        ok("WaitingForUser".into()),
        ok("UserAccepted".into()),
        fail("NotAccepted"), // aprobado pero playit aún no lo tiene listo
        ok(serde_json::json!({ "secret_key": CLAVE })),
    ]);
    let d = tmp("vincular");
    let secreto = d.join("playit.toml");
    let mut estados = Vec::new();
    link_account(&api(&base, None), "0a1b2c3d4e", &secreto, RAPIDO, PLAZO, &mut |s| estados.push(s.clone()))
        .await
        .unwrap();
    assert_eq!(read_secret(&secreto).as_deref(), Some(CLAVE));
    // Cada estado se avisa una vez, aunque playit lo repita.
    assert_eq!(estados, vec![ClaimSetup::WaitingForUserVisit, ClaimSetup::WaitingForUser, ClaimSetup::Accepted]);
    let p = pedidos.lock().unwrap();
    assert_eq!(p.len(), 6);
    assert_eq!(p[0].ruta, "/claim/setup");
    assert_eq!(p[0].cuerpo["code"], "0a1b2c3d4e");
    assert_eq!(p[0].cuerpo["agent_type"], "self-managed", "solo self-managed puede crear túneles");
    assert!(p[0].cuerpo["version"].as_str().unwrap().starts_with("AnvilCraft"));
    assert_eq!(p[5].ruta, "/claim/exchange");
    assert!(p.iter().all(|x| x.auth.is_none()), "vincular no manda clave");
    let _ = fs::remove_dir_all(d);
}

#[tokio::test]
async fn vinculo_rechazado_o_vencido_no_guarda_nada() {
    let d = tmp("rechazo");
    let secreto = d.join("playit.toml");
    let (base, _) = servidor(vec![ok("WaitingForUser".into()), ok("UserRejected".into())]);
    let e = link_account(&api(&base, None), "0a1b2c3d4e", &secreto, RAPIDO, PLAZO, &mut |_| {}).await;
    assert!(e.unwrap_err().contains("rejected"));
    let (base, _) = servidor(vec![fail("CodeExpired")]);
    let e = link_account(&api(&base, None), "0a1b2c3d4e", &secreto, RAPIDO, PLAZO, &mut |_| {}).await;
    assert!(e.unwrap_err().contains("CodeExpired"));
    let (base, _) = servidor(vec![ok("WaitingForUser".into())]);
    let e = link_account(&api(&base, None), "0a1b2c3d4e", &secreto, RAPIDO, Duration::from_millis(200), &mut |_| {})
        .await;
    assert!(e.unwrap_err().contains("Timed out"));
    assert!(!secreto.exists());
    let _ = fs::remove_dir_all(d);
}

#[tokio::test]
async fn una_clave_rara_no_se_guarda() {
    let d = tmp("rara");
    let secreto = d.join("playit.toml");
    for rara in ["corta", "abc\"\nsecret_key = \"otra0123456789abcdef0123456789", &"x".repeat(300)] {
        let (base, _) = servidor(vec![ok("UserAccepted".into()), ok(serde_json::json!({ "secret_key": rara }))]);
        let e = link_account(&api(&base, None), "0a1b2c3d4e", &secreto, RAPIDO, PLAZO, &mut |_| {}).await;
        assert!(e.is_err(), "aceptó {rara:?}");
        assert!(!secreto.exists());
    }
    let _ = fs::remove_dir_all(d);
}

#[test]
fn el_archivo_de_la_clave() {
    let d = tmp("archivo");
    let s = d.join("playit.toml");
    assert_eq!(read_secret(&s), None);
    write_secret(&s, CLAVE).unwrap();
    assert_eq!(fs::read_to_string(&s).unwrap(), format!("secret_key = \"{CLAVE}\"\n"));
    assert_eq!(read_secret(&s).as_deref(), Some(CLAVE));
    // Un archivo con algo raro se trata como "sin vincular".
    fs::write(&s, "secret_key = \"con espacios y cosas raras 0123456789\"\n").unwrap();
    assert_eq!(read_secret(&s), None);
    fs::write(&s, "esto no es toml {").unwrap();
    assert_eq!(read_secret(&s), None);
    remove_secret(&s).unwrap();
    remove_secret(&s).unwrap(); // dos veces no falla
    assert!(!s.exists());
    assert!(!d.read_dir().unwrap().flatten().any(|e| e.file_name().to_string_lossy().contains("tmp-")));
    let _ = fs::remove_dir_all(d);
}

#[test]
fn codigo_de_vinculo() {
    let a = new_claim_code();
    assert_eq!(a.len(), 10);
    assert!(a.chars().all(|c| c.is_ascii_hexdigit()));
    assert_ne!(a, new_claim_code());
    assert_eq!(claim_url(&a).unwrap(), format!("https://playit.gg/claim/{a}"));
    assert!(claim_url("../x").is_err());
    assert!(claim_url("0a1b2c3d4e?x=1").is_err());
}

#[tokio::test]
async fn la_clave_va_en_el_encabezado_y_nunca_en_un_error() {
    // Un servidor que repite la clave en su mensaje de error.
    let (base, pedidos) = servidor(vec![(
        401,
        serde_json::json!({ "status": "error", "data": { "type": "auth", "message": format!("bad key {CLAVE}") } })
            .to_string(),
    )]);
    let e = api(&base, Some(CLAVE)).tunnels_list().await.unwrap_err();
    let texto = e.to_string();
    assert!(!texto.contains(CLAVE), "la clave salió en el error: {texto}");
    assert!(texto.contains("[OCULTO]"));
    assert!(matches!(e, ApiError::Api { ref kind, .. } if kind == "auth"));
    assert_eq!(pedidos.lock().unwrap()[0].auth.as_deref(), Some(format!("Agent-Key {CLAVE}").as_str()));
}

#[tokio::test]
async fn crear_tunel_apunta_a_esta_pc_y_al_puerto_de_la_instancia() {
    let (base, pedidos) = servidor(vec![
        ok(serde_json::json!({ "id": "33333333-3333-3333-3333-333333333333" })),
        fail("RequiresVerifiedAccount"),
        (429, "{}".into()),
    ]);
    let a = api(&base, Some(CLAVE));
    let id = a.tunnels_create("agente-1", "terraria", 7790, "Terraria - Mi mundo").await.unwrap();
    assert_eq!(id, "33333333-3333-3333-3333-333333333333");
    let p = pedidos.lock().unwrap()[0].clone();
    assert_eq!(p.ruta, "/tunnels/create");
    assert_eq!(p.cuerpo["tunnel_type"], "terraria");
    assert_eq!(p.cuerpo["port_type"], "tcp");
    assert_eq!(p.cuerpo["port_count"], 1);
    assert_eq!(p.cuerpo["origin"]["type"], "agent");
    assert_eq!(p.cuerpo["origin"]["data"]["agent_id"], "agente-1");
    assert_eq!(p.cuerpo["origin"]["data"]["local_ip"], "127.0.0.1");
    assert_eq!(p.cuerpo["origin"]["data"]["local_port"], 7790);
    // Los "no" de playit llegan con su motivo, tal cual.
    let e = a.tunnels_create("agente-1", "minecraft-java", 25565, "x").await.unwrap_err();
    assert_eq!(e, ApiError::Fail("RequiresVerifiedAccount".into()));
    assert_eq!(pedidos.lock().unwrap()[1].cuerpo["tunnel_type"], "minecraft-java");
    assert_eq!(a.tunnels_list().await.unwrap_err(), ApiError::RateLimited);
    // Una plantilla fuera de la lista ni siquiera se pide.
    let antes = pedidos.lock().unwrap().len();
    assert!(a.tunnels_create("agente-1", "https", 443, "x").await.is_err());
    assert_eq!(pedidos.lock().unwrap().len(), antes);
}

#[test]
fn el_agente_no_arranca_sin_clave_ni_con_un_exe_cambiado() {
    let d = tmp("agente");
    let paths = PlayitPaths { dir: d.clone() };
    let helpers = HelperProcesses::new();
    // Sin vincular.
    assert!(start_agent(&helpers, &paths).unwrap_err().contains("not linked"));
    // Vinculado, pero el .exe no es el verificado.
    write_secret(&paths.secret(), CLAVE).unwrap();
    fs::write(paths.agent_exe(), b"MZ no soy playitd").unwrap();
    assert!(start_agent(&helpers, &paths).unwrap_err().contains("SHA-256"));
    assert!(!helpers.is_running(HELPER_NAME));
    // La clave nunca va en los argumentos.
    let spec = agent_spec(&paths, &socket_path(&paths));
    assert!(spec.args.iter().all(|a| !a.to_string_lossy().contains(CLAVE)));
    assert!(spec.args.iter().any(|a| a == "--secret-path"));
    let _ = fs::remove_dir_all(d);
}

#[test]
fn hay_agente_para_windows_y_linux_x64_y_nada_mas() {
    let w = agent_for("windows", "x86_64").unwrap();
    assert!(w.url.ends_with("/v2.0.2/playitd-windows-x86_64-signed.exe"));
    let l = agent_for("linux", "x86_64").unwrap();
    assert!(l.url.ends_with("/v2.0.2/playit-linux-amd64"));
    assert_ne!(w.sha256, l.sha256);
    for a in [w, l] {
        assert!(a.url.starts_with("https://github.com/playit-cloud/playit-agent/releases/download/v2.0.2/"));
        assert_eq!(a.sha256.len(), 64);
        assert!(a.sha256.chars().all(|c| c.is_ascii_hexdigit()));
    }
    // Sin agente: macOS, ARM, 32 bits.
    for (os, arch) in [("macos", "aarch64"), ("macos", "x86_64"), ("linux", "aarch64"), ("windows", "x86"), ("linux", "arm")] {
        assert_eq!(agent_for(os, arch), None, "{os} {arch}");
    }
    // Este build (Windows x64 o Linux x64) sí tiene.
    assert_eq!(is_supported(), agent_expected().is_ok());
}

#[test]
fn el_socket_de_linux_es_un_archivo_privado_y_corto() {
    let m = Path::new("/home/u/.local/share/com.anvilcraft.panel/modules/internet/playit");
    let t = Path::new("/tmp");
    // Primero /run/user/<uid>.
    assert_eq!(unix_socket_path(Some("/run/user/1000"), m, t, 42).replace(std::path::MAIN_SEPARATOR, "/"), "/run/user/1000/anvilcraft-playit-42.sock");
    // Sin XDG_RUNTIME_DIR (o relativo): la carpeta del módulo.
    let en_modulo = format!("{}/anvilcraft-playit-42.sock", m.display()).replace(std::path::MAIN_SEPARATOR, "/");
    assert_eq!(unix_socket_path(None, m, t, 42).replace(std::path::MAIN_SEPARATOR, "/"), en_modulo);
    assert_eq!(unix_socket_path(Some("run/user/1000"), m, t, 42).replace(std::path::MAIN_SEPARATOR, "/"), en_modulo);
    // Carpeta del módulo demasiado larga: la temporal.
    let largo = Path::new("/home/un-usuario-con-un-nombre-muy-largo/.local/share/com.anvilcraft.panel/modules/internet/playit");
    let r = unix_socket_path(None, largo, t, 42).replace(std::path::MAIN_SEPARATOR, "/");
    assert_eq!(r, "/tmp/anvilcraft-playit-42.sock");
    // Nunca abstracto ni más largo que el límite.
    for r in [unix_socket_path(Some("/run/user/1000"), m, t, u32::MAX), unix_socket_path(None, largo, largo, 1)] {
        assert!(!r.starts_with('@') && r.len() <= MAX_SOCKET_PATH, "{r}");
    }
}

/// Prueba real con el agente de desarrollo (TUNELES §7.4b), desde la raíz
/// de `src-tauri`:
/// `cargo test --lib --features internet-playit -- --ignored prueba_real_playit --nocapture`
/// Baja `playitd` de GitHub (verificado), lo arranca, crea un túnel, lo ve
/// en la lista y lo borra. No imprime la clave.
#[tokio::test]
#[ignore]
async fn prueba_real_playit() {
    // La clave de desarrollo se usa donde está (scratch/, ignorado por git):
    // nunca se copia a otro lado (TUNELES §7.4b).
    let paths = PlayitPaths { dir: Path::new(env!("CARGO_MANIFEST_DIR")).join("../scratch/playit/prueba-sm") };
    let clave = read_secret(&paths.secret()).expect("falta la clave del agente de desarrollo");

    let http = reqwest::Client::new();
    let exe = ensure_agent(&http, &paths, &mut |_, _| {}).await.unwrap();
    assert!(download::is_verified(&exe, &agent_expected().unwrap()));

    let a = Api::new(http, API_BASE, Some(clave));
    let rd = a.rundata().await.unwrap();
    println!("agente: tipo {} | cuenta {}", rd.agent_type, rd.account_status);
    assert_eq!(rd.agent_type, "self-managed");

    let helpers = HelperProcesses::new();
    let pid = start_agent(&helpers, &paths).unwrap();
    println!("playitd corriendo, PID {pid}");

    let antes = a.tunnels_list().await.unwrap();
    println!("puertos TCP: {} de {}", antes.tcp.claimed, antes.tcp.allowed);
    let id = a.tunnels_create(&rd.agent_id, "terraria", 7791, "AnvilCraft prueba 2.1").await.unwrap();
    let mut visto = None;
    for _ in 0..15 {
        let l = a.tunnels_list().await.unwrap();
        if let Some(t) = l.tunnels.into_iter().find(|t| t.id == id) {
            if t.host.is_some() {
                visto = Some(t);
                break;
            }
        }
        tokio::time::sleep(Duration::from_secs(2)).await;
    }
    let t = visto.expect("el túnel nuevo no apareció con dirección");
    println!("túnel: {}:{} -> {:?}:{:?} activo {}", t.host.unwrap(), t.port.unwrap(), t.local_ip, t.local_port, t.active);
    assert_eq!(t.local_port, Some(7791));
    assert_eq!(t.agent_id.as_deref(), Some(rd.agent_id.as_str()));
    a.tunnels_enable(&id, false).await.unwrap();
    a.tunnels_delete(&id).await.unwrap();
    let despues = a.tunnels_list().await.unwrap();
    assert!(despues.tunnels.iter().all(|t| t.id != id), "el túnel no se borró");

    assert!(helpers.is_running(HELPER_NAME));
    stop_agent(&helpers);
    assert!(!helpers.is_running(HELPER_NAME));
}
